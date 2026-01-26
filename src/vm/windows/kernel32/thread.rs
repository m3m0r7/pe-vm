//! Kernel32 thread-related stubs.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::windows::kernel32::time::helpers::{filetime_now, write_filetime};
use crate::vm::Vm;

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateThread",
        crate::vm::stdcall_args(6),
        create_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrentThread",
        crate::vm::stdcall_args(0),
        get_current_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrentThreadId",
        crate::vm::stdcall_args(0),
        get_current_thread_id,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetExitCodeThread",
        crate::vm::stdcall_args(2),
        get_exit_code_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ResumeThread",
        crate::vm::stdcall_args(1),
        resume_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetThreadPriority",
        crate::vm::stdcall_args(2),
        set_thread_priority,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetThreadPriority",
        crate::vm::stdcall_args(1),
        get_thread_priority,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetThreadAffinityMask",
        crate::vm::stdcall_args(2),
        set_thread_affinity_mask,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetThreadTimes",
        crate::vm::stdcall_args(5),
        get_thread_times,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SwitchToThread",
        crate::vm::stdcall_args(0),
        switch_to_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FreeLibraryAndExitThread",
        crate::vm::stdcall_args(2),
        free_library_and_exit_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ExitThread",
        crate::vm::stdcall_args(1),
        exit_thread,
    );
}

fn exit_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (exit_code,) = vm_args!(vm, stack_ptr; u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] ExitThread code={exit_code} at eip=0x{:08X}",
            vm.eip()
        );
    }
    let _ = vm.write_u32(stack_ptr, 0);
    exit_code
}

pub(crate) fn create_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (attrs, stack_size, start, param, flags, thread_id_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);

    if start == 0 {
        if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
            eprintln!(
                "[pe_vm] CreateThread ignored (start=0) attrs=0x{attrs:08X} stack_size=0x{stack_size:08X} \
flags=0x{flags:08X} thread_id_ptr=0x{thread_id_ptr:08X} at eip=0x{:08X}",
                vm.eip()
            );
        }
        return 0;
    }

    if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
        eprintln!(
            "[pe_vm] CreateThread start=0x{start:08X} param=0x{param:08X} attrs=0x{attrs:08X} \
stack_size=0x{stack_size:08X} flags=0x{flags:08X} thread_id_ptr=0x{thread_id_ptr:08X} \
at eip=0x{:08X}",
            vm.eip()
        );
    }

    let handle = vm.queue_thread(start, param);
    if thread_id_ptr != 0 {
        let _ = vm.write_u32(thread_id_ptr, handle);
    }
    handle
}

fn get_current_thread_id(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_current_thread(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0xFFFF_FFFE
}

fn get_exit_code_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0x103);
    }
    1
}

fn resume_thread(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_thread_priority(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_thread_priority(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn set_thread_affinity_mask(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_thread_times(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, creation, exit, kernel, user) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let now = filetime_now();
    if creation != 0 {
        write_filetime(vm, creation, now);
    }
    if exit != 0 {
        write_filetime(vm, exit, now);
    }
    if kernel != 0 {
        write_filetime(vm, kernel, 0);
    }
    if user != 0 {
        write_filetime(vm, user, 0);
    }
    1
}

fn switch_to_thread(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn free_library_and_exit_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_module, exit_code) = vm_args!(vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!("[pe_vm] FreeLibraryAndExitThread code={exit_code}");
    }
    exit_code
}
