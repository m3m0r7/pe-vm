//! SDL-backed MessageBoxA implementation.

use crate::vm::windows::user32::DLL_NAME;
use crate::vm::{MessageBoxMode, Vm};

const MB_OK: u32 = 0x0000;
const MB_OKCANCEL: u32 = 0x0001;
const MB_ABORTRETRYIGNORE: u32 = 0x0002;
const MB_YESNOCANCEL: u32 = 0x0003;
const MB_YESNO: u32 = 0x0004;
const MB_RETRYCANCEL: u32 = 0x0005;
const MB_CANCELTRYCONTINUE: u32 = 0x0006;
const MB_TYPE_MASK: u32 = 0x000F;

const MB_DEFBUTTON1: u32 = 0x0000;
const MB_DEFBUTTON2: u32 = 0x0100;
const MB_DEFBUTTON3: u32 = 0x0200;
const MB_DEFBUTTON4: u32 = 0x0300;
const MB_DEFBUTTON_MASK: u32 = 0x0300;

const IDOK: u32 = 1;
const IDCANCEL: u32 = 2;
const IDABORT: u32 = 3;
const IDRETRY: u32 = 4;
const IDIGNORE: u32 = 5;
const IDYES: u32 = 6;
const IDNO: u32 = 7;
const IDTRYAGAIN: u32 = 10;
const IDCONTINUE: u32 = 11;

mod sdl;

pub fn register(vm: &mut Vm) {
    // Expose MessageBoxA to guest imports as a stdcall host function.
    vm.register_import_stdcall(
        DLL_NAME,
        "MessageBoxA",
        crate::vm::stdcall_args(4),
        message_box_a,
    );
    // Wide-char variant used by some DLLs.
    vm.register_import_stdcall(
        DLL_NAME,
        "MessageBoxW",
        crate::vm::stdcall_args(4),
        message_box_w,
    );
}

pub(crate) fn message_box_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // Read Win32 MessageBoxA arguments from the guest stack.
    let (_hwnd, text_ptr, caption_ptr, utype) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let text = read_wide_or_utf16le_str!(vm, text_ptr);
    let caption = read_wide_or_utf16le_str!(vm, caption_ptr);
    // Dispatch based on the configured message box mode.
    match vm.message_box_mode() {
        MessageBoxMode::Stdout => {
            if caption.is_empty() {
                vm.write_stdout(&text);
                vm.write_stdout("\n");
            } else {
                vm.write_stdout(&format!("{}: {}\n", caption, text));
            }
        }
        MessageBoxMode::Dialog => {
            let _ = show_dialog(vm, &caption, &text);
        }
        MessageBoxMode::Silent => {}
    }
    message_box_result(utype)
}

pub(crate) fn message_box_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // Read Win32 MessageBoxW arguments from the guest stack.
    let (_hwnd, text_ptr, caption_ptr, utype) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let text = if text_ptr != 0 {
        read_w_string(vm, text_ptr)
    } else {
        String::new()
    };
    let caption = if caption_ptr != 0 {
        read_w_string(vm, caption_ptr)
    } else {
        String::new()
    };
    match vm.message_box_mode() {
        MessageBoxMode::Stdout => {
            if caption.is_empty() {
                vm.write_stdout(&text);
                vm.write_stdout("\n");
            } else {
                vm.write_stdout(&format!("{}: {}\n", caption, text));
            }
        }
        MessageBoxMode::Dialog => {
            let _ = show_dialog(vm, &caption, &text);
        }
        MessageBoxMode::Silent => {}
    }
    message_box_result(utype)
}

fn message_box_result(utype: u32) -> u32 {
    const BUTTONS_OK: &[u32] = &[IDOK];
    const BUTTONS_OK_CANCEL: &[u32] = &[IDOK, IDCANCEL];
    const BUTTONS_ABORT_RETRY_IGNORE: &[u32] = &[IDABORT, IDRETRY, IDIGNORE];
    const BUTTONS_YES_NO_CANCEL: &[u32] = &[IDYES, IDNO, IDCANCEL];
    const BUTTONS_YES_NO: &[u32] = &[IDYES, IDNO];
    const BUTTONS_RETRY_CANCEL: &[u32] = &[IDRETRY, IDCANCEL];
    const BUTTONS_CANCEL_TRY_CONTINUE: &[u32] = &[IDCANCEL, IDTRYAGAIN, IDCONTINUE];

    let buttons = match utype & MB_TYPE_MASK {
        MB_OK => BUTTONS_OK,
        MB_OKCANCEL => BUTTONS_OK_CANCEL,
        MB_ABORTRETRYIGNORE => BUTTONS_ABORT_RETRY_IGNORE,
        MB_YESNOCANCEL => BUTTONS_YES_NO_CANCEL,
        MB_YESNO => BUTTONS_YES_NO,
        MB_RETRYCANCEL => BUTTONS_RETRY_CANCEL,
        MB_CANCELTRYCONTINUE => BUTTONS_CANCEL_TRY_CONTINUE,
        _ => BUTTONS_OK,
    };
    let default_index = match utype & MB_DEFBUTTON_MASK {
        MB_DEFBUTTON1 => 0,
        MB_DEFBUTTON2 => 1,
        MB_DEFBUTTON3 => 2,
        MB_DEFBUTTON4 => 3,
        _ => 0,
    };
    let index = default_index.min(buttons.len().saturating_sub(1));
    buttons[index]
}

fn show_dialog(vm: &Vm, caption: &str, text: &str) -> bool {
    // Prefer SDL rendering to match a real dialog window.
    sdl::try_dialog(vm, caption, text)
}

fn read_w_string(vm: &Vm, ptr: u32) -> String {
    let mut units = Vec::new();
    let mut cursor = ptr;
    loop {
        let value = vm.read_u16(cursor).unwrap_or(0);
        if value == 0 {
            break;
        }
        units.push(value);
        cursor = cursor.wrapping_add(2);
    }
    String::from_utf16_lossy(&units)
}
