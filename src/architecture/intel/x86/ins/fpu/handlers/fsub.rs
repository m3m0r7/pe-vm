//! FSUBP/FSUBRP - Subtract and pop

use crate::architecture::intel::x86::ins::core::ModRm;
use crate::vm::{Vm, VmError};

use super::{mem_address, read_f32, read_f64};

/// FSUB m32real (D8 /4)
pub(super) fn fsub_m32(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f32(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, st0 - operand)
}

/// FSUBR m32real (D8 /5)
pub(super) fn fsubr_m32(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f32(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, operand - st0)
}

/// FSUB m64real (DC /4)
pub(super) fn fsub_m64(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f64(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, st0 - operand)
}

/// FSUBR m64real (DC /5)
pub(super) fn fsubr_m64(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f64(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, operand - st0)
}

/// FSUBP ST(i), ST(0) (DE E8+i)
pub(super) fn fsubp(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    vm.fpu_set_st(idx, sti - st0)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}

/// FSUBRP ST(i), ST(0) (DE E0+i)
pub(super) fn fsubrp(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    vm.fpu_set_st(idx, st0 - sti)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}
