//! User32 class registration stubs.

use crate::vm::windows::user32::DLL_NAME;
use crate::vm::Vm;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const WNDCLASSEX_SIZE: u32 = 48;
const WNDCLASSEX_WNDPROC_OFFSET: u32 = 8;
const WNDCLASSEX_NAME_OFFSET: u32 = 40;
const WNDCLASS_WNDPROC_OFFSET: u32 = 4;
const WNDCLASS_NAME_OFFSET: u32 = 36;

const FIRST_CLASS_ATOM: u16 = 0xC000;

#[derive(Clone, Debug)]
pub(super) struct WindowClass {
    pub(super) name: String,
    pub(super) wnd_proc: u32,
    pub(super) atom: u16,
}

#[derive(Default)]
struct ClassRegistry {
    next_atom: u16,
    by_name: HashMap<String, WindowClass>,
    by_atom: HashMap<u16, WindowClass>,
}

fn class_registry() -> &'static Mutex<ClassRegistry> {
    static REGISTRY: OnceLock<Mutex<ClassRegistry>> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        Mutex::new(ClassRegistry {
            next_atom: FIRST_CLASS_ATOM,
            ..ClassRegistry::default()
        })
    })
}

pub(super) fn lookup_class_by_name(name: &str) -> Option<WindowClass> {
    let registry = class_registry().lock().expect("class registry");
    registry.by_name.get(name).cloned()
}

pub(super) fn lookup_class_by_atom(atom: u16) -> Option<WindowClass> {
    let registry = class_registry().lock().expect("class registry");
    registry.by_atom.get(&atom).cloned()
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "GetClassInfoExA",
        crate::vm::stdcall_args(3),
        get_class_info_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetClassInfoExW",
        crate::vm::stdcall_args(3),
        get_class_info_ex_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetClassInfoW",
        crate::vm::stdcall_args(3),
        get_class_info_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterClassA",
        crate::vm::stdcall_args(1),
        register_class_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterClassW",
        crate::vm::stdcall_args(1),
        register_class_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterClassExA",
        crate::vm::stdcall_args(1),
        register_class_ex_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterClassExW",
        crate::vm::stdcall_args(1),
        register_class_ex_w,
    );
}

fn get_class_info_w(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn resolve_class(vm: &Vm, class_ptr: u32, wide: bool) -> Option<WindowClass> {
    if class_ptr == 0 {
        return None;
    }
    if class_ptr & 0xFFFF_0000 == 0 {
        return lookup_class_by_atom(class_ptr as u16);
    }
    let name = if wide {
        read_wstr_arg!(vm, class_ptr)
    } else {
        read_str_arg!(vm, class_ptr)
    };
    if name.is_empty() {
        return None;
    }
    lookup_class_by_name(&name)
}

fn register_class_internal(
    vm: &mut Vm,
    class_ptr: u32,
    wide: bool,
    wnd_proc_offset: u32,
    name_offset: u32,
) -> u32 {
    if class_ptr == 0 {
        return 0;
    }
    let wnd_proc = vm.read_u32(class_ptr + wnd_proc_offset).unwrap_or(0);
    let name_ptr = vm.read_u32(class_ptr + name_offset).unwrap_or(0);
    if name_ptr == 0 {
        return 0;
    }
    let name = if wide {
        read_wstr_arg!(vm, name_ptr)
    } else {
        read_str_arg!(vm, name_ptr)
    };
    if name.is_empty() {
        return 0;
    }
    if std::env::var("PE_VM_TRACE_MSG").is_ok() {
        eprintln!(
            "[pe_vm] RegisterClass{} name={name:?} wndproc=0x{wnd_proc:08X}",
            if wide { "W" } else { "A" }
        );
    }
    let mut registry = class_registry().lock().expect("class registry");
    if let Some(existing) = registry.by_name.get(&name) {
        return existing.atom as u32;
    }
    let mut atom = registry.next_atom;
    if atom == 0 {
        atom = FIRST_CLASS_ATOM;
    }
    registry.next_atom = atom.wrapping_add(1);
    let class = WindowClass {
        name: name.clone(),
        wnd_proc,
        atom,
    };
    registry.by_name.insert(name, class.clone());
    registry.by_atom.insert(atom, class);
    atom as u32
}

fn register_class_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (class_ptr,) = vm_args!(vm, stack_ptr; u32);
    register_class_internal(
        vm,
        class_ptr,
        false,
        WNDCLASS_WNDPROC_OFFSET,
        WNDCLASS_NAME_OFFSET,
    )
}

fn register_class_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (class_ptr,) = vm_args!(vm, stack_ptr; u32);
    register_class_internal(
        vm,
        class_ptr,
        true,
        WNDCLASS_WNDPROC_OFFSET,
        WNDCLASS_NAME_OFFSET,
    )
}

fn register_class_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (class_ptr,) = vm_args!(vm, stack_ptr; u32);
    register_class_internal(
        vm,
        class_ptr,
        false,
        WNDCLASSEX_WNDPROC_OFFSET,
        WNDCLASSEX_NAME_OFFSET,
    )
}

fn register_class_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (class_ptr,) = vm_args!(vm, stack_ptr; u32);
    register_class_internal(
        vm,
        class_ptr,
        true,
        WNDCLASSEX_WNDPROC_OFFSET,
        WNDCLASSEX_NAME_OFFSET,
    )
}

fn get_class_info_ex_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, class_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, WNDCLASSEX_SIZE);
        let _ = vm.write_bytes(out_ptr + 4, &[0u8; 44]);
        if let Some(class) = resolve_class(vm, class_ptr, false) {
            let _ = vm.write_u32(out_ptr + WNDCLASSEX_WNDPROC_OFFSET, class.wnd_proc);
        }
    }
    1
}

fn get_class_info_ex_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, class_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, WNDCLASSEX_SIZE);
        let _ = vm.write_bytes(out_ptr + 4, &[0u8; 44]);
        if let Some(class) = resolve_class(vm, class_ptr, true) {
            let _ = vm.write_u32(out_ptr + WNDCLASSEX_WNDPROC_OFFSET, class.wnd_proc);
        }
    }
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
    fn test_get_class_info_ex_a_writes_wndclassex() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 16;
        let out_ptr = vm.heap_start as u32;
        vm.write_u32(stack + 12, out_ptr).unwrap();
        let result = get_class_info_ex_a(&mut vm, stack);
        assert_eq!(result, 1);
        // Check that cbSize was written
        assert_eq!(vm.read_u32(out_ptr).unwrap(), WNDCLASSEX_SIZE);
    }

    #[test]
    fn test_get_class_info_ex_w_writes_wndclassex() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 16;
        let out_ptr = vm.heap_start as u32;
        vm.write_u32(stack + 12, out_ptr).unwrap();
        let result = get_class_info_ex_w(&mut vm, stack);
        assert_eq!(result, 1);
        assert_eq!(vm.read_u32(out_ptr).unwrap(), WNDCLASSEX_SIZE);
    }

    #[test]
    fn test_get_class_info_ex_a_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 16;
        vm.write_u32(stack + 12, 0).unwrap(); // null output
        let result = get_class_info_ex_a(&mut vm, stack);
        assert_eq!(result, 1);
    }

    #[test]
    fn test_register_class_ex_a_returns_atom() {
        let mut vm = create_test_vm();
        let class_ptr = vm.heap_start as u32;
        let name_ptr = class_ptr + 64;
        let _ = vm.write_u32(class_ptr + WNDCLASSEX_WNDPROC_OFFSET, 0x1234);
        let _ = vm.write_u32(class_ptr + WNDCLASSEX_NAME_OFFSET, name_ptr);
        let _ = vm.write_bytes(name_ptr, b"TestClass\0");
        let stack = vm.stack_top - 8;
        let _ = vm.write_u32(stack + 4, class_ptr);
        let result = register_class_ex_a(&mut vm, stack);
        assert_ne!(result, 0);
    }

    #[test]
    fn test_register_class_ex_w_returns_atom() {
        let mut vm = create_test_vm();
        let class_ptr = vm.heap_start as u32;
        let name_ptr = class_ptr + 64;
        let _ = vm.write_u32(class_ptr + WNDCLASSEX_WNDPROC_OFFSET, 0x1234);
        let _ = vm.write_u32(class_ptr + WNDCLASSEX_NAME_OFFSET, name_ptr);
        let _ = vm.write_u16(name_ptr, b'T' as u16);
        let _ = vm.write_u16(name_ptr + 2, b'e' as u16);
        let _ = vm.write_u16(name_ptr + 4, b's' as u16);
        let _ = vm.write_u16(name_ptr + 6, b't' as u16);
        let _ = vm.write_u16(name_ptr + 8, 0);
        let stack = vm.stack_top - 8;
        let _ = vm.write_u32(stack + 4, class_ptr);
        let result = register_class_ex_w(&mut vm, stack);
        assert_ne!(result, 0);
    }
}
