use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::vm::{Vm, REG_EDX};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_any_stdcall("GetTickCount", crate::vm::stdcall_args(0), get_tick_count);
    vm.register_import_any_stdcall(
        "GetTickCount64",
        crate::vm::stdcall_args(0),
        get_tick_count64,
    );
}

fn get_tick_count(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let start = TICK_START.get_or_init(Instant::now);
    let offset = TICK_OFFSET_MS.load(Ordering::Relaxed);
    start
        .elapsed()
        .as_millis()
        .saturating_add(offset as u128) as u32
}

fn get_tick_count64(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let start = TICK_START.get_or_init(Instant::now);
    let offset = TICK_OFFSET_MS.load(Ordering::Relaxed);
    let millis = start
        .elapsed()
        .as_millis()
        .saturating_add(offset as u128) as u64;
    let low = millis as u32;
    let high = (millis >> 32) as u32;
    vm.set_reg32(REG_EDX, high);
    low
}

static TICK_START: OnceLock<Instant> = OnceLock::new();
static TICK_OFFSET_MS: AtomicU64 = AtomicU64::new(0);

pub(crate) fn advance_tick_count(ms: u64) {
    if ms > 0 {
        TICK_OFFSET_MS.fetch_add(ms, Ordering::Relaxed);
    }
}
