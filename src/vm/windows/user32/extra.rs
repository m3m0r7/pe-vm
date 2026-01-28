//! Additional User32 stubs for common GUI entry points.

use crate::vm::state::ThreadMessage;
use crate::vm::windows::user32::DLL_NAME;
use crate::vm::{Value, Vm};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

const WH_GETMESSAGE: u32 = 3;
const WSF_VISIBLE: u32 = 0x0001;
const UOI_FLAGS: u32 = 1;
const UOI_TYPE: u32 = 2;
const UOI_NAME: u32 = 5;

#[derive(Default)]
struct UserObjectFlags {
    inherit: u32,
    reserved: u32,
    flags: u32,
}

#[derive(Clone, Copy)]
struct HookEntry {
    id: u32,
    proc: u32,
    thread_id: u32,
}

fn hook_entries() -> &'static Mutex<BTreeMap<u32, HookEntry>> {
    static HOOKS: OnceLock<Mutex<BTreeMap<u32, HookEntry>>> = OnceLock::new();
    HOOKS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn window_station_handle() -> u32 {
    static HANDLE: OnceLock<u32> = OnceLock::new();
    *HANDLE.get_or_init(|| alloc_user_handle())
}

pub(crate) fn dispatch_getmessage_hooks(vm: &mut Vm, msg_ptr: u32, remove: u32) {
    if msg_ptr == 0 {
        return;
    }
    let hooks = hook_entries().lock().expect("user32 hooks");
    if hooks.is_empty() {
        return;
    }
    let entries: Vec<HookEntry> = hooks.values().copied().collect();
    drop(hooks);
    let tid = vm.thread_id();
    let remove_flag = if (remove & 0x0001) != 0 { 1 } else { 0 };
    for hook in entries {
        if hook.id != WH_GETMESSAGE {
            continue;
        }
        if hook.thread_id != 0 && hook.thread_id != tid {
            continue;
        }
        if hook.proc == 0 {
            continue;
        }
        if std::env::var("PE_VM_TRACE_HOOKS").is_ok() {
            eprintln!(
                "[pe_vm] WH_GETMESSAGE hook tid=0x{tid:08X} proc=0x{proc:08X} msg_ptr=0x{msg_ptr:08X} remove=0x{remove_flag:08X}",
                proc = hook.proc
            );
        }
        let args = [
            Value::U32(0), // HC_ACTION
            Value::U32(remove_flag),
            Value::U32(msg_ptr),
        ];
        let _ = vm.execute_at_with_stack(hook.proc, &args);
    }
}

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "AdjustWindowRectEx",
        crate::vm::stdcall_args(4),
        adjust_window_rect_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CallNextHookEx",
        crate::vm::stdcall_args(4),
        call_next_hook_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ChangeClipboardChain",
        crate::vm::stdcall_args(2),
        change_clipboard_chain,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CharNextExA",
        crate::vm::stdcall_args(2),
        char_next_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ClipCursor",
        crate::vm::stdcall_args(1),
        clip_cursor,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateCaret",
        crate::vm::stdcall_args(4),
        create_caret,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateCursor",
        crate::vm::stdcall_args(7),
        create_cursor,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateIconIndirect",
        crate::vm::stdcall_args(1),
        create_icon_indirect,
    );
    vm.register_import_stdcall(DLL_NAME, "DestroyCaret", crate::vm::stdcall_args(0), destroy_caret);
    vm.register_import_stdcall(
        DLL_NAME,
        "DestroyCursor",
        crate::vm::stdcall_args(1),
        destroy_cursor,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DestroyIcon",
        crate::vm::stdcall_args(1),
        destroy_icon,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DrawIconEx",
        crate::vm::stdcall_args(9),
        draw_icon_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "EnableMenuItem",
        crate::vm::stdcall_args(3),
        enable_menu_item,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FindWindowExW",
        crate::vm::stdcall_args(4),
        find_window_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FindWindowW",
        crate::vm::stdcall_args(2),
        find_window_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FlashWindowEx",
        crate::vm::stdcall_args(1),
        flash_window_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetAsyncKeyState",
        crate::vm::stdcall_args(1),
        get_async_key_state,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCaretBlinkTime",
        crate::vm::stdcall_args(0),
        get_caret_blink_time,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetClipboardFormatNameW",
        crate::vm::stdcall_args(3),
        get_clipboard_format_name_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetDoubleClickTime",
        crate::vm::stdcall_args(0),
        get_double_click_time,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetIconInfo",
        crate::vm::stdcall_args(2),
        get_icon_info,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetKeyboardLayout",
        crate::vm::stdcall_args(1),
        get_keyboard_layout,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetKeyboardLayoutList",
        crate::vm::stdcall_args(2),
        get_keyboard_layout_list,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetKeyboardState",
        crate::vm::stdcall_args(1),
        get_keyboard_state,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetLastInputInfo",
        crate::vm::stdcall_args(1),
        get_last_input_info,
    );
    vm.register_import_stdcall(DLL_NAME, "GetMenu", crate::vm::stdcall_args(1), get_menu);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetProcessWindowStation",
        crate::vm::stdcall_args(0),
        get_process_window_station,
    );
    vm.register_import_stdcall(DLL_NAME, "GetPropA", crate::vm::stdcall_args(2), get_prop_a);
    vm.register_import_stdcall(DLL_NAME, "GetPropW", crate::vm::stdcall_args(2), get_prop_w);
    vm.register_import_stdcall(
        DLL_NAME,
        "GetQueueStatus",
        crate::vm::stdcall_args(1),
        get_queue_status,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetSysColorBrush",
        crate::vm::stdcall_args(1),
        get_sys_color_brush,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetSystemMenu",
        crate::vm::stdcall_args(2),
        get_system_menu,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetUpdateRect",
        crate::vm::stdcall_args(3),
        get_update_rect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetUserObjectInformationW",
        crate::vm::stdcall_args(5),
        get_user_object_information_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowPlacement",
        crate::vm::stdcall_args(2),
        get_window_placement,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowRgn",
        crate::vm::stdcall_args(2),
        get_window_rgn,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetWindowThreadProcessId",
        crate::vm::stdcall_args(2),
        get_window_thread_process_id,
    );
    vm.register_import_stdcall(DLL_NAME, "HideCaret", crate::vm::stdcall_args(1), hide_caret);
    vm.register_import_stdcall(DLL_NAME, "IsIconic", crate::vm::stdcall_args(1), is_iconic);
    vm.register_import_stdcall(
        DLL_NAME,
        "IsWindowVisible",
        crate::vm::stdcall_args(1),
        is_window_visible,
    );
    vm.register_import_stdcall(DLL_NAME, "IsZoomed", crate::vm::stdcall_args(1), is_zoomed);
    vm.register_import_stdcall(
        DLL_NAME,
        "LoadIconW",
        crate::vm::stdcall_args(2),
        load_icon_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "LoadImageW",
        crate::vm::stdcall_args(6),
        load_image_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "MapVirtualKeyW",
        crate::vm::stdcall_args(2),
        map_virtual_key_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "MessageBeep",
        crate::vm::stdcall_args(1),
        message_beep,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "MsgWaitForMultipleObjectsEx",
        crate::vm::stdcall_args(5),
        msg_wait_for_multiple_objects_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PeekMessageW",
        crate::vm::stdcall_args(5),
        peek_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PostMessageW",
        crate::vm::stdcall_args(4),
        post_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterClipboardFormatW",
        crate::vm::stdcall_args(1),
        register_clipboard_format_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterWindowMessageW",
        crate::vm::stdcall_args(1),
        register_window_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ScrollWindowEx",
        crate::vm::stdcall_args(8),
        scroll_window_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetCaretBlinkTime",
        crate::vm::stdcall_args(1),
        set_caret_blink_time,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetCaretPos",
        crate::vm::stdcall_args(2),
        set_caret_pos,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetClipboardViewer",
        crate::vm::stdcall_args(1),
        set_clipboard_viewer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetCursorPos",
        crate::vm::stdcall_args(2),
        set_cursor_pos,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetDoubleClickTime",
        crate::vm::stdcall_args(1),
        set_double_click_time,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetMenuItemInfoW",
        crate::vm::stdcall_args(4),
        set_menu_item_info_w,
    );
    vm.register_import_stdcall(DLL_NAME, "SetPropA", crate::vm::stdcall_args(3), set_prop_a);
    vm.register_import_stdcall(DLL_NAME, "SetPropW", crate::vm::stdcall_args(3), set_prop_w);
    vm.register_import_stdcall(
        DLL_NAME,
        "RemovePropA",
        crate::vm::stdcall_args(2),
        remove_prop_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RemovePropW",
        crate::vm::stdcall_args(2),
        remove_prop_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowPlacement",
        crate::vm::stdcall_args(2),
        set_window_placement,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowTextW",
        crate::vm::stdcall_args(2),
        set_window_text_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetWindowsHookExW",
        crate::vm::stdcall_args(4),
        set_windows_hook_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SystemParametersInfoW",
        crate::vm::stdcall_args(4),
        system_parameters_info_w,
    );
    vm.register_import_stdcall(DLL_NAME, "ToAscii", crate::vm::stdcall_args(5), to_ascii);
    vm.register_import_stdcall(DLL_NAME, "ToUnicode", crate::vm::stdcall_args(6), to_unicode);
    vm.register_import_stdcall(
        DLL_NAME,
        "TrackPopupMenuEx",
        crate::vm::stdcall_args(6),
        track_popup_menu_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "UnhookWindowsHookEx",
        crate::vm::stdcall_args(1),
        unhook_windows_hook_ex,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "UnregisterClassW",
        crate::vm::stdcall_args(2),
        unregister_class_w,
    );
    vm.register_import_stdcall(DLL_NAME, "UpdateWindow", crate::vm::stdcall_args(1), update_window);
    vm.register_import_stdcall(
        DLL_NAME,
        "ValidateRgn",
        crate::vm::stdcall_args(2),
        validate_rgn,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WindowFromPoint",
        crate::vm::stdcall_args(2),
        window_from_point,
    );
}

fn adjust_window_rect_ex(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (rect_ptr, _style, _menu, _ex_style) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if rect_ptr == 0 {
        return 0;
    }
    let left = vm.read_u32(rect_ptr).unwrap_or(0);
    let top = vm.read_u32(rect_ptr + 4).unwrap_or(0);
    let right = vm.read_u32(rect_ptr + 8).unwrap_or(0);
    let bottom = vm.read_u32(rect_ptr + 12).unwrap_or(0);
    let _ = vm.write_u32(rect_ptr, left);
    let _ = vm.write_u32(rect_ptr + 4, top);
    let _ = vm.write_u32(rect_ptr + 8, right);
    let _ = vm.write_u32(rect_ptr + 12, bottom);
    1
}

fn call_next_hook_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hook, _code, _wparam, _lparam) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    0
}

fn change_clipboard_chain(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _next) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn char_next_ex_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (code_page, ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    if ptr == 0 {
        return 0;
    }
    let byte = _vm.read_u8(ptr).unwrap_or(0);
    if code_page == 932 && is_shift_jis_lead(byte) {
        ptr.wrapping_add(2)
    } else {
        ptr.wrapping_add(1)
    }
}

fn clip_cursor(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_rect_ptr,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn create_caret(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _bitmap, _width, _height) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    1
}

fn create_cursor(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_inst, _x, _y, _w, _h, _and, _xor) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    alloc_user_handle()
}

fn create_icon_indirect(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_iconinfo,) = vm_args!(_vm, _stack_ptr; u32);
    alloc_user_handle()
}

fn destroy_caret(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn destroy_cursor(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_cursor,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn destroy_icon(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_icon,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn draw_icon_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hdc, _x, _y, _icon, _cx, _cy, _step, _brush, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32);
    1
}

fn enable_menu_item(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_menu, _item, _enable) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    0
}

fn find_window_ex_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_parent, _child_after, _class, _name) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    0
}

fn find_window_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_class, _name) = vm_args!(_vm, _stack_ptr; u32, u32);
    0
}

fn flash_window_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_info_ptr,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn get_async_key_state(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_vkey,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn get_caret_blink_time(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    500
}

fn get_clipboard_format_name_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_format, buf_ptr, buf_len) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if buf_ptr == 0 || buf_len == 0 {
        return 0;
    }
    let _ = vm.write_u16(buf_ptr, 0);
    0
}

fn get_double_click_time(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    500
}

fn get_icon_info(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_icon, info_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if info_ptr != 0 {
        let _ = vm.memset(info_ptr, 0, 20);
    }
    1
}

fn get_keyboard_layout(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_thread,) = vm_args!(_vm, _stack_ptr; u32);
    0x0409
}

fn get_keyboard_layout_list(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (count, list_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if list_ptr != 0 && count > 0 {
        let _ = vm.write_u32(list_ptr, 0x0409);
        1
    } else {
        1
    }
}

fn get_keyboard_state(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (state_ptr,) = vm_args!(vm, stack_ptr; u32);
    if state_ptr == 0 {
        return 0;
    }
    let _ = vm.memset(state_ptr, 0, 256);
    1
}

fn get_last_input_info(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (info_ptr,) = vm_args!(vm, stack_ptr; u32);
    if info_ptr == 0 {
        return 0;
    }
    let _ = vm.write_u32(info_ptr + 4, 0);
    1
}

fn get_menu(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn get_process_window_station(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    window_station_handle()
}

#[derive(Hash, Eq, PartialEq, Clone)]
enum PropKey {
    Atom(u16),
    Name(String),
}

fn window_props() -> &'static Mutex<HashMap<(u32, PropKey), u32>> {
    static PROPS: OnceLock<Mutex<HashMap<(u32, PropKey), u32>>> = OnceLock::new();
    PROPS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn prop_key_from_ptr(vm: &Vm, name_ptr: u32, wide: bool) -> Option<PropKey> {
    if name_ptr == 0 {
        return None;
    }
    if name_ptr & 0xFFFF_0000 == 0 {
        return Some(PropKey::Atom((name_ptr & 0xFFFF) as u16));
    }
    let name = if wide {
        read_wide_or_utf16le_str!(vm, name_ptr)
    } else {
        read_str_arg!(vm, name_ptr)
    };
    if name.is_empty() {
        None
    } else {
        Some(PropKey::Name(name))
    }
}

fn get_prop_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd, name_ptr) = vm_args!(_vm, _stack_ptr; u32, u32);
    let Some(key) = prop_key_from_ptr(_vm, name_ptr, true) else {
        return 0;
    };
    let props = window_props().lock().expect("window props");
    props.get(&(hwnd, key)).copied().unwrap_or(0)
}

fn get_prop_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, name_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let Some(key) = prop_key_from_ptr(vm, name_ptr, false) else {
        return 0;
    };
    let props = window_props().lock().expect("window props");
    props.get(&(hwnd, key)).copied().unwrap_or(0)
}

fn get_queue_status(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    const QS_ALLINPUT: u32 = 0x04FF;
    let (flags,) = vm_args!(_vm, _stack_ptr; u32);
    if !_vm.has_thread_messages(_vm.thread_id()) {
        return 0;
    }
    let mut status = flags & QS_ALLINPUT;
    if status == 0 {
        status = QS_ALLINPUT;
    }
    (status << 16) | status
}

fn get_sys_color_brush(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_index,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn get_system_menu(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _revert) = vm_args!(_vm, _stack_ptr; u32, u32);
    0
}

fn get_update_rect(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hwnd, rect_ptr, _erase) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if rect_ptr != 0 {
        let _ = vm.memset(rect_ptr, 0, 16);
    }
    0
}

fn get_user_object_information_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_handle, _index, _info_ptr, _info_len, return_len_ptr) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    let handle = _handle;
    let index = _index;
    let info_ptr = _info_ptr;
    let info_len = _info_len;
    let mut required = 0u32;
    if handle == 0 {
        if return_len_ptr != 0 {
            let _ = _vm.write_u32(return_len_ptr, 0);
        }
        return 0;
    }

    match index {
        UOI_FLAGS => {
            required = 12;
            if return_len_ptr != 0 {
                let _ = _vm.write_u32(return_len_ptr, required);
            }
            if info_ptr == 0 || info_len < required {
                return 0;
            }
            let flags = UserObjectFlags {
                inherit: 0,
                reserved: 0,
                flags: WSF_VISIBLE,
            };
            let _ = _vm.write_u32(info_ptr, flags.inherit);
            let _ = _vm.write_u32(info_ptr + 4, flags.reserved);
            let _ = _vm.write_u32(info_ptr + 8, flags.flags);
            1
        }
        UOI_TYPE | UOI_NAME => {
            let name = if index == UOI_TYPE { "WindowStation" } else { "WinSta0" };
            let required_chars = name.encode_utf16().count() + 1;
            required = (required_chars * 2) as u32;
            if return_len_ptr != 0 {
                let _ = _vm.write_u32(return_len_ptr, required);
            }
            if info_ptr == 0 || info_len < required {
                return 0;
            }
            for (idx, unit) in name.encode_utf16().enumerate() {
                let _ = _vm.write_u16(info_ptr + (idx as u32) * 2, unit);
            }
            let _ = _vm.write_u16(info_ptr + (required_chars as u32 - 1) * 2, 0);
            1
        }
        _ => {
            if return_len_ptr != 0 {
                let _ = _vm.write_u32(return_len_ptr, required);
            }
            0
        }
    }
}

fn get_window_placement(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hwnd, placement_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if placement_ptr != 0 {
        let _ = vm.memset(placement_ptr, 0, 44);
    }
    1
}

fn get_window_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _rgn) = vm_args!(_vm, _stack_ptr; u32, u32);
    0
}

fn get_window_thread_process_id(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hwnd, pid_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if pid_ptr != 0 {
        let _ = vm.write_u32(pid_ptr, vm.process_id());
    }
    if let Some(thread_id) = crate::vm::windows::user32::window::window_thread_for_hwnd(_hwnd) {
        return thread_id;
    }
    vm.thread_id()
}

fn hide_caret(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn is_iconic(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn is_window_visible(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    (hwnd != 0) as u32
}

fn is_zoomed(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn load_icon_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_inst, _name) = vm_args!(_vm, _stack_ptr; u32, u32);
    alloc_user_handle()
}

fn load_image_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_inst, _name, _type, _cx, _cy, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32);
    alloc_user_handle()
}

fn map_virtual_key_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (code, _map) = vm_args!(_vm, _stack_ptr; u32, u32);
    code
}

fn message_beep(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_type,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn msg_wait_for_multiple_objects_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    const WAIT_OBJECT_0: u32 = 0x0000_0000;
    const WAIT_TIMEOUT: u32 = 0x0000_0102;
    const INFINITE: u32 = 0xFFFF_FFFF;
    const MWMO_WAITALL: u32 = 0x0001;

    let (count, handles_ptr, timeout, _mask, flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    let tid = _vm.thread_id();
    let mut timeout = timeout;
    if timeout == INFINITE && count == 0 {
        let poll_ms = std::env::var("PE_VM_MSGWAIT_POLL_MS")
            .ok()
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(10);
        if poll_ms > 0 {
            timeout = poll_ms;
        }
    }
    let input_available = (flags & 0x0004) != 0; // MWMO_INPUTAVAILABLE
    let inject_input = std::env::var("PE_VM_MSGWAIT_WAKE").is_ok();
    if inject_input && count == 0 && input_available && !_vm.has_thread_messages(tid) {
        let hwnd = crate::vm::windows::user32::window::window_for_thread(tid).unwrap_or(0);
        let msg = if hwnd != 0 { 0x0401 } else { 0 };
        _vm.queue_thread_message(ThreadMessage {
            thread_id: tid,
            hwnd,
            msg,
            wparam: 0,
            lparam: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        });
        _vm.set_thread_waiting(tid, false);
        if std::env::var("PE_VM_TRACE_MSG").is_ok() {
            eprintln!(
                "[pe_vm] MsgWaitForMultipleObjectsEx immediate input tid=0x{tid:08X} msg=0x{msg:04X} hwnd=0x{hwnd:08X}"
            );
        }
        return WAIT_OBJECT_0;
    }
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        let ret_addr = _vm.read_u32(_stack_ptr).unwrap_or(0);
        eprintln!(
            "[pe_vm] MsgWaitForMultipleObjectsEx tid=0x{tid:08X} count={count} timeout=0x{timeout:08X} mask=0x{mask:08X} flags=0x{flags:08X} ret=0x{ret_addr:08X}",
            mask = _mask
        );
    }
    let wait_all = (flags & MWMO_WAITALL) != 0;

    let check_handles = |vm: &mut Vm| -> Option<u32> {
        if count == 0 || handles_ptr == 0 {
            return None;
        }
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

    _vm.set_thread_waiting(tid, true);
    let mut result = {
        let start = crate::vm::windows::kernel32::tick_count_millis();
        loop {
            _vm.pump_timers();
            if _vm.has_thread_messages(_vm.thread_id()) {
                break WAIT_OBJECT_0.wrapping_add(count);
            }
            if let Some(result) = check_handles(_vm) {
                break result;
            }
            if timeout == 0 {
                let _ = _vm.run_pending_threads_allow_nested();
                _vm.pump_timers();
                if _vm.has_thread_messages(_vm.thread_id()) {
                    break WAIT_OBJECT_0.wrapping_add(count);
                }
                if let Some(result) = check_handles(_vm) {
                    break result;
                }
                break WAIT_TIMEOUT;
            }
            let _ = _vm.run_pending_threads_allow_nested();
            _vm.pump_timers();
            if _vm.has_thread_messages(_vm.thread_id()) {
                break WAIT_OBJECT_0.wrapping_add(count);
            }
            if timeout != INFINITE {
                let now = crate::vm::windows::kernel32::tick_count_millis();
                if now.saturating_sub(start) >= timeout as u64 {
                    break WAIT_TIMEOUT;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    if result == WAIT_TIMEOUT && count == 0 {
        let input_available = (flags & 0x0004) != 0; // MWMO_INPUTAVAILABLE
        if inject_input && input_available {
            let hwnd = crate::vm::windows::user32::window::window_for_thread(tid).unwrap_or(0);
            let msg = if hwnd != 0 { 0x0401 } else { 0 };
            _vm.queue_thread_message(ThreadMessage {
                thread_id: tid,
                hwnd,
                msg,
                wparam: 0,
                lparam: 0,
                time: 0,
                pt_x: 0,
                pt_y: 0,
            });
            result = WAIT_OBJECT_0;
        } else if inject_input {
            if let Some(hwnd) = crate::vm::windows::user32::window::window_for_thread(tid) {
                _vm.queue_thread_message(ThreadMessage {
                    thread_id: tid,
                    hwnd,
                    msg: 0x0401,
                    wparam: 0,
                    lparam: 0,
                    time: 0,
                    pt_x: 0,
                    pt_y: 0,
                });
            }
        }
    }
    _vm.set_thread_waiting(tid, false);
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] MsgWaitForMultipleObjectsEx result=0x{result:08X} tid=0x{tid:08X}"
        );
    }
    result
}

fn peek_message_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (msg_ptr, hwnd, min_msg, max_msg, remove) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if msg_ptr == 0 {
        return 0;
    }
    vm.pump_timers();
    if let Some(mut message) = vm.pop_thread_message(vm.thread_id(), hwnd, min_msg, max_msg) {
        if message.time == 0 {
            message.time = message_time_millis();
        }
        if std::env::var("PE_VM_TRACE_MSG").is_ok() {
            eprintln!(
                "[pe_vm] PeekMessageW tid=0x{tid:08X} hwnd_filter=0x{hwnd:08X} msg=0x{msg:04X} msg_hwnd=0x{msg_hwnd:08X} wparam=0x{wparam:08X} lparam=0x{lparam:08X} remove=0x{remove:08X}",
                tid = vm.thread_id(),
                msg = message.msg,
                msg_hwnd = message.hwnd,
                wparam = message.wparam,
                lparam = message.lparam
            );
        }
        write_message(vm, msg_ptr, message);
        dispatch_getmessage_hooks(vm, msg_ptr, remove);
        if (remove & 0x0001) == 0 {
            vm.thread_messages.push_front(message);
        }
        1
    } else {
        let _ = vm.memset(msg_ptr, 0, 28);
        0
    }
}

fn post_message_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, msg, wparam, lparam) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let thread_id = crate::vm::windows::user32::window::window_thread_for_hwnd(hwnd)
        .unwrap_or_else(|| vm.thread_id());
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] PostMessageW tid=0x{tid:08X} hwnd=0x{hwnd:08X} msg=0x{msg:04X} wparam=0x{wparam:08X} lparam=0x{lparam:08X} dst_tid=0x{thread_id:08X}",
            tid = vm.thread_id(),
        );
    }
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

fn register_clipboard_format_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_name,) = vm_args!(_vm, _stack_ptr; u32);
    static NEXT: AtomicU32 = AtomicU32::new(0xC000);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn register_window_message_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_name,) = vm_args!(_vm, _stack_ptr; u32);
    static NEXT: AtomicU32 = AtomicU32::new(0xC000);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn scroll_window_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _dx, _dy, _scroll, _clip, _rgn, _update, _flags) =
        vm_args!(_vm, _stack_ptr; u32, i32, i32, u32, u32, u32, u32, u32);
    1
}

fn set_caret_blink_time(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_time,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn set_caret_pos(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_x, _y) = vm_args!(_vm, _stack_ptr; i32, i32);
    1
}

fn set_clipboard_viewer(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn set_cursor_pos(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_x, _y) = vm_args!(_vm, _stack_ptr; i32, i32);
    1
}

fn set_double_click_time(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_time,) = vm_args!(_vm, _stack_ptr; u32);
    1
}

fn set_menu_item_info_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_menu, _item, _by_pos, _info) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    1
}

fn set_prop_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd, name_ptr, data) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    let Some(key) = prop_key_from_ptr(_vm, name_ptr, true) else {
        return 0;
    };
    let mut props = window_props().lock().expect("window props");
    props.insert((hwnd, key), data);
    1
}

fn set_prop_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, name_ptr, data) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let Some(key) = prop_key_from_ptr(vm, name_ptr, false) else {
        return 0;
    };
    let mut props = window_props().lock().expect("window props");
    props.insert((hwnd, key), data);
    1
}

fn remove_prop_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, name_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let Some(key) = prop_key_from_ptr(vm, name_ptr, true) else {
        return 0;
    };
    let mut props = window_props().lock().expect("window props");
    props.remove(&(hwnd, key)).unwrap_or(0)
}

fn remove_prop_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, name_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let Some(key) = prop_key_from_ptr(vm, name_ptr, false) else {
        return 0;
    };
    let mut props = window_props().lock().expect("window props");
    props.remove(&(hwnd, key)).unwrap_or(0)
}

fn set_window_placement(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _placement) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn set_window_text_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _text) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn set_windows_hook_ex_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (id, proc, _inst, thread_id) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    if proc == 0 {
        return 0;
    }
    let handle = alloc_user_handle();
    let mut hooks = hook_entries().lock().expect("user32 hooks");
    hooks.insert(
        handle,
        HookEntry {
            id,
            proc,
            thread_id,
        },
    );
    if std::env::var("PE_VM_TRACE_HOOKS").is_ok() || std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] SetWindowsHookExW handle=0x{handle:08X} id=0x{id:08X} proc=0x{proc:08X} thread=0x{thread_id:08X}"
        );
    }
    handle
}

fn system_parameters_info_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    const SPI_GETNONCLIENTMETRICS: u32 = 0x0029;
    const SPI_GETICONTITLELOGFONT: u32 = 0x001F;
    const SPI_GETICONMETRICS: u32 = 0x002D;
    const SPI_GETWORKAREA: u32 = 0x0030;
    const SPI_GETFONTSMOOTHING: u32 = 0x004A;
    const SPI_GETFONTSMOOTHINGTYPE: u32 = 0x200A;
    const SPI_GETCLEARTYPE: u32 = 0x1048;
    const SPI_GETDRAGFULLWINDOWS: u32 = 0x0026;

    let (action, param, data, _flags) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_SYSINFO").is_ok() {
        eprintln!(
            "[pe_vm] SystemParametersInfoW action=0x{action:04X} param=0x{param:08X} data=0x{data:08X}"
        );
    }
    if data == 0 {
        return 0;
    }

    let zero = |vm: &mut Vm, len: u32| {
        if len > 0 {
            let _ = vm.memset(data, 0, len as usize);
        }
    };

    let write_u32 = |vm: &mut Vm, offset: u32, size: u32, value: u32| {
        if size == 0 || offset.saturating_add(4) > size {
            return;
        }
        let _ = vm.write_u32(data.wrapping_add(offset), value);
    };

    let write_logfont = |vm: &mut Vm, offset: u32, size: u32, face: &str| {
        const LOGFONTW_SIZE: u32 = 92;
        if size == 0 || offset.saturating_add(LOGFONTW_SIZE) > size {
            return;
        }
        let base = data.wrapping_add(offset);
        let height: i32 = -16;
        let weight: u32 = 400;
        let italic: u8 = 0;
        let charset: u8 = 1;
        let _ = vm.write_u32(base, height as u32);
        let _ = vm.write_u32(base + 4, 0);
        let _ = vm.write_u32(base + 8, 0);
        let _ = vm.write_u32(base + 12, 0);
        let _ = vm.write_u32(base + 16, weight);
        let _ = vm.write_u8(base + 20, italic);
        let _ = vm.write_u8(base + 21, 0);
        let _ = vm.write_u8(base + 22, 0);
        let _ = vm.write_u8(base + 23, charset);
        let _ = vm.write_u8(base + 24, 0);
        let _ = vm.write_u8(base + 25, 0);
        let _ = vm.write_u8(base + 26, 0);
        let _ = vm.write_u8(base + 27, 0);
        let mut units: Vec<u16> = face.encode_utf16().collect();
        if units.len() > 32 {
            units.truncate(32);
        }
        for idx in 0..32 {
            let unit = units.get(idx).copied().unwrap_or(0);
            let _ = vm.write_u16(base + 28 + (idx as u32) * 2, unit);
        }
    };

    match action {
        SPI_GETNONCLIENTMETRICS => {
            let size = if param > 0 {
                param
            } else {
                _vm.read_u32(data).unwrap_or(0)
            };
            zero(_vm, size);
            write_u32(_vm, 0, size, size);
            write_u32(_vm, 4, size, 1); // iBorderWidth
            write_u32(_vm, 8, size, 16); // iScrollWidth
            write_u32(_vm, 12, size, 16); // iScrollHeight
            write_u32(_vm, 16, size, 18); // iCaptionWidth
            write_u32(_vm, 20, size, 18); // iCaptionHeight
            write_logfont(_vm, 24, size, "Arial");
            write_u32(_vm, 116, size, 16); // iSmCaptionWidth
            write_u32(_vm, 120, size, 16); // iSmCaptionHeight
            write_logfont(_vm, 124, size, "Arial");
            write_u32(_vm, 216, size, 18); // iMenuWidth
            write_u32(_vm, 220, size, 18); // iMenuHeight
            write_logfont(_vm, 224, size, "Arial");
            write_logfont(_vm, 316, size, "Arial");
            write_logfont(_vm, 408, size, "Arial");
            write_u32(_vm, 500, size, 0); // iPaddedBorderWidth (Vista+)
            1
        }
        SPI_GETICONTITLELOGFONT => {
            zero(_vm, 92);
            write_logfont(_vm, 0, 92, "Arial");
            1
        }
        SPI_GETICONMETRICS => {
            let size = if param > 0 {
                param
            } else {
                _vm.read_u32(data).unwrap_or(0)
            };
            zero(_vm, size);
            write_u32(_vm, 0, size, size);
            write_u32(_vm, 4, size, 32);
            write_u32(_vm, 8, size, 32);
            write_u32(_vm, 12, size, 1);
            write_logfont(_vm, 16, size, "Arial");
            1
        }
        SPI_GETWORKAREA => {
            zero(_vm, 16);
            let _ = _vm.write_u32(data, 0);
            let _ = _vm.write_u32(data + 4, 0);
            let _ = _vm.write_u32(data + 8, 1024);
            let _ = _vm.write_u32(data + 12, 768);
            1
        }
        SPI_GETFONTSMOOTHING | SPI_GETCLEARTYPE | SPI_GETDRAGFULLWINDOWS => {
            let _ = _vm.write_u32(data, 1);
            1
        }
        SPI_GETFONTSMOOTHINGTYPE => {
            let _ = _vm.write_u32(data, 2); // FE_FONTSMOOTHINGCLEARTYPE
            1
        }
        _ => {
            if param > 0 {
                zero(_vm, param);
                let _ = _vm.write_u32(data, 0);
            }
            1
        }
    }
}

fn to_ascii(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_vkey, _scan, _state, _chars, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    0
}

fn to_unicode(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_vkey, _scan, _state, _buf, _cch, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32);
    0
}

fn track_popup_menu_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_menu, _flags, _x, _y, _hwnd, _params) =
        vm_args!(_vm, _stack_ptr; u32, u32, i32, i32, u32, u32);
    0
}

fn unhook_windows_hook_ex(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hook,) = vm_args!(_vm, _stack_ptr; u32);
    let mut hooks = hook_entries().lock().expect("user32 hooks");
    hooks.remove(&_hook).is_some() as u32
}

fn unregister_class_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_name, _inst) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn update_window(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    if hwnd != 0 {
        let thread_id =
            crate::vm::windows::user32::window::window_thread_for_hwnd(hwnd).unwrap_or_else(|| {
                _vm.thread_id()
            });
        _vm.queue_thread_message(ThreadMessage {
            thread_id,
            hwnd,
            msg: 0x000F, // WM_PAINT
            wparam: 0,
            lparam: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        });
    }
    1
}

fn validate_rgn(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _rgn) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn window_from_point(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_x, _y) = vm_args!(_vm, _stack_ptr; u32, u32);
    0
}

fn alloc_user_handle() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(0x8000_0000);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn write_message(vm: &mut Vm, msg_ptr: u32, message: ThreadMessage) {
    let _ = vm.write_u32(msg_ptr, message.hwnd);
    let _ = vm.write_u32(msg_ptr + 4, message.msg);
    let _ = vm.write_u32(msg_ptr + 8, message.wparam);
    let _ = vm.write_u32(msg_ptr + 12, message.lparam);
    let _ = vm.write_u32(msg_ptr + 16, message.time);
    let _ = vm.write_u32(msg_ptr + 20, message.pt_x as u32);
    let _ = vm.write_u32(msg_ptr + 24, message.pt_y as u32);
}

fn message_time_millis() -> u32 {
    crate::vm::windows::kernel32::tick_count_millis() as u32
}

fn is_shift_jis_lead(byte: u8) -> bool {
    (0x81..=0x9F).contains(&byte) || (0xE0..=0xFC).contains(&byte)
}
