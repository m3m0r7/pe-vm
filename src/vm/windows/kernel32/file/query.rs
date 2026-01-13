use crate::vm::Vm;
use crate::vm_args;

use super::constants::{
    ERROR_FILE_NOT_FOUND, ERROR_INVALID_HANDLE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL,
    FILE_TYPE_DISK, INVALID_FILE_ATTRIBUTES,
};
use crate::vm::windows::kernel32::time::helpers::{
    filetime_from_system_time, filetime_now, write_filetime,
};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FlushFileBuffers",
        crate::vm::stdcall_args(1),
        flush_file_buffers,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileAttributesA",
        crate::vm::stdcall_args(1),
        get_file_attributes_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileSize",
        crate::vm::stdcall_args(2),
        get_file_size,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileSizeEx",
        crate::vm::stdcall_args(2),
        get_file_size_ex,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileTime",
        crate::vm::stdcall_args(4),
        get_file_time,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileType",
        crate::vm::stdcall_args(1),
        get_file_type,
    );
}

fn flush_file_buffers(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_file_attributes_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_FILE_ATTRIBUTES;
    }
    // ANSI variant: read a null-terminated byte string from the guest.
    let path = read_string_arg_a(vm, path_ptr);
    let result = if vm.file_exists(&path) {
        let host_path = vm.map_path(&path);
        if std::path::Path::new(&host_path).is_dir() {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            FILE_ATTRIBUTE_NORMAL
        }
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        INVALID_FILE_ATTRIBUTES
    };
    let trace_all = std::env::var("PE_VM_TRACE_FILEATTR_ALL").is_ok();
    if trace_all
        || std::env::var("PE_VM_TRACE").is_ok()
        || std::env::var("PE_VM_TRACE_FILEATTR").is_ok()
        || result == INVALID_FILE_ATTRIBUTES
    {
        let host_path = vm.map_path(&path);
        let ret_addr = vm.read_u32(stack_ptr).ok();
        let preview = if trace_all {
            format!(" raw={}", preview_c_string(vm, path_ptr, 64))
        } else {
            String::new()
        };
        let ret = ret_addr
            .map(|addr| format!(" ret=0x{addr:08X}"))
            .unwrap_or_default();
        eprintln!(
            "[pe_vm] GetFileAttributesA: {path} -> 0x{result:08X} (host={host_path}){ret}{preview}"
        );
    }
    result
}

fn get_file_size(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, high_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    match vm.file_size(handle) {
        Some(size) => {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] GetFileSize: handle=0x{handle:08X} size={size}");
            }
            if high_ptr != 0 {
                let _ = vm.write_u32(high_ptr, 0);
            }
            size
        }
        None => {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] GetFileSize: handle=0x{handle:08X} INVALID");
            }
            vm.set_last_error(ERROR_INVALID_HANDLE);
            INVALID_FILE_ATTRIBUTES
        }
    }
}

fn get_file_size_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, size_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    match vm.file_size(handle) {
        Some(size) => {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] GetFileSizeEx: handle=0x{handle:08X} size={size}");
            }
            if size_ptr != 0 {
                let _ = vm.write_u64(size_ptr, size as u64);
            }
            1
        }
        None => {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] GetFileSizeEx: handle=0x{handle:08X} INVALID");
            }
            vm.set_last_error(ERROR_INVALID_HANDLE);
            if size_ptr != 0 {
                let _ = vm.write_u64(size_ptr, 0);
            }
            0
        }
    }
}

fn get_file_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, creation, access, write) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let Some(file) = vm.file_handles.get(&handle) else {
        vm.set_last_error(ERROR_INVALID_HANDLE);
        return 0;
    };
    let path = file.path.clone();
    let times = if let Some(existing) = vm.file_times.get(&path).copied() {
        existing
    } else {
        let mut creation = filetime_now();
        let mut access = creation;
        let mut write = creation;
        if let Ok(meta) = std::fs::metadata(&path) {
            if let Ok(created) = meta.created() {
                creation = filetime_from_system_time(created);
            }
            if let Ok(modified) = meta.modified() {
                write = filetime_from_system_time(modified);
            }
            if let Ok(accessed) = meta.accessed() {
                access = filetime_from_system_time(accessed);
            }
        }
        let computed = crate::vm::state::FileTimes {
            creation,
            access,
            write,
        };
        vm.file_times.insert(path.clone(), computed);
        computed
    };
    if creation != 0 {
        write_filetime(vm, creation, times.creation);
    }
    if access != 0 {
        write_filetime(vm, access, times.access);
    }
    if write != 0 {
        write_filetime(vm, write, times.write);
    }
    1
}

fn get_file_type(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    FILE_TYPE_DISK
}

fn preview_c_string(vm: &Vm, ptr: u32, max_len: usize) -> String {
    let mut bytes = Vec::new();
    for idx in 0..max_len {
        let byte = vm.read_u8(ptr.wrapping_add(idx as u32)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        bytes.push(byte);
    }
    if bytes.is_empty() {
        return String::from("<empty>");
    }
    String::from_utf8_lossy(&bytes).to_string()
}

fn read_string_arg_a(vm: &Vm, ptr: u32) -> String {
    if ptr == 0 {
        return String::new();
    }
    let mut bytes = Vec::new();
    let mut cursor = ptr;
    loop {
        let byte = vm.read_u8(cursor).unwrap_or(0);
        if byte == 0 {
            break;
        }
        bytes.push(byte);
        cursor = cursor.wrapping_add(1);
    }
    String::from_utf8_lossy(&bytes).to_string()
}
