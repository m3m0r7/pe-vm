use crate::vm::Vm;
use std::fs;

use super::constants::{
    ERROR_FILE_NOT_FOUND, ERROR_INVALID_HANDLE, FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_TYPE_DISK, INVALID_FILE_ATTRIBUTES,
};
use super::helpers::read_w_string;
use crate::vm::windows::kernel32::time::helpers::write_filetime;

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
        "GetFileAttributesW",
        crate::vm::stdcall_args(1),
        get_file_attributes_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileAttributesExW",
        crate::vm::stdcall_args(3),
        get_file_attributes_ex_w,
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
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFileInformationByHandle",
        crate::vm::stdcall_args(2),
        get_file_information_by_handle,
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
        let metadata = std::fs::metadata(&host_path).ok();
        if metadata.as_ref().map(|meta| meta.is_dir()).unwrap_or(false) {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            let mut attrs = FILE_ATTRIBUTE_ARCHIVE;
            if metadata
                .as_ref()
                .map(|meta| meta.permissions().readonly())
                .unwrap_or(false)
            {
                attrs |= FILE_ATTRIBUTE_READONLY;
            }
            if attrs == 0 {
                FILE_ATTRIBUTE_NORMAL
            } else {
                attrs
            }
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

fn get_file_attributes_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_FILE_ATTRIBUTES;
    }
    let path = read_w_string(vm, path_ptr);
    let result = if vm.file_exists(&path) {
        let host_path = vm.map_path(&path);
        let metadata = std::fs::metadata(&host_path).ok();
        if metadata.as_ref().map(|meta| meta.is_dir()).unwrap_or(false) {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            let mut attrs = FILE_ATTRIBUTE_ARCHIVE;
            if metadata
                .as_ref()
                .map(|meta| meta.permissions().readonly())
                .unwrap_or(false)
            {
                attrs |= FILE_ATTRIBUTE_READONLY;
            }
            if attrs == 0 {
                FILE_ATTRIBUTE_NORMAL
            } else {
                attrs
            }
        }
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        INVALID_FILE_ATTRIBUTES
    };
    if std::env::var("PE_VM_TRACE").is_ok()
        || std::env::var("PE_VM_TRACE_FILEATTR").is_ok()
        || result == INVALID_FILE_ATTRIBUTES
    {
        let host_path = vm.map_path(&path);
        let ret_addr = vm.read_u32(stack_ptr).ok();
        let ret = ret_addr
            .map(|addr| format!(" ret=0x{addr:08X}"))
            .unwrap_or_default();
        eprintln!(
            "[pe_vm] GetFileAttributesW: {path} -> 0x{result:08X} (host={host_path}){ret}"
        );
    }
    result
}

fn get_file_attributes_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, _level, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if path_ptr == 0 || out_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let host_path = vm.map_path(&path);
    let meta = fs::metadata(&host_path).ok();
    let has_virtual = vm.virtual_files.contains_key(&host_path);
    if meta.is_none() && !has_virtual {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        if std::env::var("PE_VM_TRACE").is_ok()
            || std::env::var("PE_VM_TRACE_FILEATTR").is_ok()
            || std::env::var("PE_VM_TRACE_FILEATTR_ALL").is_ok()
        {
            let ret_addr = vm.read_u32(stack_ptr).ok();
            let ret = ret_addr
                .map(|addr| format!(" ret=0x{addr:08X}"))
                .unwrap_or_default();
            eprintln!(
                "[pe_vm] GetFileAttributesExW: {path} -> 0 (host={host_path}){ret}"
            );
        }
        return 0;
    }
    let attrs = file_attributes_for_meta(meta.as_ref());
    let size = if let Some(data) = vm.virtual_files.get(&host_path) {
        data.len() as u64
    } else {
        meta.as_ref().map(|m| m.len()).unwrap_or(0)
    };
    let times = vm
        .file_times
        .get(&host_path)
        .copied()
        .unwrap_or_else(|| vm.compute_file_times(&host_path));
    let _ = vm.write_u32(out_ptr, attrs);
    write_filetime(vm, out_ptr + 4, times.creation);
    write_filetime(vm, out_ptr + 12, times.access);
    write_filetime(vm, out_ptr + 20, times.write);
    let _ = vm.write_u32(out_ptr + 28, (size >> 32) as u32);
    let _ = vm.write_u32(out_ptr + 32, size as u32);
    vm.set_last_error(0);
    if std::env::var("PE_VM_TRACE").is_ok()
        || std::env::var("PE_VM_TRACE_FILEATTR").is_ok()
        || std::env::var("PE_VM_TRACE_FILEATTR_ALL").is_ok()
    {
        let ret_addr = vm.read_u32(stack_ptr).ok();
        let ret = ret_addr
            .map(|addr| format!(" ret=0x{addr:08X}"))
            .unwrap_or_default();
        eprintln!(
            "[pe_vm] GetFileAttributesExW: {path} -> 1 (host={host_path}){ret}"
        );
    }
    1
}

fn get_file_size(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, high_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    match vm.file_size(handle) {
        Some(size) => {
            if std::env::var("PE_VM_TRACE").is_ok()
                || std::env::var("PE_VM_TRACE_FILE").is_ok()
            {
                eprintln!("[pe_vm] GetFileSize: handle=0x{handle:08X} size={size}");
            }
            if high_ptr != 0 {
                let _ = vm.write_u32(high_ptr, 0);
            }
            size
        }
        None => {
            if std::env::var("PE_VM_TRACE").is_ok()
                || std::env::var("PE_VM_TRACE_FILE").is_ok()
            {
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
            if std::env::var("PE_VM_TRACE").is_ok()
                || std::env::var("PE_VM_TRACE_FILE").is_ok()
            {
                eprintln!("[pe_vm] GetFileSizeEx: handle=0x{handle:08X} size={size}");
            }
            if size_ptr != 0 {
                let _ = vm.write_u64(size_ptr, size as u64);
            }
            1
        }
        None => {
            if std::env::var("PE_VM_TRACE").is_ok()
                || std::env::var("PE_VM_TRACE_FILE").is_ok()
            {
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
        let computed = vm.compute_file_times(&path);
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
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] GetFileTime: handle=0x{handle:08X} path={path} creation_ptr=0x{creation:08X} access_ptr=0x{access:08X} write_ptr=0x{write:08X} creation=0x{:016X} access=0x{:016X} write=0x{:016X}",
            times.creation,
            times.access,
            times.write
        );
    }
    1
}

fn get_file_type(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    FILE_TYPE_DISK
}

fn get_file_information_by_handle(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr == 0 {
        return 0;
    }
    let Some(file) = vm.file_handles.get(&handle) else {
        vm.set_last_error(ERROR_INVALID_HANDLE);
        return 0;
    };
    let host_path = file.path.as_str();
    let meta = fs::metadata(host_path).ok();
    let attrs = file_attributes_for_meta(meta.as_ref());
    let size = if let Some(data) = vm.virtual_files.get(host_path) {
        data.len() as u64
    } else {
        meta.as_ref().map(|m| m.len()).unwrap_or(0)
    };
    let times = vm
        .file_times
        .get(host_path)
        .copied()
        .unwrap_or_else(|| vm.compute_file_times(host_path));
    let _ = vm.write_u32(out_ptr, attrs);
    write_filetime(vm, out_ptr + 4, times.creation);
    write_filetime(vm, out_ptr + 12, times.access);
    write_filetime(vm, out_ptr + 20, times.write);
    let _ = vm.write_u32(out_ptr + 28, 0);
    let _ = vm.write_u32(out_ptr + 32, (size >> 32) as u32);
    let _ = vm.write_u32(out_ptr + 36, size as u32);
    let _ = vm.write_u32(out_ptr + 40, 1);
    let _ = vm.write_u32(out_ptr + 44, 0);
    let _ = vm.write_u32(out_ptr + 48, 0);
    vm.set_last_error(0);
    1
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

fn file_attributes_for_meta(meta: Option<&fs::Metadata>) -> u32 {
    let is_dir = meta.map(|m| m.is_dir()).unwrap_or(false);
    if is_dir {
        return FILE_ATTRIBUTE_DIRECTORY;
    }
    let mut attrs = FILE_ATTRIBUTE_ARCHIVE;
    if meta
        .map(|m| m.permissions().readonly())
        .unwrap_or(false)
    {
        attrs |= FILE_ATTRIBUTE_READONLY;
    }
    if attrs == 0 {
        FILE_ATTRIBUTE_NORMAL
    } else {
        attrs
    }
}
