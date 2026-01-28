//! Miscellaneous FPU instruction handlers.

use crate::architecture::intel::x86::ins::core::ModRm;
use crate::vm::{Vm, VmError};

pub(super) fn fchs(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    if std::env::var("PE_VM_TRACE_FPU").is_ok() {
        eprintln!(
            "[pe_vm] FCHS value={} eip=0x{:08X}",
            value,
            vm.eip()
        );
    }
    vm.fpu_set_st(0, -value)
}

pub(super) fn fabs(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    if std::env::var("PE_VM_TRACE_FPU").is_ok() {
        eprintln!(
            "[pe_vm] FABS value={} eip=0x{:08X}",
            value,
            vm.eip()
        );
    }
    vm.fpu_set_st(0, value.abs())
}

pub(super) fn fxch(vm: &mut Vm, modrm: &ModRm) -> Result<(), VmError> {
    let idx = modrm.rm as usize;
    let st0 = vm.fpu_st(0)?;
    let sti = vm.fpu_st(idx)?;
    if std::env::var("PE_VM_TRACE_FPU").is_ok() {
        eprintln!(
            "[pe_vm] FXCH st({idx}) eip=0x{:08X}",
            vm.eip()
        );
    }
    vm.fpu_set_st(0, sti)?;
    vm.fpu_set_st(idx, st0)
}

pub(super) fn f2xm1(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    let result = (2.0_f64).powf(value) - 1.0;
    vm.fpu_set_st(0, result)
}

pub(super) fn fyl2x(vm: &mut Vm) -> Result<(), VmError> {
    let x = vm.fpu_st(0)?;
    let y = vm.fpu_st(1)?;
    let result = y * x.log2();
    vm.fpu_set_st(1, result)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}

pub(super) fn fyl2xp1(vm: &mut Vm) -> Result<(), VmError> {
    let x = vm.fpu_st(0)?;
    let y = vm.fpu_st(1)?;
    let result = y * (x + 1.0).log2();
    vm.fpu_set_st(1, result)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}

pub(super) fn fptan(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    let tan = value.tan();
    vm.fpu_set_st(0, tan)?;
    vm.fpu_push(1.0)
}

pub(super) fn fpatan(vm: &mut Vm) -> Result<(), VmError> {
    let x = vm.fpu_st(0)?;
    let y = vm.fpu_st(1)?;
    let result = y.atan2(x);
    vm.fpu_set_st(1, result)?;
    let _ = vm.fpu_pop()?;
    Ok(())
}

pub(super) fn fxtract(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    if value == 0.0 {
        vm.fpu_push(0.0)?;
        vm.fpu_set_st(0, 0.0)?;
        return Ok(());
    }
    let abs = value.abs();
    let exp = abs.log2().floor();
    let mut significand = abs / (2.0_f64).powf(exp);
    let mut exp_int = exp as i32;
    if significand >= 1.0 {
        significand *= 0.5;
        exp_int += 1;
    }
    let significand = significand.copysign(value);
    vm.fpu_push(exp_int as f64)?;
    vm.fpu_set_st(0, significand)?;
    Ok(())
}

pub(super) fn fprem(vm: &mut Vm) -> Result<(), VmError> {
    let x = vm.fpu_st(0)?;
    let y = vm.fpu_st(1)?;
    if y == 0.0 {
        return Ok(());
    }
    let q = (x / y).trunc();
    let rem = x - q * y;
    vm.fpu_set_st(0, rem)
}

pub(super) fn fprem1(vm: &mut Vm) -> Result<(), VmError> {
    let x = vm.fpu_st(0)?;
    let y = vm.fpu_st(1)?;
    if y == 0.0 {
        return Ok(());
    }
    let q = (x / y).round();
    let rem = x - q * y;
    vm.fpu_set_st(0, rem)
}

pub(super) fn fsincos(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    let sin = value.sin();
    let cos = value.cos();
    vm.fpu_set_st(0, sin)?;
    vm.fpu_push(cos)
}

pub(super) fn fsin(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    vm.fpu_set_st(0, value.sin())
}

pub(super) fn fcos(vm: &mut Vm) -> Result<(), VmError> {
    let value = vm.fpu_st(0)?;
    vm.fpu_set_st(0, value.cos())
}

pub(super) fn fdecstp(vm: &mut Vm) -> Result<(), VmError> {
    vm.fpu_dec_top();
    Ok(())
}

pub(super) fn fincstp(vm: &mut Vm) -> Result<(), VmError> {
    vm.fpu_inc_top();
    Ok(())
}
