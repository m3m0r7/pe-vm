use std::cell::RefCell;
use std::path::Path;
use std::process::Command;
use std::rc::Rc;

use crate::pe::{read_compressed_u32, ClrMemberRef, ClrMethodBody, ClrMethodDef};
use crate::vm::{Vm, VmError};

use super::{ClrObjectKind, ClrRuntime, ClrValue, ManagedAssembly};

#[derive(Debug, Clone, Copy)]
struct MethodSig {
    has_this: bool,
    param_count: u32,
}

pub(crate) fn execute_entry(vm: &mut Vm, runtime: &mut ClrRuntime) -> Result<u32, VmError> {
    let assembly = runtime.main_assembly()?.clone();
    let clr = assembly
        .pe
        .directories
        .clr
        .as_ref()
        .ok_or(VmError::InvalidConfig("missing CLR header"))?;
    let token = clr.entry_point_token;
    let method = assembly.metadata.method_def_by_token(&assembly.image, token)?;
    let body = ClrMethodBody::parse(&assembly.pe, &assembly.image, method.rva)?;
    if std::env::var("PE_VM_TRACE").is_ok() {
        super::trace_entry(&method, &body);
    }
    let result = execute_method(vm, runtime, &assembly, &method, Vec::new())?;
    match result {
        ClrValue::I32(value) => Ok(value as u32),
        _ => Ok(0),
    }
}

fn execute_method(
    vm: &mut Vm,
    runtime: &mut ClrRuntime,
    assembly: &ManagedAssembly,
    method: &ClrMethodDef,
    args: Vec<ClrValue>,
) -> Result<ClrValue, VmError> {
    if method.rva == 0 {
        return Ok(ClrValue::Void);
    }
    let body = ClrMethodBody::parse(&assembly.pe, &assembly.image, method.rva)?;
    let mut ip = 0usize;
    let mut stack: Vec<ClrValue> = Vec::with_capacity(body.max_stack as usize);
    let mut locals: Vec<ClrValue> = Vec::new();
    let sig = parse_method_sig(&method.signature)?;
    let limit = std::env::var("PE_VM_CLR_EXEC_LIMIT")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(5_000_000);
    let mut steps = 0u64;

    while ip < body.code.len() {
        steps = steps.wrapping_add(1);
        if steps >= limit {
            return Err(VmError::InvalidConfig("CLR execution limit"));
        }
        let op = body.code[ip];
        ip += 1;
        match op {
            0x00 => {}
            0x02..=0x05 => {
                let idx = (op - 0x02) as usize;
                let value = args.get(idx).cloned().unwrap_or(ClrValue::Void);
                stack.push(value);
            }
            0x06..=0x09 => {
                let idx = (op - 0x06) as usize;
                let value = locals.get(idx).cloned().unwrap_or(ClrValue::Void);
                stack.push(value);
            }
            0x0A..=0x0D => {
                let idx = (op - 0x0A) as usize;
                let value = stack.pop().unwrap_or(ClrValue::Void);
                ensure_locals(&mut locals, idx);
                locals[idx] = value;
            }
            0x0E => {
                let idx = read_u8(&body.code, &mut ip) as usize;
                let value = args.get(idx).cloned().unwrap_or(ClrValue::Void);
                stack.push(value);
            }
            0x11 => {
                let idx = read_u8(&body.code, &mut ip) as usize;
                let value = locals.get(idx).cloned().unwrap_or(ClrValue::Void);
                stack.push(value);
            }
            0x13 => {
                let idx = read_u8(&body.code, &mut ip) as usize;
                let value = stack.pop().unwrap_or(ClrValue::Void);
                ensure_locals(&mut locals, idx);
                locals[idx] = value;
            }
            0x14 => stack.push(ClrValue::Ref(0)),
            0x15 => stack.push(ClrValue::I32(-1)),
            0x16..=0x1E => stack.push(ClrValue::I32((op - 0x16) as i32)),
            0x1F => {
                let value = read_i8(&body.code, &mut ip) as i32;
                stack.push(ClrValue::I32(value));
            }
            0x20 => {
                let value = read_i32(&body.code, &mut ip);
                stack.push(ClrValue::I32(value));
            }
            0x25 => {
                let value = stack.last().cloned().unwrap_or(ClrValue::Void);
                stack.push(value);
            }
            0x26 => {
                let _ = stack.pop();
            }
            0x28 | 0x6F => {
                let token = read_u32(&body.code, &mut ip);
                let result = execute_call(vm, runtime, assembly, token, &mut stack)?;
                if !matches!(result, ClrValue::Void) {
                    stack.push(result);
                }
            }
            0x2A => {
                return Ok(stack.pop().unwrap_or(ClrValue::Void));
            }
            0x2B => {
                let rel = read_i8(&body.code, &mut ip) as i32;
                ip = adjust_ip(ip, rel);
            }
            0x2C => {
                let rel = read_i8(&body.code, &mut ip) as i32;
                if is_falsey(stack.pop()) {
                    ip = adjust_ip(ip, rel);
                }
            }
            0x2D => {
                let rel = read_i8(&body.code, &mut ip) as i32;
                if !is_falsey(stack.pop()) {
                    ip = adjust_ip(ip, rel);
                }
            }
            0x2E..=0x37 => {
                let rel = read_i8(&body.code, &mut ip) as i32;
                if branch_compare(&mut stack, op) {
                    ip = adjust_ip(ip, rel);
                }
            }
            0x38 => {
                let rel = read_i32(&body.code, &mut ip);
                ip = adjust_ip(ip, rel);
            }
            0x39 => {
                let rel = read_i32(&body.code, &mut ip);
                if is_falsey(stack.pop()) {
                    ip = adjust_ip(ip, rel);
                }
            }
            0x3A => {
                let rel = read_i32(&body.code, &mut ip);
                if !is_falsey(stack.pop()) {
                    ip = adjust_ip(ip, rel);
                }
            }
            0x3B..=0x44 => {
                let rel = read_i32(&body.code, &mut ip);
                if branch_compare(&mut stack, op) {
                    ip = adjust_ip(ip, rel);
                }
            }
            0x58 => bin_i32(&mut stack, |a, b| a.wrapping_add(b)),
            0x59 => bin_i32(&mut stack, |a, b| a.wrapping_sub(b)),
            0x5A => bin_i32(&mut stack, |a, b| a.wrapping_mul(b)),
            0x5B => bin_i32(&mut stack, |a, b| a.wrapping_div(b)),
            0x5C => bin_i32(&mut stack, |a, b| a.wrapping_div(b)),
            0x5D => bin_i32(&mut stack, |a, b| a.wrapping_rem(b)),
            0x5F => bin_i32(&mut stack, |a, b| a & b),
            0x60 => bin_i32(&mut stack, |a, b| a | b),
            0x61 => bin_i32(&mut stack, |a, b| a ^ b),
            0x62 => bin_i32(&mut stack, |a, b| a << (b & 31)),
            0x63 => bin_i32(&mut stack, |a, b| a >> (b & 31)),
            0x64 => bin_i32(&mut stack, |a, b| ((a as u32) >> (b & 31)) as i32),
            0x69 => {
                let value = stack.pop().unwrap_or(ClrValue::I32(0));
                let conv = match value {
                    ClrValue::I32(v) => v,
                    ClrValue::I64(v) => v as i32,
                    ClrValue::Ref(v) => v as i32,
                    ClrValue::Str(_) | ClrValue::Array(_) | ClrValue::Void => 0,
                };
                stack.push(ClrValue::I32(conv));
            }
            0xD1 | 0xD2 | 0xD3 | 0xD4 | 0xD5 | 0xE0 => {
                let value = pop_i32(&mut stack);
                stack.push(ClrValue::I32(value));
            }
            0x72 => {
                let token = read_u32(&body.code, &mut ip);
                let text = assembly
                    .metadata
                    .user_string(&assembly.image, token)
                    .unwrap_or_default();
                stack.push(ClrValue::Str(text));
            }
            0x7A => {
                let _ = stack.pop();
            }
            0x7B => {
                let token = read_u32(&body.code, &mut ip);
                let obj = stack.pop().unwrap_or(ClrValue::Ref(0));
                let value = match obj {
                    ClrValue::Ref(id) if id != 0 => runtime.load_field(id, token),
                    _ => ClrValue::Void,
                };
                stack.push(value);
            }
            0x7C => {
                let _token = read_u32(&body.code, &mut ip);
                let obj = stack.pop().unwrap_or(ClrValue::Ref(0));
                stack.push(match obj {
                    ClrValue::Ref(id) => ClrValue::Ref(id),
                    _ => ClrValue::Ref(0),
                });
            }
            0x7D => {
                let token = read_u32(&body.code, &mut ip);
                let value = stack.pop().unwrap_or(ClrValue::Void);
                let obj = stack.pop().unwrap_or(ClrValue::Ref(0));
                if let ClrValue::Ref(id) = obj {
                    runtime.store_field(id, token, value);
                }
            }
            0x7E => {
                let token = read_u32(&body.code, &mut ip);
                stack.push(runtime.load_static(token));
            }
            0x7F => {
                let _token = read_u32(&body.code, &mut ip);
                stack.push(ClrValue::Ref(0));
            }
            0x80 => {
                let token = read_u32(&body.code, &mut ip);
                let value = stack.pop().unwrap_or(ClrValue::Void);
                runtime.store_static(token, value);
            }
            0x8D => {
                let _token = read_u32(&body.code, &mut ip);
                let len = pop_i32(&mut stack).max(0) as usize;
                stack.push(ClrValue::Array(Rc::new(RefCell::new(vec![
                    ClrValue::Void;
                    len
                ]))));
            }
            0x8E => {
                let value = stack.pop().unwrap_or(ClrValue::Void);
                let len = match value {
                    ClrValue::Array(items) => items.borrow().len() as i32,
                    ClrValue::Ref(0) => 0,
                    _ => 0,
                };
                stack.push(ClrValue::I32(len));
            }
            0x8F => {
                let _token = read_u32(&body.code, &mut ip);
                let _index = pop_i32(&mut stack);
                let _array = stack.pop();
                stack.push(ClrValue::Ref(0));
            }
            0x90..=0x9A => {
                let index = pop_i32(&mut stack).max(0) as usize;
                let array = stack.pop().unwrap_or(ClrValue::Void);
                let element = match array {
                    ClrValue::Array(items) => items
                        .borrow()
                        .get(index)
                        .cloned()
                        .unwrap_or(ClrValue::Void),
                    _ => ClrValue::Void,
                };
                if op == 0x9A {
                    match element {
                        ClrValue::Void => stack.push(ClrValue::Ref(0)),
                        value => stack.push(value),
                    }
                } else {
                    let value = match element {
                        ClrValue::I32(v) => v,
                        ClrValue::I64(v) => v as i32,
                        ClrValue::Ref(v) => v as i32,
                        _ => 0,
                    };
                    stack.push(ClrValue::I32(value));
                }
            }
            0x9B..=0xA2 => {
                let value = stack.pop().unwrap_or(ClrValue::Void);
                let index = pop_i32(&mut stack).max(0) as usize;
                let array = stack.pop().unwrap_or(ClrValue::Void);
                if let ClrValue::Array(items) = array {
                    let mut items = items.borrow_mut();
                    if index >= items.len() {
                        items.resize(index + 1, ClrValue::Void);
                    }
                    let stored = if op == 0xA2 {
                        value
                    } else {
                        match value {
                            ClrValue::I32(v) => ClrValue::I32(v),
                            ClrValue::I64(v) => ClrValue::I32(v as i32),
                            ClrValue::Ref(v) => ClrValue::I32(v as i32),
                            _ => ClrValue::I32(0),
                        }
                    };
                    items[index] = stored;
                }
            }
            0xA3 => {
                let _token = read_u32(&body.code, &mut ip);
                let index = pop_i32(&mut stack).max(0) as usize;
                let array = stack.pop().unwrap_or(ClrValue::Void);
                let element = match array {
                    ClrValue::Array(items) => items
                        .borrow()
                        .get(index)
                        .cloned()
                        .unwrap_or(ClrValue::Void),
                    _ => ClrValue::Void,
                };
                stack.push(element);
            }
            0xA4 => {
                let _token = read_u32(&body.code, &mut ip);
                let value = stack.pop().unwrap_or(ClrValue::Void);
                let index = pop_i32(&mut stack).max(0) as usize;
                let array = stack.pop().unwrap_or(ClrValue::Void);
                if let ClrValue::Array(items) = array {
                    let mut items = items.borrow_mut();
                    if index >= items.len() {
                        items.resize(index + 1, ClrValue::Void);
                    }
                    items[index] = value;
                }
            }
            0x73 => {
                let token = read_u32(&body.code, &mut ip);
                let obj = alloc_object(runtime);
                let _ = execute_newobj(vm, runtime, assembly, token, obj, &mut stack);
                stack.push(ClrValue::Ref(obj));
            }
            0xD0 => {
                let token = read_u32(&body.code, &mut ip);
                stack.push(ClrValue::I32(token as i32));
            }
            0xFE => {
                let extended = read_u8(&body.code, &mut ip);
                match extended {
                    0x01 => {
                        let right = pop_i32(&mut stack);
                        let left = pop_i32(&mut stack);
                        stack.push(ClrValue::I32((left == right) as i32));
                    }
                    0x02 => {
                        let right = pop_i32(&mut stack);
                        let left = pop_i32(&mut stack);
                        stack.push(ClrValue::I32((left > right) as i32));
                    }
                    0x03 => {
                        let right = pop_i32(&mut stack) as u32;
                        let left = pop_i32(&mut stack) as u32;
                        stack.push(ClrValue::I32((left > right) as i32));
                    }
                    0x04 => {
                        let right = pop_i32(&mut stack);
                        let left = pop_i32(&mut stack);
                        stack.push(ClrValue::I32((left < right) as i32));
                    }
                    0x05 => {
                        let right = pop_i32(&mut stack) as u32;
                        let left = pop_i32(&mut stack) as u32;
                        stack.push(ClrValue::I32((left < right) as i32));
                    }
                    _ => {
                        if std::env::var("PE_VM_TRACE").is_ok() {
                            eprintln!("[pe_vm] CLR unsupported opcode 0xFE{:02X}", extended);
                        }
                        return Err(VmError::InvalidConfig("unsupported CLR opcode"));
                    }
                }
            }
            other => {
                if std::env::var("PE_VM_TRACE").is_ok() {
                    eprintln!("[pe_vm] CLR unsupported opcode 0x{other:02X}");
                }
                return Err(VmError::InvalidConfig("unsupported CLR opcode"));
            }
        }
    }
    if sig.param_count == 0 {
        Ok(ClrValue::Void)
    } else {
        Ok(stack.pop().unwrap_or(ClrValue::Void))
    }
}

fn execute_call(
    vm: &mut Vm,
    runtime: &mut ClrRuntime,
    assembly: &ManagedAssembly,
    token: u32,
    stack: &mut Vec<ClrValue>,
) -> Result<ClrValue, VmError> {
    let table = token >> 24;
    match table {
        0x06 => {
            let method = assembly.metadata.method_def_by_token(&assembly.image, token)?;
            let sig = parse_method_sig(&method.signature)?;
            let args = pop_args(stack, sig)?;
            execute_method(vm, runtime, assembly, &method, args)
        }
        0x0A => {
            let member = assembly.metadata.member_ref_by_token(&assembly.image, token)?;
            let sig = parse_method_sig(&member.signature)?;
            let args = pop_args(stack, sig)?;
            execute_memberref_call(vm, runtime, assembly, &member, sig, args)
        }
        _ => Err(VmError::InvalidConfig("unsupported CLR call token")),
    }
}

fn execute_newobj(
    vm: &mut Vm,
    runtime: &mut ClrRuntime,
    assembly: &ManagedAssembly,
    token: u32,
    obj: u32,
    stack: &mut Vec<ClrValue>,
) -> Result<(), VmError> {
    let table = token >> 24;
    match table {
        0x06 => {
            let method = assembly.metadata.method_def_by_token(&assembly.image, token)?;
            let sig = parse_method_sig(&method.signature)?;
            let mut args = pop_args(stack, sig)?;
            args.insert(0, ClrValue::Ref(obj));
            let _ = execute_method(vm, runtime, assembly, &method, args)?;
            Ok(())
        }
        0x0A => {
            let member = assembly.metadata.member_ref_by_token(&assembly.image, token)?;
            if let Ok((type_name, _)) = resolve_memberref(assembly, &member) {
                if type_name == "System.Text.StringBuilder" {
                    runtime.set_object_kind(obj, ClrObjectKind::StringBuilder(String::new()));
                } else if type_name == "System.Diagnostics.ProcessStartInfo" {
                    runtime.set_object_kind(
                        obj,
                        ClrObjectKind::ProcessStartInfo {
                            file: String::new(),
                            args: String::new(),
                            dir: String::new(),
                        },
                    );
                } else if type_name == "System.Diagnostics.Process" {
                    runtime.set_object_kind(
                        obj,
                        ClrObjectKind::Process {
                            exit_code: None,
                            start_info: None,
                        },
                    );
                } else if type_name == "System.IO.MemoryStream" || type_name == "System.IO.Stream" {
                    runtime.set_object_kind(
                        obj,
                        ClrObjectKind::Stream {
                            data: Vec::new(),
                            pos: 0,
                        },
                    );
                }
            }
            let sig = parse_method_sig(&member.signature)?;
            let mut args = pop_args(stack, sig)?;
            args.insert(0, ClrValue::Ref(obj));
            let _ = execute_memberref_call(vm, runtime, assembly, &member, sig, args)?;
            Ok(())
        }
        _ => Ok(()),
    }
}

fn execute_memberref_call(
    vm: &mut Vm,
    _runtime: &mut ClrRuntime,
    assembly: &ManagedAssembly,
    member: &ClrMemberRef,
    sig: MethodSig,
    args: Vec<ClrValue>,
) -> Result<ClrValue, VmError> {
    let (type_name, method_name) = resolve_memberref(assembly, member)?;
    match (type_name.as_str(), method_name.as_str()) {
        (_, ".ctor") => Ok(ClrValue::Void),
        ("System.Console", "WriteLine") | ("System.Diagnostics.Debug", "WriteLine") => {
            write_args(vm, &args, sig.has_this);
            vm.write_stdout("\n");
            Ok(ClrValue::Void)
        }
        ("System.Console", "Write") => {
            write_args(vm, &args, sig.has_this);
            Ok(ClrValue::Void)
        }
        ("System.Text.StringBuilder", "Append") => {
            let Some(ClrValue::Ref(obj)) = args.get(0).cloned() else {
                return Ok(ClrValue::Void);
            };
            let mut text = String::new();
            for value in args.iter().skip(1) {
                text.push_str(&format_value(value));
            }
            if let Some(ClrObjectKind::StringBuilder(buf)) = _runtime.object_kind_mut(obj) {
                buf.push_str(&text);
            }
            Ok(ClrValue::Ref(obj))
        }
        ("System.Text.StringBuilder", "ToString") => {
            let Some(ClrValue::Ref(obj)) = args.get(0).cloned() else {
                return Ok(ClrValue::Str(String::new()));
            };
            let text = match _runtime.object_kind_mut(obj) {
                Some(ClrObjectKind::StringBuilder(buf)) => buf.clone(),
                _ => String::new(),
            };
            Ok(ClrValue::Str(text))
        }
        ("System.Reflection.Assembly", "GetExecutingAssembly")
        | ("System.Reflection.Assembly", "GetCallingAssembly")
        | ("System.Reflection.Assembly", "GetEntryAssembly") => Ok(ClrValue::Ref(alloc_object(_runtime))),
        ("System.Reflection.MemberInfo", "get_DeclaringType") => {
            Ok(ClrValue::Ref(alloc_object(_runtime)))
        }
        ("System.Reflection.Assembly", "GetManifestResourceNames") => {
            let names = assembly
                .metadata
                .manifest_resources(&assembly.image)
                .unwrap_or_default()
                .into_iter()
                .map(|res| ClrValue::Str(res.name))
                .collect::<Vec<_>>();
            Ok(ClrValue::Array(Rc::new(RefCell::new(names))))
        }
        ("System.Reflection.Assembly", "GetManifestResourceStream")
        | ("System.Diagnostics.StackTrace", "GetFrame")
        | ("System.Diagnostics.StackFrame", "GetMethod") => {
            let name = args
                .iter()
                .rev()
                .find_map(clr_value_to_string)
                .unwrap_or_default();
            let data = assembly
                .metadata
                .manifest_resource_bytes(&assembly.pe, &assembly.image, &name)
                .unwrap_or(None)
                .unwrap_or_default();
            let obj = _runtime.alloc_object(ClrObjectKind::Stream { data, pos: 0 });
            Ok(ClrValue::Ref(obj))
        }
        ("System.Diagnostics.ProcessStartInfo", "set_FileName") => {
            if let (Some(ClrValue::Ref(obj)), Some(value)) = (args.get(0), args.get(1)) {
                if let Some(ClrObjectKind::ProcessStartInfo { file, .. }) =
                    _runtime.object_kind_mut(*obj)
                {
                    *file = format_value(value);
                }
            }
            Ok(ClrValue::Void)
        }
        ("System.Diagnostics.ProcessStartInfo", "set_Arguments") => {
            if let (Some(ClrValue::Ref(obj)), Some(value)) = (args.get(0), args.get(1)) {
                if let Some(ClrObjectKind::ProcessStartInfo { args: out, .. }) =
                    _runtime.object_kind_mut(*obj)
                {
                    *out = format_value(value);
                }
            }
            Ok(ClrValue::Void)
        }
        ("System.Diagnostics.ProcessStartInfo", "set_WorkingDirectory") => {
            if let (Some(ClrValue::Ref(obj)), Some(value)) = (args.get(0), args.get(1)) {
                if let Some(ClrObjectKind::ProcessStartInfo { dir, .. }) =
                    _runtime.object_kind_mut(*obj)
                {
                    *dir = format_value(value);
                }
            }
            Ok(ClrValue::Void)
        }
        ("System.Diagnostics.Process", "set_StartInfo") => {
            if let (Some(ClrValue::Ref(proc_obj)), Some(ClrValue::Ref(info_obj))) =
                (args.get(0), args.get(1))
            {
                if let Some(ClrObjectKind::Process { start_info, .. }) =
                    _runtime.object_kind_mut(*proc_obj)
                {
                    *start_info = Some(*info_obj);
                }
            }
            Ok(ClrValue::Void)
        }
        ("System.Diagnostics.Process", "Start") => {
            let mut file = String::new();
            let mut arg_line = String::new();
            let mut dir = String::new();
            let mut proc_obj = None;
            let mut start_info = None;
            if sig.has_this {
                if let Some(ClrValue::Ref(obj)) = args.get(0) {
                    proc_obj = Some(*obj);
                    if let Some(ClrObjectKind::Process { start_info: info, .. }) =
                        _runtime.object_kind_mut(*obj)
                    {
                        start_info = *info;
                    }
                }
            }
            if start_info.is_none() {
                for value in &args {
                    if let ClrValue::Ref(obj) = value {
                        if matches!(
                            _runtime.object_kind_mut(*obj),
                            Some(ClrObjectKind::ProcessStartInfo { .. })
                        ) {
                            start_info = Some(*obj);
                            break;
                        }
                    }
                }
            }
            if let Some(info_id) = start_info {
                if let Some(ClrObjectKind::ProcessStartInfo {
                    file: info_file,
                    args: info_args,
                    dir: info_dir,
                }) = _runtime.object_kind_mut(info_id)
                {
                    file = info_file.clone();
                    arg_line = info_args.clone();
                    dir = info_dir.clone();
                }
            } else {
                if let Some(first) = args.iter().find_map(clr_value_to_string) {
                    file = first;
                }
                if args.len() >= 2 {
                    if let Some(second) = clr_value_to_string(&args[args.len() - 1]) {
                        if second != file {
                            arg_line = second;
                        }
                    }
                }
            }
            if file.is_empty() {
                return Ok(if sig.has_this {
                    ClrValue::I32(0)
                } else {
                    ClrValue::Ref(0)
                });
            }
            let proc_id = proc_obj.unwrap_or_else(|| {
                _runtime.alloc_object(ClrObjectKind::Process {
                    exit_code: None,
                    start_info,
                })
            });
            let exit_code = run_host_process(vm, &file, &arg_line, &dir);
            if let Some(ClrObjectKind::Process { exit_code: slot, .. }) =
                _runtime.object_kind_mut(proc_id)
            {
                *slot = exit_code;
            }
            if sig.has_this {
                Ok(ClrValue::I32(if exit_code.is_some() { 1 } else { 0 }))
            } else {
                Ok(ClrValue::Ref(proc_id))
            }
        }
        ("System.Diagnostics.Process", "get_ExitCode") => {
            let code = args
                .get(0)
                .and_then(|value| match value {
                    ClrValue::Ref(obj) => _runtime
                        .object_kind_mut(*obj)
                        .and_then(|kind| match kind {
                            ClrObjectKind::Process { exit_code, .. } => *exit_code,
                            _ => None,
                        }),
                    _ => None,
                })
                .unwrap_or(0);
            Ok(ClrValue::I32(code))
        }
        ("System.IO.Stream", "Read") => {
            let mut read_len = 0i32;
            let Some(ClrValue::Ref(obj)) = args.get(0).cloned() else {
                return Ok(ClrValue::I32(0));
            };
            let buf = args.get(1).cloned().unwrap_or(ClrValue::Void);
            let offset = args.get(2).cloned().unwrap_or(ClrValue::I32(0));
            let count = args.get(3).cloned().unwrap_or(ClrValue::I32(0));
            let offset = match offset {
                ClrValue::I32(v) => v.max(0) as usize,
                _ => 0,
            };
            let count = match count {
                ClrValue::I32(v) => v.max(0) as usize,
                _ => 0,
            };
            if let Some(ClrObjectKind::Stream { data, pos }) = _runtime.object_kind_mut(obj) {
                let available = data.len().saturating_sub(*pos);
                let to_read = available.min(count);
                if let ClrValue::Array(items) = buf {
                    let mut items = items.borrow_mut();
                    let required = offset + to_read;
                    if required > items.len() {
                        items.resize(required, ClrValue::I32(0));
                    }
                    for i in 0..to_read {
                        let byte = data.get(*pos + i).copied().unwrap_or(0);
                        items[offset + i] = ClrValue::I32(byte as i32);
                    }
                }
                *pos = pos.saturating_add(to_read);
                read_len = to_read as i32;
            }
            Ok(ClrValue::I32(read_len))
        }
        ("System.IO.Stream", "ReadByte") => {
            let Some(ClrValue::Ref(obj)) = args.get(0).cloned() else {
                return Ok(ClrValue::I32(-1));
            };
            if let Some(ClrObjectKind::Stream { data, pos }) = _runtime.object_kind_mut(obj) {
                if *pos < data.len() {
                    let byte = data[*pos] as i32;
                    *pos += 1;
                    return Ok(ClrValue::I32(byte));
                }
            }
            Ok(ClrValue::I32(-1))
        }
        ("System.Threading.Monitor", "Enter") | ("System.Threading.Monitor", "Exit") => {
            Ok(ClrValue::Void)
        }
        ("System.Type", "GetTypeFromHandle")
        | ("System.Reflection.MethodBase", "GetMethodFromHandle")
        | ("System.Reflection.FieldInfo", "GetFieldFromHandle") => {
            Ok(ClrValue::Ref(alloc_object(_runtime)))
        }
        ("System.Windows.Forms.Control", "SuspendLayout")
        | ("System.Windows.Forms.Control", "ResumeLayout")
        | ("System.Windows.Forms.Control", "PerformLayout")
        | ("System.Windows.Forms.Control", "set_AllowDrop")
        | ("System.Windows.Forms.Control", "set_ContextMenuStrip")
        | ("System.Windows.Forms.ListBox", "set_DrawMode") => Ok(ClrValue::Void),
        ("System.Diagnostics.Process", "GetCurrentProcess") => Ok(ClrValue::Ref(alloc_object(_runtime))),
        ("System.Diagnostics.Process", "get_ProcessName") => Ok(ClrValue::Str("pe_vm".to_string())),
        ("System.Diagnostics.Process", "GetProcessesByName") => {
            Ok(ClrValue::Array(Rc::new(RefCell::new(Vec::new()))))
        }
        ("System.Windows.Forms.Application", "EnableVisualStyles")
        | ("System.Windows.Forms.Application", "SetCompatibleTextRenderingDefault")
        | ("System.Windows.Forms.Application", "Run")
        | ("System.Windows.Forms.Application", "Exit") => Ok(ClrValue::Void),
        _ => {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] CLR unhandled memberref {}.{}", type_name, method_name);
            }
            Ok(ClrValue::Void)
        }
    }
}

fn resolve_memberref(
    assembly: &ManagedAssembly,
    member: &ClrMemberRef,
) -> Result<(String, String), VmError> {
    let (table, rid) = decode_memberref_parent(member.class)?;
    if table == 0x01 {
        let type_ref = assembly.metadata.type_ref_by_index(&assembly.image, rid)?;
        let type_name = if type_ref.namespace.is_empty() {
            type_ref.name
        } else {
            format!("{}.{}", type_ref.namespace, type_ref.name)
        };
        return Ok((type_name, member.name.clone()));
    }
    Ok(("".to_string(), member.name.clone()))
}

fn decode_memberref_parent(value: u32) -> Result<(u32, usize), VmError> {
    let tag = value & 0x7;
    let rid = (value >> 3) as usize;
    let table = match tag {
        0 => 0x02,
        1 => 0x01,
        2 => 0x1A,
        3 => 0x06,
        4 => 0x1B,
        _ => return Err(VmError::InvalidConfig("invalid memberref parent")),
    };
    Ok((table, rid))
}

fn parse_method_sig(blob: &[u8]) -> Result<MethodSig, VmError> {
    if blob.is_empty() {
        return Err(VmError::InvalidConfig("empty method signature"));
    }
    let flags = blob[0];
    let has_this = flags & 0x20 != 0;
    let mut cursor = 1usize;
    if flags & 0x10 != 0 {
        let (_count, size) = read_compressed_u32(blob, cursor)?;
        cursor += size;
    }
    let (param_count, size) = read_compressed_u32(blob, cursor)?;
    cursor += size;
    let _ = cursor;
    Ok(MethodSig {
        has_this,
        param_count,
    })
}

fn pop_args(stack: &mut Vec<ClrValue>, sig: MethodSig) -> Result<Vec<ClrValue>, VmError> {
    let mut args = Vec::with_capacity(sig.param_count as usize + if sig.has_this { 1 } else { 0 });
    for _ in 0..sig.param_count {
        args.push(stack.pop().unwrap_or(ClrValue::Void));
    }
    if sig.has_this {
        args.push(stack.pop().unwrap_or(ClrValue::Ref(0)));
    }
    args.reverse();
    Ok(args)
}

fn write_args(vm: &mut Vm, args: &[ClrValue], has_this: bool) {
    let start = if has_this { 1 } else { 0 };
    for value in args.iter().skip(start) {
        vm.write_stdout(&format_value(value));
    }
}

fn format_value(value: &ClrValue) -> String {
    match value {
        ClrValue::Str(text) => text.clone(),
        ClrValue::I32(value) => value.to_string(),
        ClrValue::I64(value) => value.to_string(),
        ClrValue::Ref(handle) => format!("obj({handle})"),
        ClrValue::Array(items) => format!("[array len={}]", items.borrow().len()),
        ClrValue::Void => String::new(),
    }
}

fn clr_value_to_string(value: &ClrValue) -> Option<String> {
    match value {
        ClrValue::Str(text) => Some(text.clone()),
        _ => None,
    }
}

fn run_host_process(vm: &Vm, file: &str, args: &str, dir: &str) -> Option<i32> {
    if std::env::var("PE_VM_CLR_HOST_PROCESS").is_err() {
        if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_PROC").is_ok() {
            eprintln!(
                "[pe_vm] CLR Process.Start skipped (set PE_VM_CLR_HOST_PROCESS=1) file={file:?} args={args:?} dir={dir:?}"
            );
        }
        return Some(0);
    }
    let program = resolve_program(vm, file);
    if program.is_empty() {
        return None;
    }
    let mut cmd = Command::new(&program);
    for arg in split_command_args(args) {
        if looks_like_guest_path(&arg) {
            cmd.arg(vm.map_path(&arg));
        } else {
            cmd.arg(arg);
        }
    }
    if !dir.is_empty() {
        let host_dir = vm.map_path(dir);
        cmd.current_dir(host_dir);
    }
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_PROC").is_ok() {
        eprintln!(
            "[pe_vm] CLR Process.Start host program={program:?} args={args:?} dir={dir:?}"
        );
    }
    match cmd.status() {
        Ok(status) => status.code(),
        Err(err) => {
            if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_PROC").is_ok() {
                eprintln!("[pe_vm] CLR Process.Start failed: {err}");
            }
            None
        }
    }
}

fn resolve_program(vm: &Vm, file: &str) -> String {
    if file.is_empty() {
        return String::new();
    }
    if is_path_like(file) {
        let mapped = vm.map_path(file);
        if Path::new(&mapped).exists() {
            return mapped;
        }
        return mapped;
    }
    if let Some(path) = vm.env_value("PATH").or_else(|| vm.env_value("Path")) {
        for entry in path.split(';') {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            let candidate = format!("{entry}\\{file}");
            let mapped = vm.map_path(&candidate);
            if Path::new(&mapped).exists() {
                return mapped;
            }
            if !file.to_ascii_lowercase().ends_with(".exe") {
                let candidate = format!("{entry}\\{file}.exe");
                let mapped = vm.map_path(&candidate);
                if Path::new(&mapped).exists() {
                    return mapped;
                }
            }
        }
    }
    file.to_string()
}

fn split_command_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' => {
                escaped = true;
            }
            '"' => {
                in_quotes = !in_quotes;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    args.push(current.clone());
                    current.clear();
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

fn looks_like_guest_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.get(1) == Some(&b':') || path.starts_with("\\\\") || path.starts_with("//")
}

fn is_path_like(path: &str) -> bool {
    looks_like_guest_path(path) || path.contains('\\') || path.contains('/')
}

fn alloc_object(runtime: &mut ClrRuntime) -> u32 {
    runtime.alloc_object(ClrObjectKind::Plain)
}

fn ensure_locals(locals: &mut Vec<ClrValue>, idx: usize) {
    if idx >= locals.len() {
        locals.resize(idx + 1, ClrValue::Void);
    }
}

fn read_u8(code: &[u8], ip: &mut usize) -> u8 {
    let value = code.get(*ip).copied().unwrap_or(0);
    *ip = ip.saturating_add(1);
    value
}

fn read_i8(code: &[u8], ip: &mut usize) -> i8 {
    read_u8(code, ip) as i8
}

fn read_u32(code: &[u8], ip: &mut usize) -> u32 {
    let start = *ip;
    let mut bytes = [0u8; 4];
    for i in 0..4 {
        bytes[i] = code.get(start + i).copied().unwrap_or(0);
    }
    *ip = ip.saturating_add(4);
    u32::from_le_bytes(bytes)
}

fn read_i32(code: &[u8], ip: &mut usize) -> i32 {
    read_u32(code, ip) as i32
}

fn adjust_ip(ip: usize, rel: i32) -> usize {
    if rel >= 0 {
        ip.wrapping_add(rel as usize)
    } else {
        ip.wrapping_sub((-rel) as usize)
    }
}

fn bin_i32(stack: &mut Vec<ClrValue>, op: impl FnOnce(i32, i32) -> i32) {
    let right = pop_i32(stack);
    let left = pop_i32(stack);
    stack.push(ClrValue::I32(op(left, right)));
}

fn branch_compare(stack: &mut Vec<ClrValue>, op: u8) -> bool {
    let right = pop_i32(stack);
    let left = pop_i32(stack);
    match op {
        0x2E | 0x3B => left == right,
        0x2F | 0x3C => left >= right,
        0x30 | 0x3D => left > right,
        0x31 | 0x3E => left <= right,
        0x32 | 0x3F => left < right,
        0x33 | 0x40 => left != right,
        0x34 | 0x41 => (left as u32) >= (right as u32),
        0x35 | 0x42 => (left as u32) > (right as u32),
        0x36 | 0x43 => (left as u32) <= (right as u32),
        0x37 | 0x44 => (left as u32) < (right as u32),
        _ => false,
    }
}

fn pop_i32(stack: &mut Vec<ClrValue>) -> i32 {
    match stack.pop().unwrap_or(ClrValue::I32(0)) {
        ClrValue::I32(value) => value,
        ClrValue::I64(value) => value as i32,
        _ => 0,
    }
}

fn is_falsey(value: Option<ClrValue>) -> bool {
    match value.unwrap_or(ClrValue::I32(0)) {
        ClrValue::I32(value) => value == 0,
        ClrValue::I64(value) => value == 0,
        ClrValue::Ref(value) => value == 0,
        ClrValue::Void => true,
        ClrValue::Str(text) => text.is_empty(),
        ClrValue::Array(items) => items.borrow().is_empty(),
    }
}
