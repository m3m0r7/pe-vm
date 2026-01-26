use crate::vm::windows::user32::DLL_NAME;
use crate::vm::Vm;

use super::constants::DUMMY_HDC;

fn release_dc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, hdc) = vm_args!(vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] ReleaseDC hwnd=0x{hwnd:08X} hdc=0x{hdc:08X}"
        );
    }
    if hwnd == 0 || hdc == 0 {
        return 0;
    }
    1
}

fn end_paint(_vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (hwnd, ps_ptr) = vm_args!(_vm, stack_ptr; u32, u32);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] EndPaint hwnd=0x{hwnd:08X} ps=0x{ps_ptr:08X}"
        );
    }
    if hwnd == 0 || ps_ptr == 0 {
        return 0;
    }
    1
}

fn create_accelerator_table_a(_vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (accel_ptr, count) = vm_args!(_vm, stack_ptr; u32, i32);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] CreateAcceleratorTableA accel=0x{accel_ptr:08X} count={count}"
        );
    }
    if accel_ptr == 0 || count <= 0 {
        return 0;
    }
    1
}

fn destroy_accelerator_table(_vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (haccel,) = vm_args!(_vm, stack_ptr; u32);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] DestroyAcceleratorTable haccel=0x{haccel:08X}");
    }
    if haccel == 0 {
        return 0;
    }
    1
}

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(DLL_NAME, "GetDC", crate::vm::stdcall_args(1), get_dc);
    vm.register_import_stdcall(
        DLL_NAME,
        "ReleaseDC",
        crate::vm::stdcall_args(2),
        release_dc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "BeginPaint",
        crate::vm::stdcall_args(2),
        begin_paint,
    );
    vm.register_import_stdcall(DLL_NAME, "EndPaint", crate::vm::stdcall_args(2), end_paint);
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateAcceleratorTableA",
        crate::vm::stdcall_args(2),
        create_accelerator_table_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DestroyAcceleratorTable",
        crate::vm::stdcall_args(1),
        destroy_accelerator_table,
    );
}

pub(super) fn get_dc(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    DUMMY_HDC
}

pub(super) fn begin_paint(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, ps_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if ps_ptr != 0 {
        let _ = vm.write_bytes(ps_ptr, &[0u8; 64]);
    }
    DUMMY_HDC
}
