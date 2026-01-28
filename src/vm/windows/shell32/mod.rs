//! SHELL32 stubs for shell execution helpers.

pub const DLL_NAME: &str = "SHELL32.dll";
const E_NOTIMPL: u32 = 0x8000_4001;

use crate::vm::Vm;

// Register shell entry points that may be imported by GUI DLLs.
pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "ShellExecuteA",
        crate::vm::stdcall_args(6),
        shell_execute_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ShellExecuteW",
        crate::vm::stdcall_args(6),
        shell_execute_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ShellExecuteExA",
        crate::vm::stdcall_args(1),
        shell_execute_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHBrowseForFolderA",
        crate::vm::stdcall_args(1),
        sh_browse_for_folder_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHBrowseForFolderW",
        crate::vm::stdcall_args(1),
        sh_browse_for_folder_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetMalloc",
        crate::vm::stdcall_args(1),
        sh_get_malloc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetSpecialFolderLocation",
        crate::vm::stdcall_args(3),
        sh_get_special_folder_location,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetPathFromIDListA",
        crate::vm::stdcall_args(2),
        sh_get_path_from_id_list_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetPathFromIDListW",
        crate::vm::stdcall_args(2),
        sh_get_path_from_id_list_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetFileInfoA",
        crate::vm::stdcall_args(5),
        sh_get_file_info_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SHGetFileInfoW",
        crate::vm::stdcall_args(5),
        sh_get_file_info_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "Shell_NotifyIconW",
        crate::vm::stdcall_args(2),
        shell_notify_icon_w,
    );
}

fn shell_execute_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hwnd, verb_ptr, file_ptr, params_ptr, dir_ptr, show_cmd) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let verb = read_str_arg!(vm, verb_ptr);
    let file = read_str_arg!(vm, file_ptr);
    let params = read_str_arg!(vm, params_ptr);
    let dir = read_str_arg!(vm, dir_ptr);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] ShellExecuteA verb={verb:?} file={file:?} params={params:?} dir={dir:?} show={show_cmd}"
        );
    }
    // ShellExecuteA returns > 32 on success.
    33
}

fn shell_execute_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hwnd, verb_ptr, file_ptr, params_ptr, dir_ptr, show_cmd) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let verb = read_wstr_arg!(vm, verb_ptr);
    let file = read_wstr_arg!(vm, file_ptr);
    let params = read_wstr_arg!(vm, params_ptr);
    let dir = read_wstr_arg!(vm, dir_ptr);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] ShellExecuteW verb={verb:?} file={file:?} params={params:?} dir={dir:?} show={show_cmd}"
        );
    }
    33
}

fn shell_execute_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (info_ptr,) = vm_args!(vm, stack_ptr; u32);
    if info_ptr == 0 {
        return 1;
    }
    let cb_size = vm.read_u32(info_ptr).unwrap_or(0);
    let verb_ptr = vm.read_u32(info_ptr.wrapping_add(0x0C)).unwrap_or(0);
    let file_ptr = vm.read_u32(info_ptr.wrapping_add(0x10)).unwrap_or(0);
    let params_ptr = vm.read_u32(info_ptr.wrapping_add(0x14)).unwrap_or(0);
    let dir_ptr = vm.read_u32(info_ptr.wrapping_add(0x18)).unwrap_or(0);
    let verb = read_str_arg!(vm, verb_ptr);
    let file = read_str_arg!(vm, file_ptr);
    let params = read_str_arg!(vm, params_ptr);
    let dir = read_str_arg!(vm, dir_ptr);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_DIALOG").is_ok() {
        eprintln!(
            "[pe_vm] ShellExecuteExA size=0x{cb_size:08X} verb={verb:?} file={file:?} params={params:?} dir={dir:?}"
        );
    }
    // hInstApp offset is 0x20 in the 32-bit SHELLEXECUTEINFOA struct.
    if cb_size >= 0x24 {
        let _ = vm.write_u32(info_ptr.wrapping_add(0x20), 33);
    }
    // hProcess offset is 0x38 in the 32-bit SHELLEXECUTEINFOA struct.
    if cb_size >= 0x3C {
        let handle = vm.next_thread_handle;
        vm.next_thread_handle = vm.next_thread_handle.wrapping_add(1);
        let _ = vm.write_u32(info_ptr.wrapping_add(0x38), handle);
    }
    1
}

fn sh_get_path_from_id_list_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, buffer) = vm_args!(vm, stack_ptr; u32, u32);
    if buffer != 0 {
        let mut path = vm.default_guest_root();
        if !path.ends_with(['\\', '/']) {
            path.push('\\');
        }
        let mut bytes = path.as_bytes().to_vec();
        bytes.push(0);
        let _ = vm.write_bytes(buffer, &bytes);
        1
    } else {
        0
    }
}

fn sh_browse_for_folder_a(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn sh_browse_for_folder_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn sh_get_malloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    E_NOTIMPL
}

fn sh_get_special_folder_location(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_hwnd, _csidl, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    E_NOTIMPL
}

fn sh_get_path_from_id_list_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, buffer) = vm_args!(vm, stack_ptr; u32, u32);
    if buffer == 0 {
        return 0;
    }
    let mut path = vm.default_guest_root();
    if !path.ends_with(['\\', '/']) {
        path.push('\\');
    }
    let mut units: Vec<u16> = path.encode_utf16().collect();
    units.push(0);
    for (idx, unit) in units.into_iter().enumerate() {
        let _ = vm.write_u16(buffer + (idx as u32) * 2, unit);
    }
    1
}

fn sh_get_file_info_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_path_ptr, _attrs, info_ptr, info_size, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if info_ptr == 0 || info_size == 0 {
        return 0;
    }
    let _ = vm.memset(info_ptr, 0, info_size as usize);
    1
}

fn sh_get_file_info_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_path_ptr, _attrs, info_ptr, info_size, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if info_ptr == 0 || info_size == 0 {
        return 0;
    }
    let _ = vm.memset(info_ptr, 0, info_size as usize);
    1
}

fn shell_notify_icon_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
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
    fn test_shell_execute_a_returns_success() {
        let mut vm = create_test_vm();
        let result = shell_execute_a(&mut vm, 0);
        // ShellExecuteA returns > 32 on success
        assert!(result > 32);
    }

    #[test]
    fn test_shell_execute_ex_a_returns_success() {
        let mut vm = create_test_vm();
        let result = shell_execute_ex_a(&mut vm, 0);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_sh_browse_for_folder_a_returns_null() {
        let mut vm = create_test_vm();
        let result = sh_browse_for_folder_a(&mut vm, 0);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_sh_get_path_from_id_list_a_null_buffer() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        vm.write_u32(stack + 8, 0).unwrap(); // null buffer
        let result = sh_get_path_from_id_list_a(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_sh_get_path_from_id_list_a_with_buffer() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let buffer = vm.heap_start as u32;
        vm.write_u32(stack + 8, buffer).unwrap();
        let result = sh_get_path_from_id_list_a(&mut vm, stack);
        assert_eq!(result, 1);
        // Should write "C:\" to buffer
        let path = read_wide_or_utf16le_str!(&vm, buffer);
        assert_eq!(path, "C:\\");
    }

    #[test]
    fn test_sh_get_file_info_a_returns_zero() {
        let mut vm = create_test_vm();
        let result = sh_get_file_info_a(&mut vm, 0);
        assert_eq!(result, 0);
    }
}
