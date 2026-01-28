//! CRT initialization and utility stubs for MSVCR100.dll.

use crate::vm::Vm;

const DLL: &str = "MSVCR100.dll";

fn resetstkoflw_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    1
}

fn crt_get_show_window_mode_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    1
}

fn crt_debugger_hook_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn except_handler4_common_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn crt_set_unhandled_exception_filter_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn crt_initialize_critical_section_ex_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (cs_ptr, _spin, _flags) = vm_args!(vm, sp; u32, u32, u32);
    if cs_ptr != 0 {
        let _ = vm.write_u32(cs_ptr + 4, (-1i32) as u32);
        let _ = vm.write_u32(cs_ptr + 8, 0);
    }
    1
}

fn crt_unhandled_exception_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

fn crt_terminate_process_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}

// CRT initialization
fn dllonexit_impl(_vm: &mut Vm, _sp: u32) -> u32 {
    0
}
fn encode_pointer(vm: &mut Vm, sp: u32) -> u32 {
    let (value,) = vm_args!(vm, sp; u32);
    value
}

fn decode_pointer(vm: &mut Vm, sp: u32) -> u32 {
    let (value,) = vm_args!(vm, sp; u32);
    value
}
define_stub_fn!(DLL, encoded_null, 0);
define_stub_fn!(DLL, crt_atexit, 0);
define_stub_fn!(DLL, crt_at_quick_exit, 0);
define_stub_fn!(DLL, get_sbh_threshold, 0);
define_stub_fn!(DLL, set_sbh_threshold, 0);
fn seh_longjmp_unwind(vm: &mut Vm, sp: u32) -> u32 {
    let (buf_ptr, value) = vm_args!(vm, sp; u32, i32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!(
            "[pe_vm] seh_longjmp_unwind buf=0x{buf_ptr:08X} value={value}"
        );
    }
    if buf_ptr != 0 {
        let _ = vm.read_u32(buf_ptr);
    }
    0
}

fn seh_longjmp_unwind4(vm: &mut Vm, sp: u32) -> u32 {
    let (buf_ptr, value, target_frame, exception_record) =
        vm_args!(vm, sp; u32, i32, u32, u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!(
            "[pe_vm] seh_longjmp_unwind4 buf=0x{buf_ptr:08X} value={value} frame=0x{target_frame:08X} record=0x{exception_record:08X}"
        );
    }
    if buf_ptr != 0 {
        let _ = vm.read_u32(buf_ptr);
    }
    0
}

fn local_unwind2(vm: &mut Vm, sp: u32) -> u32 {
    let (frame, target) = vm_args!(vm, sp; u32, u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!(
            "[pe_vm] local_unwind2 frame=0x{frame:08X} target=0x{target:08X}"
        );
    }
    0
}

fn local_unwind4(vm: &mut Vm, sp: u32) -> u32 {
    let (frame, target, exception_record, context) = vm_args!(vm, sp; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!(
            "[pe_vm] local_unwind4 frame=0x{frame:08X} target=0x{target:08X} record=0x{exception_record:08X} ctx=0x{context:08X}"
        );
    }
    0
}

fn global_unwind2(vm: &mut Vm, sp: u32) -> u32 {
    let (frame,) = vm_args!(vm, sp; u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!("[pe_vm] global_unwind2 frame=0x{frame:08X}");
    }
    0
}

fn except_handler2(vm: &mut Vm, sp: u32) -> u32 {
    let (_record, _frame, _context, _dispatch) = vm_args!(vm, sp; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!("[pe_vm] except_handler2");
    }
    0
}

fn except_handler3(vm: &mut Vm, sp: u32) -> u32 {
    let (_record, _frame, _context, _dispatch) = vm_args!(vm, sp; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!("[pe_vm] except_handler3");
    }
    0
}

fn except_handler4(vm: &mut Vm, sp: u32) -> u32 {
    let (_record, _frame, _context, _dispatch) = vm_args!(vm, sp; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_SEH").is_ok() {
        eprintln!("[pe_vm] except_handler4");
    }
    0
}
define_stub_fn!(DLL, security_error_handler, 0);
define_stub_fn!(DLL, security_init_cookie, 0);
define_stub_fn!(DLL, crt_dbg_report_v, 0);
define_stub_fn!(DLL, crt_dbg_report_wv, 0);
define_stub_fn!(DLL, pxcptinfoptrs, 0);
define_stub_fn!(DLL, signal_impl, 0);
define_stub_fn!(DLL, raise_impl, 0);

pub fn register(vm: &mut Vm) {
    // CRT initialization
    vm.register_import(DLL, "__dllonexit", dllonexit_impl);
    vm.register_import(DLL, "_resetstkoflw", resetstkoflw_impl);
    vm.register_import(
        DLL,
        "__crtSetUnhandledExceptionFilter",
        crt_set_unhandled_exception_filter_impl,
    );
    vm.register_import(
        DLL,
        "__crtInitializeCriticalSectionEx",
        crt_initialize_critical_section_ex_impl,
    );
    vm.register_import(DLL, "__crtGetShowWindowMode", crt_get_show_window_mode_impl);
    vm.register_import(DLL, "__crtUnhandledException", crt_unhandled_exception_impl);
    vm.register_import(DLL, "__crtTerminateProcess", crt_terminate_process_impl);
    vm.register_import(DLL, "_crt_debugger_hook", crt_debugger_hook_impl);
    vm.register_import(DLL, "_encoded_null", encoded_null);
    vm.register_import(DLL, "_encode_pointer", encode_pointer);
    vm.register_import(DLL, "_decode_pointer", decode_pointer);
    vm.register_import(DLL, "_crt_atexit", crt_atexit);
    vm.register_import(DLL, "_crt_at_quick_exit", crt_at_quick_exit);
    vm.register_import(DLL, "_get_sbh_threshold", get_sbh_threshold);
    vm.register_import(DLL, "_set_sbh_threshold", set_sbh_threshold);
    vm.register_import(DLL, "_seh_longjmp_unwind", seh_longjmp_unwind);
    vm.register_import(DLL, "_seh_longjmp_unwind4", seh_longjmp_unwind4);
    vm.register_import(DLL, "_local_unwind2", local_unwind2);
    vm.register_import(DLL, "_local_unwind4", local_unwind4);
    vm.register_import(DLL, "_global_unwind2", global_unwind2);
    vm.register_import(DLL, "_except_handler2", except_handler2);
    vm.register_import(DLL, "_except_handler3", except_handler3);
    vm.register_import(DLL, "_except_handler4", except_handler4);
    vm.register_import(DLL, "_except_handler4_common", except_handler4_common_impl);
    vm.register_import(DLL, "__security_error_handler", security_error_handler);
    vm.register_import(DLL, "__security_init_cookie", security_init_cookie);
    vm.register_import(DLL, "_CrtDbgReportV", crt_dbg_report_v);
    vm.register_import(DLL, "_CrtDbgReportWV", crt_dbg_report_wv);
    vm.register_import(DLL, "__pxcptinfoptrs", pxcptinfoptrs);
    vm.register_import(DLL, "signal", signal_impl);
    vm.register_import(DLL, "raise", raise_impl);
}
