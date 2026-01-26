//! VARIANT array and argument helpers for COM dispatch.

use crate::vm::windows::oleaut32;
use crate::vm::windows::oleaut32::typelib::{FuncDesc, ParamDesc};
use crate::vm::{ComOutParam, Vm, VmError};

use super::{ComArg, ComValue};
use super::{
    DISP_E_PARAMNOTFOUND, DISP_E_TYPEMISMATCH, PARAMFLAG_FIN, PARAMFLAG_FOUT, PARAMFLAG_FRETVAL,
    VARIANT_SIZE, VT_BOOL, VT_BSTR, VT_BYREF, VT_EMPTY, VT_ERROR, VT_HRESULT, VT_I1, VT_I4,
    VT_INT, VT_NULL, VT_UI1, VT_UI4, VT_UINT, VT_USERDEFINED, VT_VARIANT, VT_VOID,
};

const DEFAULT_BYTE_BUFFER_SIZE: usize = 110_000;

fn variant_bool_value(value: bool) -> u32 {
    if value {
        0xFFFF
    } else {
        0
    }
}

// Build a VARIANT array in right-to-left order.
pub(super) fn build_variant_array(vm: &mut Vm, args: &[ComArg]) -> Result<u32, VmError> {
    if args.is_empty() {
        return Ok(0);
    }
    let total = args.len() * VARIANT_SIZE;
    let base = vm.alloc_bytes(&vec![0u8; total], 4)?;
    for (index, arg) in args.iter().rev().enumerate() {
        let addr = base + (index as u32) * VARIANT_SIZE as u32;
        write_variant(vm, addr, arg)?;
        if std::env::var("PE_VM_TRACE_COM").is_ok() {
            let vt = vm.read_u16(addr).unwrap_or(0);
            eprintln!("[pe_vm] VARIANT[{index}] vt=0x{vt:04X}");
        }
    }
    Ok(base)
}

// Build a VARIANT array using typelib parameter metadata to fill out-params.
pub(super) fn build_variant_array_typed(
    vm: &mut Vm,
    args: &[ComArg],
    func: &FuncDesc,
) -> Result<(u32, usize, Vec<ComOutParam>), VmError> {
    if func.params.is_empty() {
        return Ok((0, 0, Vec::new()));
    }

    // Detect if TypeLib incorrectly marks input params as FRETVAL.
    // If method has explicit return type and only one retval-ish param AND we have args,
    // treat it as an input. Otherwise, skip it from DISPPARAMS.
    let has_explicit_return = func.ret_vt != VT_EMPTY
        && func.ret_vt != 0
        && func.ret_vt != VT_HRESULT
        && func.ret_vt != VT_VOID;
    let retval_index = infer_retval_index(func);
    let only_retval = func.params.len() == 1 && retval_index == Some(0);
    let fretval_is_input = has_explicit_return && only_retval && !args.is_empty();
    if std::env::var("PE_VM_TRACE_COM").is_ok() {
        let flags = func
            .params
            .iter()
            .map(|param| format!("0x{:08X}", param.flags))
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!(
            "[pe_vm] build_variant_array_typed memid=0x{:08X} ret_vt=0x{:04X} args={} params={} retval_index={:?} flags=[{flags}]",
            func.memid,
            func.ret_vt,
            args.len(),
            func.params.len(),
            retval_index
        );
    }

    let expected_inputs = func
        .params
        .iter()
        .enumerate()
        .filter(|(index, param)| {
            let is_retval = retval_index == Some(*index);
            if is_retval {
                return fretval_is_input;
            }
            !is_out_only(param.flags)
        })
        .count();
    if args.len() > expected_inputs {
        let base = build_variant_array(vm, args)?;
        return Ok((base, args.len(), Vec::new()));
    }

    let mut arg_slots = vec![None; func.params.len()];
    let mut required_inputs = Vec::new();
    let mut optional_inputs = Vec::new();
    for (index, param) in func.params.iter().enumerate() {
        let is_retval = retval_index == Some(index);
        if is_retval && !fretval_is_input {
            continue;
        }
        if is_out_only(param.flags) {
            continue;
        }
        if is_skippable_input(param) {
            optional_inputs.push(index);
        } else {
            required_inputs.push(index);
        }
    }
    let mut arg_index = 0usize;
    for index in &required_inputs {
        if let Some(arg) = args.get(arg_index) {
            arg_slots[*index] = Some(arg);
            arg_index += 1;
        }
    }
    for index in &optional_inputs {
        if let Some(arg) = args.get(arg_index) {
            arg_slots[*index] = Some(arg);
            arg_index += 1;
        } else {
            break;
        }
    }
    if arg_index < args.len() {
        let base = build_variant_array(vm, args)?;
        return Ok((base, args.len(), Vec::new()));
    }

    let mut params = Vec::with_capacity(func.params.len());
    let mut out_params = Vec::new();
    for (index, param) in func.params.iter().enumerate() {
        let is_retval = retval_index == Some(index);
        // Skip FRETVAL params unless they should be treated as inputs
        if is_retval && !fretval_is_input {
            continue;
        }
        let out_only = is_out_only(param.flags);
        let in_out = (param.flags & PARAMFLAG_FOUT) != 0 && (param.flags & PARAMFLAG_FIN) != 0;
        let arg = arg_slots[index];
        let force_out = out_only || in_out;
        let (vt, value, out_ptr) = if is_byte_buffer_param(param.vt, param.flags) && arg.is_none() {
            let buffer_len =
                size_hint_for_param(index, func, &arg_slots).unwrap_or(DEFAULT_BYTE_BUFFER_SIZE);
            let buffer_len = buffer_len.max(1);
            let ptr = vm.alloc_bytes(&vec![0u8; buffer_len], 1)?;
            (param.vt, ptr, Some(ptr))
        } else {
            build_param_variant(vm, param.vt, arg, force_out)?
        };
        if let Some(ptr) = out_ptr {
            out_params.push(ComOutParam {
                index,
                vt,
                flags: param.flags,
                ptr,
            });
        }
        params.push(ParamValue { vt, value });
    }

    if params.is_empty() {
        return Ok((0, 0, out_params));
    }

    let total = params.len() * VARIANT_SIZE;
    let base = vm.alloc_bytes(&vec![0u8; total], 4)?;
    for (index, param) in params.iter().rev().enumerate() {
        write_variant_raw(
            vm,
            base + (index as u32) * VARIANT_SIZE as u32,
            param.vt,
            param.value,
        )?;
    }
    Ok((base, params.len(), out_params))
}

// Build a DISPPARAMS structure for Invoke.
pub(super) fn build_disp_params(
    vm: &mut Vm,
    args_ptr: u32,
    arg_count: usize,
    named_args: Option<&[i32]>,
) -> Result<u32, VmError> {
    let base = vm.alloc_bytes(&[0u8; 16], 4)?;
    vm.write_u32(base, args_ptr)?;
    if let Some(args) = named_args {
        let mut raw = Vec::with_capacity(args.len() * 4);
        for arg in args {
            raw.extend_from_slice(&(*arg as u32).to_le_bytes());
        }
        let named_ptr = vm.alloc_bytes(&raw, 4)?;
        vm.write_u32(base + 4, named_ptr)?;
        vm.write_u32(base + 12, args.len() as u32)?;
    } else {
        vm.write_u32(base + 4, 0)?;
        vm.write_u32(base + 12, 0)?;
    }
    vm.write_u32(base + 8, arg_count as u32)?;
    Ok(base)
}

// Write a VARIANT from a COM argument.
fn write_variant(vm: &mut Vm, addr: u32, arg: &ComArg) -> Result<(), VmError> {
    vm.write_u16(addr, VT_EMPTY)?;
    vm.write_u16(addr + 2, 0)?;
    vm.write_u16(addr + 4, 0)?;
    vm.write_u16(addr + 6, 0)?;
    vm.write_u32(addr + 8, 0)?;
    vm.write_u32(addr + 12, 0)?;
    match arg {
        ComArg::I4(value) => {
            vm.write_u16(addr, VT_I4)?;
            vm.write_u32(addr + 8, *value as u32)?;
        }
        ComArg::U32(value) => {
            vm.write_u16(addr, VT_UI4)?;
            vm.write_u32(addr + 8, *value)?;
        }
        ComArg::Bool(value) => {
            vm.write_u16(addr, VT_BOOL)?;
            vm.write_u16(addr + 8, variant_bool_value(*value) as u16)?;
        }
        ComArg::BStr(value) => {
            let bstr = oleaut32::alloc_bstr(vm, value)?;
            vm.write_u16(addr, VT_BSTR)?;
            vm.write_u32(addr + 8, bstr)?;
            if std::env::var("PE_VM_TRACE_COM").is_ok() {
                eprintln!("[pe_vm] VARIANT BSTR {value}");
            }
        }
        ComArg::Ansi(_) => {
            return Err(VmError::Com(DISP_E_TYPEMISMATCH));
        }
    }
    Ok(())
}

struct ParamValue {
    vt: u16,
    value: u32,
}

fn build_param_variant(
    vm: &mut Vm,
    vt: u16,
    arg: Option<&ComArg>,
    force_out: bool,
) -> Result<(u16, u32, Option<u32>), VmError> {
    let base_vt = vt & !VT_BYREF;
    let mut out_ptr = None;
    let value = if let Some(arg) = arg {
        if base_vt == VT_I1 || base_vt == VT_UI1 {
            let value_u8 = match arg {
                ComArg::Ansi(text) => text.as_bytes().first().copied().unwrap_or(0),
                ComArg::I4(value) => *value as u8,
                ComArg::U32(value) => *value as u8,
                ComArg::Bool(value) => {
                    if *value {
                        1
                    } else {
                        0
                    }
                }
                _ => return Err(VmError::Com(DISP_E_TYPEMISMATCH)),
            };
            if (vt & VT_BYREF) != 0 {
                let ptr = alloc_param_buffer(vm, vt)?;
                write_base_value(vm, base_vt, ptr, value_u8 as u32)?;
                out_ptr = Some(ptr);
                value_u8 as u32
            } else {
                value_u8 as u32
            }
        } else {
            let base_value = match (base_vt, arg) {
                (VT_I4 | VT_INT | VT_USERDEFINED | VT_NULL, ComArg::I4(value)) => *value as u32,
                (VT_I4 | VT_INT | VT_USERDEFINED | VT_NULL, ComArg::U32(value)) => *value,
                (VT_UI4 | VT_UINT, ComArg::I4(value)) => *value as u32,
                (VT_UI4 | VT_UINT, ComArg::U32(value)) => *value,
                (VT_UI1, ComArg::I4(value)) => (*value as u32) & 0xFF,
                (VT_UI1, ComArg::U32(value)) => value & 0xFF,
                (VT_BOOL, ComArg::Bool(value)) => variant_bool_value(*value),
                (VT_BOOL, ComArg::I4(value)) => variant_bool_value(*value != 0),
                (VT_BOOL, ComArg::U32(value)) => variant_bool_value(*value != 0),
                (VT_BSTR, ComArg::BStr(text)) => oleaut32::alloc_bstr(vm, text)?,
                _ => return Err(VmError::Com(DISP_E_TYPEMISMATCH)),
            };
            if (vt & VT_BYREF) != 0 {
                let ptr = alloc_param_buffer(vm, vt)?;
                write_base_value(vm, base_vt, ptr, base_value)?;
                out_ptr = Some(ptr);
                ptr
            } else {
                base_value
            }
        }
    } else if !force_out {
        return Ok((VT_ERROR, DISP_E_PARAMNOTFOUND, None));
    } else if (vt & VT_BYREF) != 0 || base_vt == VT_VARIANT || base_vt == VT_USERDEFINED {
        let ptr = alloc_param_buffer(vm, vt)?;
        if base_vt == VT_BSTR {
            let empty = oleaut32::alloc_bstr(vm, "")?;
            write_base_value(vm, base_vt, ptr, empty)?;
        }
        out_ptr = Some(ptr);
        ptr
    } else {
        0
    };
    Ok((vt, value, out_ptr))
}

fn write_variant_raw(vm: &mut Vm, addr: u32, vt: u16, value: u32) -> Result<(), VmError> {
    vm.write_u16(addr, vt)?;
    vm.write_u16(addr + 2, 0)?;
    vm.write_u16(addr + 4, 0)?;
    vm.write_u16(addr + 6, 0)?;
    if vt == VT_BOOL {
        vm.write_u16(addr + 8, value as u16)?;
        vm.write_u16(addr + 10, 0)?;
    } else {
        vm.write_u32(addr + 8, value)?;
    }
    vm.write_u32(addr + 12, 0)?;
    Ok(())
}

fn write_base_value(vm: &mut Vm, base_vt: u16, ptr: u32, value: u32) -> Result<(), VmError> {
    match base_vt {
        VT_BOOL => vm.write_u16(ptr, value as u16),
        VT_I1 | VT_UI1 | VT_I4 | VT_INT | VT_UI4 | VT_UINT | VT_BSTR | VT_NULL => {
            vm.write_u32(ptr, value)
        }
        _ => Err(VmError::Com(DISP_E_TYPEMISMATCH)),
    }
}

fn alloc_param_buffer(vm: &mut Vm, vt: u16) -> Result<u32, VmError> {
    let base = vt & !VT_BYREF;
    let size = match base {
        VT_BOOL => 2,
        VT_I1 | VT_UI1 | VT_I4 | VT_UI4 | VT_BSTR | VT_NULL | VT_INT | VT_UINT => 4,
        VT_VARIANT | VT_USERDEFINED => VARIANT_SIZE,
        _ => 4,
    };
    vm.alloc_bytes(&vec![0u8; size], 4)
}

fn is_out_only(flags: u32) -> bool {
    (flags & PARAMFLAG_FOUT) != 0 && (flags & PARAMFLAG_FIN) == 0
}

fn base_vt(vt: u16) -> u16 {
    vt & !VT_BYREF
}

fn vt_matches_ret(ret_vt: u16, param_vt: u16) -> bool {
    let ret = base_vt(ret_vt);
    let param = base_vt(param_vt);
    match ret {
        VT_I4 | VT_INT | VT_UI4 | VT_UINT => {
            matches!(param, VT_I4 | VT_INT | VT_UI4 | VT_UINT)
        }
        _ => ret == param,
    }
}

fn infer_retval_index(func: &FuncDesc) -> Option<usize> {
    if func.ret_vt == VT_EMPTY || func.ret_vt == 0 {
        return None;
    }
    if let Some((index, _)) = func
        .params
        .iter()
        .enumerate()
        .find(|(_, param)| (param.flags & PARAMFLAG_FRETVAL) != 0)
    {
        return Some(index);
    }
    let out_only = func
        .params
        .iter()
        .enumerate()
        .filter(|(_, param)| is_out_only(param.flags))
        .collect::<Vec<_>>();
    if out_only.len() == 1 && vt_matches_ret(func.ret_vt, out_only[0].1.vt) {
        return Some(out_only[0].0);
    }
    None
}

fn is_byte_buffer_param(vt: u16, flags: u32) -> bool {
    let in_out = (flags & PARAMFLAG_FOUT) != 0 && (flags & PARAMFLAG_FIN) != 0;
    if !in_out || (vt & VT_BYREF) == 0 {
        return false;
    }
    matches!(vt & !VT_BYREF, VT_I1 | VT_UI1)
}

fn is_skippable_input(param: &ParamDesc) -> bool {
    is_byte_buffer_param(param.vt, param.flags)
}

fn size_hint_for_param(
    index: usize,
    func: &FuncDesc,
    arg_slots: &[Option<&ComArg>],
) -> Option<usize> {
    for (idx, param) in func.params.iter().enumerate().skip(index + 1) {
        let base_vt = param.vt & !VT_BYREF;
        let is_input = (param.flags & PARAMFLAG_FIN) != 0 && (param.flags & PARAMFLAG_FOUT) == 0;
        if !is_input || (param.vt & VT_BYREF) != 0 {
            continue;
        }
        if !matches!(
            base_vt,
            VT_I4 | VT_UI4 | VT_INT | VT_UINT | VT_USERDEFINED | VT_NULL
        ) {
            continue;
        }
        let Some(arg) = arg_slots.get(idx).and_then(|value| *value) else {
            continue;
        };
        let len = match arg {
            ComArg::I4(value) => (*value).max(0) as usize,
            ComArg::U32(value) => *value as usize,
            _ => continue,
        };
        if len > 0 {
            return Some(len);
        }
    }
    None
}

// Read a VARIANT into a COM value.
pub(super) fn read_variant(vm: &Vm, addr: u32) -> Result<ComValue, VmError> {
    let vt = vm.read_u16(addr)?;
    match vt {
        VT_EMPTY => Ok(ComValue::Void),
        VT_I4 => Ok(ComValue::I4(vm.read_u32(addr + 8)? as i32)),
        VT_UI4 | VT_INT | VT_UINT => Ok(ComValue::I4(vm.read_u32(addr + 8)? as i32)),
        VT_BOOL => Ok(ComValue::I4(if vm.read_u16(addr + 8)? != 0 {
            1
        } else {
            0
        })),
        VT_ERROR => Ok(ComValue::I4(vm.read_u32(addr + 8)? as i32)),
        VT_BSTR => {
            let ptr = vm.read_u32(addr + 8)?;
            let value = oleaut32::read_bstr(vm, ptr)?;
            Ok(ComValue::BStr(value))
        }
        _ => Err(VmError::InvalidConfig("unsupported variant return type")),
    }
}

pub(super) fn read_out_param_value(vm: &Vm, param: &ComOutParam) -> Result<ComValue, VmError> {
    if param.ptr == 0 {
        return Err(VmError::InvalidConfig("out param pointer is null"));
    }
    let base = param.vt & !VT_BYREF;
    match base {
        VT_I1 | VT_UI1 | VT_I4 | VT_UI4 | VT_INT | VT_UINT | VT_USERDEFINED | VT_NULL => {
            Ok(ComValue::I4(vm.read_u32(param.ptr)? as i32))
        }
        VT_BOOL => Ok(ComValue::I4(if vm.read_u16(param.ptr)? != 0 {
            1
        } else {
            0
        })),
        VT_BSTR => {
            let bstr_ptr = vm.read_u32(param.ptr)?;
            let value = oleaut32::read_bstr(vm, bstr_ptr)?;
            Ok(ComValue::BStr(value))
        }
        VT_VARIANT => read_variant(vm, param.ptr),
        _ => Err(VmError::InvalidConfig("unsupported out param type")),
    }
}
