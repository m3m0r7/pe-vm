//! IMM32 stubs for input method APIs.

pub const DLL_NAME: &str = "IMM32.dll";

use crate::vm::Vm;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn imm_states() -> &'static Mutex<HashMap<u32, u32>> {
    static STATES: OnceLock<Mutex<HashMap<u32, u32>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn imm_associate_context(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmAssociateContext");
    let (hwnd, himc) = vm_args!(vm, stack_ptr; u32, u32);
    if hwnd == 0 {
        return 0;
    }
    let mut states = imm_states().lock().expect("imm states");
    let prev = if himc == 0 {
        states.remove(&hwnd).unwrap_or(0)
    } else {
        states.insert(hwnd, himc).unwrap_or(0)
    };
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] ImmAssociateContext hwnd=0x{hwnd:08X} himc=0x{himc:08X} prev=0x{prev:08X}"
        );
    }
    prev
}

// Register minimal IMM32 entry points used by GUI DLLs.
pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmAssociateContext",
        crate::vm::stdcall_args(2),
        imm_associate_context,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmGetContext",
        crate::vm::stdcall_args(1),
        imm_get_context,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmReleaseContext",
        crate::vm::stdcall_args(2),
        imm_release_context,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmGetCompositionStringW",
        crate::vm::stdcall_args(4),
        imm_get_composition_string_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmGetDefaultIMEWnd",
        crate::vm::stdcall_args(1),
        imm_get_default_ime_wnd,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmNotifyIME",
        crate::vm::stdcall_args(3),
        imm_notify_ime,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmSetCandidateWindow",
        crate::vm::stdcall_args(2),
        imm_set_candidate_window,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmSetCompositionFontW",
        crate::vm::stdcall_args(2),
        imm_set_composition_font_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ImmSetCompositionWindow",
        crate::vm::stdcall_args(2),
        imm_set_composition_window,
    );
}

fn imm_get_context(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmGetContext");
    let (hwnd,) = vm_args!(vm, stack_ptr; u32);
    if hwnd == 0 {
        return 0;
    }
    let mut states = imm_states().lock().expect("imm states");
    if let Some(&himc) = states.get(&hwnd) {
        return himc;
    }
    let himc = alloc_imm_handle();
    states.insert(hwnd, himc);
    himc
}

fn imm_release_context(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmReleaseContext");
    let (_hwnd, _himc) = vm_args!(vm, stack_ptr; u32, u32);
    1
}

fn imm_get_composition_string_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmGetCompositionStringW");
    let (_himc, _index, _buffer_ptr, _buffer_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    0
}

fn imm_get_default_ime_wnd(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmGetDefaultIMEWnd");
    let (_hwnd,) = vm_args!(vm, stack_ptr; u32);
    0
}

fn imm_notify_ime(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmNotifyIME");
    let (_himc, _action, _index, _value) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    1
}

fn imm_set_candidate_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmSetCandidateWindow");
    let (_himc, _cand_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    1
}

fn imm_set_composition_font_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmSetCompositionFontW");
    let (_himc, _logfont_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    1
}

fn imm_set_composition_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "ImmSetCompositionWindow");
    let (_himc, _comp_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    1
}

fn alloc_imm_handle() -> u32 {
    static NEXT: OnceLock<Mutex<u32>> = OnceLock::new();
    let mut guard = NEXT.get_or_init(|| Mutex::new(0x6200_0000)).lock().expect("imm handle");
    let handle = *guard;
    *guard = guard.wrapping_add(1);
    handle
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
    fn test_imm_associate_context_returns_zero() {
        let mut vm = create_test_vm();
        let result = imm_associate_context(&mut vm, 0);
        // Returns NULL (previous IMC handle)
        assert_eq!(result, 0);
    }
}
