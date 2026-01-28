use crate::vm::Vm;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "CloseHandle",
        crate::vm::stdcall_args(1),
        close_handle,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "DeviceIoControl",
        crate::vm::stdcall_args(8),
        device_io_control,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetHandleInformation",
        crate::vm::stdcall_args(2),
        get_handle_information,
    );
}

fn close_handle(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if handle != 0 {
        vm.file_close(handle);
        vm.event_handles.remove(&handle);
        vm.semaphore_handles.remove(&handle);
    }
    1
}

fn device_io_control(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _code, _in_ptr, _in_len, out_ptr, out_len, bytes_ptr, _overlapped) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32);
    if out_ptr != 0 && out_len != 0 {
        let _ = vm.memset(out_ptr, 0, out_len as usize);
    }
    if bytes_ptr != 0 {
        let _ = vm.write_u32(bytes_ptr, 0);
    }
    vm.set_last_error(0);
    1
}

fn get_handle_information(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, flags_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let valid = vm.file_handles.contains_key(&handle)
        || vm.event_handles.contains_key(&handle)
        || vm.semaphore_handles.contains_key(&handle)
        || vm.registry_handle_path(handle).is_some()
        || handle == 0xFFFF_FFFE;
    if flags_ptr != 0 {
        let _ = vm.write_u32(flags_ptr, 0);
    }
    if valid {
        vm.set_last_error(0);
        1
    } else {
        vm.set_last_error(6);
        0
    }
}
