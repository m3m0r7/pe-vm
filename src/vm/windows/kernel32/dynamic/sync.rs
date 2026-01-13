use crate::vm::state::EventHandle;
use crate::vm::Vm;
use crate::vm_args;

const CREATE_EVENT_MANUAL_RESET: u32 = 0x0000_0001;
const CREATE_EVENT_INITIAL_SET: u32 = 0x0000_0002;
const ERROR_ALREADY_EXISTS: u32 = 183;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_any_stdcall(
        "InitializeCriticalSectionEx",
        crate::vm::stdcall_args(3),
        initialize_critical_section_ex,
    );
    vm.register_import_any_stdcall(
        "CreateEventExW",
        crate::vm::stdcall_args(4),
        create_event_ex_w,
    );
    vm.register_import_any_stdcall(
        "CreateSemaphoreExW",
        crate::vm::stdcall_args(6),
        create_semaphore_ex_w,
    );
    vm.register_import_any_stdcall(
        "SetThreadStackGuarantee",
        crate::vm::stdcall_args(1),
        set_thread_stack_guarantee,
    );
}

fn initialize_critical_section_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        let _ = vm.write_u32(cs_ptr + 4, (-1i32) as u32);
        let _ = vm.write_u32(cs_ptr + 8, 0);
    }
    1
}

fn alloc_event_handle(vm: &mut Vm) -> u32 {
    let handle = vm.event_next_handle;
    vm.event_next_handle = vm.event_next_handle.wrapping_add(1);
    handle
}

fn find_event_by_name(vm: &Vm, name: &str) -> Option<u32> {
    vm.event_handles
        .iter()
        .find(|(_, event)| event.name.as_deref() == Some(name))
        .map(|(handle, _)| *handle)
}

fn create_event_common(
    vm: &mut Vm,
    manual_reset: bool,
    initial_state: bool,
    name: Option<String>,
) -> u32 {
    if let Some(name) = name.as_ref() {
        if let Some(existing) = find_event_by_name(vm, name) {
            vm.set_last_error(ERROR_ALREADY_EXISTS);
            return existing;
        }
    }
    let handle = alloc_event_handle(vm);
    vm.event_handles.insert(
        handle,
        EventHandle {
            manual_reset,
            signaled: initial_state,
            name,
        },
    );
    vm.set_last_error(0);
    handle
}

fn create_event_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, name_ptr, flags, _access) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let manual_reset = (flags & CREATE_EVENT_MANUAL_RESET) != 0;
    let initial_state = (flags & CREATE_EVENT_INITIAL_SET) != 0;
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_wstr_arg!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_event_common(vm, manual_reset, initial_state, name)
}

fn create_semaphore_ex_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn set_thread_stack_guarantee(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}
