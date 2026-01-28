use crate::vm::Vm;

use super::helpers::{
    filetime_add_seconds, filetime_from_parts, filetime_now, local_utc_offset_seconds_from_filetime,
    parts_from_filetime, read_filetime, read_system_time, write_filetime, write_system_time,
};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetSystemTimeAsFileTime",
        crate::vm::stdcall_args(1),
        get_system_time_as_filetime,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetSystemTime",
        crate::vm::stdcall_args(1),
        get_system_time,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetLocalTime",
        crate::vm::stdcall_args(1),
        get_local_time,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SystemTimeToFileTime",
        crate::vm::stdcall_args(2),
        system_time_to_filetime,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FileTimeToSystemTime",
        crate::vm::stdcall_args(2),
        file_time_to_system_time,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "LocalFileTimeToFileTime",
        crate::vm::stdcall_args(2),
        local_file_time_to_file_time,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "FileTimeToLocalFileTime",
        crate::vm::stdcall_args(2),
        file_time_to_local_file_time,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SetLocalTime",
        crate::vm::stdcall_args(1),
        set_local_time,
    );
}

fn get_system_time_as_filetime(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (filetime_ptr,) = vm_args!(vm, stack_ptr; u32);
    if filetime_ptr == 0 {
        return 0;
    }

    let ticks = filetime_now();
    write_filetime(vm, filetime_ptr, ticks);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] GetSystemTimeAsFileTime ptr=0x{filetime_ptr:08X} ticks=0x{ticks:016X}"
        );
    }

    0
}

fn get_system_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
    if out_ptr == 0 {
        return 0;
    }
    let parts = super::helpers::now_parts();
    write_system_time(vm, out_ptr, &parts);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] GetSystemTime ptr=0x{out_ptr:08X} year={} month={} day={} hour={} min={} sec={} ms={}",
            parts.year, parts.month, parts.day, parts.hour, parts.minute, parts.second, parts.millis
        );
    }
    0
}

fn get_local_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
    if out_ptr == 0 {
        return 0;
    }
    let parts = super::helpers::now_parts();
    write_system_time(vm, out_ptr, &parts);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] GetLocalTime ptr=0x{out_ptr:08X} year={} month={} day={} hour={} min={} sec={} ms={}",
            parts.year, parts.month, parts.day, parts.hour, parts.minute, parts.second, parts.millis
        );
    }
    0
}

fn system_time_to_filetime(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (time_ptr, filetime_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if time_ptr == 0 || filetime_ptr == 0 {
        return 0;
    }
    let parts = read_system_time(vm, time_ptr);
    let ticks = filetime_from_parts(&parts);
    write_filetime(vm, filetime_ptr, ticks);
    1
}

fn file_time_to_system_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (filetime_ptr, time_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if filetime_ptr == 0 || time_ptr == 0 {
        return 0;
    }
    let ticks = read_filetime(vm, filetime_ptr);
    let parts = parts_from_filetime(ticks);
    write_system_time(vm, time_ptr, &parts);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] FileTimeToSystemTime file=0x{filetime_ptr:08X} time=0x{time_ptr:08X} ticks=0x{ticks:016X} year={} month={} day={} hour={} min={} sec={} ms={} wday={}",
            parts.year,
            parts.month,
            parts.day,
            parts.hour,
            parts.minute,
            parts.second,
            parts.millis,
            parts.weekday
        );
    }
    1
}

fn local_file_time_to_file_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (local_ptr, filetime_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if local_ptr == 0 || filetime_ptr == 0 {
        return 0;
    }
    let ticks = read_filetime(vm, local_ptr);
    let offset = local_utc_offset_seconds_from_filetime(ticks);
    let utc_ticks = filetime_add_seconds(ticks, -offset);
    write_filetime(vm, filetime_ptr, utc_ticks);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] LocalFileTimeToFileTime local=0x{local_ptr:08X} file=0x{filetime_ptr:08X} ticks=0x{ticks:016X} offset={offset} utc=0x{utc_ticks:016X}"
        );
    }
    1
}

fn file_time_to_local_file_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (filetime_ptr, local_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if filetime_ptr == 0 || local_ptr == 0 {
        return 0;
    }
    let ticks = read_filetime(vm, filetime_ptr);
    let offset = local_utc_offset_seconds_from_filetime(ticks);
    let local_ticks = filetime_add_seconds(ticks, offset);
    write_filetime(vm, local_ptr, local_ticks);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] FileTimeToLocalFileTime file=0x{filetime_ptr:08X} local=0x{local_ptr:08X} ticks=0x{ticks:016X} offset={offset} local_ticks=0x{local_ticks:016X}"
        );
    }
    1
}

fn set_local_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (time_ptr,) = vm_args!(vm, stack_ptr; u32);
    if time_ptr == 0 {
        return 0;
    }
    let _ = read_system_time(vm, time_ptr);
    1
}
