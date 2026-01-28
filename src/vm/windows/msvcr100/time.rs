//! Time function stubs for MSVCR100.dll.

use crate::vm::Vm;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use libc::{gmtime_r, localtime_r, mktime, tm, time_t};

const DLL: &str = "MSVCR100.dll";

// Time functions
define_stub_fn!(DLL, time32_impl, 0);
define_stub_fn!(DLL, time64_impl, 0);
define_stub_fn!(DLL, clock_impl, 0);
define_stub_fn!(DLL, difftime32_impl, 0);
define_stub_fn!(DLL, difftime64_impl, 0);
define_stub_fn!(DLL, mktime32_impl, 0);
define_stub_fn!(DLL, mktime64_impl, 0);
define_stub_fn!(DLL, gmtime32_impl, 0);
define_stub_fn!(DLL, gmtime32_s_impl, 0);
define_stub_fn!(DLL, gmtime64_impl, 0);
define_stub_fn!(DLL, gmtime64_s_impl, 0);
define_stub_fn!(DLL, localtime32_impl, 0);
define_stub_fn!(DLL, localtime32_s_impl, 0);
define_stub_fn!(DLL, localtime64_impl, 0);
define_stub_fn!(DLL, localtime64_s_impl, 0);
define_stub_fn!(DLL, asctime_impl, 0);
define_stub_fn!(DLL, asctime_s_impl, 0);
define_stub_fn!(DLL, wasctime_impl, 0);
define_stub_fn!(DLL, wasctime_s_impl, 0);
define_stub_fn!(DLL, ctime32_impl, 0);
define_stub_fn!(DLL, ctime32_s_impl, 0);
define_stub_fn!(DLL, ctime64_impl, 0);
define_stub_fn!(DLL, ctime64_s_impl, 0);
define_stub_fn!(DLL, wctime32_impl, 0);
define_stub_fn!(DLL, wctime32_s_impl, 0);
define_stub_fn!(DLL, wctime64_impl, 0);
define_stub_fn!(DLL, wctime64_s_impl, 0);
define_stub_fn!(DLL, strdate_impl, 0);
define_stub_fn!(DLL, strdate_s_impl, 0);
define_stub_fn!(DLL, wstrdate_impl, 0);
define_stub_fn!(DLL, wstrdate_s_impl, 0);
define_stub_fn!(DLL, strtime_impl, 0);
define_stub_fn!(DLL, strtime_s_impl, 0);
define_stub_fn!(DLL, wstrtime_impl, 0);
define_stub_fn!(DLL, wstrtime_s_impl, 0);
define_stub_fn!(DLL, tzset_impl, 0);
define_stub_fn!(DLL, daylight, 0);
define_stub_fn!(DLL, dstbias, 0);
define_stub_fn!(DLL, timezone, 0);
define_stub_fn!(DLL, tzname, 0);
define_stub_fn!(DLL, utime32_impl, 0);
define_stub_fn!(DLL, utime64_impl, 0);
define_stub_fn!(DLL, wutime32_impl, 0);
define_stub_fn!(DLL, wutime64_impl, 0);
define_stub_fn!(DLL, futime32_impl, 0);
define_stub_fn!(DLL, futime64_impl, 0);
define_stub_fn!(DLL, ftime32_impl, 0);
define_stub_fn!(DLL, ftime32_s_impl, 0);
define_stub_fn!(DLL, ftime64_impl, 0);
define_stub_fn!(DLL, ftime64_s_impl, 0);
define_stub_fn!(DLL, get_daylight, 0);
define_stub_fn!(DLL, get_dstbias, 0);
define_stub_fn!(DLL, get_timezone, 0);
define_stub_fn!(DLL, get_tzname, 0);

pub fn register(vm: &mut Vm) {
    // Time functions
    vm.register_import(DLL, "_time32", time32_impl);
    vm.register_import(DLL, "_time64", time64_impl);
    vm.register_import(DLL, "clock", clock_impl);
    vm.register_import(DLL, "_difftime32", difftime32_impl);
    vm.register_import(DLL, "_difftime64", difftime64_impl);
    vm.register_import(DLL, "_mktime32", mktime32_impl);
    vm.register_import(DLL, "_mktime64", mktime64_impl);
    vm.register_import(DLL, "_gmtime32", gmtime32_impl);
    vm.register_import(DLL, "_gmtime32_s", gmtime32_s_impl);
    vm.register_import(DLL, "_gmtime64", gmtime64_impl);
    vm.register_import(DLL, "_gmtime64_s", gmtime64_s_impl);
    vm.register_import(DLL, "_localtime32", localtime32_impl);
    vm.register_import(DLL, "_localtime32_s", localtime32_s_impl);
    vm.register_import(DLL, "_localtime64", localtime64_impl);
    vm.register_import(DLL, "_localtime64_s", localtime64_s_impl);
    vm.register_import(DLL, "asctime", asctime_impl);
    vm.register_import(DLL, "asctime_s", asctime_s_impl);
    vm.register_import(DLL, "_wasctime", wasctime_impl);
    vm.register_import(DLL, "_wasctime_s", wasctime_s_impl);
    vm.register_import(DLL, "_ctime32", ctime32_impl);
    vm.register_import(DLL, "_ctime32_s", ctime32_s_impl);
    vm.register_import(DLL, "_ctime64", ctime64_impl);
    vm.register_import(DLL, "_ctime64_s", ctime64_s_impl);
    vm.register_import(DLL, "_wctime32", wctime32_impl);
    vm.register_import(DLL, "_wctime32_s", wctime32_s_impl);
    vm.register_import(DLL, "_wctime64", wctime64_impl);
    vm.register_import(DLL, "_wctime64_s", wctime64_s_impl);
    vm.register_import(DLL, "_strdate", strdate_impl);
    vm.register_import(DLL, "_strdate_s", strdate_s_impl);
    vm.register_import(DLL, "_wstrdate", wstrdate_impl);
    vm.register_import(DLL, "_wstrdate_s", wstrdate_s_impl);
    vm.register_import(DLL, "_strtime", strtime_impl);
    vm.register_import(DLL, "_strtime_s", strtime_s_impl);
    vm.register_import(DLL, "_wstrtime", wstrtime_impl);
    vm.register_import(DLL, "_wstrtime_s", wstrtime_s_impl);
    vm.register_import(DLL, "_tzset", tzset_impl);
    vm.register_import(DLL, "__daylight", daylight);
    vm.register_import(DLL, "__dstbias", dstbias);
    vm.register_import(DLL, "__timezone", timezone);
    vm.register_import(DLL, "__tzname", tzname);
    vm.register_import(DLL, "__p__daylight", daylight);
    vm.register_import(DLL, "__p__dstbias", dstbias);
    vm.register_import(DLL, "__p__timezone", timezone);
    vm.register_import(DLL, "__p__tzname", tzname);
    vm.register_import(DLL, "_utime32", utime32_impl);
    vm.register_import(DLL, "_utime64", utime64_impl);
    vm.register_import(DLL, "_wutime32", wutime32_impl);
    vm.register_import(DLL, "_wutime64", wutime64_impl);
    vm.register_import(DLL, "_futime32", futime32_impl);
    vm.register_import(DLL, "_futime64", futime64_impl);
    vm.register_import(DLL, "_ftime32", ftime32_impl);
    vm.register_import(DLL, "_ftime32_s", ftime32_s_impl);
    vm.register_import(DLL, "_ftime64", ftime64_impl);
    vm.register_import(DLL, "_ftime64_s", ftime64_s_impl);
    vm.register_import(DLL, "_ftime", ftime_impl);
    vm.register_import(DLL, "time", time_impl);
    vm.register_import(DLL, "gmtime", gmtime_impl);
    vm.register_import(DLL, "localtime", localtime_impl);
    vm.register_import(DLL, "mktime", mktime_impl);
    vm.register_import(DLL, "_get_daylight", get_daylight);
    vm.register_import(DLL, "_get_dstbias", get_dstbias);
    vm.register_import(DLL, "_get_timezone", get_timezone);
    vm.register_import(DLL, "_get_tzname", get_tzname);
}

fn time_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (time_ptr,) = vm_args!(vm, stack_ptr; u32);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32;
    if time_ptr != 0 {
        let _ = vm.write_u32(time_ptr, now);
    }
    now
}

fn gmtime_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (time_ptr,) = vm_args!(vm, stack_ptr; u32);
    let secs = if time_ptr == 0 {
        time_impl(vm, stack_ptr) as i64
    } else {
        vm.read_u32(time_ptr).unwrap_or(0) as i64
    };
    write_tm(vm, secs, false)
}

fn localtime_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (time_ptr,) = vm_args!(vm, stack_ptr; u32);
    let secs = if time_ptr == 0 {
        time_impl(vm, stack_ptr) as i64
    } else {
        vm.read_u32(time_ptr).unwrap_or(0) as i64
    };
    write_tm(vm, secs, true)
}

fn mktime_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (tm_ptr,) = vm_args!(vm, stack_ptr; u32);
    if tm_ptr == 0 {
        return 0;
    }
    #[cfg(unix)]
    {
        unsafe {
            let mut tm_val: tm = std::mem::zeroed();
            tm_val.tm_sec = vm.read_u32(tm_ptr).unwrap_or(0) as i32;
            tm_val.tm_min = vm.read_u32(tm_ptr + 4).unwrap_or(0) as i32;
            tm_val.tm_hour = vm.read_u32(tm_ptr + 8).unwrap_or(0) as i32;
            tm_val.tm_mday = vm.read_u32(tm_ptr + 12).unwrap_or(1) as i32;
            tm_val.tm_mon = vm.read_u32(tm_ptr + 16).unwrap_or(0) as i32;
            tm_val.tm_year = vm.read_u32(tm_ptr + 20).unwrap_or(70) as i32;
            tm_val.tm_isdst = vm.read_u32(tm_ptr + 32).unwrap_or(0) as i32;
            let result = mktime(&mut tm_val);
            return result as u32;
        }
    }
    #[cfg(not(unix))]
    {
        0
    }
}

fn ftime_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (timeb_ptr,) = vm_args!(vm, stack_ptr; u32);
    if timeb_ptr == 0 {
        return 0;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs() as u32;
    let millis = now.subsec_millis() as u16;
    let _ = vm.write_u32(timeb_ptr, secs);
    let _ = vm.write_u16(timeb_ptr + 4, millis);
    let _ = vm.write_u16(timeb_ptr + 6, 0);
    let _ = vm.write_u16(timeb_ptr + 8, 0);
    0
}

fn write_tm(vm: &mut Vm, secs: i64, local: bool) -> u32 {
    let ptr = tm_static_ptr(vm);
    if ptr == 0 {
        return 0;
    }
    #[cfg(unix)]
    unsafe {
        let t: time_t = secs as time_t;
        let mut out: tm = std::mem::zeroed();
        let target = if local {
            localtime_r(&t, &mut out)
        } else {
            gmtime_r(&t, &mut out)
        };
        if target.is_null() {
            return 0;
        }
        let _ = vm.write_u32(ptr, out.tm_sec as u32);
        let _ = vm.write_u32(ptr + 4, out.tm_min as u32);
        let _ = vm.write_u32(ptr + 8, out.tm_hour as u32);
        let _ = vm.write_u32(ptr + 12, out.tm_mday as u32);
        let _ = vm.write_u32(ptr + 16, out.tm_mon as u32);
        let _ = vm.write_u32(ptr + 20, out.tm_year as u32);
        let _ = vm.write_u32(ptr + 24, out.tm_wday as u32);
        let _ = vm.write_u32(ptr + 28, out.tm_yday as u32);
        let _ = vm.write_u32(ptr + 32, out.tm_isdst as u32);
        return ptr;
    }
    #[cfg(not(unix))]
    {
        let _ = vm.memset(ptr, 0, 36);
        ptr
    }
}

fn tm_static_ptr(vm: &mut Vm) -> u32 {
    static PTR: OnceLock<Mutex<u32>> = OnceLock::new();
    let mut guard = PTR.get_or_init(|| Mutex::new(0)).lock().expect("tm ptr");
    if *guard == 0 {
        *guard = vm.heap_alloc(36);
    }
    *guard
}
