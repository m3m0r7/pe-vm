//! Kernel32 error stubs.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::Vm;
use std::sync::atomic::{AtomicU32, Ordering};

static ERROR_MODE: AtomicU32 = AtomicU32::new(0);

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "GetLastError",
        crate::vm::stdcall_args(0),
        get_last_error,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetLastError",
        crate::vm::stdcall_args(1),
        set_last_error,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetErrorMode",
        crate::vm::stdcall_args(1),
        set_error_mode,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "Beep",
        crate::vm::stdcall_args(2),
        beep,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FormatMessageA",
        crate::vm::stdcall_args(7),
        format_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FormatMessageW",
        crate::vm::stdcall_args(7),
        format_message_w,
    );
}

fn get_last_error(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.last_error()
}

fn set_last_error(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (value,) = vm_args!(vm, stack_ptr; u32);
    vm.set_last_error(value);
    0
}

fn set_error_mode(_vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (mode,) = vm_args!(_vm, stack_ptr; u32);
    ERROR_MODE.swap(mode, Ordering::Relaxed)
}

fn beep(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn format_message_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_flags, _source, message_id, _lang_id, buffer_ptr, buffer_len, _args) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    let text = format!("error {message_id}");
    let required = text.len() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    let mut bytes = text.into_bytes();
    if bytes.len() >= buffer_len as usize {
        bytes.truncate(buffer_len.saturating_sub(1) as usize);
    }
    bytes.push(0);
    let _ = vm.write_bytes(buffer_ptr, &bytes);
    bytes.len().saturating_sub(1) as u32
}

fn format_message_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_flags, _source, message_id, _lang_id, buffer_ptr, buffer_len, _args) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    let text = format!("error {message_id}");
    let required = text.encode_utf16().count() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    let mut units: Vec<u16> = text.encode_utf16().collect();
    if units.len() >= buffer_len as usize {
        units.truncate(buffer_len.saturating_sub(1) as usize);
    }
    units.push(0);
    for (idx, unit) in units.iter().enumerate() {
        let _ = vm.write_u16(buffer_ptr + (idx as u32) * 2, *unit);
    }
    units.len().saturating_sub(1) as u32
}
