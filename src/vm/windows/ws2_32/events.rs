//! Winsock event helpers.

use crate::vm::Vm;
use crate::vm::state::EventHandle;
use crate::vm::windows::kernel32::advance_tick_count;

use super::constants::{SOCKET_ERROR, WSAEINVAL, WSAENOTSOCK, WSANETWORKEVENTS_SIZE};
use super::store::{set_last_error, set_socket_event, take_socket_events};
use super::trace::trace_net;

const WSA_WAIT_EVENT_0: u32 = 0;
const WSA_WAIT_TIMEOUT: u32 = 0x0000_0102;
const WSA_WAIT_FAILED: u32 = 0xFFFF_FFFF;

fn trace_wsa(message: &str) {
    trace_net(message);
}

fn alloc_wsa_event(vm: &mut Vm) -> u32 {
    let handle = vm.event_next_handle;
    vm.event_next_handle = vm.event_next_handle.wrapping_add(1);
    vm.event_handles.insert(
        handle,
        EventHandle {
            manual_reset: true,
            signaled: false,
            name: None,
        },
    );
    handle
}

pub(super) fn wsa_create_event(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let handle = alloc_wsa_event(vm);
    set_last_error(0);
    if std::env::var("PE_VM_TRACE_NET").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        trace_wsa(&format!("WSA create event handle=0x{handle:08X}"));
    }
    handle
}

pub(super) fn wsa_close_event(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if handle == 0 {
        set_last_error(WSAEINVAL);
        return 0;
    }
    let removed = vm.event_handles.remove(&handle).is_some();
    if !removed {
        set_last_error(WSAEINVAL);
        return 0;
    }
    set_last_error(0);
    if std::env::var("PE_VM_TRACE_NET").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        trace_wsa(&format!("WSA close event handle=0x{handle:08X}"));
    }
    1
}

pub(super) fn wsa_event_select(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (socket, event_handle, events) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if !set_socket_event(socket, event_handle, events) {
        set_last_error(WSAENOTSOCK);
        return SOCKET_ERROR;
    }
    if std::env::var("PE_VM_TRACE_NET").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        trace_wsa(&format!(
            "WSA event select socket=0x{socket:08X} event=0x{event_handle:08X} mask=0x{events:08X}"
        ));
    }
    set_last_error(0);
    0
}

pub(super) fn wsa_enum_network_events(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (socket, _, events_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let Some((event_handle, pending)) = take_socket_events(socket) else {
        set_last_error(WSAENOTSOCK);
        return SOCKET_ERROR;
    };
    if events_ptr != 0 {
        let _ = vm.write_u32(events_ptr, pending);
        let _ = vm.memset(events_ptr.wrapping_add(4), 0, WSANETWORKEVENTS_SIZE - 4);
    }
    if let Some(event) = vm.event_handles.get_mut(&event_handle) {
        event.signaled = false;
    }
    if std::env::var("PE_VM_TRACE_NET").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        trace_wsa(&format!(
            "WSA enum network events socket=0x{socket:08X} event=0x{event_handle:08X} pending=0x{pending:08X}"
        ));
    }
    set_last_error(0);
    0
}

pub(super) fn wsa_wait_for_multiple_events(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (count, handles_ptr, wait_all, timeout, _alertable) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if count == 0 || handles_ptr == 0 {
        set_last_error(WSAEINVAL);
        return WSA_WAIT_FAILED;
    }
    let wait_all = wait_all != 0;
    let check_wait = |vm: &mut Vm| -> Option<u32> {
        let mut found_index = None;
        let mut all_signaled = true;
        for index in 0..count {
            let handle = vm
                .read_u32(handles_ptr.wrapping_add(index * 4))
                .unwrap_or(0);
            if let Some(event) = vm.event_handles.get(&handle) {
                if event.signaled {
                    if found_index.is_none() {
                        found_index = Some(index);
                    }
                } else {
                    all_signaled = false;
                }
            } else {
                all_signaled = false;
            }
        }
        if wait_all {
            if !all_signaled {
                return None;
            }
            for index in 0..count {
                let handle = vm
                    .read_u32(handles_ptr.wrapping_add(index * 4))
                    .unwrap_or(0);
                if let Some(event) = vm.event_handles.get_mut(&handle) {
                    if event.signaled && !event.manual_reset {
                        event.signaled = false;
                    }
                }
            }
            return Some(WSA_WAIT_EVENT_0);
        }
        if let Some(index) = found_index {
            let handle = vm
                .read_u32(handles_ptr.wrapping_add(index * 4))
                .unwrap_or(0);
            if let Some(event) = vm.event_handles.get_mut(&handle) {
                if !event.manual_reset {
                    event.signaled = false;
                }
            }
            return Some(WSA_WAIT_EVENT_0.wrapping_add(index));
        }
        None
    };

    if let Some(result) = check_wait(vm) {
        set_last_error(0);
        return result;
    }
    if timeout == 0 {
        set_last_error(0);
        return WSA_WAIT_TIMEOUT;
    }
    let _ = vm.run_pending_threads();
    if let Some(result) = check_wait(vm) {
        set_last_error(0);
        return result;
    }
    advance_tick_count(timeout as u64);
    set_last_error(0);
    WSA_WAIT_TIMEOUT
}

pub(super) fn wsafd_is_set(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, set_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if set_ptr == 0 {
        return 0;
    }
    let count = vm.read_u32(set_ptr).unwrap_or(0);
    let mut cursor = set_ptr + 4;
    for _ in 0..count {
        let value = vm.read_u32(cursor).unwrap_or(0);
        if value == handle {
            return 1;
        }
        cursor = cursor.wrapping_add(4);
    }
    0
}
