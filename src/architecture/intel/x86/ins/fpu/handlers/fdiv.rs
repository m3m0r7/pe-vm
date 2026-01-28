//! FDIV/FDIVR - Divide

use crate::architecture::intel::x86::ins::core::ModRm;
use crate::vm::{Vm, VmError};

use super::{mem_address, read_f32, read_f64};

/// FDIV ST(0), ST(i) (D8 F0+i)
pub(super) fn fdiv(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    vm.fpu_set_st(0, st0 / sti)
}

/// FDIVR ST(0), ST(i) (D8 F8+i)
pub(super) fn fdivr(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    vm.fpu_set_st(0, sti / st0)
}

/// FDIVP ST(i), ST(0) (DE F8+i)
pub(super) fn fdivp(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    vm.fpu_set_st(idx, sti / st0)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}

/// FDIVRP ST(i), ST(0) (DE F0+i)
pub(super) fn fdivrp(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    vm.fpu_set_st(idx, st0 / sti)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}

/// FDIV m32real (D8 /6)
pub(super) fn fdiv_m32(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f32(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, st0 / operand)
}

/// FDIVR m32real (D8 /7)
pub(super) fn fdivr_m32(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f32(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, operand / st0)
}

/// FDIV m64real (DC /6)
pub(super) fn fdiv_m64(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f64(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, st0 / operand)
}

/// FDIVR m64real (DC /7)
pub(super) fn fdivr_m64(vm: &mut Vm, modrm: &ModRm, segment: u32) -> Result<(), VmError> {
    let addr = mem_address(vm, modrm, segment)?;
    let operand = read_f64(vm, addr)?;
    let st0 = vm.fpu_st(0)?;
    vm.fpu_set_st(0, operand / st0)
}
