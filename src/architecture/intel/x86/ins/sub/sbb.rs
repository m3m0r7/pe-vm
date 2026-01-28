use crate::vm::{Vm, VmError, REG_AL, REG_EAX};

use crate::architecture::intel::x86::ins::core::{
    decode_modrm, read_rm16, read_rm32, read_rm8, sbb16, sbb32, sbb8,
    update_flags_sub16_with_cf, update_flags_sub32_with_cf, update_flags_sub8_with_cf,
    write_rm16, write_rm32, write_rm8, ModRm, Prefixes,
};

pub(crate) fn sbb_rm8_r8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    let lhs = read_rm8(vm, &modrm, prefixes.segment_base)?;
    let rhs = vm.reg8(modrm.reg);
    let (result, cf) = sbb8(vm, lhs, rhs);
    write_rm8(vm, &modrm, prefixes.segment_base, result)?;
    update_flags_sub8_with_cf(vm, lhs, rhs, result, cf);
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn sbb_rm32_r32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if prefixes.operand_size_16 {
        let lhs = read_rm16(vm, &modrm, prefixes.segment_base)?;
        let rhs = vm.reg16(modrm.reg);
        let (result, cf) = sbb16(vm, lhs, rhs);
        write_rm16(vm, &modrm, prefixes.segment_base, result)?;
        update_flags_sub16_with_cf(vm, lhs, rhs, result, cf);
    } else {
        let lhs = read_rm32(vm, &modrm, prefixes.segment_base)?;
        let rhs = vm.reg32(modrm.reg);
        let (result, cf) = sbb32(vm, lhs, rhs);
        write_rm32(vm, &modrm, prefixes.segment_base, result)?;
        update_flags_sub32_with_cf(vm, lhs, rhs, result, cf);
    }
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn sbb_r8_rm8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    let lhs = vm.reg8(modrm.reg);
    let rhs = read_rm8(vm, &modrm, prefixes.segment_base)?;
    let (result, cf) = sbb8(vm, lhs, rhs);
    vm.set_reg8(modrm.reg, result);
    update_flags_sub8_with_cf(vm, lhs, rhs, result, cf);
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn sbb_r32_rm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if prefixes.operand_size_16 {
        let lhs = vm.reg16(modrm.reg);
        let rhs = read_rm16(vm, &modrm, prefixes.segment_base)?;
        let (result, cf) = sbb16(vm, lhs, rhs);
        vm.set_reg16(modrm.reg, result);
        update_flags_sub16_with_cf(vm, lhs, rhs, result, cf);
    } else {
        let lhs = vm.reg32(modrm.reg);
        let rhs = read_rm32(vm, &modrm, prefixes.segment_base)?;
        let (result, cf) = sbb32(vm, lhs, rhs);
        vm.set_reg32(modrm.reg, result);
        update_flags_sub32_with_cf(vm, lhs, rhs, result, cf);
    }
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn sbb_al_imm8(vm: &mut Vm, cursor: u32, _prefixes: Prefixes) -> Result<(), VmError> {
    let imm = vm.read_u8(cursor + 1)?;
    let lhs = vm.reg8(REG_AL);
    let (result, cf) = sbb8(vm, lhs, imm);
    vm.set_reg8(REG_AL, result);
    update_flags_sub8_with_cf(vm, lhs, imm, result, cf);
    vm.set_eip(cursor + 2);
    Ok(())
}

pub(crate) fn sbb_eax_imm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    if prefixes.operand_size_16 {
        let imm = vm.read_u16(cursor + 1)?;
        let lhs = vm.reg16(REG_EAX);
        let (result, cf) = sbb16(vm, lhs, imm);
        vm.set_reg16(REG_EAX, result);
        update_flags_sub16_with_cf(vm, lhs, imm, result, cf);
        vm.set_eip(cursor + 3);
    } else {
        let imm = vm.read_u32(cursor + 1)?;
        let lhs = vm.reg32(REG_EAX);
        let (result, cf) = sbb32(vm, lhs, imm);
        vm.set_reg32(REG_EAX, result);
        update_flags_sub32_with_cf(vm, lhs, imm, result, cf);
        vm.set_eip(cursor + 5);
    }
    Ok(())
}

pub(crate) fn sbb_rm32_imm(
    vm: &mut Vm,
    modrm: &ModRm,
    prefixes: Prefixes,
    imm: u32,
) -> Result<(), VmError> {
    let dst = read_rm32(vm, modrm, prefixes.segment_base)?;
    let (result, cf) = sbb32(vm, dst, imm);
    write_rm32(vm, modrm, prefixes.segment_base, result)?;
    update_flags_sub32_with_cf(vm, dst, imm, result, cf);
    Ok(())
}

pub(crate) fn sbb_rm8_imm(
    vm: &mut Vm,
    modrm: &ModRm,
    prefixes: Prefixes,
    imm: u8,
) -> Result<(), VmError> {
    let dst = read_rm8(vm, modrm, prefixes.segment_base)?;
    let (result, cf) = sbb8(vm, dst, imm);
    write_rm8(vm, modrm, prefixes.segment_base, result)?;
    update_flags_sub8_with_cf(vm, dst, imm, result, cf);
    Ok(())
}
