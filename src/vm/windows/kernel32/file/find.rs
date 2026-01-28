use crate::vm::state::{EventHandle, FindEntry, FindHandle};
use crate::vm::Vm;

use super::constants::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL};
use super::helpers::read_w_string;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::constants::INVALID_HANDLE_VALUE;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindClose",
        crate::vm::stdcall_args(1),
        find_close,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindFirstFileA",
        crate::vm::stdcall_args(2),
        find_first_file_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindFirstFileW",
        crate::vm::stdcall_args(2),
        find_first_file_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindFirstFileExA",
        crate::vm::stdcall_args(6),
        find_first_file_ex_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindFirstFileExW",
        crate::vm::stdcall_args(6),
        find_first_file_ex_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindNextFileA",
        crate::vm::stdcall_args(2),
        find_next_file_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindNextFileW",
        crate::vm::stdcall_args(2),
        find_next_file_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindFirstChangeNotificationW",
        crate::vm::stdcall_args(3),
        find_first_change_notification_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindNextChangeNotification",
        crate::vm::stdcall_args(1),
        find_next_change_notification,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FindCloseChangeNotification",
        crate::vm::stdcall_args(1),
        find_close_change_notification,
    );
}

fn find_close(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(_vm, _stack_ptr; u32);
    if handle == 0 {
        return 0;
    }
    _vm.find_handles.remove(&handle);
    1
}

fn find_first_file_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (path_ptr, out_ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    if path_ptr == 0 || out_ptr == 0 {
        _vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let guest_path = read_wide_or_utf16le_str!(_vm, path_ptr);
    find_first_file_common(_vm, &guest_path, out_ptr, false)
}

fn find_first_file_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (path_ptr, out_ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    if path_ptr == 0 || out_ptr == 0 {
        _vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let guest_path = read_w_string(_vm, path_ptr);
    find_first_file_common(_vm, &guest_path, out_ptr, true)
}

fn find_first_file_ex_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (path_ptr, _info_level, out_ptr, _search_op, _filter, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32);
    if path_ptr == 0 || out_ptr == 0 {
        _vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let guest_path = read_wide_or_utf16le_str!(_vm, path_ptr);
    find_first_file_common(_vm, &guest_path, out_ptr, false)
}

fn find_first_file_ex_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (path_ptr, _info_level, out_ptr, _search_op, _filter, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32);
    if path_ptr == 0 || out_ptr == 0 {
        _vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let guest_path = read_wide_or_utf16le_str!(_vm, path_ptr);
    find_first_file_common(_vm, &guest_path, out_ptr, true)
}

fn find_next_file_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (handle, out_ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    find_next_file_common(_vm, handle, out_ptr, false)
}

fn find_next_file_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (handle, out_ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    find_next_file_common(_vm, handle, out_ptr, true)
}

fn find_first_change_notification_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, _watch_subtree, _filter) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if path_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    let _path = read_w_string(vm, path_ptr);
    let handle = vm.event_next_handle;
    vm.event_next_handle = vm.event_next_handle.wrapping_add(1);
    vm.event_handles.insert(
        handle,
        EventHandle {
            manual_reset: true,
            signaled: true,
            name: None,
        },
    );
    vm.set_last_error(0);
    handle
}

fn find_next_change_notification(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if let Some(event) = vm.event_handles.get_mut(&handle) {
        event.signaled = true;
        vm.set_last_error(0);
        1
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        0
    }
}

fn find_close_change_notification(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    vm.event_handles.remove(&handle);
    vm.set_last_error(0);
    1
}

const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_NO_MORE_FILES: u32 = 18;
const MAX_PATH_LEN: usize = 260;

fn find_first_file_common(vm: &mut Vm, guest_path: &str, out_ptr: u32, wide: bool) -> u32 {
    let host_path = vm.map_path(guest_path);
    let (dir, pattern) = split_search_path(&host_path);
    let mut entries = collect_entries(vm, &dir, &pattern);
    if entries.is_empty() {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    let handle = vm.find_next_handle;
    vm.find_next_handle = vm.find_next_handle.wrapping_add(1);
    vm.find_handles
        .insert(handle, FindHandle { entries, cursor: 0 });
    let entry = vm
        .find_handles
        .get(&handle)
        .and_then(|state| state.entries.first().cloned());
    let Some(entry) = entry else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return INVALID_HANDLE_VALUE;
    };
    write_find_data(vm, out_ptr, &entry, wide);
    vm.set_last_error(0);
    handle
}

fn find_next_file_common(vm: &mut Vm, handle: u32, out_ptr: u32, wide: bool) -> u32 {
    if handle == 0 || out_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return 0;
    }
    let Some(state) = vm.find_handles.get_mut(&handle) else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        return 0;
    };
    state.cursor = state.cursor.saturating_add(1);
    let entry = state.entries.get(state.cursor).cloned();
    let Some(entry) = entry else {
        vm.set_last_error(ERROR_NO_MORE_FILES);
        return 0;
    };
    write_find_data(vm, out_ptr, &entry, wide);
    vm.set_last_error(0);
    1
}

fn split_search_path(path: &str) -> (PathBuf, String) {
    let normalized = path.replace('/', "\\");
    let path_obj = Path::new(&normalized);
    if normalized.ends_with('\\') || normalized.ends_with('/') {
        return (PathBuf::from(normalized), "*".to_string());
    }
    if path_obj.is_dir() {
        return (PathBuf::from(normalized), "*".to_string());
    }
    let pattern = path_obj
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "*".to_string());
    let dir = path_obj
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    (dir, pattern)
}

fn collect_entries(vm: &Vm, dir: &Path, pattern: &str) -> Vec<FindEntry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    let pattern = pattern.to_string();
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return entries;
    };
    for entry in read_dir.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if !matches_pattern(&name, &pattern) {
            continue;
        }
        let name_key = name.to_ascii_lowercase();
        if seen.contains(&name_key) {
            continue;
        }
        let is_dir = meta.is_dir();
        let attributes = if is_dir {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            FILE_ATTRIBUTE_NORMAL
        };
        let host_path = entry.path();
        let host_path_str = host_path.to_string_lossy().into_owned();
        let size = if is_dir {
            0
        } else if let Some(data) = vm.virtual_files.get(&host_path_str) {
            data.len() as u64
        } else {
            meta.len()
        };
        let write_time = vm
            .file_times
            .get(&host_path_str)
            .map(|times| times.write)
            .unwrap_or_else(|| {
                meta.modified()
                    .ok()
                    .map(filetime_from_system_time)
                    .unwrap_or(0)
            });
        entries.push(FindEntry {
            name,
            attributes,
            size,
            write_time,
        });
        seen.insert(name_key);
    }
    for (host_path, data) in vm.virtual_files.iter() {
        let path = Path::new(host_path);
        let parent = path.parent();
        if parent != Some(dir) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if !matches_pattern(name, &pattern) {
            continue;
        }
        let name_key = name.to_ascii_lowercase();
        if seen.contains(&name_key) {
            continue;
        }
        let is_dir = path.is_dir();
        let attributes = if is_dir {
            FILE_ATTRIBUTE_DIRECTORY
        } else {
            FILE_ATTRIBUTE_NORMAL
        };
        let size = if is_dir { 0 } else { data.len() as u64 };
        let write_time = vm
            .file_times
            .get(host_path)
            .map(|times| times.write)
            .unwrap_or(0);
        entries.push(FindEntry {
            name: name.to_string(),
            attributes,
            size,
            write_time,
        });
        seen.insert(name_key);
    }
    entries
}

fn filetime_from_system_time(time: SystemTime) -> u64 {
    const WINDOWS_TICK: u64 = 10_000_000;
    const SEC_TO_UNIX_EPOCH: u64 = 11_644_473_600;
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => {
            (duration.as_secs() + SEC_TO_UNIX_EPOCH) * WINDOWS_TICK
                + (duration.subsec_nanos() as u64 / 100)
        }
        Err(_) => 0,
    }
}

fn write_find_data(vm: &mut Vm, out_ptr: u32, entry: &FindEntry, wide: bool) {
    if wide {
        write_find_data_w(vm, out_ptr, entry);
    } else {
        write_find_data_a(vm, out_ptr, entry);
    }
}

fn write_find_data_a(vm: &mut Vm, out_ptr: u32, entry: &FindEntry) {
    let _ = vm.write_u32(out_ptr, entry.attributes);
    write_filetime(vm, out_ptr + 4, entry.write_time);
    write_filetime(vm, out_ptr + 12, entry.write_time);
    write_filetime(vm, out_ptr + 20, entry.write_time);
    let size_high = (entry.size >> 32) as u32;
    let size_low = (entry.size & 0xFFFF_FFFF) as u32;
    let _ = vm.write_u32(out_ptr + 28, size_high);
    let _ = vm.write_u32(out_ptr + 32, size_low);
    let _ = vm.write_u32(out_ptr + 36, 0);
    let _ = vm.write_u32(out_ptr + 40, 0);
    let mut name = entry.name.as_bytes().to_vec();
    if name.len() >= MAX_PATH_LEN {
        name.truncate(MAX_PATH_LEN - 1);
    }
    name.push(0);
    let _ = vm.write_bytes(out_ptr + 44, &name);
    let _ = vm.write_bytes(out_ptr + 44 + MAX_PATH_LEN as u32, &[0u8; 14]);
}

fn write_find_data_w(vm: &mut Vm, out_ptr: u32, entry: &FindEntry) {
    let _ = vm.write_u32(out_ptr, entry.attributes);
    write_filetime(vm, out_ptr + 4, entry.write_time);
    write_filetime(vm, out_ptr + 12, entry.write_time);
    write_filetime(vm, out_ptr + 20, entry.write_time);
    let size_high = (entry.size >> 32) as u32;
    let size_low = (entry.size & 0xFFFF_FFFF) as u32;
    let _ = vm.write_u32(out_ptr + 28, size_high);
    let _ = vm.write_u32(out_ptr + 32, size_low);
    let _ = vm.write_u32(out_ptr + 36, 0);
    let _ = vm.write_u32(out_ptr + 40, 0);
    let utf16: Vec<u16> = entry.name.encode_utf16().collect();
    let mut written = 0usize;
    for unit in utf16.iter().take(MAX_PATH_LEN - 1) {
        let _ = vm.write_u16(out_ptr + 44 + (written as u32) * 2, *unit);
        written += 1;
    }
    let _ = vm.write_u16(out_ptr + 44 + (written as u32) * 2, 0);
    let alt_offset = out_ptr + 44 + (MAX_PATH_LEN as u32) * 2;
    for i in 0..14u32 {
        let _ = vm.write_u16(alt_offset + i * 2, 0);
    }
}

fn write_filetime(vm: &mut Vm, ptr: u32, ticks: u64) {
    let low = ticks as u32;
    let high = (ticks >> 32) as u32;
    let _ = vm.write_u32(ptr, low);
    let _ = vm.write_u32(ptr + 4, high);
}

fn matches_pattern(name: &str, pattern: &str) -> bool {
    let name = name.to_ascii_lowercase().into_bytes();
    let pattern = pattern.to_ascii_lowercase().into_bytes();
    match_pattern_bytes(&name, &pattern)
}

fn match_pattern_bytes(name: &[u8], pattern: &[u8]) -> bool {
    if pattern.is_empty() {
        return name.is_empty();
    }
    match pattern[0] {
        b'*' => {
            if match_pattern_bytes(name, &pattern[1..]) {
                return true;
            }
            !name.is_empty() && match_pattern_bytes(&name[1..], pattern)
        }
        b'?' => !name.is_empty() && match_pattern_bytes(&name[1..], &pattern[1..]),
        ch => !name.is_empty() && name[0] == ch && match_pattern_bytes(&name[1..], &pattern[1..]),
    }
}
