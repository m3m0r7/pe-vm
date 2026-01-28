use crate::vm::state::ThreadMessage;
use crate::vm::windows::user32::DLL_NAME;
use crate::vm::{Value, Vm};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::super::class;
use super::constants::DUMMY_HWND;
use super::dialog;
use super::helpers::{write_c_string, write_rect};

/// DestroyWindow - Destroys the specified window
/// Returns: TRUE if succeeded, FALSE if failed
fn destroy_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    // In our VM, we don't track windows, so just return success if hwnd is valid
    if hwnd == 0 {
        return 0;
    }
    let _ = destroy_window_by_hwnd(vm, hwnd);
    1
}

pub(super) fn destroy_window_by_hwnd(vm: &mut Vm, hwnd: u32) -> bool {
    if hwnd == 0 {
        return false;
    }
    let mut registry = window_registry().lock().expect("window registry");
    let Some(entry) = registry.windows.remove(&hwnd) else {
        return false;
    };
    let thread_id = entry.thread_id;
    let has_other = registry
        .windows
        .values()
        .any(|window| window.thread_id == thread_id);
    drop(registry);
    if !has_other {
        const WM_QUIT: u32 = 0x0012;
        vm.queue_thread_message(ThreadMessage {
            thread_id,
            hwnd: 0,
            msg: WM_QUIT,
            wparam: 0,
            lparam: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        });
    }
    true
}

/// ShowWindow - Sets the specified window's show state
/// Returns: TRUE if window was previously visible, FALSE otherwise
fn show_window(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    // Return FALSE (window was not previously visible)
    0
}

/// MoveWindow - Changes position and dimensions of window
/// Returns: TRUE if succeeded, FALSE if failed
fn move_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _x, _y, _width, _height, _repaint) =
        vm_args!(vm, stack_ptr; u32, i32, i32, i32, i32, u32);
    if hwnd != 0 {
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// SetWindowPos - Changes size, position, and Z order of window
/// Returns: TRUE if succeeded, FALSE if failed
fn set_window_pos(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _insert_after, _x, _y, _cx, _cy, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, i32, i32, i32, i32, u32);
    if hwnd != 0 {
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// GetWindowTextLengthA - Gets length of window title text
/// Returns: Length of text in characters (not including null terminator), or 0
fn get_window_text_length_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    if hwnd == 0 {
        return 0;
    }
    dialog::control_text_for_hwnd(hwnd)
        .map(|text| text.len() as u32)
        .unwrap_or(0)
}

/// SetWindowTextA - Sets window title text
/// Returns: TRUE if succeeded, FALSE if failed
fn set_window_text_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _text_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if hwnd != 0 {
        if _text_ptr != 0 {
            let text = read_str_arg!(vm, _text_ptr);
            dialog::set_control_text_for_hwnd(hwnd, text);
        }
        1 // TRUE
    } else {
        0 // FALSE
    }
}

/// GetWindowTextA - Retrieves window title text
/// Returns: Length of text copied, or 0 on failure
fn get_window_text_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, buf_ptr, max_len) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if hwnd == 0 || buf_ptr == 0 || max_len == 0 {
        return 0;
    }
    let text = dialog::control_text_for_hwnd(hwnd).unwrap_or_default();
    let max_len = max_len as usize;
    write_c_string(vm, buf_ptr, &text, max_len);
    text.len().min(max_len.saturating_sub(1)) as u32
}

/// GetWindow - Gets handle to related window (owner, child, sibling, etc.)
/// Returns: Window handle, or NULL if no window exists
fn get_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _cmd) = vm_args!(vm, stack_ptr; u32, u32);
    // Return the same window handle if valid, simulating a simple hierarchy
    if hwnd != 0 {
        hwnd
    } else {
        DUMMY_HWND
    }
}

/// GetParent - Gets handle to parent window
/// Returns: Parent window handle, or NULL if no parent
fn get_parent(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    // Return desktop window as parent if hwnd is valid
    if hwnd != 0 {
        DUMMY_HWND
    } else {
        0
    }
}

/// IsChild - Tests whether window is child of specified parent
/// Returns: TRUE if child, FALSE otherwise
fn is_child(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    // We don't track window hierarchy, return FALSE
    0
}

/// GetWindowLongA - Gets information about window
/// Returns: Requested value, or 0 on failure
#[derive(Default)]
struct WindowLongState {
    values: HashMap<i32, u32>,
}

fn window_long_states() -> &'static Mutex<HashMap<u32, WindowLongState>> {
    static STATES: OnceLock<Mutex<HashMap<u32, WindowLongState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Clone)]
struct WindowInstance {
    wnd_proc: u32,
    class_name: Option<String>,
    thread_id: u32,
}

struct WindowRegistry {
    next_hwnd: u32,
    windows: HashMap<u32, WindowInstance>,
}

fn window_registry() -> &'static Mutex<WindowRegistry> {
    static REGISTRY: OnceLock<Mutex<WindowRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        Mutex::new(WindowRegistry {
            next_hwnd: 0x1000,
            windows: HashMap::new(),
        })
    })
}

pub(super) fn window_proc_for_hwnd(hwnd: u32) -> Option<u32> {
    let registry = window_registry().lock().expect("window registry");
    registry.windows.get(&hwnd).map(|entry| entry.wnd_proc)
}

pub(super) fn window_thread_for_hwnd(hwnd: u32) -> Option<u32> {
    let registry = window_registry().lock().expect("window registry");
    registry.windows.get(&hwnd).map(|entry| entry.thread_id)
}

pub(super) fn window_for_thread(thread_id: u32) -> Option<u32> {
    let registry = window_registry().lock().expect("window registry");
    registry
        .windows
        .iter()
        .find(|(_, entry)| entry.thread_id == thread_id)
        .map(|(hwnd, _)| *hwnd)
}

fn get_window_long_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, index) = vm_args!(vm, stack_ptr; u32, i32);
    if hwnd == 0 {
        return 0;
    }
    let states = window_long_states().lock().expect("window long states");
    let value = states
        .get(&hwnd)
        .and_then(|state| state.values.get(&index).copied())
        .unwrap_or(0);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!("[pe_vm] GetWindowLongA hwnd=0x{hwnd:08X} index={index} -> 0x{value:08X}");
    }
    value
}

fn get_window_long_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    get_window_long_a(vm, stack_ptr)
}

/// SetWindowLongA - Changes attribute of window
/// Returns: Previous value, or 0 on failure
fn set_window_long_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, index, new_value) = vm_args!(vm, stack_ptr; u32, i32, u32);
    if hwnd == 0 {
        return 0;
    }
    let mut states = window_long_states().lock().expect("window long states");
    let state = states.entry(hwnd).or_default();
    let mut prev = state.values.insert(index, new_value).unwrap_or(0);
    if index == -4 {
        let mut registry = window_registry().lock().expect("window registry");
        if let Some(window) = registry.windows.get_mut(&hwnd) {
            prev = window.wnd_proc;
            window.wnd_proc = new_value;
        }
    }
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] SetWindowLongA hwnd=0x{hwnd:08X} index={index} value=0x{new_value:08X} prev=0x{prev:08X}"
        );
    }
    prev
}

fn set_window_long_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    set_window_long_a(vm, stack_ptr)
}

/// SetParent - Changes parent window of specified child window
/// Returns: Previous parent window handle, or NULL on failure
fn set_parent(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, _new_parent) = vm_args!(vm, stack_ptr; u32, u32);
    // Return previous parent (desktop window) if child is valid
    if hwnd != 0 {
        DUMMY_HWND
    } else {
        0
    }
}

/// GetActiveWindow - Gets handle to active window attached to calling thread's message queue
/// Returns: Active window handle, or NULL if no active window
fn get_active_window(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    // Return a valid dummy window handle
    DUMMY_HWND
}

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateWindowExA",
        crate::vm::stdcall_args(12),
        create_window_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateWindowExW",
        crate::vm::stdcall_args(12),
        create_window_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DestroyWindow",
        crate::vm::stdcall_args(1),
        destroy_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ShowWindow",
        crate::vm::stdcall_args(2),
        show_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "MoveWindow",
        crate::vm::stdcall_args(6),
        move_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowPos",
        crate::vm::stdcall_args(7),
        set_window_pos,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowRect",
        crate::vm::stdcall_args(2),
        get_window_rect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetClientRect",
        crate::vm::stdcall_args(2),
        get_client_rect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowTextLengthA",
        crate::vm::stdcall_args(1),
        get_window_text_length_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowTextA",
        crate::vm::stdcall_args(3),
        get_window_text_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowTextA",
        crate::vm::stdcall_args(2),
        set_window_text_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindow",
        crate::vm::stdcall_args(2),
        get_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetParent",
        crate::vm::stdcall_args(1),
        get_parent,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetDesktopWindow",
        crate::vm::stdcall_args(0),
        get_desktop_window,
    );
    vm.register_import_stdcall(DLL_NAME, "IsWindow", crate::vm::stdcall_args(1), is_window);
    vm.register_import_stdcall(DLL_NAME, "IsChild", crate::vm::stdcall_args(2), is_child);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetClassNameA",
        crate::vm::stdcall_args(3),
        get_class_name_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowLongA",
        crate::vm::stdcall_args(2),
        get_window_long_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowLongW",
        crate::vm::stdcall_args(2),
        get_window_long_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowLongA",
        crate::vm::stdcall_args(3),
        set_window_long_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowLongW",
        crate::vm::stdcall_args(3),
        set_window_long_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetParent",
        crate::vm::stdcall_args(2),
        set_parent,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetActiveWindow",
        crate::vm::stdcall_args(0),
        get_active_window,
    );
}

pub(super) fn create_window_ex_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    const WM_CREATE: u32 = 0x0001;
    const WM_NCCREATE: u32 = 0x0081;
    let (ex_style, class_ptr, name_ptr, style, x, y, w, h, parent, menu, instance, param) =
        vm_args!(
            _vm,
            _stack_ptr;
            u32, u32, u32, u32, i32, i32, i32, i32, u32, u32, u32, u32
        );
    let (wnd_proc, class_name) = if class_ptr & 0xFFFF_0000 == 0 {
        class::lookup_class_by_atom(class_ptr as u16)
            .map(|class| (class.wnd_proc, Some(class.name)))
            .unwrap_or((0, None))
    } else {
        let name = read_str_arg!(_vm, class_ptr);
        let wnd_proc = class::lookup_class_by_name(&name)
            .map(|class| class.wnd_proc)
            .unwrap_or(0);
        let class_name = if name.is_empty() { None } else { Some(name) };
        (wnd_proc, class_name)
    };
    let class_name_log = class_name.clone();
    let mut registry = window_registry().lock().expect("window registry");
    let hwnd = registry.next_hwnd;
    registry.next_hwnd = registry.next_hwnd.wrapping_add(1).max(0x1000);
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] CreateWindowExA tid=0x{tid:08X} hwnd=0x{hwnd:08X}",
            tid = _vm.thread_id()
        );
    }
    registry
        .windows.insert(
            hwnd,
            WindowInstance {
                wnd_proc,
                class_name,
                thread_id: _vm.thread_id(),
            },
        );
    if wnd_proc != 0 && _vm.contains_addr(wnd_proc) {
        let create_ptr = _vm.alloc_bytes(&vec![0u8; 48], 4).unwrap_or(0);
        if create_ptr != 0 {
            let _ = _vm.write_u32(create_ptr, param);
            let _ = _vm.write_u32(create_ptr + 4, instance);
            let _ = _vm.write_u32(create_ptr + 8, menu);
            let _ = _vm.write_u32(create_ptr + 12, parent);
            let _ = _vm.write_u32(create_ptr + 16, h as u32);
            let _ = _vm.write_u32(create_ptr + 20, w as u32);
            let _ = _vm.write_u32(create_ptr + 24, y as u32);
            let _ = _vm.write_u32(create_ptr + 28, x as u32);
            let _ = _vm.write_u32(create_ptr + 32, style);
            let _ = _vm.write_u32(create_ptr + 36, name_ptr);
            let _ = _vm.write_u32(create_ptr + 40, class_ptr);
            let _ = _vm.write_u32(create_ptr + 44, ex_style);
        }
        let args = [
            Value::U32(hwnd),
            Value::U32(WM_NCCREATE),
            Value::U32(0),
            Value::U32(create_ptr),
        ];
        let result = match _vm.execute_at_with_stack(wnd_proc, &args) {
            Ok(value) => value,
            Err(err) => {
                if std::env::var("PE_VM_TRACE_MSG").is_ok() {
                    eprintln!(
                        "[pe_vm] CreateWindowExW WM_NCCREATE error hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} err={err}",
                    );
                }
                0
            }
        };
        if std::env::var("PE_VM_TRACE_MSG").is_ok() {
            eprintln!(
                "[pe_vm] CreateWindowExW WM_NCCREATE hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} result=0x{result:08X}",
            );
        }
        if result == 0 {
            if std::env::var("PE_VM_TRACE_MSG").is_ok() {
                eprintln!(
                    "[pe_vm] CreateWindowExA WM_NCCREATE failed hwnd=0x{hwnd:08X} class={class_name_log:?} ex_style=0x{ex_style:08X} style=0x{style:08X} parent=0x{parent:08X} menu=0x{menu:08X} instance=0x{instance:08X} param=0x{param:08X} create_ptr=0x{create_ptr:08X}",
                );
            }
            registry.windows.remove(&hwnd);
            return 0;
        }
        let args = [
            Value::U32(hwnd),
            Value::U32(WM_CREATE),
            Value::U32(0),
            Value::U32(create_ptr),
        ];
        let result = match _vm.execute_at_with_stack(wnd_proc, &args) {
            Ok(value) => value,
            Err(err) => {
                if std::env::var("PE_VM_TRACE_MSG").is_ok() {
                    eprintln!(
                        "[pe_vm] CreateWindowExW WM_CREATE error hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} err={err}",
                    );
                }
                0
            }
        };
        if std::env::var("PE_VM_TRACE_MSG").is_ok() {
            eprintln!(
                "[pe_vm] CreateWindowExW WM_CREATE hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} result=0x{result:08X}",
            );
        }
        if result == 0xFFFF_FFFF {
            registry.windows.remove(&hwnd);
            return 0;
        }
    }
    if hwnd == 0 {
        DUMMY_HWND
    } else {
        hwnd
    }
}

pub(super) fn create_window_ex_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    const WM_CREATE: u32 = 0x0001;
    const WM_NCCREATE: u32 = 0x0081;
    let (ex_style, class_ptr, name_ptr, style, x, y, w, h, parent, menu, instance, param) =
        vm_args!(
            _vm,
            _stack_ptr;
            u32, u32, u32, u32, i32, i32, i32, i32, u32, u32, u32, u32
        );
    let (wnd_proc, class_name) = if class_ptr & 0xFFFF_0000 == 0 {
        class::lookup_class_by_atom(class_ptr as u16)
            .map(|class| (class.wnd_proc, Some(class.name)))
            .unwrap_or((0, None))
    } else {
        let name = read_wstr_arg!(_vm, class_ptr);
        let wnd_proc = class::lookup_class_by_name(&name)
            .map(|class| class.wnd_proc)
            .unwrap_or(0);
        let class_name = if name.is_empty() { None } else { Some(name) };
        (wnd_proc, class_name)
    };
    let class_name_log = class_name.clone();
    let mut registry = window_registry().lock().expect("window registry");
    let hwnd = registry.next_hwnd;
    registry.next_hwnd = registry.next_hwnd.wrapping_add(1).max(0x1000);
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        let title = if name_ptr == 0 {
            None
        } else {
            Some(read_wstr_arg!(_vm, name_ptr))
        };
        eprintln!(
            "[pe_vm] CreateWindowExW tid=0x{tid:08X} hwnd=0x{hwnd:08X} class={class_name_log:?} title={title:?} param=0x{param:08X}",
            tid = _vm.thread_id()
        );
    }
    registry
        .windows.insert(
            hwnd,
            WindowInstance {
                wnd_proc,
                class_name,
                thread_id: _vm.thread_id(),
            },
        );
    if wnd_proc != 0 && _vm.contains_addr(wnd_proc) {
        let create_ptr = _vm.alloc_bytes(&vec![0u8; 48], 4).unwrap_or(0);
        if create_ptr != 0 {
            let _ = _vm.write_u32(create_ptr, param);
            let _ = _vm.write_u32(create_ptr + 4, instance);
            let _ = _vm.write_u32(create_ptr + 8, menu);
            let _ = _vm.write_u32(create_ptr + 12, parent);
            let _ = _vm.write_u32(create_ptr + 16, h as u32);
            let _ = _vm.write_u32(create_ptr + 20, w as u32);
            let _ = _vm.write_u32(create_ptr + 24, y as u32);
            let _ = _vm.write_u32(create_ptr + 28, x as u32);
            let _ = _vm.write_u32(create_ptr + 32, style);
            let _ = _vm.write_u32(create_ptr + 36, name_ptr);
            let _ = _vm.write_u32(create_ptr + 40, class_ptr);
            let _ = _vm.write_u32(create_ptr + 44, ex_style);
        }
        let args = [
            Value::U32(hwnd),
            Value::U32(WM_NCCREATE),
            Value::U32(0),
            Value::U32(create_ptr),
        ];
        let result = match _vm.execute_at_with_stack(wnd_proc, &args) {
            Ok(value) => value,
            Err(err) => {
                if std::env::var("PE_VM_TRACE_MSG").is_ok() {
                    eprintln!(
                        "[pe_vm] CreateWindowExW WM_NCCREATE error hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} err={err}",
                    );
                }
                0
            }
        };
        if std::env::var("PE_VM_TRACE_MSG").is_ok() {
            eprintln!(
                "[pe_vm] CreateWindowExW WM_NCCREATE hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} result=0x{result:08X}",
            );
        }
        if result == 0 {
            if std::env::var("PE_VM_TRACE_MSG").is_ok() {
                eprintln!(
                    "[pe_vm] CreateWindowExW WM_NCCREATE failed hwnd=0x{hwnd:08X} class={class_name_log:?} ex_style=0x{ex_style:08X} style=0x{style:08X} parent=0x{parent:08X} menu=0x{menu:08X} instance=0x{instance:08X} param=0x{param:08X} create_ptr=0x{create_ptr:08X}",
                );
            }
            registry.windows.remove(&hwnd);
            return 0;
        }
        let args = [
            Value::U32(hwnd),
            Value::U32(WM_CREATE),
            Value::U32(0),
            Value::U32(create_ptr),
        ];
        let result = match _vm.execute_at_with_stack(wnd_proc, &args) {
            Ok(value) => value,
            Err(err) => {
                if std::env::var("PE_VM_TRACE_MSG").is_ok() {
                    eprintln!(
                        "[pe_vm] CreateWindowExW WM_CREATE error hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} err={err}",
                    );
                }
                0
            }
        };
        if std::env::var("PE_VM_TRACE_MSG").is_ok() {
            eprintln!(
                "[pe_vm] CreateWindowExW WM_CREATE hwnd=0x{hwnd:08X} wndproc=0x{wnd_proc:08X} result=0x{result:08X}",
            );
        }
        if result == 0xFFFF_FFFF {
            registry.windows.remove(&hwnd);
            return 0;
        }
    }
    if hwnd == 0 {
        DUMMY_HWND
    } else {
        hwnd
    }
}

pub(super) fn get_window_rect(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, rect_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if rect_ptr != 0 {
        write_rect(vm, rect_ptr, 0, 0, 640, 480);
    }
    1
}

pub(super) fn get_client_rect(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, rect_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if rect_ptr != 0 {
        write_rect(vm, rect_ptr, 0, 0, 640, 480);
    }
    1
}

pub(super) fn get_desktop_window(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    DUMMY_HWND
}

pub(super) fn is_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    if hwnd == 0 {
        0
    } else {
        1
    }
}

pub(super) fn get_class_name_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, buf_ptr, max_len) = vm_args!(vm, stack_ptr; u32, u32, usize);
    if hwnd == 0 || buf_ptr == 0 || max_len == 0 {
        return 0;
    }
    let registry = window_registry().lock().expect("window registry");
    let Some(entry) = registry.windows.get(&hwnd) else {
        return 0;
    };
    let Some(name) = entry.class_name.as_deref() else {
        return 0;
    };
    write_c_string(vm, buf_ptr, name, max_len);
    name.len().min(max_len.saturating_sub(1)) as u32
}
