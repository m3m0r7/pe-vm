//! ADVAPI32 service/event/token stubs.

use crate::vm::windows::advapi32::DLL_NAME;
use crate::vm::{Value, Vm};

const SERVICE_WIN32_OWN_PROCESS: u32 = 0x00000010;
const SERVICE_RUNNING: u32 = 0x00000004;
const SERVICE_STOPPED: u32 = 0x00000001;
const SERVICE_ACCEPT_STOP: u32 = 0x00000001;

fn alloc_fake_handle(vm: &mut Vm) -> u32 {
    let handle = vm.event_next_handle;
    vm.event_next_handle = vm.event_next_handle.wrapping_add(1);
    handle
}

fn write_service_status(vm: &mut Vm, ptr: u32, state: u32) {
    if ptr == 0 {
        return;
    }
    let _ = vm.write_u32(ptr, SERVICE_WIN32_OWN_PROCESS);
    let _ = vm.write_u32(ptr.wrapping_add(4), state);
    let _ = vm.write_u32(ptr.wrapping_add(8), SERVICE_ACCEPT_STOP);
    let _ = vm.write_u32(ptr.wrapping_add(12), 0);
    let _ = vm.write_u32(ptr.wrapping_add(16), 0);
    let _ = vm.write_u32(ptr.wrapping_add(20), 0);
    let _ = vm.write_u32(ptr.wrapping_add(24), 0);
}

fn start_service_ctrl_dispatcher_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (table_ptr,) = vm_args!(vm, stack_ptr; u32);
    if table_ptr == 0 {
        vm.set_last_error(0);
        return 0;
    }
    let name_ptr = vm.read_u32(table_ptr).unwrap_or(0);
    let proc_ptr = vm.read_u32(table_ptr.wrapping_add(4)).unwrap_or(0);
    if std::env::var("PE_VM_TRACE").is_ok() {
        let name = if name_ptr == 0 {
            String::new()
        } else {
            read_str_arg!(vm, name_ptr)
        };
        eprintln!(
            "[pe_vm] StartServiceCtrlDispatcherA name={name:?} proc=0x{proc_ptr:08X}"
        );
    }
    if proc_ptr == 0 {
        vm.set_last_error(0);
        return 0;
    }
    let mut argc = 0u32;
    let mut argv_ptr = 0u32;
    if name_ptr != 0 {
        let mut argv_bytes = Vec::with_capacity(8);
        argv_bytes.extend_from_slice(&name_ptr.to_le_bytes());
        argv_bytes.extend_from_slice(&0u32.to_le_bytes());
        if let Ok(ptr) = vm.alloc_bytes(&argv_bytes, 4) {
            argc = 1;
            argv_ptr = ptr;
        }
    }
    let result = vm.execute_at_with_stack(proc_ptr, &[Value::U32(argc), Value::U32(argv_ptr)]);
    if let Err(err) = result {
        eprintln!("[pe_vm] StartServiceCtrlDispatcherA service main error: {err}");
        vm.set_last_error(0);
        return 0;
    }
    vm.run_pending_threads();
    vm.set_last_error(0);
    1
}

fn register_service_ctrl_handler_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_name_ptr, _handler) = vm_args!(vm, stack_ptr; u32, u32);
    let handle = alloc_fake_handle(vm);
    vm.set_last_error(0);
    handle
}

fn set_service_status(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _status_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    vm.set_last_error(0);
    1
}

fn open_sc_manager_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_machine, _database, _access) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let handle = alloc_fake_handle(vm);
    vm.set_last_error(0);
    handle
}

fn create_service_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let _ = stack_ptr;
    let handle = alloc_fake_handle(vm);
    vm.set_last_error(0);
    handle
}

fn open_service_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_scm, _name, _access) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let handle = alloc_fake_handle(vm);
    vm.set_last_error(0);
    handle
}

fn close_service_handle(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle,) = vm_args!(vm, stack_ptr; u32);
    vm.set_last_error(0);
    1
}

fn control_service(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, control, status_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let state = if control == 1 {
        SERVICE_STOPPED
    } else {
        SERVICE_RUNNING
    };
    write_service_status(vm, status_ptr, state);
    vm.set_last_error(0);
    1
}

fn delete_service(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle,) = vm_args!(vm, stack_ptr; u32);
    vm.set_last_error(0);
    1
}

fn change_service_config_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _service_type, _start, _error, _path, _group, _tag, _deps, _account, _pwd, _display) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);
    vm.set_last_error(0);
    1
}

fn query_service_status(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, status_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    write_service_status(vm, status_ptr, SERVICE_RUNNING);
    vm.set_last_error(0);
    1
}

fn start_service_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _argc, _argv) = vm_args!(vm, stack_ptr; u32, u32, u32);
    vm.set_last_error(0);
    1
}

fn register_event_source_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_server, _source) = vm_args!(vm, stack_ptr; u32, u32);
    let handle = alloc_fake_handle(vm);
    vm.set_last_error(0);
    handle
}

fn register_event_source_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_server, _source) = vm_args!(vm, stack_ptr; u32, u32);
    let handle = alloc_fake_handle(vm);
    vm.set_last_error(0);
    handle
}

fn report_event_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _type, _category, _event_id, _user_sid, _num_strings, _data_size, _strings, _data) =
        vm_args!(vm, stack_ptr; u32, u16, u16, u32, u32, u16, u32, u32, u32);
    vm.set_last_error(0);
    1
}

fn report_event_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _type, _category, _event_id, _user_sid, _num_strings, _data_size, _strings, _data) =
        vm_args!(vm, stack_ptr; u32, u16, u16, u32, u32, u16, u32, u32, u32);
    vm.set_last_error(0);
    1
}

fn deregister_event_source(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle,) = vm_args!(vm, stack_ptr; u32);
    vm.set_last_error(0);
    1
}

fn open_process_token(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_process, _access, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let handle = alloc_fake_handle(vm);
        let _ = vm.write_u32(out_ptr, handle);
    }
    vm.set_last_error(0);
    1
}

fn lookup_privilege_value_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_system, _name, luid_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if luid_ptr != 0 {
        let _ = vm.write_u32(luid_ptr, 0);
        let _ = vm.write_u32(luid_ptr.wrapping_add(4), 0);
    }
    vm.set_last_error(0);
    1
}

fn adjust_token_privileges(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_token, _disable_all, _new_state, _buffer_len, _prev_state, _return_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    vm.set_last_error(0);
    1
}

fn duplicate_token_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_token, _access, _attrs, _impersonation, _token_type, out_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    if out_ptr != 0 {
        let handle = alloc_fake_handle(vm);
        let _ = vm.write_u32(out_ptr, handle);
    }
    vm.set_last_error(0);
    1
}

fn set_token_information(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_token, _class, _info, _len) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    vm.set_last_error(0);
    1
}

fn create_process_as_user_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_token, _app, _cmd, _proc_attr, _thread_attr, _inherit, _flags, _env, _dir, _startup, proc_info) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32);
    if proc_info != 0 {
        let process_handle = alloc_fake_handle(vm);
        let thread_handle = alloc_fake_handle(vm);
        let _ = vm.write_u32(proc_info, process_handle);
        let _ = vm.write_u32(proc_info.wrapping_add(4), thread_handle);
        let _ = vm.write_u32(proc_info.wrapping_add(8), process_handle);
        let _ = vm.write_u32(proc_info.wrapping_add(12), thread_handle);
    }
    vm.set_last_error(0);
    1
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "StartServiceCtrlDispatcherA",
        crate::vm::stdcall_args(1),
        start_service_ctrl_dispatcher_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterServiceCtrlHandlerA",
        crate::vm::stdcall_args(2),
        register_service_ctrl_handler_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetServiceStatus",
        crate::vm::stdcall_args(2),
        set_service_status,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenSCManagerA",
        crate::vm::stdcall_args(3),
        open_sc_manager_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateServiceA",
        crate::vm::stdcall_args(13),
        create_service_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenServiceA",
        crate::vm::stdcall_args(3),
        open_service_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CloseServiceHandle",
        crate::vm::stdcall_args(1),
        close_service_handle,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ControlService",
        crate::vm::stdcall_args(3),
        control_service,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeleteService",
        crate::vm::stdcall_args(1),
        delete_service,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ChangeServiceConfigA",
        crate::vm::stdcall_args(11),
        change_service_config_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "QueryServiceStatus",
        crate::vm::stdcall_args(2),
        query_service_status,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "StartServiceA",
        crate::vm::stdcall_args(3),
        start_service_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterEventSourceA",
        crate::vm::stdcall_args(2),
        register_event_source_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterEventSourceW",
        crate::vm::stdcall_args(2),
        register_event_source_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReportEventA",
        crate::vm::stdcall_args(9),
        report_event_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReportEventW",
        crate::vm::stdcall_args(9),
        report_event_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeregisterEventSource",
        crate::vm::stdcall_args(1),
        deregister_event_source,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenProcessToken",
        crate::vm::stdcall_args(3),
        open_process_token,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "LookupPrivilegeValueA",
        crate::vm::stdcall_args(3),
        lookup_privilege_value_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AdjustTokenPrivileges",
        crate::vm::stdcall_args(6),
        adjust_token_privileges,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DuplicateTokenEx",
        crate::vm::stdcall_args(6),
        duplicate_token_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetTokenInformation",
        crate::vm::stdcall_args(4),
        set_token_information,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateProcessAsUserA",
        crate::vm::stdcall_args(11),
        create_process_as_user_a,
    );
}
