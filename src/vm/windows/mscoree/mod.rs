//! mscoree stubs (CLR loader entry points).
#![allow(non_snake_case)]

use crate::vm::Vm;
use crate::vm::windows::clr;

pub const DLL_NAME: &str = "mscoree.dll";

fn _CorExeMain(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    match clr::execute_managed_entry(vm) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("[pe_vm] CLR execute failed: {err}");
            0
        }
    }
}
fn _CorExeMain2(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    _CorExeMain(vm, _stack_ptr)
}
define_stub_fn!(DLL_NAME, _CorImageUnloading, 0);
define_stub_fn!(DLL_NAME, _CorValidateImage, 0);

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "_CorDllMain",
        crate::vm::stdcall_args(3),
        cor_dll_main,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "_CorExeMain",
        crate::vm::stdcall_args(2),
        _CorExeMain,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "_CorExeMain2",
        crate::vm::stdcall_args(5),
        _CorExeMain2,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "_CorImageUnloading",
        crate::vm::stdcall_args(1),
        _CorImageUnloading,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "_CorValidateImage",
        crate::vm::stdcall_args(1),
        _CorValidateImage,
    );
}

fn cor_dll_main(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}
