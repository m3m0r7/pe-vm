//! Path-related SHLWAPI stubs.

use crate::vm::windows::shlwapi::DLL_NAME;
use crate::vm::Vm;

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "PathFileExistsA",
        crate::vm::stdcall_args(1),
        path_file_exists_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PathCombineW",
        crate::vm::stdcall_args(3),
        path_combine_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PathRemoveFileSpecW",
        crate::vm::stdcall_args(1),
        path_remove_file_spec_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetValueW",
        crate::vm::stdcall_args(6),
        sh_get_value_w,
    );
}

// BOOL PathFileExistsA(LPCSTR pszPath)
fn path_file_exists_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, ptr);
    let exists = vm.file_exists(&path);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] PathFileExistsA: {path} -> {exists}");
    }
    if exists {
        1
    } else {
        0
    }
}

fn path_combine_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest_ptr, dir_ptr, file_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if dest_ptr == 0 {
        return 0;
    }
    let dir = read_wstr_arg!(vm, dir_ptr);
    let file = read_wstr_arg!(vm, file_ptr);
    let combined = if file.contains(':') || file.starts_with(['\\', '/']) {
        file
    } else if dir.is_empty() {
        file
    } else if dir.ends_with(['\\', '/']) {
        format!("{dir}{file}")
    } else {
        format!("{dir}\\{file}")
    };
    for (idx, unit) in combined.encode_utf16().enumerate() {
        let _ = vm.write_u16(dest_ptr + (idx as u32) * 2, unit);
    }
    let end = combined.encode_utf16().count() as u32;
    let _ = vm.write_u16(dest_ptr + end * 2, 0);
    dest_ptr
}

fn path_remove_file_spec_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let mut path = read_wstr_arg!(vm, path_ptr);
    if let Some(idx) = path.rfind(['\\', '/']) {
        path.truncate(idx);
    } else {
        return 0;
    }
    for (i, unit) in path.encode_utf16().enumerate() {
        let _ = vm.write_u16(path_ptr + (i as u32) * 2, unit);
    }
    let end = path.encode_utf16().count() as u32;
    let _ = vm.write_u16(path_ptr + end * 2, 0);
    1
}

fn sh_get_value_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    use crate::vm::windows::advapi32::registry::constants::{
        ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, REG_BINARY, REG_DWORD, REG_MULTI_SZ,
        REG_SZ,
    };
    use crate::vm::windows::advapi32::registry::helpers::{format_registry_key, join_key, registry_prefix};
    use crate::vm::windows::advapi32::registry::helpers::read_string_arg_w;
    use crate::vm::windows::advapi32::registry::helpers::resolve_registry_value;
    use crate::vm::windows::{get_registry};
    use crate::vm::windows::registry::RegistryValue;

    let (hkey, subkey_ptr, value_ptr, type_ptr, data_ptr, size_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let subkey = if subkey_ptr == 0 {
        String::new()
    } else {
        read_string_arg_w(vm, subkey_ptr)
    };
    let value_name = if value_ptr == 0 {
        None
    } else {
        let name = read_string_arg_w(vm, value_ptr);
        if name.is_empty() { None } else { Some(name) }
    };
    let key = format_registry_key(&join_key(&prefix, &subkey), value_name.as_deref());
    let registry = match get_registry(vm) {
        Some(value) => value,
        None => return ERROR_FILE_NOT_FOUND,
    };
    let resolved = resolve_registry_value(vm, registry, &key);
    let (value_type, bytes): (u32, Vec<u8>) = match resolved {
        Some(value) => match value {
            RegistryValue::String(text) => {
                let mut bytes = Vec::new();
                for unit in text.encode_utf16() {
                    bytes.extend_from_slice(&unit.to_le_bytes());
                }
                bytes.extend_from_slice(&0u16.to_le_bytes());
                (REG_SZ, bytes)
            }
            RegistryValue::Dword(value) => (REG_DWORD, value.to_le_bytes().to_vec()),
            RegistryValue::MultiString(values) => {
                let mut bytes = Vec::new();
                for entry in values {
                    for unit in entry.encode_utf16() {
                        bytes.extend_from_slice(&unit.to_le_bytes());
                    }
                    bytes.extend_from_slice(&0u16.to_le_bytes());
                }
                bytes.extend_from_slice(&0u16.to_le_bytes());
                (REG_MULTI_SZ, bytes)
            }
            RegistryValue::Binary(bytes) => (REG_BINARY, bytes.clone()),
        },
        None => return ERROR_FILE_NOT_FOUND,
    };
    if type_ptr != 0 {
        let _ = vm.write_u32(type_ptr, value_type);
    }
    let requested = if size_ptr == 0 {
        None
    } else {
        Some(vm.read_u32(size_ptr).unwrap_or(0) as usize)
    };
    if size_ptr != 0 {
        let _ = vm.write_u32(size_ptr, bytes.len() as u32);
    }
    if data_ptr == 0 {
        return ERROR_SUCCESS;
    }
    let buffer_size = requested.unwrap_or(bytes.len());
    if buffer_size < bytes.len() {
        let _ = vm.write_bytes(data_ptr, &bytes[..buffer_size]);
        return ERROR_MORE_DATA;
    }
    let _ = vm.write_bytes(data_ptr, &bytes);
    ERROR_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{Architecture, VmConfig};

    fn create_test_vm() -> Vm {
        let mut vm = Vm::new(VmConfig::new().architecture(Architecture::X86)).expect("vm");
        vm.memory = vec![0u8; 0x10000];
        vm.base = 0x1000;
        vm.stack_top = 0x1000 + 0x10000 - 4;
        vm.regs.esp = vm.stack_top;
        vm.heap_start = 0x2000;
        vm.heap_end = 0x8000;
        vm.heap_cursor = vm.heap_start;
        vm
    }

    #[test]
    fn test_path_file_exists_a_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 0).unwrap(); // null path pointer
        let result = path_file_exists_a(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_path_file_exists_a_nonexistent_path() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let path_ptr = vm.heap_start as u32;
        vm.write_bytes(path_ptr, b"C:\\nonexistent\\path\\file.txt\0")
            .unwrap();
        vm.write_u32(stack + 4, path_ptr).unwrap();
        let result = path_file_exists_a(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_path_combine_w() {
        let mut vm = create_test_vm();
        let dest_ptr = vm.heap_start as u32;
        let dir_ptr = dest_ptr + 64;
        let file_ptr = dir_ptr + 64;
        let stack = vm.stack_top - 16;
        write_utf16(&mut vm, dir_ptr, "C:\\Temp");
        write_utf16(&mut vm, file_ptr, "file.txt");
        vm.write_u32(stack + 4, dest_ptr).unwrap();
        vm.write_u32(stack + 8, dir_ptr).unwrap();
        vm.write_u32(stack + 12, file_ptr).unwrap();
        let _ = path_combine_w(&mut vm, stack);
        let combined = read_wstr_arg!(&vm, dest_ptr);
        assert_eq!(combined, "C:\\Temp\\file.txt");
    }

    #[test]
    fn test_path_remove_file_spec_w() {
        let mut vm = create_test_vm();
        let path_ptr = vm.heap_start as u32;
        write_utf16(&mut vm, path_ptr, "C:\\Temp\\file.txt");
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, path_ptr).unwrap();
        let result = path_remove_file_spec_w(&mut vm, stack);
        assert_eq!(result, 1);
        let path = read_wstr_arg!(&vm, path_ptr);
        assert_eq!(path, "C:\\Temp");
    }

    fn write_utf16(vm: &mut Vm, ptr: u32, text: &str) {
        for (idx, unit) in text.encode_utf16().enumerate() {
            let _ = vm.write_u16(ptr + (idx as u32) * 2, unit);
        }
        let end = text.encode_utf16().count() as u32;
        let _ = vm.write_u16(ptr + end * 2, 0);
    }
}
