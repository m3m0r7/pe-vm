use std::sync::OnceLock;
use std::time::Instant;

use crate::vm::Vm;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "QueryPerformanceCounter",
        crate::vm::stdcall_args(1),
        query_performance_counter,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "QueryPerformanceFrequency",
        crate::vm::stdcall_args(1),
        query_performance_frequency,
    );
}

fn query_performance_counter(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (counter_ptr,) = vm_args!(vm, stack_ptr; u32);
    if counter_ptr == 0 {
        return 0;
    }

    let start = QPC_START.get_or_init(Instant::now);
    let ticks = start.elapsed().as_nanos() as u64;
    let low = ticks as u32;
    let high = (ticks >> 32) as u32;
    let _ = vm.write_u32(counter_ptr, low);
    let _ = vm.write_u32(counter_ptr.wrapping_add(4), high);

    1
}

fn query_performance_frequency(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (freq_ptr,) = vm_args!(vm, stack_ptr; u32);
    if freq_ptr == 0 {
        return 0;
    }
    let freq: u64 = 1_000_000_000;
    let _ = vm.write_u32(freq_ptr, freq as u32);
    let _ = vm.write_u32(freq_ptr.wrapping_add(4), (freq >> 32) as u32);
    1
}

static QPC_START: OnceLock<Instant> = OnceLock::new();
