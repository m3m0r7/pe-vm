use crate::vm::Vm;

use super::helpers::{
    filetime_now, local_utc_offset_seconds_from_filetime, read_system_time, write_system_time,
};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetTimeZoneInformation",
        crate::vm::stdcall_args(1),
        get_time_zone_information,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "SystemTimeToTzSpecificLocalTime",
        crate::vm::stdcall_args(3),
        system_time_to_tz_specific_local_time,
    );
}

fn get_time_zone_information(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (info_ptr,) = vm_args!(vm, stack_ptr; u32);
    if info_ptr == 0 {
        return 0;
    }
    let offset_secs = local_utc_offset_seconds_from_filetime(filetime_now());
    let bias_minutes = -(offset_secs / 60);
    let mut buffer = [0u8; 172];
    buffer[..4].copy_from_slice(&(bias_minutes as i32).to_le_bytes());
    let _ = vm.write_bytes(info_ptr, &buffer);
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] GetTimeZoneInformation ptr=0x{info_ptr:08X} bias_minutes={bias_minutes} offset_secs={offset_secs}"
        );
    }
    0
}

fn system_time_to_tz_specific_local_time(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_tz_ptr, utc_ptr, local_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if utc_ptr == 0 || local_ptr == 0 {
        return 0;
    }
    let parts = read_system_time(vm, utc_ptr);
    write_system_time(vm, local_ptr, &parts);
    1
}
