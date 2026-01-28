//! User32 windowing and input stubs.

mod constants;
mod dialog;
mod helpers;
mod input;
mod message;
mod monitor;
mod paint;
mod rect;
mod window_ops;

use crate::vm::Vm;

pub(crate) fn dispatch_dialog_message(
    vm: &mut Vm,
    hwnd: u32,
    msg: u32,
    wparam: u32,
    lparam: u32,
) -> Option<u32> {
    dialog::dispatch_dialog_message(vm, hwnd, msg, wparam, lparam)
}

pub(crate) fn dispatch_control_message(
    vm: &mut Vm,
    hwnd: u32,
    msg: u32,
    wparam: u32,
    lparam: u32,
) -> Option<u32> {
    dialog::dispatch_control_message(vm, hwnd, msg, wparam, lparam)
}

pub(crate) fn window_proc_for_hwnd(hwnd: u32) -> Option<u32> {
    window_ops::window_proc_for_hwnd(hwnd)
}

pub(crate) fn window_thread_for_hwnd(hwnd: u32) -> Option<u32> {
    window_ops::window_thread_for_hwnd(hwnd)
}

pub(crate) fn window_for_thread(thread_id: u32) -> Option<u32> {
    window_ops::window_for_thread(thread_id)
}

pub fn register(vm: &mut Vm) {
    window_ops::register(vm);
    dialog::register(vm);
    message::register(vm);
    input::register(vm);
    monitor::register(vm);
    rect::register(vm);
    paint::register(vm);
}
