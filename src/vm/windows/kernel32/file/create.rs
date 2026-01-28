use crate::vm::Vm;

use super::constants::{
    CREATE_ALWAYS, CREATE_NEW, ERROR_FILE_EXISTS, ERROR_FILE_NOT_FOUND, GENERIC_READ,
    GENERIC_WRITE, INVALID_HANDLE_VALUE, OPEN_ALWAYS, TRUNCATE_EXISTING,
};
use super::helpers::read_w_string;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CopyFileA",
        crate::vm::stdcall_args(3),
        copy_file_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CopyFileW",
        crate::vm::stdcall_args(3),
        copy_file_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CreateDirectoryA",
        crate::vm::stdcall_args(2),
        create_directory_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CreateDirectoryW",
        crate::vm::stdcall_args(2),
        create_directory_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CreateFileA",
        crate::vm::stdcall_args(7),
        create_file_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CreateFileW",
        crate::vm::stdcall_args(7),
        create_file_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "DeleteFileA",
        crate::vm::stdcall_args(1),
        delete_file_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "DeleteFileW",
        crate::vm::stdcall_args(1),
        delete_file_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "MoveFileExW",
        crate::vm::stdcall_args(3),
        move_file_ex_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "MoveFileW",
        crate::vm::stdcall_args(2),
        move_file_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CreateHardLinkW",
        crate::vm::stdcall_args(3),
        create_hard_link_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "RemoveDirectoryW",
        crate::vm::stdcall_args(1),
        remove_directory_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "RemoveDirectoryA",
        crate::vm::stdcall_args(1),
        remove_directory_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetFileAttributesA",
        crate::vm::stdcall_args(2),
        set_file_attributes_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetFileAttributesW",
        crate::vm::stdcall_args(2),
        set_file_attributes_w,
    );
}

fn copy_file_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (src_ptr, dst_ptr, fail_if_exists) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    if src_ptr == 0 || dst_ptr == 0 {
        return 0;
    }
    let src = read_wide_or_utf16le_str!(_vm, src_ptr);
    let dst = read_wide_or_utf16le_str!(_vm, dst_ptr);
    copy_file_common(_vm, &src, &dst, fail_if_exists != 0)
}

fn copy_file_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (src_ptr, dst_ptr, fail_if_exists) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    if src_ptr == 0 || dst_ptr == 0 {
        return 0;
    }
    let src = read_w_string(_vm, src_ptr);
    let dst = read_w_string(_vm, dst_ptr);
    copy_file_common(_vm, &src, &dst, fail_if_exists != 0)
}

fn move_file_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (src_ptr, dst_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if src_ptr == 0 || dst_ptr == 0 {
        return 0;
    }
    let src = read_w_string(vm, src_ptr);
    let dst = read_w_string(vm, dst_ptr);
    move_file_common(vm, &src, &dst)
}

fn create_directory_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let host_path = vm.map_path(&path);
    let trace_file = std::env::var("PE_VM_TRACE").is_ok()
        || std::env::var("PE_VM_TRACE_FILE").is_ok();
    let result = std::fs::create_dir_all(&host_path).map(|_| 1).unwrap_or(0);
    if trace_file {
        eprintln!(
            "[pe_vm] CreateDirectoryA: {path} -> {result} (host={host_path})"
        );
    }
    result
}

fn create_directory_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_w_string(vm, path_ptr);
    let host_path = vm.map_path(&path);
    let trace_file = std::env::var("PE_VM_TRACE").is_ok()
        || std::env::var("PE_VM_TRACE_FILE").is_ok();
    let result = std::fs::create_dir_all(&host_path).map(|_| 1).unwrap_or(0);
    if trace_file {
        eprintln!(
            "[pe_vm] CreateDirectoryW: {path} -> {result} (host={host_path})"
        );
    }
    result
}

fn create_file_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, desired, _share_mode, _security_attrs, disposition) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if path_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    if disposition == CREATE_NEW && vm.file_exists(&path) {
        vm.set_last_error(ERROR_FILE_EXISTS);
        return INVALID_HANDLE_VALUE;
    }
    let readable = desired & GENERIC_READ != 0;
    let writable = desired & GENERIC_WRITE != 0;
    let create = matches!(disposition, CREATE_NEW | CREATE_ALWAYS | OPEN_ALWAYS);
    let truncate = matches!(disposition, CREATE_ALWAYS | TRUNCATE_EXISTING);
    let trace_file = std::env::var("PE_VM_TRACE").is_ok()
        || std::env::var("PE_VM_TRACE_FILE").is_ok();
    if trace_file {
        eprintln!(
            "[pe_vm] CreateFileA: {path} read={readable} write={writable} create={create} truncate={truncate}"
        );
    }
    match vm.file_open(&path, readable, writable, create, truncate) {
        Ok(handle) => {
            if trace_file {
                eprintln!("[pe_vm] CreateFileA: {path} -> handle=0x{handle:08X}");
            }
            handle
        }
        Err(_) => {
            if trace_file {
                eprintln!("[pe_vm] CreateFileA: {path} -> INVALID");
            }
            vm.set_last_error(ERROR_FILE_NOT_FOUND);
            INVALID_HANDLE_VALUE
        }
    }
}

fn create_file_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, desired, _share_mode, _security_attrs, disposition) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if path_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let path = read_w_string(vm, path_ptr);
    if disposition == CREATE_NEW && vm.file_exists(&path) {
        vm.set_last_error(ERROR_FILE_EXISTS);
        return INVALID_HANDLE_VALUE;
    }
    let readable = desired & GENERIC_READ != 0;
    let writable = desired & GENERIC_WRITE != 0;
    let create = matches!(disposition, CREATE_NEW | CREATE_ALWAYS | OPEN_ALWAYS);
    let truncate = matches!(disposition, CREATE_ALWAYS | TRUNCATE_EXISTING);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] CreateFileW: {path} read={readable} write={writable} create={create} truncate={truncate}"
        );
    }
    match vm.file_open(&path, readable, writable, create, truncate) {
        Ok(handle) => {
            handle
        }
        Err(_) => {
            vm.set_last_error(ERROR_FILE_NOT_FOUND);
            INVALID_HANDLE_VALUE
        }
    }
}

fn delete_file_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let existed = vm.file_exists(&path);
    vm.file_delete(&path);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] DeleteFileA: {path} existed={existed}");
    }
    if existed {
        1
    } else {
        0
    }
}

fn delete_file_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_w_string(vm, path_ptr);
    let existed = vm.file_exists(&path);
    vm.file_delete(&path);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] DeleteFileW: {path} existed={existed}");
    }
    if existed {
        1
    } else {
        0
    }
}

fn move_file_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (src_ptr, dst_ptr, _flags) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if src_ptr == 0 || dst_ptr == 0 {
        return 0;
    }
    let src = read_w_string(vm, src_ptr);
    let dst = read_w_string(vm, dst_ptr);
    move_file_common(vm, &src, &dst)
}

fn create_hard_link_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (new_ptr, existing_ptr, _reserved) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if new_ptr == 0 || existing_ptr == 0 {
        return 0;
    }
    let new_path = read_w_string(vm, new_ptr);
    let existing_path = read_w_string(vm, existing_ptr);
    let host_new = vm.map_path(&new_path);
    let host_existing = vm.map_path(&existing_path);
    if let Some(parent) = std::path::Path::new(&host_new).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::hard_link(&host_existing, &host_new).map(|_| 1).unwrap_or(0)
}

fn remove_directory_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn remove_directory_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_file_attributes_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_file_attributes_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn copy_file_common(vm: &mut Vm, src: &str, dst: &str, fail_if_exists: bool) -> u32 {
    if src.trim().is_empty() || dst.trim().is_empty() {
        return 0;
    }
    let host_src = vm.map_path(src);
    let host_dst = vm.map_path(dst);
    if fail_if_exists && std::path::Path::new(&host_dst).exists() {
        vm.set_last_error(ERROR_FILE_EXISTS);
        return 0;
    }
    if let Some(parent) = std::path::Path::new(&host_dst).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Some(data) = vm.virtual_files.get(&host_src).cloned() {
        if std::fs::write(&host_dst, &data).is_ok() {
            vm.virtual_files.insert(host_dst, data);
            return 1;
        }
    }
    match std::fs::copy(&host_src, &host_dst) {
        Ok(_) => {
            if let Ok(bytes) = std::fs::read(&host_dst) {
                vm.virtual_files.insert(host_dst, bytes);
            }
            1
        }
        Err(_) => {
            vm.set_last_error(ERROR_FILE_NOT_FOUND);
            0
        }
    }
}

fn move_file_common(vm: &mut Vm, src: &str, dst: &str) -> u32 {
    if src.trim().is_empty() || dst.trim().is_empty() {
        return 0;
    }
    let host_src = vm.map_path(src);
    let host_dst = vm.map_path(dst);
    if let Some(parent) = std::path::Path::new(&host_dst).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Some(data) = vm.virtual_files.remove(&host_src) {
        vm.virtual_files.insert(host_dst.clone(), data);
    }
    if std::fs::rename(&host_src, &host_dst).is_ok() {
        return 1;
    }
    if std::fs::copy(&host_src, &host_dst).is_ok() {
        let _ = std::fs::remove_file(&host_src);
        return 1;
    }
    vm.set_last_error(ERROR_FILE_NOT_FOUND);
    0
}
