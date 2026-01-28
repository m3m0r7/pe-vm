use crate::vm::{CallFrame, Vm, VmError, REG_EAX, REG_ECX, REG_EDX, REG_ESP};
use std::sync::OnceLock;

use crate::architecture::intel::x86::ins::core::{calc_ea, ModRm, Prefixes};

pub(crate) fn call_rel32(vm: &mut Vm, cursor: u32, _prefixes: Prefixes) -> Result<(), VmError> {
    let rel = vm.read_u32(cursor + 1)? as i32;
    let next = cursor + 5;
    let target = (next as i32).wrapping_add(rel) as u32;
    if let Some((start, end)) = trace_calls_range() {
        if target >= start && target <= end {
            eprintln!(
                "[pe_vm] call_rel32 eip=0x{cursor:08X} target=0x{target:08X} next=0x{next:08X}"
            );
        }
    }
    trace_call_target(vm, target, cursor, next);
    if target == 0 && std::env::var("PE_VM_ABORT_ON_NULL_CALL").is_ok() {
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] null call_rel32 target at eip=0x{cursor:08X} next=0x{next:08X}");
        }
        return Err(VmError::InvalidConfig("null call"));
    }
    if !vm.try_call_import(target, next)? {
        if trace_call_stack_enabled(cursor) {
            let esp_before = vm.reg32(REG_ESP);
            vm.call_stack.push(CallFrame {
                return_eip: next,
                esp_before,
                call_site: cursor,
                target,
            });
        }
        vm.push(next)?;
        vm.set_eip(target);
    }
    Ok(())
}

pub(crate) fn call_rm32(
    vm: &mut Vm,
    modrm: &ModRm,
    prefixes: Prefixes,
    next: u32,
) -> Result<(), VmError> {
    if modrm.mod_bits == 3 {
        let target = vm.reg32(modrm.rm);
        if let Some((start, end)) = trace_calls_range() {
            if target >= start && target <= end {
                eprintln!(
                    "[pe_vm] call_rm32 reg target=0x{target:08X} next=0x{next:08X}"
                );
            }
        }
        trace_call_target(vm, target, next, next);
        if std::env::var("PE_VM_TRACE_CALLS").is_ok() {
            let mut line = format!(
                "[pe_vm] call_rm32 target=0x{target:08X} next=0x{next:08X} esp=0x{:08X} eax=0x{:08X} ecx=0x{:08X} edx=0x{:08X}",
                vm.reg32(REG_ESP),
                vm.reg32(REG_EAX),
                vm.reg32(REG_ECX),
                vm.reg32(REG_EDX)
            );
            for idx in 0..5 {
                let addr = vm.reg32(REG_ESP).wrapping_add((idx * 4) as u32);
                let value = vm.read_u32(addr).unwrap_or(0);
                line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
            }
            eprintln!("{line}");
        }
        if target == 0 && std::env::var("PE_VM_ABORT_ON_NULL_CALL").is_ok() {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] null call_rm32 target reg at next=0x{next:08X}");
            }
            return Err(VmError::InvalidConfig("null call"));
        }
        if !vm.try_call_import(target, next)? {
            if trace_call_stack_enabled(next.wrapping_sub(1 + modrm.len as u32)) {
                let esp_before = vm.reg32(REG_ESP);
                vm.call_stack.push(CallFrame {
                    return_eip: next,
                    esp_before,
                    call_site: next.wrapping_sub(1 + modrm.len as u32),
                    target,
                });
            }
            if !vm.contains_addr(target) && std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!(
                    "[pe_vm] call_rm32 target outside vm: target=0x{target:08X} next=0x{next:08X}"
                );
            }
            vm.push(next)?;
            vm.set_eip(target);
        }
        return Ok(());
    }

    let mem_addr = calc_ea(vm, modrm, prefixes.segment_base)?;
    if !vm.try_call_import(mem_addr, next)? {
        let target = vm.read_u32(mem_addr)?;
        if let Some((start, end)) = trace_calls_range() {
            if target >= start && target <= end {
                eprintln!(
                    "[pe_vm] call_rm32 mem target=0x{target:08X} mem=0x{mem_addr:08X} next=0x{next:08X}"
                );
            }
        }
        trace_call_target(vm, target, next, next);
        if target == 0 && vm.try_handle_atl_string_mgr_call(mem_addr, next)? {
            return Ok(());
        }
        if std::env::var("PE_VM_TRACE_CALLS").is_ok() {
            let mut line = format!(
                "[pe_vm] call_rm32 target=0x{target:08X} mem=0x{mem_addr:08X} next=0x{next:08X} esp=0x{:08X} eax=0x{:08X} ecx=0x{:08X} edx=0x{:08X}",
                vm.reg32(REG_ESP),
                vm.reg32(REG_EAX),
                vm.reg32(REG_ECX),
                vm.reg32(REG_EDX)
            );
            for idx in 0..5 {
                let addr = vm.reg32(REG_ESP).wrapping_add((idx * 4) as u32);
                let value = vm.read_u32(addr).unwrap_or(0);
                line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
            }
            eprintln!("{line}");
        }
        if target == 0 && std::env::var("PE_VM_ABORT_ON_NULL_CALL").is_ok() {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] null call_rm32 target mem=0x{mem_addr:08X} next=0x{next:08X}");
            }
            return Err(VmError::InvalidConfig("null call"));
        }
        if !vm.try_call_import(target, next)? {
            if trace_call_stack_enabled(next.wrapping_sub(1 + modrm.len as u32)) {
                let esp_before = vm.reg32(REG_ESP);
                vm.call_stack.push(CallFrame {
                    return_eip: next,
                    esp_before,
                    call_site: next.wrapping_sub(1 + modrm.len as u32),
                    target,
                });
            }
            if !vm.contains_addr(target) && std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!(
                    "[pe_vm] call_rm32 target outside vm: target=0x{target:08X} mem=0x{mem_addr:08X} next=0x{next:08X}"
                );
            }
            vm.push(next)?;
            vm.set_eip(target);
        }
    }
    Ok(())
}

fn trace_calls_range() -> Option<(u32, u32)> {
    static RANGE: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *RANGE.get_or_init(|| {
        let raw = std::env::var("PE_VM_TRACE_CALLS_RANGE").ok()?;
        let mut parts = raw.split('-');
        let start = parse_u32(parts.next()?.trim())?;
        let end = parse_u32(parts.next()?.trim())?;
        Some((start.min(end), start.max(end)))
    })
}

fn parse_u32(value: &str) -> Option<u32> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse::<u32>().ok()
    }
}

fn trace_call_target(vm: &Vm, target: u32, cursor: u32, next: u32) {
    let target_env = match std::env::var("PE_VM_TRACE_CALLS_TARGET") {
        Ok(value) => value,
        Err(_) => return,
    };
    let target_addr = match parse_u32(&target_env) {
        Some(value) => value,
        None => return,
    };
    if target != target_addr {
        return;
    }
    let mut line = format!(
        "[pe_vm] call_target hit eip=0x{cursor:08X} target=0x{target:08X} next=0x{next:08X} esp=0x{:08X}",
        vm.reg32(REG_ESP)
    );
    for idx in 0..8 {
        let addr = vm.reg32(REG_ESP).wrapping_add((idx * 4) as u32);
        let value = vm.read_u32(addr).unwrap_or(0);
        line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
    }
    eprintln!("{line}");
    if std::env::var("PE_VM_TRACE_CALLS_TARGET_ARGV").is_ok() {
        let argc = vm.read_u32(vm.reg32(REG_ESP).wrapping_add(4)).unwrap_or(0);
        let argv_ptr = vm.read_u32(vm.reg32(REG_ESP).wrapping_add(8)).unwrap_or(0);
        let mut args_line = format!("[pe_vm] call_target argv argc={argc} argv=0x{argv_ptr:08X}");
        for idx in 0..argc.min(6) {
            let ptr = vm
                .read_u32(argv_ptr.wrapping_add(idx.wrapping_mul(4)))
                .unwrap_or(0);
            let text = read_c_string(vm, ptr, 128);
            args_line.push_str(&format!(" [{idx}]={text:?}"));
        }
        eprintln!("{args_line}");
    }
}

fn trace_call_stack_enabled(cursor: u32) -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    static RANGE: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    if !*ENABLED.get_or_init(|| {
        std::env::var("PE_VM_TRACE_CALL_STACK").is_ok()
            || std::env::var("PE_VM_TRACE_STACK_OVERFLOW").is_ok()
    }) {
        return false;
    }
    let range = RANGE.get_or_init(|| {
        if let Ok(raw) = std::env::var("PE_VM_TRACE_STACK_OVERFLOW_RANGE") {
            let mut parts = raw.split('-');
            let start = parse_u32(parts.next()?.trim())?;
            let end = parse_u32(parts.next().unwrap_or("").trim()).unwrap_or(start);
            return Some((start.min(end), start.max(end)));
        }
        let raw = std::env::var("PE_VM_TRACE_CALL_STACK_RANGE").ok()?;
        let mut parts = raw.split('-');
        let start = parse_u32(parts.next()?.trim())?;
        let end = parse_u32(parts.next().unwrap_or("").trim()).unwrap_or(start);
        Some((start.min(end), start.max(end)))
    });
    match *range {
        Some((start, end)) => cursor >= start && cursor <= end,
        None => true,
    }
}

fn read_c_string(vm: &Vm, ptr: u32, max_len: usize) -> String {
    if ptr == 0 || max_len == 0 {
        return String::new();
    }
    let mut bytes = Vec::new();
    for idx in 0..max_len {
        let byte = vm.read_u8(ptr.wrapping_add(idx as u32)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        bytes.push(byte);
    }
    String::from_utf8_lossy(&bytes).to_string()
}
