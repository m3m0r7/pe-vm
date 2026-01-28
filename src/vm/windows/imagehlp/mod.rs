//! IMAGEHLP.dll stubs.

pub const DLL_NAME: &str = "imagehlp.dll";

use crate::vm::Vm;

fn make_sure_directory_path_exists(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "MakeSureDirectoryPathExists");
    let (path_ptr,) = vm_args!(vm, stack_ptr; u32);
    if path_ptr == 0 {
        return 0;
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    if path.is_empty() {
        return 0;
    }
    let host_path = vm.map_path(&path);
    let host_path = host_path.as_str();
    let target = if host_path.ends_with(['\\', '/']) {
        std::path::Path::new(host_path)
    } else {
        std::path::Path::new(host_path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(host_path))
    };
    if target.as_os_str().is_empty() {
        return 0;
    }
    std::fs::create_dir_all(target).map(|_| 1).unwrap_or(0)
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "MakeSureDirectoryPathExists",
        crate::vm::stdcall_args(1),
        make_sure_directory_path_exists,
    );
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
    fn test_make_sure_directory_path_exists_returns_false_on_null() {
        let mut vm = create_test_vm();
        let result = make_sure_directory_path_exists(&mut vm, 0);
        assert_eq!(result, 0);
    }
}
