//! Kernel32 version-check helpers.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::Vm;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "VerSetConditionMask",
        crate::vm::stdcall_args(3),
        ver_set_condition_mask,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "VerifyVersionInfoW",
        crate::vm::stdcall_args(3),
        verify_version_info_w,
    );
}

fn ver_set_condition_mask(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (mask_low, _type_mask, _condition) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    mask_low
}

fn verify_version_info_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_info_ptr, _type_mask, _condition_mask) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    1
}
