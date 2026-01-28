use crate::pe::{ResourceData, ResourceDirectory, ResourceId, ResourceNode};
use crate::vm::windows::user32::{misc, DLL_NAME};
use crate::vm::{MessageBoxMode, Value, Vm};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use super::helpers::{write_c_string, write_rect};
use super::constants::DUMMY_HWND;

/// Dummy dialog item handle base
const DUMMY_DLG_ITEM_HANDLE: u32 = 0x20000;
const WM_INITDIALOG: u32 = 0x0110;
const WM_COMMAND: u32 = 0x0111;
const WM_NOTIFY: u32 = 0x004E;
const WM_SETTEXT: u32 = 0x000C;
const WM_GETTEXT: u32 = 0x000D;
const WM_GETTEXTLENGTH: u32 = 0x000E;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const BN_CLICKED: u32 = 0;
const EN_CHANGE: u32 = 0x0300;
const IDOK: u32 = 1;
const IDCANCEL: u32 = 2;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const EM_GETSEL: u32 = 0x00B0;
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;
const EM_EXSETSEL: u32 = 0x0437;
const EM_SETBKGNDCOLOR: u32 = 0x0443;
const EM_SETCHARFORMAT: u32 = 0x0444;
const EM_SETEVENTMASK: u32 = 0x0445;
const EM_SETWORDBREAKPROCEX: u32 = 0x0447;
const EM_SETTEXTEX: u32 = 0x0461;
const EN_LINK: u32 = 0x070B;
const BST_UNCHECKED: u32 = 0;
const BST_CHECKED: u32 = 1;
const BS_CHECKBOX: u32 = 0x0002;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const BS_3STATE: u32 = 0x0005;
const BS_AUTO3STATE: u32 = 0x0006;
const _BS_PUSHBUTTON: u32 = 0x0000;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const DS_SETFONT: u32 = 0x0040;

#[derive(Clone, Debug)]
enum DialogClass {
    Atom(u16),
    Name(String),
}

#[derive(Clone, Debug)]
struct DialogControl {
    id: u32,
    class: DialogClass,
    style: u32,
    title: Option<String>,
}

#[derive(Clone, Debug)]
struct DialogTemplate {
    title: Option<String>,
    controls: Vec<DialogControl>,
}

#[derive(Default)]
struct DialogState {
    result: Option<i32>,
    checks: HashMap<u32, u32>,
    texts: HashMap<u32, String>,
    dlg_proc: Option<u32>,
}

#[derive(Clone, Copy)]
struct ControlState {
    dialog: u32,
    id: u32,
}

fn dialog_states() -> &'static Mutex<HashMap<u32, DialogState>> {
    static STATES: OnceLock<Mutex<HashMap<u32, DialogState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn control_states() -> &'static Mutex<HashMap<u32, ControlState>> {
    static STATES: OnceLock<Mutex<HashMap<u32, ControlState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn dialog_auto_accept(vm: &Vm) -> bool {
    if let Ok(value) = std::env::var("PE_VM_DIALOG_AUTO_ACCEPT") {
        let value = value.trim().to_ascii_lowercase();
        return !(value == "0" || value == "false" || value == "off");
    }
    match vm.message_box_mode() {
        MessageBoxMode::Stdout | MessageBoxMode::Silent => true,
        MessageBoxMode::Dialog => !cfg!(feature = "sdl2"),
    }
}

fn align_dword(value: u32) -> u32 {
    (value + 3) & !3
}

fn read_u16(vm: &Vm, ptr: u32) -> Option<u16> {
    vm.read_u16(ptr).ok()
}

fn read_u32(vm: &Vm, ptr: u32) -> Option<u32> {
    vm.read_u32(ptr).ok()
}

fn read_utf16_string(vm: &Vm, mut cursor: u32) -> Option<(String, u32)> {
    let mut units = Vec::new();
    loop {
        let unit = read_u16(vm, cursor)?;
        cursor = cursor.wrapping_add(2);
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    Some((String::from_utf16_lossy(&units), cursor))
}

fn skip_var_field(vm: &Vm, cursor: u32) -> Option<u32> {
    let first = read_u16(vm, cursor)?;
    if first == 0 {
        return Some(cursor + 2);
    }
    if first == 0xFFFF {
        return Some(cursor + 4);
    }
    let (_, next) = read_utf16_string(vm, cursor)?;
    Some(next)
}

fn read_class_field(vm: &Vm, cursor: u32) -> Option<(DialogClass, u32)> {
    let first = read_u16(vm, cursor)?;
    if first == 0 {
        return Some((DialogClass::Atom(0), cursor + 2));
    }
    if first == 0xFFFF {
        let atom = read_u16(vm, cursor + 2)?;
        return Some((DialogClass::Atom(atom), cursor + 4));
    }
    let (text, next) = read_utf16_string(vm, cursor)?;
    Some((DialogClass::Name(text), next))
}

fn read_title_field(vm: &Vm, cursor: u32) -> Option<(Option<String>, u32)> {
    let first = read_u16(vm, cursor)?;
    if first == 0 {
        return Some((None, cursor + 2));
    }
    if first == 0xFFFF {
        return Some((None, cursor + 4));
    }
    let (text, next) = read_utf16_string(vm, cursor)?;
    Some((Some(text), next))
}

fn parse_dialog_template(vm: &Vm, template_ptr: u32) -> Option<DialogTemplate> {
    if template_ptr == 0 {
        return None;
    }
    let mut cursor = template_ptr;
    let maybe_ver = read_u16(vm, cursor)?;
    let maybe_sig = read_u16(vm, cursor + 2)?;
    let (style, items) = if maybe_ver == 1 && maybe_sig == 0xFFFF {
        // DLGTEMPLATEEX
        cursor = cursor.wrapping_add(4);
        let _help_id = read_u32(vm, cursor)?;
        cursor = cursor.wrapping_add(4);
        let _ex_style = read_u32(vm, cursor)?;
        cursor = cursor.wrapping_add(4);
        let style = read_u32(vm, cursor)?;
        cursor = cursor.wrapping_add(4);
        let items = read_u16(vm, cursor)?;
        cursor = cursor.wrapping_add(2 + 8);
        (style, items)
    } else {
        // DLGTEMPLATE
        let style = read_u32(vm, cursor)?;
        cursor = cursor.wrapping_add(4);
        let _ex_style = read_u32(vm, cursor)?;
        cursor = cursor.wrapping_add(4);
        let items = read_u16(vm, cursor)?;
        cursor = cursor.wrapping_add(2 + 8);
        (style, items)
    };

    cursor = skip_var_field(vm, cursor)?;
    cursor = skip_var_field(vm, cursor)?;
    let (title, next) = read_title_field(vm, cursor)?;
    cursor = next;

    if style & DS_SETFONT != 0 {
        cursor = cursor.wrapping_add(2);
        if maybe_ver == 1 && maybe_sig == 0xFFFF {
            cursor = cursor.wrapping_add(2 + 1 + 1);
        }
        cursor = read_utf16_string(vm, cursor)?.1;
    }

    let mut controls = Vec::new();
    let is_ex = maybe_ver == 1 && maybe_sig == 0xFFFF;
    for _ in 0..items {
        cursor = align_dword(cursor);
        let (style, id, next) = if is_ex {
            cursor = cursor.wrapping_add(4); // help ID
            let _ex_style = read_u32(vm, cursor)?;
            cursor = cursor.wrapping_add(4);
            let style = read_u32(vm, cursor)?;
            cursor = cursor.wrapping_add(4);
            cursor = cursor.wrapping_add(8); // x,y,cx,cy
            let id = read_u32(vm, cursor)?;
            cursor = cursor.wrapping_add(4);
            (style, id, cursor)
        } else {
            let style = read_u32(vm, cursor)?;
            cursor = cursor.wrapping_add(4);
            let _ex_style = read_u32(vm, cursor)?;
            cursor = cursor.wrapping_add(4);
            cursor = cursor.wrapping_add(8); // x,y,cx,cy
            let id = read_u16(vm, cursor)? as u32;
            cursor = cursor.wrapping_add(2);
            (style, id, cursor)
        };
        cursor = next;
        let (class, next) = read_class_field(vm, cursor)?;
        cursor = next;
        let (title, next) = read_title_field(vm, cursor)?;
        cursor = next;
        let extra = read_u16(vm, cursor)? as u32;
        cursor = cursor.wrapping_add(2 + extra);
        controls.push(DialogControl {
            id,
            class,
            style,
            title,
        });
    }
    Some(DialogTemplate { title, controls })
}

fn is_button_class(class: &DialogClass) -> bool {
    match class {
        DialogClass::Atom(atom) => *atom == 0x80,
        DialogClass::Name(name) => name.eq_ignore_ascii_case("button"),
    }
}

fn button_kind(style: u32) -> u32 {
    style & 0x000F
}

fn is_checkbox_style(style: u32) -> bool {
    matches!(
        button_kind(style),
        BS_CHECKBOX | BS_AUTOCHECKBOX | BS_3STATE | BS_AUTO3STATE
    )
}

fn contains_agreement_keywords(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.contains("agree")
        || lower.contains("accept")
        || lower.contains("consent")
        || lower.contains("license")
        || lower.contains("terms")
        || lower.contains("agreement")
    {
        return true;
    }
    text.contains("利用規約")
        || text.contains("規約")
        || text.contains("同意")
        || text.contains("承諾")
        || text.contains("許諾")
        || text.contains("契約")
        || text.contains("アクセス許可")
}

fn contains_agreement_weak_keywords(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if lower.contains("allow") || lower.contains("permission") || lower.contains("read") {
        return true;
    }
    text.contains("確認") || text.contains("許可する")
}

fn dialog_has_agreement_context(
    hdlg: u32,
    dialog_title: Option<&str>,
    controls: &[DialogControl],
) -> bool {
    let dialog_text = dialog_get_text(hdlg, 0);
    if let Some(text) = dialog_text.as_deref() {
        if contains_agreement_keywords(text) {
            return true;
        }
    } else if let Some(title) = dialog_title {
        if contains_agreement_keywords(title) {
            return true;
        }
    }
    for control in controls {
        if is_button_class(&control.class) {
            continue;
        }
        let control_text = dialog_get_text(hdlg, control.id);
        let text = control_text.as_deref().or(control.title.as_deref());
        if let Some(text) = text {
            if contains_agreement_keywords(text) {
                return true;
            }
        }
    }
    false
}

fn should_auto_check(title: Option<&str>, dialog_has_agreement: bool) -> bool {
    let Some(title) = title else {
        return false;
    };
    if contains_agreement_keywords(title) {
        return true;
    }
    dialog_has_agreement && contains_agreement_weak_keywords(title)
}

fn is_accept_button_title(title: &str) -> bool {
    if is_decline_button_title(title) {
        return false;
    }
    let lower = title.to_ascii_lowercase();
    if lower == "ok" || lower == "yes" || lower.contains("agree") || lower.contains("accept") {
        return true;
    }
    title.contains("同意")
        || title.contains("承諾")
        || title.contains("許可")
        || title.contains("はい")
        || title.contains("了解")
        || title.contains("続行")
        || title.contains("次へ")
}

fn is_decline_button_title(title: &str) -> bool {
    let lower = title.to_ascii_lowercase();
    if lower.contains("cancel")
        || lower == "no"
        || lower.contains("decline")
        || lower.contains("disagree")
        || lower.contains("reject")
    {
        return true;
    }
    title.contains("キャンセル")
        || title.contains("取消")
        || title.contains("中止")
        || title.contains("いいえ")
        || title.contains("同意しない")
        || title.contains("同意しません")
        || title.contains("許可しない")
        || title.contains("承諾しない")
        || title.contains("拒否")
}

/// GetDlgItem - Retrieves a handle to a control in the dialog box
/// Parameters:
///   - hDlg: Handle to the dialog box
///   - nIDDlgItem: Identifier of the control
///     Returns: Handle to the control, or NULL if failed
fn get_dlg_item(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hdlg, id) = vm_args!(vm, stack_ptr; u32, u32);
    if hdlg != 0 && id != 0 {
        // Return a dummy handle derived from the control ID.
        let handle = DUMMY_DLG_ITEM_HANDLE | (id & 0xFFFF);
        let mut states = control_states().lock().expect("dialog control states");
        states.insert(
            handle,
            ControlState {
                dialog: hdlg,
                id,
            },
        );
        if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
            eprintln!(
                "[pe_vm] GetDlgItem hdlg=0x{hdlg:08X} id={id} -> 0x{handle:08X}"
            );
        }
        handle
    } else {
        0 // NULL
    }
}

fn dialog_set_check(hdlg: u32, id: u32, value: u32) {
    let mut states = dialog_states().lock().expect("dialog states");
    let state = states.entry(hdlg).or_default();
    state.checks.insert(id, value);
}

fn dialog_set_text(hdlg: u32, id: u32, text: String) {
    let mut states = dialog_states().lock().expect("dialog states");
    let state = states.entry(hdlg).or_default();
    state.texts.insert(id, text);
}

fn dialog_get_check(_vm: &Vm, hdlg: u32, id: u32) -> u32 {
    let states = dialog_states().lock().expect("dialog states");
    states
        .get(&hdlg)
        .and_then(|state| state.checks.get(&id).copied())
        .unwrap_or(BST_UNCHECKED)
}

fn dialog_get_text(hdlg: u32, id: u32) -> Option<String> {
    let states = dialog_states().lock().expect("dialog states");
    states.get(&hdlg).and_then(|state| state.texts.get(&id).cloned())
}

pub(super) fn control_text_for_hwnd(hwnd: u32) -> Option<String> {
    if hwnd == 0 {
        return None;
    }
    let states = control_states().lock().expect("dialog control states");
    if let Some(state) = states.get(&hwnd) {
        return dialog_get_text(state.dialog, state.id);
    }
    if hwnd & DUMMY_DLG_ITEM_HANDLE != 0 {
        return dialog_get_text(DUMMY_HWND, hwnd & 0xFFFF);
    }
    dialog_get_text(hwnd, 0)
}

pub(super) fn set_control_text_for_hwnd(hwnd: u32, text: String) {
    if hwnd == 0 {
        return;
    }
    let states = control_states().lock().expect("dialog control states");
    if let Some(state) = states.get(&hwnd) {
        dialog_set_text(state.dialog, state.id, text);
        return;
    }
    if hwnd & DUMMY_DLG_ITEM_HANDLE != 0 {
        dialog_set_text(DUMMY_HWND, hwnd & 0xFFFF, text);
        return;
    }
    dialog_set_text(hwnd, 0, text);
}

fn ensure_control_handle(hdlg: u32, id: u32) -> u32 {
    let handle = DUMMY_DLG_ITEM_HANDLE | (id & 0xFFFF);
    let mut states = control_states().lock().expect("dialog control states");
    states.entry(handle).or_insert(ControlState { dialog: hdlg, id });
    handle
}

fn simulate_en_link(vm: &mut Vm, hdlg: u32, dlg_proc: u32, control_id: u32) {
    let hwnd_from = ensure_control_handle(hdlg, control_id);
    let enlink_ptr = vm.heap_alloc(32);
    let mut send_notify = |msg: u32| {
        let _ = vm.write_u32(enlink_ptr, hwnd_from);
        let _ = vm.write_u32(enlink_ptr + 4, control_id);
        let _ = vm.write_u32(enlink_ptr + 8, EN_LINK);
        let _ = vm.write_u32(enlink_ptr + 12, msg);
        let _ = vm.write_u32(enlink_ptr + 16, 0);
        let _ = vm.write_u32(enlink_ptr + 20, 0);
        let _ = vm.write_u32(enlink_ptr + 24, 0);
        let _ = vm.write_u32(enlink_ptr + 28, 1);
        let args = [
            Value::U32(hdlg),
            Value::U32(WM_NOTIFY),
            Value::U32(control_id),
            Value::U32(enlink_ptr),
        ];
        let _ = vm.execute_at_with_stack(dlg_proc, &args);
        if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
            eprintln!(
                "[pe_vm] DialogBoxIndirectParamA WM_NOTIFY EN_LINK id={control_id} msg=0x{msg:04X}"
            );
        }
    };
    send_notify(WM_LBUTTONDOWN);
    send_notify(WM_LBUTTONUP);
}

pub(super) fn dispatch_dialog_message(
    vm: &mut Vm,
    hwnd: u32,
    msg: u32,
    wparam: u32,
    lparam: u32,
) -> Option<u32> {
    let hdlg = {
        let states = control_states().lock().expect("dialog control states");
        if let Some(state) = states.get(&hwnd) {
            state.dialog
        } else if hwnd & DUMMY_DLG_ITEM_HANDLE != 0 {
            DUMMY_HWND
        } else {
            hwnd
        }
    };
    let dlg_proc = {
        let states = dialog_states().lock().expect("dialog states");
        states.get(&hdlg).and_then(|state| state.dlg_proc)
    }?;
    let trace = std::env::var("PE_VM_TRACE_DIALOG").is_ok();
    if trace {
        eprintln!(
            "[pe_vm] DialogProc hdlg=0x{hdlg:08X} msg=0x{msg:04X} wparam=0x{wparam:08X} lparam=0x{lparam:08X}"
        );
    }
    let args = [
        Value::U32(hdlg),
        Value::U32(msg),
        Value::U32(wparam),
        Value::U32(lparam),
    ];
    let result = vm.execute_at_with_stack(dlg_proc, &args).ok();
    if trace {
        if let Some(value) = result {
            eprintln!("[pe_vm] DialogProc result=0x{value:08X}");
        } else {
            eprintln!("[pe_vm] DialogProc result=<error>");
        }
    }
    result
}

pub(super) fn dispatch_control_message(
    vm: &mut Vm,
    hwnd: u32,
    msg: u32,
    wparam: u32,
    _lparam: u32,
) -> Option<u32> {
    let (hdlg, id) = {
        let states = control_states().lock().expect("dialog control states");
        if let Some(state) = states.get(&hwnd) {
            (state.dialog, state.id)
        } else if hwnd & DUMMY_DLG_ITEM_HANDLE != 0 {
            (DUMMY_HWND, hwnd & 0xFFFF)
        } else {
            return None;
        }
    };
    match msg {
        BM_SETCHECK => {
            let value = if wparam != 0 { BST_CHECKED } else { BST_UNCHECKED };
            dialog_set_check(hdlg, id, value);
            if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                eprintln!(
                    "[pe_vm] SendMessageA hwnd=0x{hwnd:08X} id={id} BM_SETCHECK={value}"
                );
            }
            Some(1)
        }
        BM_GETCHECK => {
            let value = dialog_get_check(vm, hdlg, id);
            if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                eprintln!(
                    "[pe_vm] SendMessageA hwnd=0x{hwnd:08X} id={id} BM_GETCHECK -> {value}"
                );
            }
            Some(value)
        }
        WM_SETTEXT | EM_SETTEXTEX => {
            let text = crate::read_str_arg!(vm, _lparam);
            dialog_set_text(hdlg, id, text.clone());
            let notify = (EN_CHANGE << 16) | id;
            let _ = dispatch_dialog_message(vm, hwnd, WM_COMMAND, notify, hwnd);
            if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                eprintln!(
                    "[pe_vm] SendMessageA hwnd=0x{hwnd:08X} id={id} WM_SETTEXT={text:?}"
                );
            }
            Some(1)
        }
        WM_GETTEXT => {
            let max_len = wparam as usize;
            if _lparam != 0 && max_len > 0 {
                let text = dialog_get_text(hdlg, id).unwrap_or_default();
                write_c_string(vm, _lparam, &text, max_len);
                return Some(text.len().min(max_len.saturating_sub(1)) as u32);
            }
            Some(0)
        }
        WM_GETTEXTLENGTH => {
            let text_len = dialog_get_text(hdlg, id).map_or(0, |text| text.len() as u32);
            Some(text_len)
        }
        EM_GETSEL => {
            if wparam != 0 {
                let _ = vm.write_u32(wparam, 0);
            }
            if _lparam != 0 {
                let _ = vm.write_u32(_lparam, 0);
            }
            Some(0)
        }
        EM_SETSEL | EM_EXSETSEL => Some(1),
        EM_REPLACESEL => {
            let text = crate::read_str_arg!(vm, _lparam);
            let mut current = dialog_get_text(hdlg, id).unwrap_or_default();
            current.push_str(&text);
            dialog_set_text(hdlg, id, current);
            if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                eprintln!(
                    "[pe_vm] SendMessageA hwnd=0x{hwnd:08X} id={id} EM_REPLACESEL len={}",
                    text.len()
                );
            }
            Some(1)
        }
        EM_SETBKGNDCOLOR | EM_SETCHARFORMAT | EM_SETEVENTMASK | EM_SETWORDBREAKPROCEX => Some(1),
        _ => {
            if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                eprintln!(
                    "[pe_vm] SendMessageA hwnd=0x{hwnd:08X} id={id} msg=0x{msg:04X} (unhandled)"
                );
            }
            Some(0)
        }
    }
}

/// SendDlgItemMessageA - Sends a message to a control in a dialog box
/// Parameters:
///   - hDlg: Handle to the dialog box
///   - nIDDlgItem: Identifier of the control
///   - Msg: Message to send
///   - wParam: Additional message-specific information
///   - lParam: Additional message-specific information
///     Returns: Result of message processing (depends on the message)
fn send_dlg_item_message_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hdlg, id, msg, wparam, lparam) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let trace =
        std::env::var("PE_VM_TRACE_DIALOG").is_ok() || std::env::var("PE_VM_TRACE").is_ok();
    if hdlg == 0 || id == 0 {
        return 0;
    }
    match msg {
        BM_SETCHECK => {
            let value = if wparam != 0 { BST_CHECKED } else { BST_UNCHECKED };
            dialog_set_check(hdlg, id, value);
            if trace {
                eprintln!(
                    "[pe_vm] SendDlgItemMessageA hdlg=0x{hdlg:08X} id={id} BM_SETCHECK={value}"
                );
            }
            1
        }
        BM_GETCHECK => {
            let value = dialog_get_check(vm, hdlg, id);
            if trace {
                eprintln!(
                    "[pe_vm] SendDlgItemMessageA hdlg=0x{hdlg:08X} id={id} BM_GETCHECK -> {value}"
                );
            }
            value
        }
        WM_SETTEXT | EM_SETTEXTEX => {
            let text = crate::read_str_arg!(vm, lparam);
            dialog_set_text(hdlg, id, text.clone());
            let handle = ensure_control_handle(hdlg, id);
            let notify = (EN_CHANGE << 16) | id;
            let _ = dispatch_dialog_message(vm, handle, WM_COMMAND, notify, handle);
            if trace {
                eprintln!(
                    "[pe_vm] SendDlgItemMessageA hdlg=0x{hdlg:08X} id={id} WM_SETTEXT={text:?}"
                );
            }
            1
        }
        WM_GETTEXT => {
            let max_len = wparam as usize;
            if lparam != 0 && max_len > 0 {
                let text = dialog_get_text(hdlg, id).unwrap_or_default();
                write_c_string(vm, lparam, &text, max_len);
                return text.len().min(max_len.saturating_sub(1)) as u32;
            }
            0
        }
        WM_GETTEXTLENGTH => dialog_get_text(hdlg, id).map_or(0, |text| text.len() as u32),
        _ => {
            if trace {
                eprintln!(
                    "[pe_vm] SendDlgItemMessageA hdlg=0x{hdlg:08X} id={id} msg=0x{msg:04X} wparam=0x{wparam:08X}"
                );
            }
            0
        }
    }
}

/// EndDialog - Destroys a modal dialog box and returns to caller
/// Parameters:
///   - hDlg: Handle to the dialog box
///   - nResult: Value to return to caller
///     Returns: TRUE if succeeded, FALSE if failed
fn end_dialog(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hdlg, result) = vm_args!(vm, stack_ptr; u32, i32);
    if hdlg == 0 {
        return 0;
    }
    let mut states = dialog_states().lock().expect("dialog states");
    if let Some(state) = states.get_mut(&hdlg) {
        state.result = Some(result);
    }
    if std::env::var("PE_VM_TRACE_DIALOG").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] EndDialog hdlg=0x{hdlg:08X} result={result}");
    }
    1
}

/// DialogBoxIndirectParamA - Creates a modal dialog box from a template in memory
/// Parameters:
///   - hInstance: Handle to the module
///   - lpTemplate: Pointer to dialog box template
///   - hWndParent: Handle to owner window
///   - lpDialogFunc: Pointer to dialog box procedure
///   - dwInitParam: Value to pass to dialog box procedure
///     Returns: nResult from EndDialog, or -1 on failure
fn dialog_box_indirect_param_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hinstance, template_ptr, parent, dlg_proc, init_param) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if template_ptr == 0 || dlg_proc == 0 {
        return 0xFFFFFFFF; // -1 (failure)
    }
    let trace =
        std::env::var("PE_VM_TRACE_DIALOG").is_ok() || std::env::var("PE_VM_TRACE").is_ok();
    if trace {
        eprintln!(
            "[pe_vm] DialogBoxIndirectParamA template=0x{template_ptr:08X} dlg_proc=0x{dlg_proc:08X} init=0x{init_param:08X}"
        );
    }
    let hdlg = DUMMY_HWND;
    {
        let mut states = dialog_states().lock().expect("dialog states");
        let state = states.entry(hdlg).or_default();
        state.dlg_proc = Some(dlg_proc);
    }
    let init_args = [
        Value::U32(hdlg),
        Value::U32(WM_INITDIALOG),
        Value::U32(parent),
        Value::U32(init_param),
    ];
    let init_result = vm.execute_at_with_stack(dlg_proc, &init_args);
    if trace {
        match init_result {
            Ok(value) => eprintln!("[pe_vm] DialogBoxIndirectParamA WM_INITDIALOG -> 0x{value:08X}"),
            Err(err) => eprintln!("[pe_vm] DialogBoxIndirectParamA WM_INITDIALOG error={err:?}"),
        }
    }

    let template = parse_dialog_template(vm, template_ptr);
    if let Some(template) = &template {
        let mut states = dialog_states().lock().expect("dialog states");
        let state = states.entry(hdlg).or_default();
        if let Some(title) = &template.title {
            state.texts.entry(0).or_insert_with(|| title.clone());
        }
        for control in &template.controls {
            if let Some(title) = &control.title {
                state.texts.entry(control.id).or_insert_with(|| title.clone());
            }
        }
    }

    let mut auto_result = None;
    let mut dialog_has_agreement = false;
    if dialog_auto_accept(vm) {
        let mut accept_id: Option<u32> = None;
        let mut default_button: Option<u32> = None;
        let mut fallback_button: Option<u32> = None;
        let mut cancel_button: Option<u32> = None;
        let mut accept_button_by_title: Option<u32> = None;
        let mut decline_buttons: HashSet<u32> = HashSet::new();
        let mut push_buttons = Vec::new();
        let mut auto_check_ids = Vec::new();
        let mut rich_edit_id = None;
        if let Some(template) = &template {
            let controls = &template.controls;
            dialog_has_agreement =
                dialog_has_agreement_context(hdlg, template.title.as_deref(), controls);
            let checkbox_count = controls
                .iter()
                .filter(|control| is_button_class(&control.class) && is_checkbox_style(control.style))
                .count();
            for control in controls {
                if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                    eprintln!(
                        "[pe_vm] Dialog control id={} class={:?} style=0x{:08X} title={:?}",
                        control.id, control.class, control.style, control.title
                    );
                }
                if rich_edit_id.is_none() {
                    if let DialogClass::Name(name) = &control.class {
                        if name.eq_ignore_ascii_case("richedit20a")
                            || name.eq_ignore_ascii_case("richedit20w")
                            || name.eq_ignore_ascii_case("richedit")
                        {
                            rich_edit_id = Some(control.id);
                        }
                    }
                }
                if !is_button_class(&control.class) || control.id == 0 {
                    continue;
                }
                if is_checkbox_style(control.style) {
                    let control_text = dialog_get_text(hdlg, control.id);
                    let label_text = control_text.as_deref().or(control.title.as_deref());
                    let has_title = label_text.map(|title| !title.trim().is_empty());
                    let should_check = should_auto_check(label_text, dialog_has_agreement)
                        || (dialog_has_agreement && checkbox_count == 1 && has_title != Some(true));
                    if !should_check {
                        continue;
                    }
                    dialog_set_check(hdlg, control.id, BST_CHECKED);
                    auto_check_ids.push(control.id);
                    if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
                        eprintln!(
                            "[pe_vm] Dialog auto-check id={} (style=0x{:08X})",
                            control.id, control.style
                        );
                    }
                    continue;
                }
                if let Some(title) = control.title.as_deref() {
                    if is_accept_button_title(title) && accept_button_by_title.is_none() {
                        accept_button_by_title = Some(control.id);
                    }
                    if is_decline_button_title(title) {
                        decline_buttons.insert(control.id);
                    }
                }
                if control.id == IDOK {
                    accept_id = Some(IDOK);
                    push_buttons.push(control.id);
                    continue;
                }
                if button_kind(control.style) == BS_DEFPUSHBUTTON {
                    default_button = Some(control.id);
                }
                push_buttons.push(control.id);
            }
        }
        for id in push_buttons {
            if id == IDCANCEL || decline_buttons.contains(&id) {
                cancel_button = Some(id);
                continue;
            }
            fallback_button = Some(fallback_button.map_or(id, |prev| prev.min(id)));
        }
        if fallback_button.is_none() {
            fallback_button = cancel_button;
        }
        if let Some(rich_id) = rich_edit_id {
            simulate_en_link(vm, hdlg, dlg_proc, rich_id);
        }
        for check_id in auto_check_ids {
            let wparam = (BN_CLICKED << 16) | check_id;
            let lparam = ensure_control_handle(hdlg, check_id);
            misc::set_window_enabled_state(lparam, true);
            let cmd_args = [
                Value::U32(hdlg),
                Value::U32(WM_COMMAND),
                Value::U32(wparam),
                Value::U32(lparam),
            ];
            let cmd_result = vm.execute_at_with_stack(dlg_proc, &cmd_args);
            if trace {
                match cmd_result {
                    Ok(value) => eprintln!(
                        "[pe_vm] DialogBoxIndirectParamA WM_COMMAND check id={check_id} -> 0x{value:08X}"
                    ),
                    Err(err) => eprintln!(
                        "[pe_vm] DialogBoxIndirectParamA WM_COMMAND check id={check_id} error={err:?}"
                    ),
                }
            }
        }
        let mut click_id = accept_button_by_title
            .or(accept_id)
            .or(default_button)
            .or(fallback_button)
            .unwrap_or(IDOK);
        if decline_buttons.contains(&click_id) {
            click_id = accept_button_by_title
                .or(accept_id)
                .or(fallback_button)
                .unwrap_or(IDOK);
        }
        let wparam = (BN_CLICKED << 16) | click_id;
        let lparam = ensure_control_handle(hdlg, click_id);
        let cmd_args = [
            Value::U32(hdlg),
            Value::U32(WM_COMMAND),
            Value::U32(wparam),
            Value::U32(lparam),
        ];
        if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
            eprintln!(
                "[pe_vm] DialogBoxIndirectParamA auto-click id={click_id} wparam=0x{wparam:08X}"
            );
        }
        misc::set_window_enabled_state(lparam, true);
        let cmd_result = vm.execute_at_with_stack(dlg_proc, &cmd_args);
        if trace {
            match cmd_result {
                Ok(value) => eprintln!(
                    "[pe_vm] DialogBoxIndirectParamA WM_COMMAND click id={click_id} -> 0x{value:08X}"
                ),
                Err(err) => eprintln!(
                    "[pe_vm] DialogBoxIndirectParamA WM_COMMAND click id={click_id} error={err:?}"
                ),
            }
        }
        let mut result_id = click_id as i32;
        if dialog_has_agreement && accept_button_by_title == Some(click_id) {
            result_id = IDOK as i32;
        }
        auto_result = Some(result_id);
    }

    let result = {
        let mut states = dialog_states().lock().expect("dialog states");
        let state = states.remove(&hdlg).unwrap_or_default();
        state
            .result
            .or(auto_result)
            .unwrap_or_else(|| if dialog_auto_accept(vm) { IDOK as i32 } else { 0 })
    };
    {
        let mut controls = control_states().lock().expect("dialog control states");
        controls.retain(|_, state| state.dialog != hdlg);
    }
    if trace {
        eprintln!("[pe_vm] DialogBoxIndirectParamA result={result}");
    }
    result as u32
}

fn dialog_box_indirect_param_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    dialog_box_indirect_param_a(vm, stack_ptr)
}

fn dialog_box_param_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn create_dialog_param_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn create_dialog_indirect_param_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

/// MapWindowPoints - Maps a set of points from one window's coordinate space to another
/// Parameters:
///   - hWndFrom: Handle to source window
///   - hWndTo: Handle to destination window
///   - lpPoints: Pointer to array of POINT structures
///   - cPoints: Number of points in array
///     Returns: Number of pixels added to horizontal/vertical coordinates (MAKELONG format)
fn map_window_points(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_from, _to, _points_ptr, _count) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    // Without real window positions, return 0 (no offset)
    0
}

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "GetDlgItem",
        crate::vm::stdcall_args(2),
        get_dlg_item,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetDlgItemTextA",
        crate::vm::stdcall_args(4),
        get_dlg_item_text_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SendDlgItemMessageA",
        crate::vm::stdcall_args(5),
        send_dlg_item_message_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "IsDlgButtonChecked",
        crate::vm::stdcall_args(2),
        is_dlg_button_checked,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CheckDlgButton",
        crate::vm::stdcall_args(3),
        check_dlg_button,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "EndDialog",
        crate::vm::stdcall_args(2),
        end_dialog,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DialogBoxIndirectParamA",
        crate::vm::stdcall_args(5),
        dialog_box_indirect_param_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DialogBoxIndirectParamW",
        crate::vm::stdcall_args(5),
        dialog_box_indirect_param_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DialogBoxParamW",
        crate::vm::stdcall_args(5),
        dialog_box_param_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateDialogParamW",
        crate::vm::stdcall_args(5),
        create_dialog_param_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateDialogIndirectParamW",
        crate::vm::stdcall_args(5),
        create_dialog_indirect_param_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "MapWindowPoints",
        crate::vm::stdcall_args(4),
        map_window_points,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "MapDialogRect",
        crate::vm::stdcall_args(2),
        map_dialog_rect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "LoadStringA",
        crate::vm::stdcall_args(4),
        load_string_a,
    );
    vm.register_import(DLL_NAME, "wsprintfA", wsprintf_a);
}

pub(super) fn get_dlg_item_text_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hdlg, id, buf_ptr, max_len) = vm_args!(vm, stack_ptr; u32, u32, u32, usize);
    if buf_ptr == 0 || max_len == 0 || hdlg == 0 || id == 0 {
        return 0;
    }
    let text = dialog_get_text(hdlg, id).unwrap_or_default();
    write_c_string(vm, buf_ptr, &text, max_len);
    text.len().min(max_len.saturating_sub(1)) as u32
}

fn is_dlg_button_checked(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hdlg, id) = vm_args!(vm, stack_ptr; u32, u32);
    if hdlg == 0 || id == 0 {
        return BST_UNCHECKED;
    }
    let value = dialog_get_check(vm, hdlg, id);
    if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] IsDlgButtonChecked hdlg=0x{hdlg:08X} id={id} -> {value}"
        );
    }
    value
}

fn check_dlg_button(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hdlg, id, check) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if hdlg == 0 || id == 0 {
        return 0;
    }
    let value = if check == BST_UNCHECKED {
        BST_UNCHECKED
    } else {
        BST_CHECKED
    };
    dialog_set_check(hdlg, id, value);
    if std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] CheckDlgButton hdlg=0x{hdlg:08X} id={id} value={value}"
        );
    }
    1
}

pub(super) fn map_dialog_rect(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, rect_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if rect_ptr != 0 {
        write_rect(vm, rect_ptr, 0, 0, 0, 0);
    }
    1
}

pub(super) fn load_string_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, string_id, buf_ptr, max_len) = vm_args!(vm, stack_ptr; u32, u32, u32, usize);
    if buf_ptr != 0 && max_len > 0 {
        if let Some(text) = load_string_resource(vm, string_id) {
            if std::env::var("PE_VM_TRACE").is_ok() {
                eprintln!("[pe_vm] LoadStringA id={string_id} text={text:?}");
            }
            write_c_string(vm, buf_ptr, &text, max_len);
            return text.len().min(max_len.saturating_sub(1)) as u32;
        }
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] LoadStringA id={string_id} miss");
        }
        write_c_string(vm, buf_ptr, "", max_len);
    }
    0
}

fn load_string_resource(vm: &Vm, string_id: u32) -> Option<String> {
    let dir = vm.resource_dir()?;
    let block_id = (string_id / 16).wrapping_add(1);
    let entry = (string_id % 16) as usize;
    let data = find_string_block(dir, block_id)?;
    read_string_entry(data, entry)
}

fn find_string_block(dir: &ResourceDirectory, block_id: u32) -> Option<&ResourceData> {
    let type_node = dir
        .roots
        .iter()
        .find(|node| matches!(node.id, ResourceId::Id(id) if id == 6))?;
    let name_node = type_node
        .children
        .iter()
        .find(|node| matches!(node.id, ResourceId::Id(id) if id == block_id))?;
    find_resource_data(name_node)
}

fn find_resource_data(node: &ResourceNode) -> Option<&ResourceData> {
    if let Some(data) = node.data.as_ref() {
        return Some(data);
    }
    for child in &node.children {
        if let Some(data) = find_resource_data(child) {
            return Some(data);
        }
    }
    None
}

fn read_string_entry(data: &ResourceData, entry: usize) -> Option<String> {
    let bytes = &data.data;
    let mut cursor = 0usize;
    for idx in 0..16usize {
        if cursor + 2 > bytes.len() {
            return None;
        }
        let len = u16::from_le_bytes([bytes[cursor], bytes[cursor + 1]]) as usize;
        cursor += 2;
        let byte_len = len.saturating_mul(2);
        if cursor + byte_len > bytes.len() {
            return None;
        }
        if idx == entry {
            let mut units = Vec::with_capacity(len);
            for chunk in bytes[cursor..cursor + byte_len].chunks(2) {
                let lo = *chunk.first().unwrap_or(&0);
                let hi = *chunk.get(1).unwrap_or(&0);
                units.push(u16::from_le_bytes([lo, hi]));
            }
            return Some(String::from_utf16_lossy(&units));
        }
        cursor += byte_len;
    }
    None
}

pub(super) fn wsprintf_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, fmt_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if buf_ptr == 0 || fmt_ptr == 0 {
        return 0;
    }
    let fmt = read_str_arg!(vm, fmt_ptr);
    let mut output = String::new();
    let mut arg_offset = 12u32;
    let mut arg_log = Vec::new();
    let trace_wsprintf =
        std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_WSPRINTF").is_ok();
    let mut chars = fmt.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            output.push(ch);
            continue;
        }
        if matches!(chars.peek(), Some('%')) {
            chars.next();
            output.push('%');
            continue;
        }
        let mut pad = ' ';
        let mut width = 0usize;
        if matches!(chars.peek(), Some('0')) {
            pad = '0';
            chars.next();
        }
        while let Some(next) = chars.peek().copied() {
            if next.is_ascii_digit() {
                width = width
                    .saturating_mul(10)
                    .saturating_add((next as u8 - b'0') as usize);
                chars.next();
            } else {
                break;
            }
        }
        let long = matches!(chars.peek(), Some('l'));
        if long {
            chars.next();
        }
        let spec = chars.next().unwrap_or('%');
        let arg_ptr = stack_ptr + arg_offset;
        let formatted = match spec {
            's' => {
                let ptr = vm.read_u32(arg_ptr).unwrap_or(0);
                arg_offset = arg_offset.wrapping_add(4);
                let value = read_str_arg!(vm, ptr);
                if trace_wsprintf {
                    arg_log.push(format!("s=0x{ptr:08X} {value:?}"));
                }
                value
            }
            'd' | 'i' => {
                let value = vm.read_u32(arg_ptr).unwrap_or(0) as i32;
                arg_offset = arg_offset.wrapping_add(4);
                if trace_wsprintf {
                    arg_log.push(format!("d={value}"));
                }
                format!("{value}")
            }
            'u' => {
                let value = vm.read_u32(arg_ptr).unwrap_or(0);
                arg_offset = arg_offset.wrapping_add(4);
                if trace_wsprintf {
                    arg_log.push(format!("u={value}"));
                }
                format!("{value}")
            }
            'x' => {
                let value = vm.read_u32(arg_ptr).unwrap_or(0);
                arg_offset = arg_offset.wrapping_add(4);
                if trace_wsprintf {
                    arg_log.push(format!("x=0x{value:X}"));
                }
                format!("{value:x}")
            }
            'X' => {
                let value = vm.read_u32(arg_ptr).unwrap_or(0);
                arg_offset = arg_offset.wrapping_add(4);
                if trace_wsprintf {
                    arg_log.push(format!("X=0x{value:X}"));
                }
                format!("{value:X}")
            }
            'c' => {
                let value = vm.read_u32(arg_ptr).unwrap_or(0) as u8;
                arg_offset = arg_offset.wrapping_add(4);
                if trace_wsprintf {
                    arg_log.push(format!("c={value}"));
                }
                (value as char).to_string()
            }
            _ => {
                if long {
                    arg_offset = arg_offset.wrapping_add(4);
                }
                format!("%{spec}")
            }
        };
        if width > formatted.len() {
            for _ in 0..(width - formatted.len()) {
                output.push(pad);
            }
        }
        output.push_str(&formatted);
    }
    if trace_wsprintf {
        eprintln!(
            "[pe_vm] wsprintfA fmt={fmt:?} args=[{}]",
            arg_log.join(", ")
        );
    }
    let mut bytes = output.into_bytes();
    bytes.push(0);
    let _ = vm.write_bytes(buf_ptr, &bytes);
    if trace_wsprintf {
        let text = read_str_arg!(vm, buf_ptr);
        eprintln!("[pe_vm] wsprintfA dest=0x{buf_ptr:08X} text={text:?}");
    }
    (bytes.len().saturating_sub(1)) as u32
}
