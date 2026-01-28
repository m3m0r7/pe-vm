//! Kernel32 locale-related helpers.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::windows::kernel32::time::helpers::write_utf16;
use crate::vm::Vm;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "GetUserDefaultLangID",
        crate::vm::stdcall_args(0),
        get_user_default_lang_id,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetUserDefaultUILanguage",
        crate::vm::stdcall_args(0),
        get_user_default_ui_language,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "IsValidLanguageGroup",
        crate::vm::stdcall_args(2),
        is_valid_language_group,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrencyFormatW",
        crate::vm::stdcall_args(6),
        get_currency_format_w,
    );
}

fn get_user_default_lang_id(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0x0409
}

fn get_user_default_ui_language(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0x0409
}

fn is_valid_language_group(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_lang_group, _flags) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn get_currency_format_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_locale, _flags, value_ptr, _format_ptr, out_ptr, out_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    if value_ptr == 0 {
        return 0;
    }
    let value = read_wstr_arg!(vm, value_ptr);
    let required = value.encode_utf16().count() + 1;
    if out_ptr == 0 || out_len == 0 {
        return required as u32;
    }
    write_utf16(vm, out_ptr, out_len as usize, &value)
}

