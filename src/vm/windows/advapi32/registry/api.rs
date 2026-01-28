//! Registry API entry points.

use crate::vm::windows::advapi32::DLL_NAME;
use crate::vm::windows::registry::RegistryValue;
use crate::vm::windows::{get_registry, get_registry_mut};
use crate::vm::Vm;

use super::constants::{
    ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, REG_BINARY,
    REG_DWORD, REG_MULTI_SZ, REG_SZ,
};
use super::helpers::{
    format_registry_key, is_root_hive, join_key, read_bytes, read_raw_ascii, read_raw_bytes,
    read_string_arg_a, read_string_arg_w, redirect_wow6432_key, registry_prefix,
    resolve_registry_value,
};

define_stub_fn!(DLL_NAME, reg_delete_value_a, ERROR_SUCCESS);
define_stub_fn!(DLL_NAME, reg_delete_value_w, ERROR_SUCCESS);
define_stub_fn!(DLL_NAME, reg_delete_key_a, ERROR_SUCCESS);
define_stub_fn!(DLL_NAME, reg_delete_key_w, ERROR_SUCCESS);

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "RegOpenKeyExA",
        crate::vm::stdcall_args(5),
        reg_open_key_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegOpenKeyExW",
        crate::vm::stdcall_args(5),
        reg_open_key_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCreateKeyExA",
        crate::vm::stdcall_args(9),
        reg_create_key_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCreateKeyExW",
        crate::vm::stdcall_args(9),
        reg_create_key_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCreateKeyA",
        crate::vm::stdcall_args(3),
        reg_create_key_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCreateKeyW",
        crate::vm::stdcall_args(3),
        reg_create_key_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegQueryValueExA",
        crate::vm::stdcall_args(6),
        reg_query_value_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegQueryValueExW",
        crate::vm::stdcall_args(6),
        reg_query_value_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegSetValueExA",
        crate::vm::stdcall_args(6),
        reg_set_value_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegSetValueExW",
        crate::vm::stdcall_args(6),
        reg_set_value_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCloseKey",
        crate::vm::stdcall_args(1),
        reg_close_key,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteValueA",
        crate::vm::stdcall_args(2),
        reg_delete_value_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteValueW",
        crate::vm::stdcall_args(2),
        reg_delete_value_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteKeyA",
        crate::vm::stdcall_args(2),
        reg_delete_key_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteKeyW",
        crate::vm::stdcall_args(2),
        reg_delete_key_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteKeyExA",
        crate::vm::stdcall_args(4),
        reg_delete_key_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteKeyExW",
        crate::vm::stdcall_args(4),
        reg_delete_key_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegOpenKeyTransactedA",
        crate::vm::stdcall_args(7),
        reg_open_key_transacted_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegOpenKeyTransactedW",
        crate::vm::stdcall_args(7),
        reg_open_key_transacted_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCreateKeyTransactedA",
        crate::vm::stdcall_args(11),
        reg_create_key_transacted_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegCreateKeyTransactedW",
        crate::vm::stdcall_args(11),
        reg_create_key_transacted_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteKeyTransactedA",
        crate::vm::stdcall_args(6),
        reg_delete_key_transacted_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteKeyTransactedW",
        crate::vm::stdcall_args(6),
        reg_delete_key_transacted_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteTreeA",
        crate::vm::stdcall_args(2),
        reg_delete_tree_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegDeleteTreeW",
        crate::vm::stdcall_args(2),
        reg_delete_tree_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegEnumKeyExA",
        crate::vm::stdcall_args(8),
        reg_enum_key_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegEnumKeyExW",
        crate::vm::stdcall_args(8),
        reg_enum_key_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegQueryInfoKeyA",
        crate::vm::stdcall_args(12),
        reg_query_info_key_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegQueryInfoKeyW",
        crate::vm::stdcall_args(12),
        reg_query_info_key_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegEnumValueW",
        crate::vm::stdcall_args(8),
        reg_enum_value_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegFlushKey",
        crate::vm::stdcall_args(1),
        reg_flush_key,
    );
}

fn reg_open_key_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_open_key_ex(vm, stack_ptr, "RegOpenKeyExA", false)
}

fn reg_open_key_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_open_key_ex(vm, stack_ptr, "RegOpenKeyExW", true)
}

fn reg_open_key_ex(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (hkey, subkey_ptr, _, _, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    reg_open_key_ex_impl(vm, hkey, subkey_ptr, out_ptr, api, wide)
}

fn reg_open_key_ex_impl(
    vm: &mut Vm,
    hkey: u32,
    subkey_ptr: u32,
    out_ptr: u32,
    api: &str,
    wide: bool,
) -> u32 {
    if out_ptr == 0 {
        return ERROR_FILE_NOT_FOUND;
    }
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let subkey = if wide {
        read_string_arg_w(vm, subkey_ptr)
    } else {
        read_string_arg_a(vm, subkey_ptr)
    };
    let mut path = join_key(&prefix, &subkey);
    if let Some(redirected) = redirect_wow6432_key(vm, &path) {
        path = redirected;
    }
    let trace_key =
        std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_REGKEYS").is_ok();
    if trace_key {
        eprintln!("[pe_vm] {api}: {path} (hkey=0x{hkey:08X} subkey_ptr=0x{subkey_ptr:08X})");
        if subkey_ptr != 0 && std::env::var("PE_VM_TRACE").is_ok() {
            let raw = read_raw_bytes(vm, subkey_ptr, 128);
            let ascii = read_raw_ascii(vm, subkey_ptr, 128);
            eprintln!("[pe_vm] {api} subkey raw: {raw}");
            eprintln!("[pe_vm] {api} subkey ascii: {ascii}");
            let window_start = subkey_ptr.wrapping_sub(64);
            let window_raw = read_raw_bytes(vm, window_start, 192);
            let window_ascii = read_raw_ascii(vm, window_start, 192);
            eprintln!("[pe_vm] {api} subkey window @0x{window_start:08X} raw: {window_raw}");
            eprintln!(
                "[pe_vm] {api} subkey window @0x{window_start:08X} ascii: {window_ascii}"
            );
        }
    }
    let handle = vm.registry_open_handle(path);
    let _ = vm.write_u32(out_ptr, handle);
    ERROR_SUCCESS
}

fn reg_create_key_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_create_key_ex(vm, stack_ptr, "RegCreateKeyExA", false)
}

fn reg_create_key_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_create_key_ex(vm, stack_ptr, "RegCreateKeyExW", true)
}

fn reg_create_key_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, subkey_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    reg_create_key_ex_impl(vm, hkey, subkey_ptr, out_ptr, "RegCreateKeyA", false)
}

fn reg_create_key_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, subkey_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    reg_create_key_ex_impl(vm, hkey, subkey_ptr, out_ptr, "RegCreateKeyW", true)
}

fn reg_create_key_ex(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (hkey, subkey_ptr, _, _, _, _, _, out_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32);
    reg_create_key_ex_impl(vm, hkey, subkey_ptr, out_ptr, api, wide)
}

fn reg_create_key_ex_impl(
    vm: &mut Vm,
    hkey: u32,
    subkey_ptr: u32,
    out_ptr: u32,
    api: &str,
    wide: bool,
) -> u32 {
    if out_ptr == 0 {
        return ERROR_FILE_NOT_FOUND;
    }
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let subkey = if wide {
        read_string_arg_w(vm, subkey_ptr)
    } else {
        read_string_arg_a(vm, subkey_ptr)
    };
    let mut path = join_key(&prefix, &subkey);
    if let Some(redirected) = redirect_wow6432_key(vm, &path) {
        path = redirected;
    }
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] {api}: {path}");
    }
    let handle = vm.registry_open_handle(path);
    let _ = vm.write_u32(out_ptr, handle);
    ERROR_SUCCESS
}

fn reg_open_key_transacted_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, subkey_ptr, _, _, out_ptr, _, _) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    reg_open_key_ex_impl(
        vm,
        hkey,
        subkey_ptr,
        out_ptr,
        "RegOpenKeyTransactedA",
        false,
    )
}

fn reg_open_key_transacted_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, subkey_ptr, _, _, out_ptr, _, _) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    reg_open_key_ex_impl(
        vm,
        hkey,
        subkey_ptr,
        out_ptr,
        "RegOpenKeyTransactedW",
        true,
    )
}

fn reg_create_key_transacted_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, subkey_ptr, _, _, _, _, _, out_ptr, _, _, _) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);
    reg_create_key_ex_impl(
        vm,
        hkey,
        subkey_ptr,
        out_ptr,
        "RegCreateKeyTransactedA",
        false,
    )
}

fn reg_create_key_transacted_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, subkey_ptr, _, _, _, _, _, out_ptr, _, _, _) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);
    reg_create_key_ex_impl(
        vm,
        hkey,
        subkey_ptr,
        out_ptr,
        "RegCreateKeyTransactedW",
        true,
    )
}

define_stub_fn!(DLL_NAME, reg_delete_key_ex_a, ERROR_SUCCESS);
define_stub_fn!(DLL_NAME, reg_delete_key_ex_w, ERROR_SUCCESS);
define_stub_fn!(DLL_NAME, reg_delete_key_transacted_a, ERROR_SUCCESS);
define_stub_fn!(DLL_NAME, reg_delete_key_transacted_w, ERROR_SUCCESS);

fn reg_delete_tree_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_delete_tree(vm, stack_ptr, "RegDeleteTreeA", false)
}

fn reg_delete_tree_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_delete_tree(vm, stack_ptr, "RegDeleteTreeW", true)
}

fn reg_delete_tree(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (hkey, subkey_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let subkey = if subkey_ptr == 0 {
        String::new()
    } else if wide {
        read_string_arg_w(vm, subkey_ptr)
    } else {
        read_string_arg_a(vm, subkey_ptr)
    };
    let mut path = join_key(&prefix, &subkey);
    if let Some(redirected) = redirect_wow6432_key(vm, &path) {
        path = redirected;
    }
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] {api}: {path}");
    }
    let Some(registry) = get_registry_mut(vm) else {
        return ERROR_FILE_NOT_FOUND;
    };
    match registry.delete_tree(&path) {
        Ok(true) => ERROR_SUCCESS,
        Ok(false) => ERROR_FILE_NOT_FOUND,
        Err(_) => ERROR_FILE_NOT_FOUND,
    }
}

fn reg_query_value_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_query_value_ex(vm, stack_ptr, "RegQueryValueExA", false)
}

fn reg_query_value_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_query_value_ex(vm, stack_ptr, "RegQueryValueExW", true)
}

fn reg_query_value_ex(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (hkey, value_ptr, _, type_ptr, data_ptr, size_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);

    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let value_name = if value_ptr == 0 {
        None
    } else {
        let name = if wide {
            read_string_arg_w(vm, value_ptr)
        } else {
            read_string_arg_a(vm, value_ptr)
        };
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    };
    let key = format_registry_key(&prefix, value_name.as_deref());
    if std::env::var("PE_VM_TRACE").is_ok() {
        let name = value_name.as_deref().unwrap_or("(Default)");
        eprintln!("[pe_vm] {api}: {key} ({name}) value_ptr=0x{value_ptr:08X}");
        eprintln!(
            "[pe_vm] {api}: data_ptr=0x{data_ptr:08X} size_ptr=0x{size_ptr:08X} type_ptr=0x{type_ptr:08X}"
        );
        if size_ptr != 0 {
            let requested = vm.read_u32(size_ptr).unwrap_or(0);
            eprintln!("[pe_vm] {api} size request: {requested}");
        }
        if value_ptr != 0 {
            let raw = read_raw_bytes(vm, value_ptr, 96);
            let ascii = read_raw_ascii(vm, value_ptr, 96);
            eprintln!("[pe_vm] {api} name raw: {raw}");
            eprintln!("[pe_vm] {api} name ascii: {ascii}");
        }
    }

    let registry = match get_registry(vm) {
        Some(value) => value,
        None => return ERROR_FILE_NOT_FOUND,
    };
    let resolved = resolve_registry_value(vm, registry, &key);
    if std::env::var("PE_VM_TRACE_REGKEYS").is_ok() {
        let status = if resolved.is_some() { "HIT" } else { "MISS" };
        eprintln!("[pe_vm] {api} {status}: {key}");
    }

    let (value_type, bytes) = match resolved {
        Some(value) => match value {
            RegistryValue::String(text) => {
                let bytes = if wide {
                    encode_wide_string(text)
                } else {
                    let mut bytes = text.as_bytes().to_vec();
                    bytes.push(0);
                    bytes
                };
                (REG_SZ, bytes)
            }
            RegistryValue::Dword(value) => (REG_DWORD, value.to_le_bytes().to_vec()),
            RegistryValue::MultiString(values) => {
                let bytes = if wide {
                    encode_wide_multi_string(values)
                } else {
                    let mut bytes = Vec::new();
                    for item in values {
                        bytes.extend_from_slice(item.as_bytes());
                        bytes.push(0);
                    }
                    bytes.push(0);
                    bytes
                };
                (REG_MULTI_SZ, bytes)
            }
            RegistryValue::Binary(bytes) => (REG_BINARY, bytes.clone()),
        },
        None => return ERROR_FILE_NOT_FOUND,
    };

    if std::env::var("PE_VM_TRACE_REGVAL").is_ok() {
        let name = value_name.as_deref().unwrap_or("(Default)");
        let preview = bytes
            .iter()
            .take(64)
            .map(|byte| format!("{byte:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "[pe_vm] {api} value: {key} ({name}) type=0x{value_type:08X} len={} data={preview}",
            bytes.len()
        );
    }

    if type_ptr != 0 {
        let _ = vm.write_u32(type_ptr, value_type);
    }
    let requested_raw = if size_ptr == 0 {
        0
    } else {
        vm.read_u32(size_ptr).unwrap_or(0)
    };
    if std::env::var("PE_VM_TRACE_REGVAL").is_ok() {
        eprintln!(
            "[pe_vm] {api} requested_size={requested_raw} actual_size={}",
            bytes.len()
        );
    }
    let requested_size = if size_ptr == 0 {
        None
    } else {
        Some(requested_raw as usize)
    };
    if size_ptr != 0 {
        let _ = vm.write_u32(size_ptr, bytes.len() as u32);
    }
    if data_ptr == 0 {
        return ERROR_SUCCESS;
    }
    let buffer_size = requested_size.unwrap_or(bytes.len());
    if buffer_size < bytes.len() {
        let _ = vm.write_bytes(data_ptr, &bytes[..buffer_size]);
        return ERROR_MORE_DATA;
    }
    let _ = vm.write_bytes(data_ptr, &bytes);
    if value_type == REG_SZ {
        let len = if wide {
            bytes.len().saturating_sub(2) / 2
        } else {
            bytes.len().saturating_sub(1)
        };
        update_atl_string_len(vm, data_ptr, len);
    }
    ERROR_SUCCESS
}

fn reg_set_value_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_set_value_ex(vm, stack_ptr, "RegSetValueExA", false)
}

fn reg_set_value_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_set_value_ex(vm, stack_ptr, "RegSetValueExW", true)
}

fn reg_set_value_ex(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (hkey, value_ptr, _reserved, value_type, data_ptr, data_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let value_name = if value_ptr == 0 {
        None
    } else {
        let name = if wide {
            read_string_arg_w(vm, value_ptr)
        } else {
            read_string_arg_a(vm, value_ptr)
        };
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    };
    let key = format_registry_key(&prefix, value_name.as_deref());

    let data_len = data_len as usize;
    if data_ptr == 0 {
        if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_REGVAL").is_ok() {
            let name = value_name.as_deref().unwrap_or("(Default)");
            eprintln!(
                "[pe_vm] {api}: {key} ({name}) type=0x{value_type:08X} len={data_len} data_ptr=NULL"
            );
        }
        return ERROR_SUCCESS;
    }

    let data = read_bytes(vm, data_ptr, data_len);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_REGVAL").is_ok() {
        let name = value_name.as_deref().unwrap_or("(Default)");
        eprintln!("[pe_vm] {api}: {key} ({name}) type=0x{value_type:08X} len={data_len}");
    }
    let value = match value_type {
        REG_SZ => RegistryValue::String(if wide {
            decode_wide_string(&data)
        } else {
            String::from_utf8_lossy(&data)
                .trim_end_matches('\0')
                .to_string()
        }),
        REG_DWORD if data.len() >= 4 => {
            let mut bytes = [0u8; 4];
            bytes.copy_from_slice(&data[..4]);
            RegistryValue::Dword(u32::from_le_bytes(bytes))
        }
        REG_MULTI_SZ => RegistryValue::MultiString(if wide {
            decode_wide_multi_string(&data)
        } else {
            let text = String::from_utf8_lossy(&data);
            text.split('\0')
                .filter(|item| !item.is_empty())
                .map(|item| item.to_string())
                .collect::<Vec<_>>()
        }),
        REG_BINARY => RegistryValue::Binary(data),
        _ => return ERROR_SUCCESS,
    };
    // For 32-bit processes, Windows automatically redirects HKLM\SOFTWARE\... to
    // HKLM\SOFTWARE\WOW6432Node\... The key path should already be redirected if
    // it was opened via RegOpenKeyEx/RegCreateKeyEx (since those apply redirection).
    // However, if this is a direct write using a root hive handle, we need to apply
    // the redirection here.
    let write_key = redirect_wow6432_key(vm, &key).unwrap_or(key);
    let registry = match get_registry_mut(vm) {
        Some(value) => value,
        None => return ERROR_FILE_NOT_FOUND,
    };
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_REGVAL").is_ok() {
        eprintln!("[pe_vm] {api}: writing to {write_key}");
    }
    let _ = registry.set(&write_key, value);
    ERROR_SUCCESS
}

fn encode_wide_string(value: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for unit in value.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

fn encode_wide_multi_string(values: &[String]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for value in values {
        for unit in value.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

fn decode_wide_string(bytes: &[u8]) -> String {
    let mut units = decode_wide_units(bytes);
    if let Some(end) = units.iter().position(|unit| *unit == 0) {
        units.truncate(end);
    }
    String::from_utf16_lossy(&units)
}

fn decode_wide_multi_string(bytes: &[u8]) -> Vec<String> {
    let units = decode_wide_units(bytes);
    let mut values = Vec::new();
    let mut current = Vec::new();
    for unit in units {
        if unit == 0 {
            if current.is_empty() {
                break;
            }
            values.push(String::from_utf16_lossy(&current));
            current.clear();
        } else {
            current.push(unit);
        }
    }
    if !current.is_empty() {
        values.push(String::from_utf16_lossy(&current));
    }
    values
}

fn decode_wide_units(bytes: &[u8]) -> Vec<u16> {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    let mut chunks = bytes.chunks_exact(2);
    for chunk in &mut chunks {
        units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
    }
    units
}

fn is_heap_addr(vm: &Vm, addr: u32) -> bool {
    if addr < vm.base {
        return false;
    }
    let offset = addr - vm.base;
    let heap_start = vm.heap_start as u32;
    let heap_end = vm.heap_end as u32;
    offset >= heap_start && offset < heap_end
}

fn update_atl_string_len(vm: &mut Vm, data_ptr: u32, len: usize) {
    if data_ptr < 12 || !is_heap_addr(vm, data_ptr) {
        return;
    }
    if update_atl_string_len_atl(vm, data_ptr, len) {
        return;
    }
    update_atl_string_len_mfc(vm, data_ptr, len);
}

fn update_atl_string_len_atl(vm: &mut Vm, data_ptr: u32, len: usize) -> bool {
    if data_ptr < 16 {
        return false;
    }
    let header_ptr = data_ptr.wrapping_sub(16);
    if !is_heap_addr(vm, header_ptr) {
        return false;
    }
    let mgr_ptr = vm.read_u32(header_ptr).unwrap_or(0);
    let alloc_len = vm.read_u32(header_ptr.wrapping_add(8)).unwrap_or(0);
    let refs = vm.read_u32(header_ptr.wrapping_add(12)).unwrap_or(0) as i32;

    let mgr_matches = vm
        .atl_string_mgr
        .map(|mgr| mgr.object == mgr_ptr)
        .unwrap_or(false);
    let mgr_in_vm = mgr_ptr != 0 && vm.contains_addr(mgr_ptr);
    let alloc_ok = alloc_len > 0 && alloc_len <= 0x0010_0000 && (len as u32) <= alloc_len;
    let refs_ok = refs == -1 || (0..=0x7FFF).contains(&refs);
    let end_ok = vm.contains_addr(data_ptr.wrapping_add(alloc_len).wrapping_add(1));

    if !(mgr_matches || (mgr_in_vm && alloc_ok && refs_ok && end_ok)) {
        return false;
    }

    let new_len = (len as u32).min(alloc_len);
    let _ = vm.write_u32(header_ptr.wrapping_add(4), new_len);
    if std::env::var("PE_VM_TRACE_ATL").is_ok() {
        eprintln!(
            "[pe_vm] ATL CString len update data=0x{data_ptr:08X} header=0x{header_ptr:08X} len={len} alloc={alloc_len} mgr=0x{mgr_ptr:08X} refs={refs}"
        );
    }
    true
}

fn update_atl_string_len_mfc(vm: &mut Vm, data_ptr: u32, len: usize) {
    if data_ptr < 12 || !is_heap_addr(vm, data_ptr) {
        return;
    }
    let header_ptr = data_ptr.wrapping_sub(12);
    if !is_heap_addr(vm, header_ptr) {
        return;
    }
    let refs = vm.read_u32(header_ptr).unwrap_or(0) as i32;
    let current_len = vm.read_u32(header_ptr.wrapping_add(4)).unwrap_or(0);
    let alloc_len = vm.read_u32(header_ptr.wrapping_add(8)).unwrap_or(0);

    let alloc_ok = alloc_len > 0
        && alloc_len <= 0x0010_0000
        && (len as u32) <= alloc_len
        && alloc_len >= current_len;
    let refs_ok = refs == -1 || (0..=0x7FFF).contains(&refs);
    let end_ok = vm.contains_addr(data_ptr.wrapping_add(alloc_len).wrapping_add(1));

    if !(alloc_ok && refs_ok && end_ok) {
        return;
    }

    let new_len = (len as u32).min(alloc_len);
    let _ = vm.write_u32(header_ptr.wrapping_add(4), new_len);
    if std::env::var("PE_VM_TRACE_ATL").is_ok() {
        eprintln!(
            "[pe_vm] MFC CString len update data=0x{data_ptr:08X} header=0x{header_ptr:08X} len={len} alloc={alloc_len} refs={refs}"
        );
    }
}

fn reg_close_key(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey,) = vm_args!(vm, stack_ptr; u32);
    if is_root_hive(hkey) {
        return ERROR_SUCCESS;
    }
    vm.registry_close_handle(hkey);
    ERROR_SUCCESS
}

fn reg_enum_key_ex_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    reg_enum_key_ex(_vm, _stack_ptr, "RegEnumKeyExA", false)
}

fn reg_enum_key_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_enum_key_ex(vm, stack_ptr, "RegEnumKeyExW", true)
}

fn reg_query_info_key_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_query_info_key(vm, stack_ptr, "RegQueryInfoKeyA", false)
}

fn reg_query_info_key_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    reg_query_info_key(vm, stack_ptr, "RegQueryInfoKeyW", true)
}

fn reg_enum_value_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hkey, index, name_ptr, name_len_ptr, _reserved, type_ptr, data_ptr, data_len_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32);
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let key = redirect_wow6432_key(vm, &prefix).unwrap_or(prefix);
    let registry = match get_registry(vm) {
        Some(value) => value,
        None => return ERROR_FILE_NOT_FOUND,
    };
    let values = match registry.values(&key) {
        Ok(values) => values,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let Some((name, value)) = values.get(index as usize) else {
        return ERROR_NO_MORE_ITEMS;
    };
    let (value_type, bytes) = match value {
        RegistryValue::String(text) => (REG_SZ, encode_wide_string(text)),
        RegistryValue::Dword(value) => (REG_DWORD, value.to_le_bytes().to_vec()),
        RegistryValue::MultiString(values) => (REG_MULTI_SZ, encode_wide_multi_string(values)),
        RegistryValue::Binary(bytes) => (REG_BINARY, bytes.clone()),
    };
    if type_ptr != 0 {
        let _ = vm.write_u32(type_ptr, value_type);
    }

    let name_units: Vec<u16> = name.encode_utf16().collect();
    let required_name = name_units.len();
    let buffer_len = if name_len_ptr == 0 {
        required_name
    } else {
        vm.read_u32(name_len_ptr).unwrap_or(required_name as u32) as usize
    };
    if name_len_ptr != 0 {
        let _ = vm.write_u32(name_len_ptr, required_name as u32);
    }
    if name_ptr != 0 {
        if buffer_len < required_name {
            return ERROR_MORE_DATA;
        }
        for (idx, unit) in name_units.iter().enumerate() {
            let _ = vm.write_u16(name_ptr + (idx as u32) * 2, *unit);
        }
        let _ = vm.write_u16(name_ptr + (required_name as u32) * 2, 0);
    }

    let requested_size = if data_len_ptr == 0 {
        None
    } else {
        Some(vm.read_u32(data_len_ptr).unwrap_or(0) as usize)
    };
    if data_len_ptr != 0 {
        let _ = vm.write_u32(data_len_ptr, bytes.len() as u32);
    }
    if data_ptr == 0 {
        return ERROR_SUCCESS;
    }
    let buffer_size = requested_size.unwrap_or(bytes.len());
    if buffer_size < bytes.len() {
        let _ = vm.write_bytes(data_ptr, &bytes[..buffer_size]);
        return ERROR_MORE_DATA;
    }
    let _ = vm.write_bytes(data_ptr, &bytes);
    ERROR_SUCCESS
}

fn reg_flush_key(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    ERROR_SUCCESS
}

fn reg_enum_key_ex(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (hkey, index, name_ptr, name_len_ptr, _, class_ptr, class_len_ptr, filetime_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32);
    let index = index as usize;
    if name_len_ptr == 0 {
        return ERROR_FILE_NOT_FOUND;
    }
    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let query_prefix = redirect_wow6432_key(vm, &prefix).unwrap_or(prefix);
    let registry = match get_registry(vm) {
        Some(value) => value,
        None => return ERROR_FILE_NOT_FOUND,
    };
    let subkeys = match registry.subkeys(&query_prefix) {
        Ok(values) => values,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    if index >= subkeys.len() {
        return ERROR_NO_MORE_ITEMS;
    }
    let name = &subkeys[index];
    let required_len = if wide {
        name.encode_utf16().count()
    } else {
        name.len()
    };
    let buffer_len = vm.read_u32(name_len_ptr).unwrap_or(0) as usize;
    if buffer_len <= required_len {
        let _ = vm.write_u32(name_len_ptr, required_len as u32);
        return ERROR_MORE_DATA;
    }
    if name_ptr == 0 {
        return ERROR_FILE_NOT_FOUND;
    }
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] {api}: {query_prefix} index={index} name={name}");
    }
    if wide {
        let mut cursor = name_ptr;
        for unit in name.encode_utf16() {
            let _ = vm.write_u16(cursor, unit);
            cursor = cursor.wrapping_add(2);
        }
        let _ = vm.write_u16(cursor, 0);
    } else {
        let mut bytes = name.as_bytes().to_vec();
        bytes.push(0);
        let _ = vm.write_bytes(name_ptr, &bytes);
    }
    let _ = vm.write_u32(name_len_ptr, required_len as u32);
    if class_len_ptr != 0 {
        let _ = vm.write_u32(class_len_ptr, 0);
    }
    if class_ptr != 0 {
        if wide {
            let _ = vm.write_u16(class_ptr, 0);
        } else {
            let _ = vm.write_u8(class_ptr, 0);
        }
    }
    if filetime_ptr != 0 {
        let _ = vm.write_u32(filetime_ptr, 0);
        let _ = vm.write_u32(filetime_ptr + 4, 0);
    }
    ERROR_SUCCESS
}

fn reg_query_info_key(vm: &mut Vm, stack_ptr: u32, api: &str, wide: bool) -> u32 {
    let (
        hkey,
        class_ptr,
        class_len_ptr,
        _,
        subkeys_ptr,
        max_subkey_ptr,
        max_class_ptr,
        values_ptr,
        max_value_ptr,
        max_value_len_ptr,
        security_ptr,
        filetime_ptr,
    ) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);

    let prefix = match registry_prefix(vm, hkey) {
        Ok(value) => value,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };
    let query_prefix = redirect_wow6432_key(vm, &prefix).unwrap_or(prefix);
    let registry = match get_registry(vm) {
        Some(value) => value,
        None => return ERROR_FILE_NOT_FOUND,
    };
    let stats = match registry.stats(&query_prefix, wide) {
        Ok(stats) => stats,
        Err(_) => return ERROR_FILE_NOT_FOUND,
    };

    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_REGKEYS").is_ok() {
        eprintln!(
            "[pe_vm] {api}: {query_prefix} subkeys={} values={}",
            stats.subkey_count, stats.value_count
        );
    }
    if subkeys_ptr != 0 {
        let _ = vm.write_u32(subkeys_ptr, stats.subkey_count);
    }
    if max_subkey_ptr != 0 {
        let _ = vm.write_u32(max_subkey_ptr, stats.max_subkey_len);
    }
    if values_ptr != 0 {
        let _ = vm.write_u32(values_ptr, stats.value_count);
    }
    if max_value_ptr != 0 {
        let _ = vm.write_u32(max_value_ptr, stats.max_value_name_len);
    }
    if max_value_len_ptr != 0 {
        let _ = vm.write_u32(max_value_len_ptr, stats.max_value_len);
    }
    if max_class_ptr != 0 {
        let _ = vm.write_u32(max_class_ptr, 0);
    }
    if class_len_ptr != 0 {
        let _ = vm.write_u32(class_len_ptr, 0);
    }
    if class_ptr != 0 {
        if wide {
            let _ = vm.write_u16(class_ptr, 0);
        } else {
            let _ = vm.write_u8(class_ptr, 0);
        }
    }
    if security_ptr != 0 {
        let _ = vm.write_u32(security_ptr, 0);
    }
    if filetime_ptr != 0 {
        let _ = vm.write_u32(filetime_ptr, 0);
        let _ = vm.write_u32(filetime_ptr + 4, 0);
    }
    ERROR_SUCCESS
}
