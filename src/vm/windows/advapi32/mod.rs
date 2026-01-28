//! ADVAPI32 stubs.

pub const DLL_NAME: &str = "ADVAPI32.dll";

pub(crate) mod registry;
mod security;
mod service;

use crate::vm::Vm;

pub fn register(vm: &mut Vm) {
    registry::register(vm);
    security::register(vm);
    service::register(vm);
}
