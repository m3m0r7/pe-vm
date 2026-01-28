//! Kernel32 thread-related stubs.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::windows::kernel32::time::helpers::{filetime_now, write_filetime};
use crate::vm::Vm;

const CREATE_SUSPENDED: u32 = 0x00000004;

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
        "GetThreadContext",
        crate::vm::stdcall_args(2),
        get_thread_context,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetThreadContext",
        crate::vm::stdcall_args(2),
        set_thread_context,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SuspendThread",
        crate::vm::stdcall_args(1),
        suspend_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TerminateThread",
        crate::vm::stdcall_args(2),
        terminate_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ConvertThreadToFiber",
        crate::vm::stdcall_args(1),
        convert_thread_to_fiber,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ConvertFiberToThread",
        crate::vm::stdcall_args(0),
        convert_fiber_to_thread,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateFiber",
        crate::vm::stdcall_args(3),
        create_fiber,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeleteFiber",
        crate::vm::stdcall_args(1),
        delete_fiber,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SwitchToFiber",
        crate::vm::stdcall_args(1),
        switch_to_fiber,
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
    vm.regs.eax = exit_code;
    vm.regs.eip = 0;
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

    let suspended = (flags & CREATE_SUSPENDED) != 0;
    let handle = vm.queue_thread(start, param, stack_size, suspended);
    if thread_id_ptr != 0 {
        let _ = vm.write_u32(thread_id_ptr, handle);
    }
    handle
}

fn get_current_thread_id(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.thread_id()
}

fn get_current_thread(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0xFFFF_FFFE
}

fn get_exit_code_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let handle = match _handle {
        0 => 0,
        0xFFFF_FFFE => vm.thread_id(),
        _ => _handle,
    };
    let exit_code = vm
        .threads
        .get(&handle)
        .and_then(|ctx| ctx.exit_code)
        .unwrap_or(0x103);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, exit_code);
    }
    1
}

fn resume_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let result = vm.resume_thread_handle(handle);
    if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
        eprintln!(
            "[pe_vm] ResumeThread handle=0x{handle:08X} -> {result}"
        );
    }
    result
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

fn get_thread_context(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, context_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if context_ptr != 0 {
        let _ = vm.memset(context_ptr, 0, 128);
    }
    1
}

fn set_thread_context(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_handle, _context_ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn suspend_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    vm.suspend_thread_handle(handle)
}

fn terminate_thread(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (handle, exit_code) = vm_args!(_vm, _stack_ptr; u32, u32);
    let target = match handle {
        0 => _vm.thread_id(),
        0xFFFF_FFFE => _vm.thread_id(),
        _ => handle,
    };
    if target == _vm.thread_id() {
        _vm.regs.eax = exit_code;
        _vm.regs.eip = 0;
        return 1;
    }
    if let Some(ctx) = _vm.threads.get_mut(&target) {
        ctx.status = crate::vm::state::ThreadStatus::Exited;
        ctx.exit_code = Some(exit_code);
        if let Some(event) = _vm.event_handles.get_mut(&target) {
            event.signaled = true;
        }
    }
    1
}

fn convert_thread_to_fiber(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_param,) = vm_args!(vm, stack_ptr; u32);
    alloc_fiber_handle(vm)
}

fn convert_fiber_to_thread(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn create_fiber(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_stack_size, _start, _param) = vm_args!(vm, stack_ptr; u32, u32, u32);
    alloc_fiber_handle(vm)
}

fn delete_fiber(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let mut store = fiber_store().lock().expect("fiber store");
    store.remove(&handle);
    0
}

fn switch_to_fiber(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle,) = vm_args!(vm, stack_ptr; u32);
    0
}

fn switch_to_thread(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let tid = vm.thread_id();
    vm.set_thread_waiting(tid, true);
    let _ = vm.run_pending_threads();
    vm.set_thread_waiting(tid, false);
    1
}

fn free_library_and_exit_thread(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_module, exit_code) = vm_args!(vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!("[pe_vm] FreeLibraryAndExitThread code={exit_code}");
    }
    vm.regs.eax = exit_code;
    vm.regs.eip = 0;
    exit_code
}

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

fn fiber_store() -> &'static Mutex<HashSet<u32>> {
    static STORE: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashSet::new()))
}

fn alloc_fiber_handle(_vm: &mut Vm) -> u32 {
    static NEXT: OnceLock<Mutex<u32>> = OnceLock::new();
    let mut guard = NEXT.get_or_init(|| Mutex::new(0x5100_0000)).lock().expect("fiber id");
    let handle = *guard;
    *guard = guard.wrapping_add(1);
    fiber_store().lock().expect("fiber store").insert(handle);
    handle
}
