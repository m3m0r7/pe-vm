//! Miscellaneous User32 helpers.

use crate::vm::state::ThreadMessage;
use crate::vm::windows::gdi32;
use crate::vm::windows::user32::DLL_NAME;
use crate::vm::{Value, Vm};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Default)]
struct WindowState {
    enabled: bool,
}

const WM_QUIT: u32 = 0x0012;

fn window_states() -> &'static Mutex<HashMap<u32, WindowState>> {
    static STATES: OnceLock<Mutex<HashMap<u32, WindowState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn set_window_enabled_state(hwnd: u32, enabled: bool) {
    if hwnd == 0 {
        return;
    }
    let mut states = window_states().lock().expect("window states");
    let state = states.entry(hwnd).or_insert_with(|| WindowState { enabled: true });
    state.enabled = enabled;
}

pub(super) fn window_enabled_state(hwnd: u32) -> bool {
    if hwnd == 0 {
        return false;
    }
    let states = window_states().lock().expect("window states");
    states.get(&hwnd).map(|state| state.enabled).unwrap_or(true)
}

fn enable_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, enable) = vm_args!(vm, stack_ptr; u32, u32);
    if hwnd == 0 {
        return 1;
    }
    let prev_enabled = window_enabled_state(hwnd);
    set_window_enabled_state(hwnd, enable != 0);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] EnableWindow hwnd=0x{hwnd:08X} enable={} prev={}",
            enable != 0,
            prev_enabled
        );
    }
    prev_enabled as u32
}

fn is_window_enabled(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    let enabled = window_enabled_state(hwnd);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] IsWindowEnabled hwnd=0x{hwnd:08X} -> {}",
            enabled
        );
    }
    enabled as u32
}

// Register smaller helpers that don't warrant their own module.
pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "EnableWindow",
        crate::vm::stdcall_args(2),
        enable_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "IsWindowEnabled",
        crate::vm::stdcall_args(1),
        is_window_enabled,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CharNextA",
        crate::vm::stdcall_args(1),
        char_next_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CharNextW",
        crate::vm::stdcall_args(1),
        char_next_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CharUpperA",
        crate::vm::stdcall_args(1),
        char_upper_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CharLowerA",
        crate::vm::stdcall_args(1),
        char_lower_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CharToOemA",
        crate::vm::stdcall_args(2),
        char_to_oem_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PostThreadMessageA",
        crate::vm::stdcall_args(4),
        post_thread_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PostThreadMessageW",
        crate::vm::stdcall_args(4),
        post_thread_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetMessageA",
        crate::vm::stdcall_args(4),
        get_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetMessageW",
        crate::vm::stdcall_args(4),
        get_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TranslateMessage",
        crate::vm::stdcall_args(1),
        translate_message,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TranslateAcceleratorW",
        crate::vm::stdcall_args(3),
        translate_accelerator_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DispatchMessageA",
        crate::vm::stdcall_args(1),
        dispatch_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DispatchMessageW",
        crate::vm::stdcall_args(1),
        dispatch_message_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PostQuitMessage",
        crate::vm::stdcall_args(1),
        post_quit_message,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WaitMessage",
        crate::vm::stdcall_args(0),
        wait_message,
    );
    vm.register_import_stdcall(DLL_NAME, "SetTimer", crate::vm::stdcall_args(4), set_timer);
    vm.register_import_stdcall(
        DLL_NAME,
        "KillTimer",
        crate::vm::stdcall_args(2),
        kill_timer,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "LoadImageA",
        crate::vm::stdcall_args(6),
        load_image_a,
    );
}

fn char_next_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr == 0 {
        return 0;
    }
    let byte = vm.read_u8(ptr).unwrap_or(0);
    if is_shift_jis_lead(byte) {
        ptr.wrapping_add(2)
    } else {
        ptr.wrapping_add(1)
    }
}

fn char_next_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr == 0 {
        return 0;
    }
    ptr.wrapping_add(2)
}

fn char_upper_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (value,) = vm_args!(vm, stack_ptr; u32);
    if value <= 0xFFFF {
        let mut ch = (value & 0xFF) as u8;
        if ch.is_ascii_lowercase() {
            ch = ch.to_ascii_uppercase();
        }
        return ch as u32;
    }
    let byte = vm.read_u8(value).unwrap_or(0);
    let upper = if byte.is_ascii_lowercase() {
        byte.to_ascii_uppercase()
    } else {
        byte
    };
    let _ = vm.write_u8(value, upper);
    value
}

fn char_lower_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (value,) = vm_args!(vm, stack_ptr; u32);
    if value <= 0xFFFF {
        let mut ch = (value & 0xFF) as u8;
        if ch.is_ascii_uppercase() {
            ch = ch.to_ascii_lowercase();
        }
        return ch as u32;
    }
    let byte = vm.read_u8(value).unwrap_or(0);
    let lower = if byte.is_ascii_uppercase() {
        byte.to_ascii_lowercase()
    } else {
        byte
    };
    let _ = vm.write_u8(value, lower);
    value
}

fn char_to_oem_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (src_ptr, dst_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if src_ptr == 0 || dst_ptr == 0 {
        return 0;
    }
    let mut bytes = Vec::new();
    let mut cursor = src_ptr;
    for _ in 0..0x10000 {
        let value = vm.read_u8(cursor).unwrap_or(0);
        bytes.push(value);
        cursor = cursor.wrapping_add(1);
        if value == 0 {
            break;
        }
    }
    let _ = vm.write_bytes(dst_ptr, &bytes);
    1
}

fn post_thread_message_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (thread_id, msg, wparam, lparam) = vm_args!(_vm, _stack_ptr; u32, u32, u32, u32);
    queue_thread_message(_vm, thread_id, 0, msg, wparam, lparam);
    1
}

fn post_thread_message_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    post_thread_message_a(_vm, _stack_ptr)
}

fn get_message_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (msg_ptr, hwnd, min_msg, max_msg) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if msg_ptr == 0 {
        return 0;
    }
    let tid = vm.thread_id();
    vm.pump_timers();
    if let Some(mut message) = vm.pop_thread_message(vm.thread_id(), hwnd, min_msg, max_msg) {
        if message.time == 0 {
            message.time = message_time_millis();
        }
        write_message(vm, msg_ptr, message);
        crate::vm::windows::user32::extra::dispatch_getmessage_hooks(vm, msg_ptr, 1);
        if message.msg == WM_QUIT {
            return 0;
        }
        return 1;
    }
    if vm.scheduler_active {
        let _ = vm.write_bytes(msg_ptr, &[0u8; 28]);
        std::thread::sleep(Duration::from_millis(1));
        return 1;
    }
    vm.set_thread_waiting(tid, true);
    let result = loop {
        let _ = vm.run_pending_threads_allow_nested();
        vm.pump_timers();
        if let Some(mut message) = vm.pop_thread_message(vm.thread_id(), hwnd, min_msg, max_msg) {
            if message.time == 0 {
                message.time = message_time_millis();
            }
            write_message(vm, msg_ptr, message);
            crate::vm::windows::user32::extra::dispatch_getmessage_hooks(vm, msg_ptr, 1);
            if message.msg == WM_QUIT {
                break 0;
            }
            break 1;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    vm.set_thread_waiting(tid, false);
    result
}

fn get_message_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    get_message_a(vm, stack_ptr)
}

fn wait_message(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    if vm.has_thread_messages(vm.thread_id()) {
        return 1;
    }
    let tid = vm.thread_id();
    vm.set_thread_waiting(tid, true);
    let result = loop {
        vm.pump_timers();
        if vm.has_thread_messages(vm.thread_id()) {
            break 1;
        }
        let _ = vm.run_pending_threads_allow_nested();
        if vm.has_thread_messages(vm.thread_id()) {
            break 1;
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    vm.set_thread_waiting(tid, false);
    result
}

fn translate_message(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn translate_accelerator_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn dispatch_message_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (msg_ptr,) = vm_args!(_vm, _stack_ptr; u32);
    if msg_ptr == 0 {
        return 0;
    }
    let hwnd = _vm.read_u32(msg_ptr).unwrap_or(0);
    let msg = _vm.read_u32(msg_ptr + 4).unwrap_or(0);
    let wparam = _vm.read_u32(msg_ptr + 8).unwrap_or(0);
    let lparam = _vm.read_u32(msg_ptr + 12).unwrap_or(0);
    let trace_msg = std::env::var("PE_VM_TRACE_MSG").is_ok();
    if trace_msg {
        eprintln!(
            "[pe_vm] DispatchMessageA tid=0x{tid:08X} hwnd=0x{hwnd:08X} msg=0x{msg:04X} wparam=0x{wparam:08X} lparam=0x{lparam:08X}",
            tid = _vm.thread_id(),
        );
    }
    if let Some(result) =
        crate::vm::windows::user32::window::dispatch_control_message(
            _vm, hwnd, msg, wparam, lparam,
        )
    {
        return result;
    }
    if let Some(result) =
        crate::vm::windows::user32::window::dispatch_dialog_message(
            _vm, hwnd, msg, wparam, lparam,
        )
    {
        return result;
    }
    if let Some(proc) = crate::vm::windows::user32::window::window_proc_for_hwnd(hwnd) {
        let in_vm = proc != 0 && _vm.contains_addr(proc);
        if trace_msg {
            eprintln!(
                "[pe_vm] DispatchMessageA wndproc=0x{proc:08X} in_vm={in_vm}"
            );
        }
        if in_vm {
            let args = [
                Value::U32(hwnd),
                Value::U32(msg),
                Value::U32(wparam),
                Value::U32(lparam),
            ];
            return _vm.execute_at_with_stack(proc, &args).unwrap_or(0);
        }
    } else if trace_msg {
        eprintln!("[pe_vm] DispatchMessageA wndproc missing");
    }
    0
}

fn dispatch_message_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    dispatch_message_a(_vm, _stack_ptr)
}

fn post_quit_message(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (exit_code,) = vm_args!(vm, stack_ptr; u32);
    queue_thread_message(vm, vm.thread_id(), 0, WM_QUIT, exit_code, 0);
    1
}

fn is_shift_jis_lead(byte: u8) -> bool {
    matches!(byte, 0x81..=0x9F | 0xE0..=0xFC)
}

fn set_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, timer_id, elapse, callback) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] SetTimer hwnd=0x{hwnd:08X} id=0x{timer_id:08X} elapse={elapse} callback=0x{callback:08X}"
        );
    }
    vm.set_user_timer(hwnd, timer_id, elapse, callback)
}

fn kill_timer(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, timer_id) = vm_args!(vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] KillTimer hwnd=0x{hwnd:08X} id=0x{timer_id:08X}"
        );
    }
    vm.kill_user_timer(hwnd, timer_id) as u32
}

fn load_image_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (hinst, name_ptr, image_type, cx, cy, _flags) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32, u32);
    if hinst == 0 && name_ptr == 0 {
        return 0;
    }
    // Only handle bitmap-from-file for now.
    if image_type != 0 {
        return 0;
    }
    if name_ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(_vm, name_ptr);
    let host_path = _vm.map_path(&path);
    let data = match std::fs::read(&host_path) {
        Ok(data) => data,
        Err(_) => return 0,
    };
    let bmp = match parse_bmp(&data) {
        Some(info) => info,
        None => return 0,
    };
    let width = if cx == 0 { bmp.width } else { cx };
    let height = if cy == 0 { bmp.height } else { cy };
    let Some((handle, _)) =
        gdi32::create_bitmap(_vm, width, height, bmp.bit_count, Some(&bmp.bits))
    else {
        return 0;
    };
    handle
}

fn queue_thread_message(
    vm: &mut Vm,
    thread_id: u32,
    hwnd: u32,
    msg: u32,
    wparam: u32,
    lparam: u32,
) {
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

struct BmpInfo {
    width: u32,
    height: u32,
    bit_count: u16,
    bits: Vec<u8>,
}

fn parse_bmp(data: &[u8]) -> Option<BmpInfo> {
    if data.len() < 54 {
        return None;
    }
    if &data[0..2] != b"BM" {
        return None;
    }
    let pixel_offset = u32::from_le_bytes([data[10], data[11], data[12], data[13]]) as usize;
    let header_size = u32::from_le_bytes([data[14], data[15], data[16], data[17]]) as usize;
    if data.len() < 14 + header_size {
        return None;
    }
    let width_raw = i32::from_le_bytes([data[18], data[19], data[20], data[21]]);
    let height_raw = i32::from_le_bytes([data[22], data[23], data[24], data[25]]);
    let planes = u16::from_le_bytes([data[26], data[27]]);
    let bit_count = u16::from_le_bytes([data[28], data[29]]);
    let compression = u32::from_le_bytes([data[30], data[31], data[32], data[33]]);
    if planes == 0 || compression != 0 {
        return None;
    }
    let width = width_raw.unsigned_abs();
    let height = height_raw.unsigned_abs();
    if width == 0 || height == 0 {
        return None;
    }
    let stride = (u32::from(bit_count) * width).div_ceil(32).saturating_mul(4);
    let size = stride.saturating_mul(height) as usize;
    if pixel_offset >= data.len() {
        return None;
    }
    let available = data.len().saturating_sub(pixel_offset);
    let copy_len = size.min(available);
    let mut bits = vec![0u8; size];
    bits[..copy_len].copy_from_slice(&data[pixel_offset..pixel_offset + copy_len]);
    Some(BmpInfo {
        width,
        height,
        bit_count,
        bits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BypassSettings;
    use crate::vm::{Architecture, VmConfig};

    fn create_test_vm() -> Vm {
        let mut bypass = BypassSettings::new();
        bypass.not_implemented_module = true;
        let mut vm = Vm::new(
            VmConfig::new()
                .architecture(Architecture::X86)
                .bypass(bypass),
        )
        .expect("vm");
        vm.memory = vec![0u8; 0x10000];
        vm.base = 0x1000;
        vm.stack_top = 0x1000 + 0x10000 - 4;
        vm.regs.esp = vm.stack_top;
        vm.heap_start = 0x2000;
        vm.heap_end = 0x8000;
        vm.heap_cursor = vm.heap_start;
        vm
    }

    #[test]
    fn test_enable_window_returns_one() {
        let mut vm = create_test_vm();
        let result = enable_window(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_char_next_a_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 0).unwrap();
        let result = char_next_a(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_char_next_a_advances_by_one() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let ptr = 0x1000u32;
        vm.write_u32(stack + 4, ptr).unwrap();
        let result = char_next_a(&mut vm, stack);
        assert_eq!(result, 0x1001);
    }

    #[test]
    fn test_char_next_w_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 0).unwrap();
        let result = char_next_w(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_char_next_w_advances_by_two() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let ptr = 0x1000u32;
        vm.write_u32(stack + 4, ptr).unwrap();
        let result = char_next_w(&mut vm, stack);
        assert_eq!(result, 0x1002);
    }
}
