//! USERENV stubs.

pub const DLL_NAME: &str = "USERENV.dll";

use crate::vm::Vm;

fn create_environment_block(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "CreateEnvironmentBlock");
    let (out_ptr, _token, _inherit) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr == 0 {
        return 0;
    }
    let block = match vm.alloc_bytes(&[0u8, 0u8], 1) {
        Ok(ptr) => ptr,
        Err(_) => return 0,
    };
    let _ = vm.write_u32(out_ptr, block);
    1
}

fn destroy_environment_block(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "DestroyEnvironmentBlock");
    let (env_ptr,) = vm_args!(vm, stack_ptr; u32);
    if env_ptr != 0 {
        let _ = vm.heap_free(env_ptr);
    }
    1
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateEnvironmentBlock",
        crate::vm::stdcall_args(3),
        create_environment_block,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DestroyEnvironmentBlock",
        crate::vm::stdcall_args(1),
        destroy_environment_block,
    );
}
