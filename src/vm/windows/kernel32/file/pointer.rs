use crate::vm::Vm;
use crate::vm_args;

use super::constants::{ERROR_INVALID_HANDLE, INVALID_HANDLE_VALUE};
use crate::vm::windows::kernel32::time::helpers::read_filetime;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetEndOfFile",
        crate::vm::stdcall_args(1),
        set_end_of_file,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetFilePointer",
        crate::vm::stdcall_args(4),
        set_file_pointer,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetFilePointerEx",
        crate::vm::stdcall_args(5),
        set_file_pointer_ex,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetFileTime",
        crate::vm::stdcall_args(4),
        set_file_time,
    );
}

fn set_end_of_file(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_file_pointer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, distance, high_ptr, method) = vm_args!(vm, stack_ptr; u32, i32, u32, u32);
    let mut offset = distance as i64;
    if high_ptr != 0 {
        let high = vm.read_u32(high_ptr).unwrap_or(0) as i32 as i64;
        offset |= high << 32;
    }
    match vm.file_seek(handle, offset, method) {
        Some(pos) => {
            if high_ptr != 0 {
                let _ = vm.write_u32(high_ptr, (pos >> 32) as u32);
            }
            pos as u32
        }
        None => {
            vm.set_last_error(ERROR_INVALID_HANDLE);
            INVALID_HANDLE_VALUE
        }
    }
}

fn set_file_pointer_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, low, high, out, method) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let offset = (((high as u64) << 32) | (low as u64)) as i64;
    match vm.file_seek(handle, offset, method) {
        Some(pos) => {
            if out != 0 {
                let _ = vm.write_u32(out, pos as u32);
                let _ = vm.write_u32(out + 4, (pos >> 32) as u32);
            }
            1
        }
        None => {
            vm.set_last_error(ERROR_INVALID_HANDLE);
            0
        }
    }
}

fn set_file_time(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (handle, creation_ptr, access_ptr, write_ptr) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    let Some(file) = _vm.file_handles.get(&handle).cloned() else {
        _vm.set_last_error(ERROR_INVALID_HANDLE);
        return 0;
    };
    let path = file.path;
    let mut times = _vm.file_times.get(&path).copied().unwrap_or_else(|| {
        let now = crate::vm::windows::kernel32::time::helpers::filetime_now();
        crate::vm::state::FileTimes {
            creation: now,
            access: now,
            write: now,
        }
    });
    if creation_ptr != 0 {
        times.creation = read_filetime(_vm, creation_ptr);
    }
    if access_ptr != 0 {
        times.access = read_filetime(_vm, access_ptr);
    }
    if write_ptr != 0 {
        times.write = read_filetime(_vm, write_ptr);
    }
    _vm.file_times.insert(path, times);
    1
}
