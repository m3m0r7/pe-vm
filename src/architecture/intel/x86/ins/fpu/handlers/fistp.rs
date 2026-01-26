//! FISTP - Store integer and pop

use crate::architecture::intel::x86::ins::core::ModRm;
use crate::vm::{Vm, VmError};

use super::{mem_address, round_fpu, write_i64};

/// FISTP m32int (DB /3)
/// Store ST(0) to memory as 32-bit integer and pop the FPU stack
pub(super) fn fistp_m32(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let value = vm.fpu_pop()?;
    let rounded = round_fpu(value, vm.fpu_control());
    let int_value = if !rounded.is_finite()
        || rounded > i32::MAX as f64
        || rounded < i32::MIN as f64
    {
        i32::MIN
    } else {
        rounded as i32
    };
    vm.write_u32(addr, int_value as u32)?;
    Ok(())
}

/// FIST m32int (DB /2)
/// Store ST(0) to memory as 32-bit integer without popping
pub(super) fn fist_m32(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let value = vm.fpu_st(0)?;
    let rounded = round_fpu(value, vm.fpu_control());
    let int_value = if !rounded.is_finite()
        || rounded > i32::MAX as f64
        || rounded < i32::MIN as f64
    {
        i32::MIN
    } else {
        rounded as i32
    };
    vm.write_u32(addr, int_value as u32)?;
    Ok(())
}

/// FISTP m64int (DF /7)
/// Store ST(0) to memory as 64-bit integer and pop the FPU stack
pub(super) fn fistp_m64(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let value = vm.fpu_pop()?;
    if std::env::var("PE_VM_TRACE_FPU").is_ok() {
        eprintln!(
            "[pe_vm] FISTP m64 addr=0x{addr:08X} value={value} eip=0x{:08X}",
            vm.eip()
        );
    }
    let rounded = round_fpu(value, vm.fpu_control());
    let int_value = if !rounded.is_finite()
        || rounded > i64::MAX as f64
        || rounded < i64::MIN as f64
    {
        i64::MIN
    } else {
        rounded as i64
    };
    write_i64(vm, addr, int_value)
}
