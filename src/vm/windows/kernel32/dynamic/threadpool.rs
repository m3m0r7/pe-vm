use crate::vm::state::{ThreadpoolTimer, ThreadpoolWait};
use crate::vm::{Value, Vm};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_any_stdcall(
        "CreateThreadpoolTimer",
        crate::vm::stdcall_args(3),
        create_threadpool_timer,
    );
    vm.register_import_any_stdcall(
        "SetThreadpoolTimer",
        crate::vm::stdcall_args(4),
        set_threadpool_timer,
    );
    vm.register_import_any_stdcall(
        "WaitForThreadpoolTimerCallbacks",
        crate::vm::stdcall_args(2),
        wait_for_threadpool_timer_callbacks,
    );
    vm.register_import_any_stdcall(
        "CloseThreadpoolTimer",
        crate::vm::stdcall_args(1),
        close_threadpool_timer,
    );
    vm.register_import_any_stdcall(
        "CreateThreadpoolWait",
        crate::vm::stdcall_args(3),
        create_threadpool_wait,
    );
    vm.register_import_any_stdcall(
        "SetThreadpoolWait",
        crate::vm::stdcall_args(3),
        set_threadpool_wait,
    );
    vm.register_import_any_stdcall(
        "CloseThreadpoolWait",
        crate::vm::stdcall_args(1),
        close_threadpool_wait,
    );
    vm.register_import_any_stdcall(
        "FreeLibraryWhenCallbackReturns",
        crate::vm::stdcall_args(2),
        free_library_when_callback_returns,
    );
}

fn create_threadpool_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (callback, context, _env) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if callback == 0 {
        return 0;
    }
    let handle = vm.alloc_threadpool_handle();
    vm.insert_threadpool_timer(
        handle,
        ThreadpoolTimer {
            callback,
            context,
            active: false,
        },
    );
    handle
}

fn set_threadpool_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (timer_handle, due_time_ptr, _period, _window) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let (callback, context) = {
        let Some(timer) = vm.threadpool_timer_mut(timer_handle) else {
            return 0;
        };
        if due_time_ptr == 0 {
            timer.active = false;
            return 1;
        }
        timer.active = true;
        (timer.callback, timer.context)
    };
    invoke_timer_callback(vm, callback, context, timer_handle);
    1
}

fn wait_for_threadpool_timer_callbacks(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (timer_handle, cancel) = vm_args!(vm, stack_ptr; u32, u32);
    if cancel != 0 {
        if let Some(timer) = vm.threadpool_timer_mut(timer_handle) {
            timer.active = false;
        }
    }
    let _ = vm.run_pending_threads();
    1
}

fn close_threadpool_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (timer_handle,) = vm_args!(vm, stack_ptr; u32);
    vm.remove_threadpool_timer(timer_handle);
    1
}

fn create_threadpool_wait(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (callback, context, _env) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if callback == 0 {
        return 0;
    }
    let handle = vm.alloc_threadpool_handle();
    vm.insert_threadpool_wait(
        handle,
        ThreadpoolWait {
            callback,
            context,
            active: false,
        },
    );
    handle
}

fn set_threadpool_wait(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (wait_handle, _object, timeout_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let (callback, context) = {
        let Some(wait) = vm.threadpool_wait_mut(wait_handle) else {
            return 0;
        };
        if timeout_ptr == 0 {
            wait.active = false;
            return 1;
        }
        wait.active = true;
        (wait.callback, wait.context)
    };
    invoke_wait_callback(vm, callback, context, wait_handle, 0);
    1
}

fn close_threadpool_wait(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (wait_handle,) = vm_args!(vm, stack_ptr; u32);
    vm.remove_threadpool_wait(wait_handle);
    1
}

fn free_library_when_callback_returns(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn invoke_timer_callback(vm: &mut Vm, callback: u32, context: u32, timer_handle: u32) {
    let _ = vm.execute_at_with_stack(
        callback,
        &[Value::U32(0), Value::U32(context), Value::U32(timer_handle)],
    );
}

fn invoke_wait_callback(vm: &mut Vm, callback: u32, context: u32, wait_handle: u32, result: u32) {
    let _ = vm.execute_at_with_stack(
        callback,
        &[
            Value::U32(0),
            Value::U32(context),
            Value::U32(wait_handle),
            Value::U32(result),
        ],
    );
}
