use crate::vm::Vm;

use super::constants::DRIVE_FIXED;
use std::sync::atomic::{AtomicU32, Ordering};

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(1);

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetDriveTypeA",
        crate::vm::stdcall_args(1),
        get_drive_type_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetDriveTypeW",
        crate::vm::stdcall_args(1),
        get_drive_type_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetLogicalDrives",
        crate::vm::stdcall_args(0),
        get_logical_drives,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetLogicalDriveStringsA",
        crate::vm::stdcall_args(2),
        get_logical_drive_strings_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetTempPathA",
        crate::vm::stdcall_args(2),
        get_temp_path_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetTempPathW",
        crate::vm::stdcall_args(2),
        get_temp_path_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetTempFileNameA",
        crate::vm::stdcall_args(4),
        get_temp_file_name_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetWindowsDirectoryA",
        crate::vm::stdcall_args(2),
        get_windows_directory_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetWindowsDirectoryW",
        crate::vm::stdcall_args(2),
        get_windows_directory_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetSystemDirectoryW",
        crate::vm::stdcall_args(2),
        get_system_directory_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFullPathNameA",
        crate::vm::stdcall_args(4),
        get_full_path_name_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetFullPathNameW",
        crate::vm::stdcall_args(4),
        get_full_path_name_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetLongPathNameW",
        crate::vm::stdcall_args(3),
        get_long_path_name_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetCurrentDirectoryA",
        crate::vm::stdcall_args(2),
        get_current_directory_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetCurrentDirectoryW",
        crate::vm::stdcall_args(2),
        get_current_directory_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetCurrentDirectoryA",
        crate::vm::stdcall_args(1),
        set_current_directory_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetCurrentDirectoryW",
        crate::vm::stdcall_args(1),
        set_current_directory_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetDiskFreeSpaceA",
        crate::vm::stdcall_args(5),
        get_disk_free_space_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetDiskFreeSpaceW",
        crate::vm::stdcall_args(5),
        get_disk_free_space_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetDiskFreeSpaceExW",
        crate::vm::stdcall_args(4),
        get_disk_free_space_ex_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetVolumeInformationW",
        crate::vm::stdcall_args(8),
        get_volume_information_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetProfileStringW",
        crate::vm::stdcall_args(5),
        get_profile_string_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SearchPathA",
        crate::vm::stdcall_args(6),
        search_path_a,
    );
}

fn get_drive_type_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (root_ptr,) = vm_args!(vm, stack_ptr; u32);
    let result = DRIVE_FIXED;
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        let root = if root_ptr == 0 {
            String::new()
        } else {
            read_wide_or_utf16le_str!(vm, root_ptr)
        };
        eprintln!("[pe_vm] GetDriveTypeA: {root} -> {result}");
    }
    result
}

fn get_drive_type_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (root_ptr,) = vm_args!(vm, stack_ptr; u32);
    let result = DRIVE_FIXED;
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        let root = if root_ptr == 0 {
            String::new()
        } else {
            read_wide_or_utf16le_str!(vm, root_ptr)
        };
        eprintln!("[pe_vm] GetDriveTypeW: {root} -> {result}");
    }
    result
}

fn get_logical_drives(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let root = vm.default_guest_root();
    let drive = root
        .chars()
        .next()
        .unwrap_or('C')
        .to_ascii_uppercase();
    if drive.is_ascii_uppercase() {
        1u32 << (drive as u32 - 'A' as u32)
    } else {
        1u32 << 2
    }
}

fn get_logical_drive_strings_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_buffer_len, buffer) = vm_args!(vm, stack_ptr; u32, u32);
    if buffer == 0 {
        return 0;
    }
    let mut root = vm.default_guest_root();
    if !root.ends_with(['\\', '/']) {
        root.push('\\');
    }
    let mut bytes = root.as_bytes().to_vec();
    bytes.push(0);
    bytes.push(0);
    let _ = vm.write_bytes(buffer, &bytes);
    bytes.len() as u32 - 1
}

fn get_temp_path_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer_len, buffer) = vm_args!(vm, stack_ptr; u32, u32);
    let buffer_len = buffer_len as usize;
    let path = ensure_trailing_sep(vm.default_temp_dir());
    let required = path.len() + 1;
    if buffer == 0 || buffer_len == 0 {
        return required as u32;
    }
    let mut bytes = path.as_bytes().to_vec();
    if bytes.len() >= buffer_len {
        bytes.truncate(buffer_len.saturating_sub(1));
    }
    bytes.push(0);
    let _ = vm.write_bytes(buffer, &bytes);
    (bytes.len().saturating_sub(1)) as u32
}

fn get_temp_path_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer_len, buffer) = vm_args!(vm, stack_ptr; u32, u32);
    let buffer_len = buffer_len as usize;
    let path = ensure_trailing_sep(vm.default_temp_dir());
    let required = path.encode_utf16().count() + 1;
    if buffer == 0 || buffer_len == 0 {
        return required as u32;
    }
    write_utf16(vm, buffer, buffer_len, &path)
}

fn get_temp_file_name_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (path_ptr, prefix_ptr, unique, out_ptr) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    if out_ptr == 0 {
        return 0;
    }
    let mut path = if path_ptr == 0 {
        _vm.default_temp_dir()
    } else {
        read_wide_or_utf16le_str!(_vm, path_ptr)
    };
    if path.is_empty() {
        path = _vm.default_temp_dir();
    }
    let mut prefix = if prefix_ptr == 0 {
        "TMP".to_string()
    } else {
        read_wide_or_utf16le_str!(_vm, prefix_ptr)
    };
    if prefix.is_empty() {
        prefix = "TMP".to_string();
    }
    if prefix.len() > 3 {
        prefix.truncate(3);
    }
    let unique_val = if unique != 0 {
        unique
    } else {
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed).max(1)
    };
    let sep = if path.ends_with(['\\', '/']) {
        ""
    } else {
        "\\"
    };
    let filename = format!("{path}{sep}{prefix}{:04X}.tmp", unique_val & 0xFFFF);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] GetTempFileNameA: {filename}");
    }
    let mut bytes = filename.as_bytes().to_vec();
    bytes.push(0);
    let _ = _vm.write_bytes(out_ptr, &bytes);
    if unique == 0 {
        let host_path = _vm.map_path(&filename);
        if let Some(parent) = std::path::Path::new(&host_path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&host_path, b"");
    }
    unique_val
}

fn get_windows_directory_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer, size) = vm_args!(vm, stack_ptr; u32, u32);
    let size = size as usize;
    if buffer == 0 || size == 0 {
        return 0;
    }
    let mut bytes = vm.default_windows_dir().as_bytes().to_vec();
    if bytes.len() >= size {
        bytes.truncate(size.saturating_sub(1));
    }
    bytes.push(0);
    let _ = vm.write_bytes(buffer, &bytes);
    (bytes.len().saturating_sub(1)) as u32
}

fn get_windows_directory_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer, size) = vm_args!(vm, stack_ptr; u32, u32);
    let size = size as usize;
    let path = vm.default_windows_dir();
    if buffer == 0 || size == 0 {
        return (path.encode_utf16().count() + 1) as u32;
    }
    write_utf16(vm, buffer, size, &path)
}

fn get_system_directory_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer, size) = vm_args!(vm, stack_ptr; u32, u32);
    let size = size as usize;
    let mut path = vm
        .env_value("SystemRoot")
        .unwrap_or("C:\\Windows")
        .to_string();
    if !path.ends_with(['\\', '/']) {
        path.push('\\');
    }
    path.push_str("System32");
    if buffer == 0 || size == 0 {
        return (path.encode_utf16().count() + 1) as u32;
    }
    write_utf16(vm, buffer, size, &path)
}

fn get_full_path_name_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, buffer_len, buffer_ptr, file_part_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if path_ptr == 0 {
        return 0;
    }
    let input = read_wide_or_utf16le_str!(vm, path_ptr);
    let full = full_path(vm, &input);
    let required = full.len() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    let buffer_len = buffer_len as usize;
    if buffer_len < required {
        return required as u32;
    }
    let mut bytes = full.as_bytes().to_vec();
    bytes.push(0);
    let _ = vm.write_bytes(buffer_ptr, &bytes);
    if file_part_ptr != 0 {
        let part_offset = full
            .rfind(['\\', '/'])
            .map(|idx| idx + 1)
            .unwrap_or(0);
        let _ = vm.write_u32(file_part_ptr, buffer_ptr + part_offset as u32);
    }
    (bytes.len().saturating_sub(1)) as u32
}

fn get_full_path_name_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, buffer_len, buffer_ptr, file_part_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if path_ptr == 0 {
        return 0;
    }
    let input = read_wide_or_utf16le_str!(vm, path_ptr);
    let full = full_path(vm, &input);
    let required = full.encode_utf16().count() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    let buffer_len = buffer_len as usize;
    if buffer_len < required {
        return required as u32;
    }
    let written = write_utf16(vm, buffer_ptr, buffer_len, &full);
    if file_part_ptr != 0 {
        let part_offset = full
            .rfind(['\\', '/'])
            .map(|idx| idx + 1)
            .unwrap_or(0);
        let _ = vm.write_u32(file_part_ptr, buffer_ptr + (part_offset as u32 * 2));
    }
    written
}

fn get_long_path_name_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, buffer_ptr, buffer_len) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if path_ptr == 0 {
        return 0;
    }
    let input = read_wide_or_utf16le_str!(vm, path_ptr);
    let required = input.encode_utf16().count() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    write_utf16(vm, buffer_ptr, buffer_len as usize, &input)
}

fn get_current_directory_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer_len, buffer_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let buffer_len = buffer_len as usize;
    let path = current_dir(vm);
    let required = path.len() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    if buffer_len < required {
        return required as u32;
    }
    let mut bytes = path.as_bytes().to_vec();
    bytes.push(0);
    let _ = vm.write_bytes(buffer_ptr, &bytes);
    (bytes.len().saturating_sub(1)) as u32
}

fn get_current_directory_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer_len, buffer_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let buffer_len = buffer_len as usize;
    let path = current_dir(vm);
    let required = path.encode_utf16().count() + 1;
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    if buffer_len < required {
        return required as u32;
    }
    write_utf16(vm, buffer_ptr, buffer_len, &path)
}

fn set_current_directory_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    if path.trim().is_empty() {
        return 0;
    }
    vm.set_env_entry("PE_VM_CURRENT_DIR".to_string(), Some(path));
    1
}

fn set_current_directory_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    if path.trim().is_empty() {
        return 0;
    }
    vm.set_env_entry("PE_VM_CURRENT_DIR".to_string(), Some(path));
    1
}

fn get_disk_free_space_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_root_ptr, sectors_ptr, bytes_ptr, free_ptr, total_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if sectors_ptr != 0 {
        let _ = vm.write_u32(sectors_ptr, 1);
    }
    if bytes_ptr != 0 {
        let _ = vm.write_u32(bytes_ptr, 4096);
    }
    if free_ptr != 0 {
        let _ = vm.write_u32(free_ptr, 1_000_000);
    }
    if total_ptr != 0 {
        let _ = vm.write_u32(total_ptr, 2_000_000);
    }
    1
}

fn get_disk_free_space_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_root_ptr, sectors_ptr, bytes_ptr, free_ptr, total_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if sectors_ptr != 0 {
        let _ = vm.write_u32(sectors_ptr, 1);
    }
    if bytes_ptr != 0 {
        let _ = vm.write_u32(bytes_ptr, 4096);
    }
    if free_ptr != 0 {
        let _ = vm.write_u32(free_ptr, 1_000_000);
    }
    if total_ptr != 0 {
        let _ = vm.write_u32(total_ptr, 2_000_000);
    }
    1
}

fn get_disk_free_space_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_root_ptr, free_ptr, total_ptr, total_free_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let free = 512u64 * 1024 * 1024;
    let total = 2u64 * 1024 * 1024 * 1024;
    if free_ptr != 0 {
        let _ = vm.write_u64(free_ptr, free);
    }
    if total_ptr != 0 {
        let _ = vm.write_u64(total_ptr, total);
    }
    if total_free_ptr != 0 {
        let _ = vm.write_u64(total_free_ptr, free);
    }
    1
}

fn get_volume_information_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (
        _root_ptr,
        volume_name_ptr,
        volume_name_len,
        serial_ptr,
        max_component_ptr,
        flags_ptr,
        fs_name_ptr,
        fs_name_len,
    ) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32);
    let volume = "PEVM";
    let fs_name = "NTFS";
    if volume_name_ptr != 0 && volume_name_len != 0 {
        let _ = write_utf16(vm, volume_name_ptr, volume_name_len as usize, volume);
    }
    if fs_name_ptr != 0 && fs_name_len != 0 {
        let _ = write_utf16(vm, fs_name_ptr, fs_name_len as usize, fs_name);
    }
    if serial_ptr != 0 {
        let _ = vm.write_u32(serial_ptr, 0x1234_5678);
    }
    if max_component_ptr != 0 {
        let _ = vm.write_u32(max_component_ptr, 255);
    }
    if flags_ptr != 0 {
        let _ = vm.write_u32(flags_ptr, 0);
    }
    1
}

fn get_profile_string_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_app_ptr, _key_ptr, default_ptr, out_ptr, out_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let out_len = out_len as usize;
    if out_ptr == 0 || out_len == 0 {
        return 0;
    }
    let default = if default_ptr == 0 {
        String::new()
    } else {
        read_wstr_arg!(vm, default_ptr)
    };
    write_utf16(vm, out_ptr, out_len, &default)
}

fn search_path_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, file_ptr, ext_ptr, buffer_len, buffer_ptr, file_part_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let buffer_len = buffer_len as usize;

    if file_ptr == 0 {
        return 0;
    }
    let file = read_wide_or_utf16le_str!(vm, file_ptr);
    let path = if path_ptr == 0 {
        String::new()
    } else {
        read_wide_or_utf16le_str!(vm, path_ptr)
    };
    let ext = if ext_ptr == 0 {
        String::new()
    } else {
        read_wide_or_utf16le_str!(vm, ext_ptr)
    };

    let mut candidates = Vec::new();
    let file_has_sep = file.contains('\\') || file.contains('/') || file.contains(':');
    let file_has_ext = {
        let last_sep = file.rfind(['\\', '/']).unwrap_or(0);
        file[last_sep..].contains('.')
    };
    let suffix = if !ext.is_empty() && !file_has_ext {
        if ext.starts_with('.') {
            ext.clone()
        } else {
            format!(".{ext}")
        }
    } else {
        String::new()
    };

    if file_has_sep || path.is_empty() {
        candidates.push(format!("{file}{suffix}"));
    } else {
        for dir in path.split(';') {
            let dir = dir.trim();
            if dir.is_empty() {
                continue;
            }
            let sep = if dir.ends_with(['\\', '/']) { "" } else { "\\" };
            candidates.push(format!("{dir}{sep}{file}{suffix}"));
        }
    }

    let mut found = None;
    for candidate in candidates {
        if vm.file_exists(&candidate) {
            found = Some(candidate);
            break;
        }
    }

    let Some(result) = found else {
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] SearchPathA: {path} {file} {ext} -> <missing>");
    }
        return 0;
    };

    let required = result.len() + 1;
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] SearchPathA: {path} {file} {ext} -> {result}");
    }
    if buffer_ptr == 0 || buffer_len == 0 {
        return required as u32;
    }
    let mut bytes = result.as_bytes().to_vec();
    if bytes.len() >= buffer_len {
        bytes.truncate(buffer_len.saturating_sub(1));
    }
    bytes.push(0);
    let _ = vm.write_bytes(buffer_ptr, &bytes);
    if file_part_ptr != 0 {
        let part_offset = result.rfind(['\\', '/']).map(|idx| idx + 1).unwrap_or(0);
        let _ = vm.write_u32(file_part_ptr, buffer_ptr + part_offset as u32);
    }
    required as u32
}

fn current_dir(vm: &Vm) -> String {
    if let Some(value) = vm.env_value("PE_VM_CURRENT_DIR") {
        if !value.trim().is_empty() {
            return value.to_string();
        }
    }
    if let Some(path) = vm.image_path() {
        if let Some(pos) = path.rfind(['\\', '/']) {
            if pos > 0 {
                return path[..pos].to_string();
            }
        }
    }
    vm.default_guest_root()
}

fn ensure_trailing_sep(mut path: String) -> String {
    if !path.ends_with(['\\', '/']) {
        path.push('\\');
    }
    path
}

fn full_path(vm: &Vm, input: &str) -> String {
    let mut path = input.replace('/', "\\");
    if path.starts_with("\\\\") {
        return path;
    }
    if path.len() >= 2 && path.as_bytes().get(1) == Some(&b':') {
        return path;
    }
    if path.starts_with('\\') {
        let base = current_dir(vm);
        let drive = base
            .chars()
            .take(2)
            .collect::<String>();
        if drive.len() == 2 && drive.as_bytes().get(1) == Some(&b':') {
            let trimmed = path.trim_start_matches('\\');
            return format!("{drive}\\{trimmed}");
        }
        return format!("C:{path}");
    }
    let base = current_dir(vm);
    let sep = if base.ends_with(['\\', '/']) { "" } else { "\\" };
    path = format!("{base}{sep}{path}");
    path
}

fn write_utf16(vm: &mut Vm, ptr: u32, max_len: usize, text: &str) -> u32 {
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    if utf16.len() >= max_len {
        utf16.truncate(max_len.saturating_sub(1));
    }
    for (idx, unit) in utf16.iter().enumerate() {
        let _ = vm.write_u16(ptr + (idx as u32) * 2, *unit);
    }
    let _ = vm.write_u16(ptr + (utf16.len() as u32) * 2, 0);
    utf16.len() as u32
}
