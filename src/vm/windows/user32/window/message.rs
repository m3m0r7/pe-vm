use crate::vm::state::ThreadMessage;
use crate::vm::windows::user32::DLL_NAME;
use crate::vm::{Value, Vm};

use super::dialog;
use super::window_proc_for_hwnd;
use super::window_ops::destroy_window_by_hwnd;
use super::window_ops::window_thread_for_hwnd;

/// Counter for registered window messages (starts above WM_USER range)
static NEXT_REGISTERED_MSG: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0xC000);

const WM_PAINT: u32 = 0x000F;

fn queue_paint_message(vm: &mut Vm, hwnd: u32) {
    if hwnd == 0 {
        return;
    }
    let thread_id = window_thread_for_hwnd(hwnd).unwrap_or_else(|| vm.thread_id());
    vm.queue_thread_message(ThreadMessage {
        thread_id,
        hwnd,
        msg: WM_PAINT,
        wparam: 0,
        lparam: 0,
        time: 0,
        pt_x: 0,
        pt_y: 0,
    });
}

/// ScreenToClient - Converts screen coordinates to client-area coordinates
/// Parameters:
///   - hWnd: Handle to the window
///   - lpPoint: Pointer to POINT structure with screen coordinates
///     Returns: TRUE if succeeded, FALSE if failed
fn screen_to_client(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, point_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    // In our VM, we don't track actual window positions
    // Just succeed without modifying the point (assumes 0,0 client offset)
    if hwnd != 0 && point_ptr != 0 {
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// ClientToScreen - Converts client-area coordinates to screen coordinates
/// Parameters:
///   - hWnd: Handle to the window
///   - lpPoint: Pointer to POINT structure with client coordinates
///     Returns: TRUE if succeeded, FALSE if failed
fn client_to_screen(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, point_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    // In our VM, we don't track actual window positions
    // Just succeed without modifying the point (assumes 0,0 screen offset)
    if hwnd != 0 && point_ptr != 0 {
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// SetWindowRgn - Sets the window region of a window
/// Parameters:
///   - hWnd: Handle to the window
///   - hRgn: Handle to the region
///   - bRedraw: Specifies whether to redraw the window
///     Returns: TRUE if succeeded, FALSE if failed
fn set_window_rgn(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _hrgn, _redraw) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if hwnd != 0 {
        1 // TRUE - we don't actually track regions
    } else {
        0 // FALSE
    }
}

/// SetWindowContextHelpId - Associates a Help context identifier with the window
/// Parameters:
///   - hWnd: Handle to the window
///   - dwContextHelpId: Help context identifier
///     Returns: TRUE if succeeded, FALSE if failed
fn set_window_context_help_id(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _help_id) = vm_args!(vm, stack_ptr; u32, u32);
    if hwnd != 0 {
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// SetForegroundWindow - Brings window to foreground and activates it
/// Parameters:
///   - hWnd: Handle to the window
///     Returns: TRUE if succeeded, FALSE if failed
fn set_foreground_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    if hwnd != 0 {
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// InvalidateRect - Adds a rectangle to the window's update region
/// Parameters:
///   - hWnd: Handle to the window (NULL = entire screen)
///   - lpRect: Pointer to RECT structure (NULL = entire client area)
///   - bErase: Whether to erase background
///     Returns: TRUE if succeeded, FALSE if failed
fn invalidate_rect(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd, _rect, _erase) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    // We don't track update regions, but queue a paint to keep message loops active.
    queue_paint_message(_vm, hwnd);
    1 // TRUE
}

/// InvalidateRgn - Adds a region to the window's update region
/// Parameters:
///   - hWnd: Handle to the window
///   - hRgn: Handle to the region (NULL = entire client area)
///   - bErase: Whether to erase background
///     Returns: TRUE if succeeded (always returns TRUE per MSDN)
fn invalidate_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd, _rgn, _erase) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    queue_paint_message(_vm, hwnd);
    // Always succeeds per Windows spec
    1 // TRUE
}

/// RedrawWindow - Updates the specified rectangle or region in a window's client area
/// Parameters:
///   - hWnd: Handle to the window (NULL = desktop window)
///   - lprcUpdate: Pointer to RECT structure
///   - hrgnUpdate: Handle to the update region
///   - flags: Redraw flags
///     Returns: TRUE if succeeded, FALSE if failed
fn redraw_window(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd, _rect, _rgn, _flags) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    queue_paint_message(_vm, hwnd);
    // We don't track window painting
    1 // TRUE
}

/// PostMessageA - Places a message in the message queue and returns immediately
/// Parameters:
///   - hWnd: Handle to the window
///   - Msg: Message to post
///   - wParam: Additional message-specific information
///   - lParam: Additional message-specific information
///     Returns: TRUE if succeeded, FALSE if failed
fn post_message_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, msg, wparam, lparam) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let thread_id = crate::vm::windows::user32::window::window_thread_for_hwnd(hwnd)
        .unwrap_or_else(|| vm.thread_id());
    vm.queue_thread_message(ThreadMessage {
        thread_id,
        hwnd,
        msg,
        wparam,
        lparam,
        time: 0,
        pt_x: 0,
        pt_y: 0,
    });
    1
}

/// SendMessageA - Sends a message to a window procedure
/// Parameters:
///   - hWnd: Handle to the window
///   - Msg: Message to send
///   - wParam: Additional message-specific information
///   - lParam: Additional message-specific information
///     Returns: Result of message processing (depends on the message)
fn send_message_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, msg, wparam, lparam) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if let Some(result) = dialog::dispatch_control_message(vm, hwnd, msg, wparam, lparam) {
        return result;
    }
    if let Some(result) = dialog::dispatch_dialog_message(vm, hwnd, msg, wparam, lparam) {
        return result;
    }
    if let Some(proc) = window_proc_for_hwnd(hwnd) {
        if proc != 0 && vm.contains_addr(proc) {
            let args = [
                Value::U32(hwnd),
                Value::U32(msg),
                Value::U32(wparam),
                Value::U32(lparam),
            ];
            return vm.execute_at_with_stack(proc, &args).unwrap_or(0);
        }
    }
    if std::env::var("PE_VM_TRACE_DIALOG").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] SendMessageA hwnd=0x{hwnd:08X} msg=0x{msg:04X} wparam=0x{wparam:08X} lparam=0x{lparam:08X}"
        );
    }
    0
}

fn send_message_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    send_message_a(vm, stack_ptr)
}

/// RegisterWindowMessageA - Defines a new window message guaranteed to be unique
/// Parameters:
///   - lpString: Pointer to null-terminated string for the message name
///     Returns: Message identifier (0xC000-0xFFFF range), or 0 on failure
fn register_window_message_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (string_ptr,) = vm_args!(vm, stack_ptr; u32);
    if string_ptr == 0 {
        return 0; // Failure - NULL string
    }
    // Return a unique message ID in the registered message range
    // Real Windows starts at 0xC000 and goes up to 0xFFFF
    let msg_id = NEXT_REGISTERED_MSG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if msg_id > 0xFFFF {
        0 // Out of message IDs (shouldn't happen in practice)
    } else {
        msg_id
    }
}

/// CallWindowProcA - Passes message to the specified window procedure
/// Parameters:
///   - lpPrevWndFunc: Previous window procedure
///   - hWnd: Handle to the window
///   - Msg: Message
///   - wParam: Additional message-specific information
///   - lParam: Additional message-specific information
///     Returns: Result of message processing
fn call_window_proc_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (proc, hwnd, msg, wparam, lparam) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    if proc == 0 {
        return 0;
    }
    let args = [
        Value::U32(hwnd),
        Value::U32(msg),
        Value::U32(wparam),
        Value::U32(lparam),
    ];
    if _vm.contains_addr(proc) {
        return _vm.execute_at_with_stack(proc, &args).unwrap_or(0);
    }
    if let Some(result) = dialog::dispatch_control_message(_vm, hwnd, msg, wparam, lparam) {
        return result;
    }
    if let Some(result) = dialog::dispatch_dialog_message(_vm, hwnd, msg, wparam, lparam) {
        return result;
    }
    0
}

fn call_window_proc_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    call_window_proc_a(_vm, _stack_ptr)
}

/// DefWindowProcA - Default window procedure for messages not handled
/// Parameters:
///   - hWnd: Handle to the window
///   - Msg: Message
///   - wParam: Additional message-specific information
///   - lParam: Additional message-specific information
///     Returns: Result of message processing (depends on the message)
fn def_window_proc_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    const WM_NCCREATE: u32 = 0x0081;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    let (hwnd, msg, wparam, lparam) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    if msg == WM_NCCREATE {
        // Allow window creation to continue.
        return 1;
    }
    if matches!(msg, WM_CLOSE | WM_DESTROY) {
        let _ = destroy_window_by_hwnd(_vm, hwnd);
        return 0;
    }
    if let Some(result) = dialog::dispatch_control_message(_vm, hwnd, msg, wparam, lparam) {
        return result;
    }
    if let Some(result) = dialog::dispatch_dialog_message(_vm, hwnd, msg, wparam, lparam) {
        return result;
    }
    0
}

fn def_window_proc_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    def_window_proc_a(_vm, _stack_ptr)
}

/// UnregisterClassA - Unregisters a window class
/// Parameters:
///   - lpClassName: Pointer to class name or atom
///   - hInstance: Handle to instance that created the class
///     Returns: TRUE if succeeded, FALSE if failed
fn unregister_class_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    // We don't track registered classes, just return success
    1 // TRUE
}

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "ScreenToClient",
        crate::vm::stdcall_args(2),
        screen_to_client,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ClientToScreen",
        crate::vm::stdcall_args(2),
        client_to_screen,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowRgn",
        crate::vm::stdcall_args(3),
        set_window_rgn,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowContextHelpId",
        crate::vm::stdcall_args(2),
        set_window_context_help_id,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetForegroundWindow",
        crate::vm::stdcall_args(1),
        set_foreground_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InvalidateRect",
        crate::vm::stdcall_args(3),
        invalidate_rect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "InvalidateRgn",
        crate::vm::stdcall_args(3),
        invalidate_rgn,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RedrawWindow",
        crate::vm::stdcall_args(4),
        redraw_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PostMessageA",
        crate::vm::stdcall_args(4),
        post_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SendMessageA",
        crate::vm::stdcall_args(4),
        send_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SendMessageW",
        crate::vm::stdcall_args(4),
        send_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterWindowMessageA",
        crate::vm::stdcall_args(1),
        register_window_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CallWindowProcA",
        crate::vm::stdcall_args(5),
        call_window_proc_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CallWindowProcW",
        crate::vm::stdcall_args(5),
        call_window_proc_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DefWindowProcA",
        crate::vm::stdcall_args(4),
        def_window_proc_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DefWindowProcW",
        crate::vm::stdcall_args(4),
        def_window_proc_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "UnregisterClassA",
        crate::vm::stdcall_args(2),
        unregister_class_a,
    );
}
