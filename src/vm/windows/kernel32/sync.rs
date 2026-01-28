//! Kernel32 synchronization primitives.
//!
//! This module provides basic synchronization primitives for the VM.
//! Since the VM is single-threaded, most operations are no-ops but we
//! maintain proper state for critical sections.

use crate::vm::state::{EventHandle, SemaphoreHandle};
use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::{Value, Vm};
use crate::vm::windows::kernel32::dynamic::advance_tick_count;
use std::sync::OnceLock;
use std::time::Duration;

const CREATE_EVENT_MANUAL_RESET: u32 = 0x0000_0001;
const CREATE_EVENT_INITIAL_SET: u32 = 0x0000_0002;
const WAIT_OBJECT_0: u32 = 0x0000_0000;
const WAIT_TIMEOUT: u32 = 0x0000_0102;
const WAIT_FAILED: u32 = 0xFFFF_FFFF;
const ERROR_ALREADY_EXISTS: u32 = 183;
const ERROR_FILE_NOT_FOUND: u32 = 2;
const ERROR_TOO_MANY_POSTS: u32 = 298;
const ERROR_INVALID_PARAMETER: u32 = 87;

fn trace_sync_enabled() -> bool {
    static TRACE_SYNC: OnceLock<bool> = OnceLock::new();
    *TRACE_SYNC.get_or_init(|| std::env::var("PE_VM_TRACE_SYNC").is_ok())
}

fn trace_sync(vm: &Vm, message: &str) {
    if trace_sync_enabled() {
        eprintln!("[pe_vm] sync {message} eip=0x{:08X}", vm.eip());
    }
}

fn alloc_event_handle(vm: &mut Vm) -> u32 {
    let handle = vm.event_next_handle;
    vm.event_next_handle = vm.event_next_handle.wrapping_add(1);
    handle
}

fn alloc_wait_handle(vm: &mut Vm) -> u32 {
    let handle = alloc_event_handle(vm);
    vm.event_handles.insert(
        handle,
        EventHandle {
            manual_reset: true,
            signaled: true,
            name: None,
        },
    );
    handle
}

fn find_event_by_name(vm: &Vm, name: &str) -> Option<u32> {
    vm.event_handles
        .iter()
        .find(|(_, event)| event.name.as_deref() == Some(name))
        .map(|(handle, _)| *handle)
}

fn alloc_semaphore_handle(vm: &mut Vm) -> u32 {
    let handle = vm.semaphore_next_handle;
    vm.semaphore_next_handle = vm.semaphore_next_handle.wrapping_add(1);
    handle
}

fn find_semaphore_by_name(vm: &Vm, name: &str) -> Option<u32> {
    vm.semaphore_handles
        .iter()
        .find(|(_, sem)| sem.name.as_deref() == Some(name))
        .map(|(handle, _)| *handle)
}

fn create_semaphore_common(
    vm: &mut Vm,
    initial_count: i32,
    max_count: i32,
    name: Option<String>,
) -> u32 {
    if max_count <= 0 || initial_count < 0 || initial_count > max_count {
        vm.set_last_error(ERROR_INVALID_PARAMETER);
        return 0;
    }
    if let Some(name) = name.as_ref() {
        if let Some(existing) = find_semaphore_by_name(vm, name) {
            vm.set_last_error(ERROR_ALREADY_EXISTS);
            if trace_sync_enabled() {
                eprintln!(
                    "[pe_vm] sync CreateSemaphore existing handle=0x{existing:08X} initial={initial_count} max={max_count} name={name:?} eip=0x{:08X}",
                    vm.eip()
                );
            }
            return existing;
        }
    }
    let handle = alloc_semaphore_handle(vm);
    vm.semaphore_handles.insert(
        handle,
        SemaphoreHandle {
            count: initial_count,
            max: max_count,
            name,
        },
    );
    vm.set_last_error(0);
    if trace_sync_enabled() {
        let name = vm
            .semaphore_handles
            .get(&handle)
            .and_then(|sem| sem.name.as_deref())
            .unwrap_or("");
        eprintln!(
            "[pe_vm] sync CreateSemaphore handle=0x{handle:08X} initial={initial_count} max={max_count} name={name:?} eip=0x{:08X}",
            vm.eip()
        );
    }
    handle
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
            if trace_sync_enabled() {
                eprintln!(
                    "[pe_vm] sync CreateEvent existing handle=0x{existing:08X} manual_reset={manual_reset} initial_state={initial_state} name={name:?} eip=0x{:08X}",
                    vm.eip()
                );
            }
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
    if trace_sync_enabled() {
        let name = vm
            .event_handles
            .get(&handle)
            .and_then(|event| event.name.as_deref())
            .unwrap_or("");
        eprintln!(
            "[pe_vm] sync CreateEvent handle=0x{handle:08X} manual_reset={manual_reset} initial_state={initial_state} name={name:?} eip=0x{:08X}",
            vm.eip()
        );
    }
    handle
}

fn create_event_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, manual_reset, initial_state, name_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_str_arg!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_event_common(vm, manual_reset != 0, initial_state != 0, name)
}

fn create_event_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, manual_reset, initial_state, name_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_wide_or_utf16le_str!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_event_common(vm, manual_reset != 0, initial_state != 0, name)
}

fn create_event_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, name_ptr, flags, _access) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let manual_reset = (flags & CREATE_EVENT_MANUAL_RESET) != 0;
    let initial_state = (flags & CREATE_EVENT_INITIAL_SET) != 0;
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_str_arg!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_event_common(vm, manual_reset, initial_state, name)
}

fn create_semaphore_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, initial, max_count, name_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_str_arg!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_semaphore_common(vm, initial as i32, max_count as i32, name)
}

fn create_semaphore_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, initial, max_count, name_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_wide_or_utf16le_str!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_semaphore_common(vm, initial as i32, max_count as i32, name)
}

fn create_semaphore_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, initial, max_count, name_ptr, _flags, _access) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_str_arg!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_semaphore_common(vm, initial as i32, max_count as i32, name)
}

fn create_semaphore_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, initial, max_count, name_ptr, _flags, _access) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let name = if name_ptr == 0 {
        None
    } else {
        let text = read_wide_or_utf16le_str!(vm, name_ptr);
        if text.is_empty() {
            None
        } else {
            Some(text)
        }
    };
    create_semaphore_common(vm, initial as i32, max_count as i32, name)
}

fn create_waitable_timer_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_attrs, manual_reset, name_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let name = if name_ptr != 0 {
        Some(read_str_arg!(vm, name_ptr))
    } else {
        None
    };
    create_event_common(vm, manual_reset != 0, false, name)
}

fn set_waitable_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, _due_time, _period, _routine, _arg, _resume) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    if let Some(event) = vm.event_handles.get_mut(&handle) {
        event.signaled = true;
    }
    vm.set_last_error(0);
    1
}

fn open_event_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_access, _inherit, name_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if name_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        trace_sync(vm, "OpenEvent name_ptr=0 -> not_found");
        return 0;
    }
    let name = read_str_arg!(vm, name_ptr);
    if let Some(handle) = find_event_by_name(vm, &name) {
        vm.set_last_error(0);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenEvent name={name:?} handle=0x{handle:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        handle
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenEvent name={name:?} not_found eip=0x{:08X}",
                vm.eip()
            );
        }
        0
    }
}

fn open_event_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_access, _inherit, name_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if name_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        trace_sync(vm, "OpenEventW name_ptr=0 -> not_found");
        return 0;
    }
    let name = read_wide_or_utf16le_str!(vm, name_ptr);
    if let Some(handle) = find_event_by_name(vm, &name) {
        vm.set_last_error(0);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenEventW name={name:?} handle=0x{handle:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        handle
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenEventW name={name:?} not_found eip=0x{:08X}",
                vm.eip()
            );
        }
        0
    }
}

fn open_semaphore_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_access, _inherit, name_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if name_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        trace_sync(vm, "OpenSemaphoreA name_ptr=0 -> not_found");
        return 0;
    }
    let name = read_str_arg!(vm, name_ptr);
    if let Some(handle) = find_semaphore_by_name(vm, &name) {
        vm.set_last_error(0);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenSemaphoreA name={name:?} handle=0x{handle:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        handle
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenSemaphoreA name={name:?} not_found eip=0x{:08X}",
                vm.eip()
            );
        }
        0
    }
}

fn open_semaphore_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_access, _inherit, name_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if name_ptr == 0 {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        trace_sync(vm, "OpenSemaphoreW name_ptr=0 -> not_found");
        return 0;
    }
    let name = read_wide_or_utf16le_str!(vm, name_ptr);
    if let Some(handle) = find_semaphore_by_name(vm, &name) {
        vm.set_last_error(0);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenSemaphoreW name={name:?} handle=0x{handle:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        handle
    } else {
        vm.set_last_error(ERROR_FILE_NOT_FOUND);
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync OpenSemaphoreW name={name:?} not_found eip=0x{:08X}",
                vm.eip()
            );
        }
        0
    }
}

fn release_semaphore(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, release_count, previous_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let release_count = release_count as i32;
    if release_count <= 0 {
        vm.set_last_error(ERROR_INVALID_PARAMETER);
        return 0;
    }
    let (prev, new_count, max) = match vm.semaphore_handles.get(&handle) {
        Some(semaphore) => (
            semaphore.count,
            semaphore.count.saturating_add(release_count),
            semaphore.max,
        ),
        None => {
            vm.set_last_error(6);
            return 0;
        }
    };
    if new_count > max {
        vm.set_last_error(ERROR_TOO_MANY_POSTS);
        return 0;
    }
    if let Some(semaphore) = vm.semaphore_handles.get_mut(&handle) {
        semaphore.count = new_count;
    }
    if previous_ptr != 0 {
        let _ = vm.write_u32(previous_ptr, prev as u32);
    }
    vm.set_last_error(0);
    if trace_sync_enabled() {
        eprintln!(
            "[pe_vm] sync ReleaseSemaphore handle=0x{handle:08X} release={release_count} prev={prev} new={new_count} eip=0x{:08X}",
            vm.eip()
        );
    }
    1
}

fn set_event(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let eip = vm.eip();
    if let Some(event) = vm.event_handles.get_mut(&handle) {
        event.signaled = true;
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync SetEvent handle=0x{handle:08X} manual_reset={} name={:?} eip=0x{:08X}",
                event.manual_reset,
                event.name.as_deref().unwrap_or(""),
                eip
            );
        }
        1
    } else {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync SetEvent handle=0x{handle:08X} missing eip=0x{:08X}",
                eip
            );
        }
        0
    }
}

fn reset_event(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let eip = vm.eip();
    if let Some(event) = vm.event_handles.get_mut(&handle) {
        event.signaled = false;
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync ResetEvent handle=0x{handle:08X} manual_reset={} name={:?} eip=0x{:08X}",
                event.manual_reset,
                event.name.as_deref().unwrap_or(""),
                eip
            );
        }
        1
    } else {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync ResetEvent handle=0x{handle:08X} missing eip=0x{:08X}",
                eip
            );
        }
        0
    }
}

fn pulse_event(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let eip = vm.eip();
    if let Some(event) = vm.event_handles.get_mut(&handle) {
        event.signaled = true;
        if !event.manual_reset {
            event.signaled = false;
        }
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync PulseEvent handle=0x{handle:08X} manual_reset={} name={:?} eip=0x{:08X}",
                event.manual_reset,
                event.name.as_deref().unwrap_or(""),
                eip
            );
        }
        1
    } else {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync PulseEvent handle=0x{handle:08X} missing eip=0x{:08X}",
                eip
            );
        }
        0
    }
}

// Critical Section implementation
// CRITICAL_SECTION structure (simplified for single-threaded VM):
// Offset 0: DebugInfo (PRTL_CRITICAL_SECTION_DEBUG)
// Offset 4: LockCount (LONG)
// Offset 8: RecursionCount (LONG)
// Offset 12: OwningThread (HANDLE)
// Offset 16: LockSemaphore (HANDLE)
// Offset 20: SpinCount (ULONG_PTR)
const CS_LOCK_COUNT_OFFSET: u32 = 4;
const CS_RECURSION_COUNT_OFFSET: u32 = 8;
const CS_OWNING_THREAD_OFFSET: u32 = 12;

/// InitializeCriticalSection - Initialize a critical section object.
/// void InitializeCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
fn initialize_critical_section(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        // Initialize the critical section structure
        // Set LockCount to -1 (unlocked state) - use u32 cast for -1i32
        let _ = vm.write_u32(cs_ptr + CS_LOCK_COUNT_OFFSET, (-1i32) as u32);
        // Set RecursionCount to 0
        let _ = vm.write_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET, 0);
        let _ = vm.write_u32(cs_ptr + CS_OWNING_THREAD_OFFSET, 0);
    }
    0 // void return
}

/// InitializeCriticalSectionAndSpinCount - Initialize with spin count.
/// BOOL InitializeCriticalSectionAndSpinCount(LPCRITICAL_SECTION lpCriticalSection, DWORD dwSpinCount);
fn initialize_critical_section_and_spin_count(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    // dwSpinCount at stack_ptr + 8 (ignored in single-threaded VM)
    if cs_ptr != 0 {
        let _ = vm.write_u32(cs_ptr + CS_LOCK_COUNT_OFFSET, (-1i32) as u32);
        let _ = vm.write_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET, 0);
        let _ = vm.write_u32(cs_ptr + CS_OWNING_THREAD_OFFSET, 0);
    }
    1 // TRUE - success
}

/// InitializeCriticalSectionEx - Initialize with spin count and flags.
/// BOOL InitializeCriticalSectionEx(LPCRITICAL_SECTION lpCriticalSection, DWORD dwSpinCount, DWORD Flags);
fn initialize_critical_section_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        let _ = vm.write_u32(cs_ptr + CS_LOCK_COUNT_OFFSET, (-1i32) as u32);
        let _ = vm.write_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET, 0);
        let _ = vm.write_u32(cs_ptr + CS_OWNING_THREAD_OFFSET, 0);
    }
    1 // TRUE - success
}

/// EnterCriticalSection - Enter a critical section.
/// void EnterCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
fn enter_critical_section(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        let tid = vm.thread_id();
        loop {
            let owner = vm.read_u32(cs_ptr + CS_OWNING_THREAD_OFFSET).unwrap_or(0);
            if owner == 0 || owner == tid {
                let recursion = vm.read_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET).unwrap_or(0);
                let _ = vm.write_u32(
                    cs_ptr + CS_RECURSION_COUNT_OFFSET,
                    recursion.wrapping_add(1),
                );
                let lock_count = vm
                    .read_u32(cs_ptr + CS_LOCK_COUNT_OFFSET)
                    .unwrap_or((-1i32) as u32) as i32;
                let _ = vm.write_u32(
                    cs_ptr + CS_LOCK_COUNT_OFFSET,
                    lock_count.wrapping_add(1) as u32,
                );
                let _ = vm.write_u32(cs_ptr + CS_OWNING_THREAD_OFFSET, tid);
                break;
            }
            if vm.scheduler_active {
                let _ = vm.run_pending_threads_allow_nested();
            } else {
                let _ = vm.run_pending_threads();
            }
            vm.pump_timers();
            std::thread::yield_now();
        }
    }
    0 // void return
}

/// TryEnterCriticalSection - Try to enter a critical section without blocking.
/// BOOL TryEnterCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
fn try_enter_critical_section(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        let tid = vm.thread_id();
        let owner = vm.read_u32(cs_ptr + CS_OWNING_THREAD_OFFSET).unwrap_or(0);
        if owner != 0 && owner != tid {
            return 0;
        }
        let recursion = vm.read_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET).unwrap_or(0);
        let _ = vm.write_u32(
            cs_ptr + CS_RECURSION_COUNT_OFFSET,
            recursion.wrapping_add(1),
        );
        let lock_count = vm
            .read_u32(cs_ptr + CS_LOCK_COUNT_OFFSET)
            .unwrap_or((-1i32) as u32) as i32;
        let _ = vm.write_u32(
            cs_ptr + CS_LOCK_COUNT_OFFSET,
            lock_count.wrapping_add(1) as u32,
        );
        let _ = vm.write_u32(cs_ptr + CS_OWNING_THREAD_OFFSET, tid);
        return 1;
    }
    0
}

/// LeaveCriticalSection - Leave a critical section.
/// void LeaveCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
fn leave_critical_section(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        // Decrement recursion count
        let recursion = vm.read_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET).unwrap_or(1);
        if recursion > 0 {
            let _ = vm.write_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET, recursion - 1);
        }
        // Decrement lock count
        let lock_count = vm.read_u32(cs_ptr + CS_LOCK_COUNT_OFFSET).unwrap_or(0) as i32;
        let _ = vm.write_u32(
            cs_ptr + CS_LOCK_COUNT_OFFSET,
            lock_count.wrapping_sub(1) as u32,
        );
        if recursion <= 1 {
            let _ = vm.write_u32(cs_ptr + CS_OWNING_THREAD_OFFSET, 0);
            let _ = vm.write_u32(cs_ptr + CS_LOCK_COUNT_OFFSET, (-1i32) as u32);
        }
    }
    0 // void return
}

/// DeleteCriticalSection - Delete a critical section object.
/// void DeleteCriticalSection(LPCRITICAL_SECTION lpCriticalSection);
fn delete_critical_section(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let cs_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if cs_ptr != 0 {
        // Clear the structure
        let _ = vm.write_u32(cs_ptr + CS_LOCK_COUNT_OFFSET, (-1i32) as u32);
        let _ = vm.write_u32(cs_ptr + CS_RECURSION_COUNT_OFFSET, 0);
    }
    0 // void return
}

/// SetCriticalSectionSpinCount - Set spin count for a critical section.
/// DWORD SetCriticalSectionSpinCount(LPCRITICAL_SECTION lpCriticalSection, DWORD dwSpinCount);
fn set_critical_section_spin_count(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    // In single-threaded VM, spin count is ignored
    // Return previous spin count (0)
    0
}

// Additional stubs
// CreateEventW/CreateEventExA implemented above.
define_stub_fn!(DLL_NAME, create_mutex_a, 1);
define_stub_fn!(DLL_NAME, create_mutex_w, 1);
define_stub_fn!(DLL_NAME, create_mutex_ex_a, 1);
define_stub_fn!(DLL_NAME, create_mutex_ex_w, 1);
define_stub_fn!(DLL_NAME, open_mutex_a, 1);
define_stub_fn!(DLL_NAME, open_mutex_w, 1);
define_stub_fn!(DLL_NAME, release_mutex, 1);
// OpenEvent/ResetEvent/PulseEvent implemented above.

// SRW locks and condition variables
define_stub_fn!(DLL_NAME, initialize_srw_lock, 0);
define_stub_fn!(DLL_NAME, acquire_srw_lock_exclusive, 0);
define_stub_fn!(DLL_NAME, acquire_srw_lock_shared, 0);
define_stub_fn!(DLL_NAME, release_srw_lock_exclusive, 0);
define_stub_fn!(DLL_NAME, release_srw_lock_shared, 0);
define_stub_fn!(DLL_NAME, try_acquire_srw_lock_exclusive, 1);
define_stub_fn!(DLL_NAME, try_acquire_srw_lock_shared, 1);
define_stub_fn!(DLL_NAME, initialize_condition_variable, 0);
define_stub_fn!(DLL_NAME, wake_condition_variable, 0);
define_stub_fn!(DLL_NAME, wake_all_condition_variable, 0);
define_stub_fn!(DLL_NAME, sleep_condition_variable_cs, 1);
define_stub_fn!(DLL_NAME, sleep_condition_variable_srw, 1);

// Init once implemented below.

fn init_once_begin_initialize(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (init_once_ptr, _flags, pending_ptr, context_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if init_once_ptr == 0 {
        return 0;
    }
    let context = vm.init_once.get(&init_once_ptr).copied().unwrap_or(0);
    let pending = if vm.init_once.contains_key(&init_once_ptr) {
        0u32
    } else {
        1u32
    };
    if pending_ptr != 0 {
        let _ = vm.write_u32(pending_ptr, pending);
    }
    if context_ptr != 0 {
        let _ = vm.write_u32(context_ptr, context);
    }
    1
}

fn init_once_complete(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (init_once_ptr, _flags, context) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if init_once_ptr == 0 {
        return 0;
    }
    vm.init_once.insert(init_once_ptr, context);
    1
}

fn init_once_execute_once(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (init_once_ptr, init_fn, param, context_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if init_once_ptr == 0 || init_fn == 0 {
        return 0;
    }
    if let Some(context) = vm.init_once.get(&init_once_ptr).copied() {
        if context_ptr != 0 {
            let _ = vm.write_u32(context_ptr, context);
        }
        return 1;
    }
    let args = [
        Value::U32(init_once_ptr),
        Value::U32(param),
        Value::U32(context_ptr),
    ];
    let result = vm.execute_at_with_stack(init_fn, &args).unwrap_or(0);
    if result != 0 {
        let context = if context_ptr != 0 {
            vm.read_u32(context_ptr).unwrap_or(0)
        } else {
            0
        };
        vm.init_once.insert(init_once_ptr, context);
        return 1;
    }
    0
}

fn create_timer_queue(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_wait_handle(vm)
}

fn create_timer_queue_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (timer_ptr, _queue, callback, param, due, period, flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    let handle = alloc_wait_handle(vm);
    if let Some(event) = vm.event_handles.get_mut(&handle) {
        event.signaled = false;
        event.manual_reset = true;
    }
    vm.register_timer_queue_timer(handle, callback, param, due, period, flags);
    if timer_ptr != 0 {
        let _ = vm.write_u32(timer_ptr, handle);
    }
    if due == 0 {
        vm.pump_timers();
    }
    1
}

fn change_timer_queue_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_queue, timer, due, period) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    vm.change_timer_queue_timer(timer, due, period) as u32
}

fn delete_timer_queue_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_queue, timer, completion_event) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let removed = vm.delete_timer_queue_timer(timer);
    if completion_event != 0 {
        if let Some(event) = vm.event_handles.get_mut(&completion_event) {
            event.signaled = true;
        }
    }
    removed as u32
}

fn register_wait_for_single_object(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (wait_ptr, _handle, _callback, _context, _ms, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    if wait_ptr != 0 {
        let handle = alloc_wait_handle(vm);
        let _ = vm.write_u32(wait_ptr, handle);
    }
    1
}

fn unregister_wait(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn unregister_wait_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateEventA",
        crate::vm::stdcall_args(4),
        create_event_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InitializeCriticalSectionAndSpinCount",
        crate::vm::stdcall_args(2),
        initialize_critical_section_and_spin_count,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "EnterCriticalSection",
        crate::vm::stdcall_args(1),
        enter_critical_section,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "LeaveCriticalSection",
        crate::vm::stdcall_args(1),
        leave_critical_section,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeleteCriticalSection",
        crate::vm::stdcall_args(1),
        delete_critical_section,
    );
    vm.register_import_stdcall(DLL_NAME, "SetEvent", crate::vm::stdcall_args(1), set_event);
    vm.register_import_stdcall(
        DLL_NAME,
        "WaitForSingleObject",
        crate::vm::stdcall_args(2),
        wait_for_single_object,
    );
    vm.register_import_stdcall(DLL_NAME, "Sleep", crate::vm::stdcall_args(1), sleep);
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateTimerQueue",
        crate::vm::stdcall_args(0),
        create_timer_queue,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateTimerQueueTimer",
        crate::vm::stdcall_args(7),
        create_timer_queue_timer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ChangeTimerQueueTimer",
        crate::vm::stdcall_args(4),
        change_timer_queue_timer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DeleteTimerQueueTimer",
        crate::vm::stdcall_args(3),
        delete_timer_queue_timer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterWaitForSingleObject",
        crate::vm::stdcall_args(6),
        register_wait_for_single_object,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "UnregisterWait",
        crate::vm::stdcall_args(1),
        unregister_wait,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "UnregisterWaitEx",
        crate::vm::stdcall_args(2),
        unregister_wait_ex,
    );

    // Additional
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateEventW",
        crate::vm::stdcall_args(4),
        create_event_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateEventExA",
        crate::vm::stdcall_args(4),
        create_event_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateWaitableTimerA",
        crate::vm::stdcall_args(3),
        create_waitable_timer_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWaitableTimer",
        crate::vm::stdcall_args(6),
        set_waitable_timer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateMutexA",
        crate::vm::stdcall_args(3),
        create_mutex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateMutexW",
        crate::vm::stdcall_args(3),
        create_mutex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateMutexExA",
        crate::vm::stdcall_args(4),
        create_mutex_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateMutexExW",
        crate::vm::stdcall_args(4),
        create_mutex_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenMutexA",
        crate::vm::stdcall_args(3),
        open_mutex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenMutexW",
        crate::vm::stdcall_args(3),
        open_mutex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReleaseMutex",
        crate::vm::stdcall_args(1),
        release_mutex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateSemaphoreA",
        crate::vm::stdcall_args(4),
        create_semaphore_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateSemaphoreW",
        crate::vm::stdcall_args(4),
        create_semaphore_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateSemaphoreExA",
        crate::vm::stdcall_args(6),
        create_semaphore_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateSemaphoreExW",
        crate::vm::stdcall_args(6),
        create_semaphore_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenSemaphoreA",
        crate::vm::stdcall_args(3),
        open_semaphore_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenSemaphoreW",
        crate::vm::stdcall_args(3),
        open_semaphore_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReleaseSemaphore",
        crate::vm::stdcall_args(3),
        release_semaphore,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenEventA",
        crate::vm::stdcall_args(3),
        open_event_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenEventW",
        crate::vm::stdcall_args(3),
        open_event_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ResetEvent",
        crate::vm::stdcall_args(1),
        reset_event,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PulseEvent",
        crate::vm::stdcall_args(1),
        pulse_event,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InitializeCriticalSection",
        crate::vm::stdcall_args(1),
        initialize_critical_section,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InitializeCriticalSectionEx",
        crate::vm::stdcall_args(3),
        initialize_critical_section_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TryEnterCriticalSection",
        crate::vm::stdcall_args(1),
        try_enter_critical_section,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetCriticalSectionSpinCount",
        crate::vm::stdcall_args(2),
        set_critical_section_spin_count,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WaitForMultipleObjects",
        crate::vm::stdcall_args(4),
        wait_for_multiple_objects,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WaitForMultipleObjectsEx",
        crate::vm::stdcall_args(5),
        wait_for_multiple_objects_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WaitForSingleObjectEx",
        crate::vm::stdcall_args(3),
        wait_for_single_object_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SignalObjectAndWait",
        crate::vm::stdcall_args(4),
        signal_object_and_wait,
    );
    vm.register_import_stdcall(DLL_NAME, "SleepEx", crate::vm::stdcall_args(2), sleep_ex);

    // SRW locks and condition variables
    vm.register_import_stdcall(
        DLL_NAME,
        "InitializeSRWLock",
        crate::vm::stdcall_args(1),
        initialize_srw_lock,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AcquireSRWLockExclusive",
        crate::vm::stdcall_args(1),
        acquire_srw_lock_exclusive,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AcquireSRWLockShared",
        crate::vm::stdcall_args(1),
        acquire_srw_lock_shared,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReleaseSRWLockExclusive",
        crate::vm::stdcall_args(1),
        release_srw_lock_exclusive,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReleaseSRWLockShared",
        crate::vm::stdcall_args(1),
        release_srw_lock_shared,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TryAcquireSRWLockExclusive",
        crate::vm::stdcall_args(1),
        try_acquire_srw_lock_exclusive,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TryAcquireSRWLockShared",
        crate::vm::stdcall_args(1),
        try_acquire_srw_lock_shared,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InitializeConditionVariable",
        crate::vm::stdcall_args(1),
        initialize_condition_variable,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WakeConditionVariable",
        crate::vm::stdcall_args(1),
        wake_condition_variable,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WakeAllConditionVariable",
        crate::vm::stdcall_args(1),
        wake_all_condition_variable,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SleepConditionVariableCS",
        crate::vm::stdcall_args(3),
        sleep_condition_variable_cs,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SleepConditionVariableSRW",
        crate::vm::stdcall_args(4),
        sleep_condition_variable_srw,
    );

    // Init once
    vm.register_import_stdcall(
        DLL_NAME,
        "InitOnceBeginInitialize",
        crate::vm::stdcall_args(4),
        init_once_begin_initialize,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InitOnceComplete",
        crate::vm::stdcall_args(3),
        init_once_complete,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InitOnceExecuteOnce",
        crate::vm::stdcall_args(4),
        init_once_execute_once,
    );
}

// These have actual implementation (run_pending_threads)
fn wait_for_single_object(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, timeout) = vm_args!(vm, stack_ptr; u32, u32);
    const INFINITE: u32 = 0xFFFF_FFFF;
    let tid = vm.thread_id();
    let check_handle = |vm: &mut Vm| -> Option<bool> {
        if let Some(event) = vm.event_handles.get_mut(&handle) {
            if event.signaled {
                if !event.manual_reset {
                    event.signaled = false;
                }
                return Some(true);
            }
            return Some(false);
        }
        if let Some(semaphore) = vm.semaphore_handles.get_mut(&handle) {
            if semaphore.count > 0 {
                semaphore.count -= 1;
                return Some(true);
            }
            return Some(false);
        }
        None
    };

    let observed = check_handle(vm);
    vm.set_thread_waiting(tid, true);
    let result = if let Some(signaled) = observed {
        if signaled {
            if trace_sync_enabled() {
                eprintln!(
                    "[pe_vm] sync WaitForSingleObject handle=0x{handle:08X} timeout=0x{timeout:08X} result=WAIT_OBJECT_0 observed={observed:?} eip=0x{:08X}",
                    vm.eip()
                );
            }
            WAIT_OBJECT_0
        } else if timeout == 0 {
            if trace_sync_enabled() {
                eprintln!(
                    "[pe_vm] sync WaitForSingleObject handle=0x{handle:08X} timeout=0x{timeout:08X} result=WAIT_TIMEOUT observed={observed:?} eip=0x{:08X}",
                    vm.eip()
                );
            }
            WAIT_TIMEOUT
        } else {
            let start = crate::vm::windows::kernel32::tick_count_millis();
            loop {
                vm.pump_timers();
                let _ = vm.run_pending_threads_allow_nested();
                if let Some(signaled) = check_handle(vm) {
                    if signaled {
                        if trace_sync_enabled() {
                            eprintln!(
                                "[pe_vm] sync WaitForSingleObject handle=0x{handle:08X} timeout=0x{timeout:08X} result=WAIT_OBJECT_0 eip=0x{:08X}",
                                vm.eip()
                            );
                        }
                        break WAIT_OBJECT_0;
                    }
                } else {
                    if trace_sync_enabled() {
                        eprintln!(
                            "[pe_vm] sync WaitForSingleObject handle=0x{handle:08X} timeout=0x{timeout:08X} result=WAIT_OBJECT_0 (missing_handle) eip=0x{:08X}",
                            vm.eip()
                        );
                    }
                    break WAIT_OBJECT_0;
                }
                if timeout != INFINITE {
                    let now = crate::vm::windows::kernel32::tick_count_millis();
                    if now.saturating_sub(start) >= timeout as u64 {
                        if trace_sync_enabled() {
                            eprintln!(
                                "[pe_vm] sync WaitForSingleObject handle=0x{handle:08X} timeout=0x{timeout:08X} result=WAIT_TIMEOUT eip=0x{:08X}",
                                vm.eip()
                            );
                        }
                        break WAIT_TIMEOUT;
                    }
                }
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    } else {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync WaitForSingleObject handle=0x{handle:08X} timeout=0x{timeout:08X} result=WAIT_OBJECT_0 (missing_handle) eip=0x{:08X}",
                vm.eip()
            );
        }
        WAIT_OBJECT_0
    };
    vm.set_thread_waiting(tid, false);
    result
}

fn sleep(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (millis,) = vm_args!(vm, stack_ptr; u32);
    let tid = vm.thread_id();
    if trace_sync_enabled() {
        eprintln!(
            "[pe_vm] sync Sleep ms={millis} eip=0x{:08X}",
            vm.eip()
        );
    }
    advance_tick_count(millis as u64);
    vm.pump_timers();
    vm.set_thread_waiting(tid, true);
    let _ = vm.run_pending_threads_allow_nested();
    vm.set_thread_waiting(tid, false);
    0
}

fn wait_for_multiple_objects(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (count, handles_ptr, wait_all, timeout) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    const INFINITE: u32 = 0xFFFF_FFFF;
    if count == 0 || handles_ptr == 0 {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync WaitForMultipleObjects count={count} handles_ptr=0x{handles_ptr:08X} -> WAIT_FAILED eip=0x{:08X}",
                vm.eip()
            );
        }
        return WAIT_FAILED;
    }
    let wait_all = wait_all != 0;
    let tid = vm.thread_id();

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
                continue;
            }
            if let Some(semaphore) = vm.semaphore_handles.get(&handle) {
                if semaphore.count > 0 {
                    if found_index.is_none() {
                        found_index = Some(index);
                    }
                } else {
                    all_signaled = false;
                }
                continue;
            }
            if found_index.is_none() {
                found_index = Some(index);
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
                } else if let Some(semaphore) = vm.semaphore_handles.get_mut(&handle) {
                    if semaphore.count > 0 {
                        semaphore.count -= 1;
                    }
                }
            }
            return Some(WAIT_OBJECT_0);
        }

        if let Some(index) = found_index {
            let handle = vm
                .read_u32(handles_ptr.wrapping_add(index * 4))
                .unwrap_or(0);
            if let Some(event) = vm.event_handles.get_mut(&handle) {
                if !event.manual_reset {
                    event.signaled = false;
                }
            } else if let Some(semaphore) = vm.semaphore_handles.get_mut(&handle) {
                if semaphore.count > 0 {
                    semaphore.count -= 1;
                }
            }
            return Some(WAIT_OBJECT_0.wrapping_add(index));
        }
        None
    };

    if let Some(result) = check_wait(vm) {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync WaitForMultipleObjects count={count} wait_all={wait_all} timeout=0x{timeout:08X} result=0x{result:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        return result;
    }
    if timeout == 0 {
        if trace_sync_enabled() {
            eprintln!(
                "[pe_vm] sync WaitForMultipleObjects count={count} wait_all={wait_all} timeout=0x{timeout:08X} result=WAIT_TIMEOUT eip=0x{:08X}",
                vm.eip()
            );
        }
        return WAIT_TIMEOUT;
    }
    vm.set_thread_waiting(tid, true);
    let result = {
        let start = crate::vm::windows::kernel32::tick_count_millis();
        loop {
            vm.pump_timers();
            let _ = vm.run_pending_threads_allow_nested();
            if let Some(result) = check_wait(vm) {
                if trace_sync_enabled() {
                    eprintln!(
                        "[pe_vm] sync WaitForMultipleObjects count={count} wait_all={wait_all} timeout=0x{timeout:08X} result=0x{result:08X} eip=0x{:08X}",
                        vm.eip()
                    );
                }
                break result;
            }
            if timeout != INFINITE {
                let now = crate::vm::windows::kernel32::tick_count_millis();
                if now.saturating_sub(start) >= timeout as u64 {
                    if trace_sync_enabled() {
                        eprintln!(
                            "[pe_vm] sync WaitForMultipleObjects count={count} wait_all={wait_all} timeout=0x{timeout:08X} result=WAIT_TIMEOUT eip=0x{:08X}",
                            vm.eip()
                        );
                    }
                    break WAIT_TIMEOUT;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    vm.set_thread_waiting(tid, false);
    result
}

fn wait_for_multiple_objects_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    wait_for_multiple_objects(vm, stack_ptr)
}

fn wait_for_single_object_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    wait_for_single_object(vm, stack_ptr)
}

fn signal_object_and_wait(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (signal_handle, _wait_handle, _timeout, _alertable) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if let Some(event) = vm.event_handles.get_mut(&signal_handle) {
        event.signaled = true;
    }
    let _ = vm.run_pending_threads_allow_nested();
    WAIT_OBJECT_0
}

fn sleep_ex(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let tid = vm.thread_id();
    vm.set_thread_waiting(tid, true);
    let _ = vm.run_pending_threads_allow_nested();
    vm.set_thread_waiting(tid, false);
    0
}
