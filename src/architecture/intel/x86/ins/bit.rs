//! x86 bit test and modify instruction handlers.

use crate::vm::{Vm, VmError};

use super::core::{decode_modrm, read_rm16, read_rm32, write_rm32, Prefixes};

pub(crate) fn bt_rm32_r32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let index = vm.reg32(modrm.reg) & 0x1f;
    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let bit_set = (value & (1u32 << index)) != 0;
    vm.set_flags(vm.zf(), vm.sf(), vm.of(), bit_set, vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn bts_rm32_r32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let index = vm.reg32(modrm.reg) & 0x1f;
    let mask = 1u32 << index;
    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let bit_set = (value & mask) != 0;
    let new_value = value | mask;
    write_rm32(vm, &modrm, prefixes.segment_base, new_value)?;
    vm.set_flags(vm.zf(), vm.sf(), vm.of(), bit_set, vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn btr_rm32_r32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let index = vm.reg32(modrm.reg) & 0x1f;
    let mask = 1u32 << index;
    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let bit_set = (value & mask) != 0;
    let new_value = value & !mask;
    write_rm32(vm, &modrm, prefixes.segment_base, new_value)?;
    vm.set_flags(vm.zf(), vm.sf(), vm.of(), bit_set, vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn btc_rm32_r32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let index = vm.reg32(modrm.reg) & 0x1f;
    let mask = 1u32 << index;
    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let bit_set = (value & mask) != 0;
    let new_value = value ^ mask;
    write_rm32(vm, &modrm, prefixes.segment_base, new_value)?;
    vm.set_flags(vm.zf(), vm.sf(), vm.of(), bit_set, vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn bsf_r32_rm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    if prefixes.operand_size_16 {
        let value = read_rm16(vm, &modrm, prefixes.segment_base)?;
        let zf = value == 0;
        if !zf {
            let index = value.trailing_zeros();
            vm.set_reg16(modrm.reg, index as u16);
        }
        vm.set_flags(zf, vm.sf(), vm.of(), vm.cf(), vm.pf());
        vm.set_eip(cursor + 2 + modrm.len as u32);
        return Ok(());
    }

    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let zf = value == 0;
    if !zf {
        let index = value.trailing_zeros();
        vm.set_reg32(modrm.reg, index);
    }
    vm.set_flags(zf, vm.sf(), vm.of(), vm.cf(), vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn bsr_r32_rm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    if prefixes.operand_size_16 {
        let value = read_rm16(vm, &modrm, prefixes.segment_base)?;
        let zf = value == 0;
        if !zf {
            let index = 15u32.saturating_sub(value.leading_zeros());
            vm.set_reg16(modrm.reg, index as u16);
        }
        vm.set_flags(zf, vm.sf(), vm.of(), vm.cf(), vm.pf());
        vm.set_eip(cursor + 2 + modrm.len as u32);
        return Ok(());
    }

    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let zf = value == 0;
    if !zf {
        let index = 31u32.saturating_sub(value.leading_zeros());
        vm.set_reg32(modrm.reg, index);
    }
    vm.set_flags(zf, vm.sf(), vm.of(), vm.cf(), vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn group_ba(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let imm = vm.read_u8(cursor + 2 + modrm.len as u32)?;
    let bit = (imm & 0x1f) as u32;
    let mask = 1u32 << bit;
    let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
    let bit_set = (value & mask) != 0;
    let mut new_value = value;
    match modrm.reg {
        4 => {}
        5 => new_value = value | mask,
        6 => new_value = value & !mask,
        7 => new_value = value ^ mask,
        _ => return Err(VmError::UnsupportedInstruction(0xBA)),
    }
    if modrm.reg != 4 {
        write_rm32(vm, &modrm, prefixes.segment_base, new_value)?;
    }
    vm.set_flags(vm.zf(), vm.sf(), vm.of(), bit_set, vm.pf());
    vm.set_eip(cursor + 2 + modrm.len as u32 + 1);
    Ok(())
}
