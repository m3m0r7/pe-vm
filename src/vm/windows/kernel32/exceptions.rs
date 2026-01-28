//! Kernel32 exception-related stubs.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::{Value, Vm};


define_stub_fn!(DLL_NAME, rtl_unwind, 0);

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "SetUnhandledExceptionFilter",
        crate::vm::stdcall_args(1),
        set_unhandled_exception_filter,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "UnhandledExceptionFilter",
        crate::vm::stdcall_args(1),
        unhandled_exception_filter,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RaiseException",
        crate::vm::stdcall_args(4),
        raise_exception,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RtlUnwind",
        crate::vm::stdcall_args(4),
        rtl_unwind,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AddVectoredExceptionHandler",
        crate::vm::stdcall_args(2),
        add_vectored_exception_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "add_vectored_exception_handler",
        crate::vm::stdcall_args(2),
        add_vectored_exception_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RemoveVectoredExceptionHandler",
        crate::vm::stdcall_args(1),
        remove_vectored_exception_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "remove_vectored_exception_handler",
        crate::vm::stdcall_args(1),
        remove_vectored_exception_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AddVectoredContinueHandler",
        crate::vm::stdcall_args(2),
        add_vectored_continue_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "add_vectored_continue_handler",
        crate::vm::stdcall_args(2),
        add_vectored_continue_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RemoveVectoredContinueHandler",
        crate::vm::stdcall_args(1),
        remove_vectored_continue_handler,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "remove_vectored_continue_handler",
        crate::vm::stdcall_args(1),
        remove_vectored_continue_handler,
    );
}

fn set_unhandled_exception_filter(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (filter,) = vm_args!(vm, stack_ptr; u32);
    let previous = vm.unhandled_exception_filter();
    vm.set_unhandled_exception_filter(filter);
    previous
}

fn unhandled_exception_filter(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] UnhandledExceptionFilter at eip=0x{:08X}",
            _vm.eip()
        );
    }
    0
}

fn raise_exception(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (code, flags, arg_count, args_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] RaiseException code=0x{code:08X} flags=0x{flags:08X} count={arg_count} args=0x{args_ptr:08X}"
        );
    }
    let exception_address = vm.read_u32(stack_ptr).unwrap_or(0);
    const EXCEPTION_MAXIMUM_PARAMETERS: usize = 15;
    const EXCEPTION_RECORD_SIZE: usize = 4 * (5 + EXCEPTION_MAXIMUM_PARAMETERS);
    let record_ptr = vm.heap_alloc(EXCEPTION_RECORD_SIZE);
    if record_ptr == 0 {
        return 0;
    }
    let count = (arg_count as usize).min(EXCEPTION_MAXIMUM_PARAMETERS);
    let _ = vm.write_u32(record_ptr, code);
    let _ = vm.write_u32(record_ptr + 4, flags);
    let _ = vm.write_u32(record_ptr + 8, 0);
    let _ = vm.write_u32(record_ptr + 12, exception_address);
    let _ = vm.write_u32(record_ptr + 16, count as u32);
    for idx in 0..EXCEPTION_MAXIMUM_PARAMETERS {
        let value = if idx < count && args_ptr != 0 {
            vm.read_u32(args_ptr + (idx as u32) * 4).unwrap_or(0)
        } else {
            0
        };
        let _ = vm.write_u32(record_ptr + 20 + (idx as u32) * 4, value);
    }

    let pointers_ptr = vm.heap_alloc(8);
    if pointers_ptr != 0 {
        let _ = vm.write_u32(pointers_ptr, record_ptr);
        let _ = vm.write_u32(pointers_ptr + 4, 0);
        let filter = vm.unhandled_exception_filter();
        if filter != 0 {
            let _ = vm.execute_at_with_stack(filter, &[Value::U32(pointers_ptr)]);
        }
        let _ = vm.heap_free(pointers_ptr);
    }
    let _ = vm.heap_free(record_ptr);
    0
}

fn add_vectored_exception_handler(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_first, handler) = vm_args!(vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] AddVectoredExceptionHandler handler=0x{handler:08X}"
        );
    }
    if handler == 0 {
        0
    } else {
        handler
    }
}

fn remove_vectored_exception_handler(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] RemoveVectoredExceptionHandler handle=0x{handle:08X}"
        );
    }
    if handle == 0 {
        0
    } else {
        1
    }
}

fn add_vectored_continue_handler(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_first, handler) = vm_args!(vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] AddVectoredContinueHandler handler=0x{handler:08X}"
        );
    }
    if handler == 0 {
        0
    } else {
        handler
    }
}

fn remove_vectored_continue_handler(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] RemoveVectoredContinueHandler handle=0x{handle:08X}"
        );
    }
    if handle == 0 {
        0
    } else {
        1
    }
}
