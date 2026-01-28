//! Kernel32 stub registration.

pub const DLL_NAME: &str = "KERNEL32.dll";

mod console;
mod dynamic;
mod env;
mod error;
mod exceptions;
mod file;
mod interlocked;
mod locale;
mod memory;
mod module;
mod pointer;
mod process;
mod slist;
pub mod strings;
mod sync;
mod thread;
pub(crate) mod time;
mod tls;
mod version;

use crate::vm::Vm;

pub(crate) use thread::create_thread;
pub(crate) use dynamic::advance_tick_count;
pub(crate) use dynamic::tick_count_millis;

pub fn register(vm: &mut Vm) {
    console::register(vm);
    dynamic::register(vm);
    error::register(vm);
    env::register(vm);
    file::register(vm);
    interlocked::register(vm);
    locale::register(vm);
    memory::register(vm);
    module::register(vm);
    pointer::register(vm);
    thread::register(vm);
    process::register(vm);
    slist::register(vm);
    strings::register(vm);
    sync::register(vm);
    time::register(vm);
    tls::register(vm);
    exceptions::register(vm);
    version::register(vm);
}
