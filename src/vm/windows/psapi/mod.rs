//! PSAPI stubs.

pub const DLL_NAME: &str = "PSAPI.DLL";

use crate::vm::Vm;

fn enum_processes(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buffer_ptr, buffer_size, bytes_returned_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32);
    if buffer_ptr != 0 && buffer_size >= 4 {
        let _ = vm.write_u32(buffer_ptr, 1);
        if bytes_returned_ptr != 0 {
            let _ = vm.write_u32(bytes_returned_ptr, 4);
        }
        return 1;
    }
    if bytes_returned_ptr != 0 {
        let _ = vm.write_u32(bytes_returned_ptr, 0);
    }
    1
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "EnumProcesses",
        crate::vm::stdcall_args(3),
        enum_processes,
    );
}
