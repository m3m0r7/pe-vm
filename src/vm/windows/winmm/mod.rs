//! WINMM stubs for multimedia timers.

pub const DLL_NAME: &str = "WINMM.dll";

use crate::vm::Vm;

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "timeBeginPeriod",
        crate::vm::stdcall_args(1),
        time_begin_period,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "timeEndPeriod",
        crate::vm::stdcall_args(1),
        time_end_period,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "timeSetEvent",
        crate::vm::stdcall_args(5),
        time_set_event,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "timeKillEvent",
        crate::vm::stdcall_args(1),
        time_kill_event,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "timeGetTime",
        crate::vm::stdcall_args(0),
        time_get_time,
    );
}

fn time_begin_period(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_period,) = vm_args!(vm, stack_ptr; u32);
    0
}

fn time_end_period(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_period,) = vm_args!(vm, stack_ptr; u32);
    0
}

fn time_set_event(vm: &mut Vm, stack_ptr: u32) -> u32 {
    const TIME_PERIODIC: u32 = 0x0001;
    let (delay, _resolution, callback, user, flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_TIMER").is_ok() {
        eprintln!(
            "[pe_vm] winmm timeSetEvent delay={delay} callback=0x{callback:08X} user=0x{user:08X} flags=0x{flags:08X}"
        );
    }
    let period = if (flags & TIME_PERIODIC) != 0 { delay } else { 0 };
    vm.register_winmm_timer(delay, period, callback, user, flags)
}

fn time_kill_event(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (timer_id,) = vm_args!(vm, stack_ptr; u32);
    if vm.kill_winmm_timer(timer_id) {
        0
    } else {
        1
    }
}

fn time_get_time(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    crate::vm::windows::kernel32::tick_count_millis() as u32
}
