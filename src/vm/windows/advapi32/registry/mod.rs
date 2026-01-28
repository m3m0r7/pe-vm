//! ADVAPI32 registry stubs.

mod api;
pub(crate) mod constants;
pub(crate) mod helpers;

use crate::vm::Vm;

pub fn register(vm: &mut Vm) {
    api::register(vm);
}
