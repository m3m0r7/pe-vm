//! MSVCP120.dll stub registration.

use crate::vm::Vm;

const DLL: &str = "MSVCP120.dll";

fn xbad_alloc_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn xout_of_range_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn xlength_error_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn syserror_map_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn winerror_map_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

pub fn register(vm: &mut Vm) {
    vm.register_import(DLL, "?_Xbad_alloc@std@@YAXXZ", xbad_alloc_impl);
    vm.register_import(DLL, "?_Xout_of_range@std@@YAXPBD@Z", xout_of_range_impl);
    vm.register_import(DLL, "?_Xlength_error@std@@YAXPBD@Z", xlength_error_impl);
    vm.register_import(DLL, "?_Syserror_map@std@@YAPBDH@Z", syserror_map_impl);
    vm.register_import(DLL, "?_Winerror_map@std@@YAPBDH@Z", winerror_map_impl);
}
