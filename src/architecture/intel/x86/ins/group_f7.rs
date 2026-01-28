//! x86 group F7 instruction handlers.

use crate::vm::{Vm, VmError, REG_EAX, REG_EDX};

use super::core::{
    decode_modrm, read_rm16, read_rm32, update_flags_logic16, update_flags_logic32,
    update_flags_sub16, Prefixes,
};
use super::{logic, sub};

pub(crate) fn exec(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    match modrm.reg {
        0 => {
            if prefixes.operand_size_16 {
                let imm = vm.read_u16(cursor + 1 + modrm.len as u32)?;
                let lhs = read_rm16(vm, &modrm, prefixes.segment_base)?;
                let result = lhs & imm;
                update_flags_logic16(vm, result);
                vm.set_eip(cursor + 1 + modrm.len as u32 + 2);
            } else {
                let imm = vm.read_u32(cursor + 1 + modrm.len as u32)?;
                let lhs = read_rm32(vm, &modrm, prefixes.segment_base)?;
                let result = lhs & imm;
                update_flags_logic32(vm, result);
                vm.set_eip(cursor + 1 + modrm.len as u32 + 4);
            }
        }
        2 => {
            if prefixes.operand_size_16 {
                let value = read_rm16(vm, &modrm, prefixes.segment_base)?;
                let result = !value;
                super::core::write_rm16(vm, &modrm, prefixes.segment_base, result)?;
            } else {
                logic::not_rm32(vm, &modrm, prefixes)?;
            }
            vm.set_eip(cursor + 1 + modrm.len as u32);
        }
        3 => {
            if prefixes.operand_size_16 {
                let value = read_rm16(vm, &modrm, prefixes.segment_base)?;
                let result = (0u16).wrapping_sub(value);
                update_flags_sub16(vm, 0, value, result);
                super::core::write_rm16(vm, &modrm, prefixes.segment_base, result)?;
            } else {
                sub::neg_rm32(vm, &modrm, prefixes)?;
            }
            vm.set_eip(cursor + 1 + modrm.len as u32);
        }
        4 => {
            if prefixes.operand_size_16 {
                let value = read_rm16(vm, &modrm, prefixes.segment_base)? as u32;
                let ax = vm.reg16(REG_EAX) as u32;
                let result = ax.wrapping_mul(value);
                vm.set_reg16(REG_EAX, result as u16);
                vm.set_reg16(REG_EDX, (result >> 16) as u16);
                let overflow = (result >> 16) != 0;
                vm.set_flags(vm.zf(), vm.sf(), overflow, overflow, vm.pf());
            } else {
                let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
                let eax = vm.reg32(REG_EAX);
                let result = (eax as u64) * (value as u64);
                vm.set_reg32(REG_EAX, result as u32);
                vm.set_reg32(REG_EDX, (result >> 32) as u32);
                let overflow = (result >> 32) != 0;
                vm.set_flags(vm.zf(), vm.sf(), overflow, overflow, vm.pf());
            }
            vm.set_eip(cursor + 1 + modrm.len as u32);
        }
        5 => {
            if prefixes.operand_size_16 {
                let value = read_rm16(vm, &modrm, prefixes.segment_base)? as i16 as i32;
                let ax = vm.reg16(REG_EAX) as i16 as i32;
                let result = ax.wrapping_mul(value);
                let low = result as u16;
                let high = (result >> 16) as u16;
                vm.set_reg16(REG_EAX, low);
                vm.set_reg16(REG_EDX, high);
                let sign_ext = if (low & 0x8000) != 0 { 0xFFFF } else { 0 };
                let overflow = high != sign_ext;
                vm.set_flags(vm.zf(), vm.sf(), overflow, overflow, vm.pf());
            } else {
                let value = read_rm32(vm, &modrm, prefixes.segment_base)? as i32 as i64;
                let eax = vm.reg32(REG_EAX) as i32 as i64;
                let result = eax.wrapping_mul(value);
                let low = result as u32;
                let high = (result >> 32) as u32;
                vm.set_reg32(REG_EAX, low);
                vm.set_reg32(REG_EDX, high);
                let sign_ext = if (low & 0x8000_0000) != 0 {
                    0xFFFF_FFFF
                } else {
                    0
                };
                let overflow = high != sign_ext;
                vm.set_flags(vm.zf(), vm.sf(), overflow, overflow, vm.pf());
            }
            vm.set_eip(cursor + 1 + modrm.len as u32);
        }
        6 => {
            if prefixes.operand_size_16 {
                let divisor = read_rm16(vm, &modrm, prefixes.segment_base)? as u32;
                if divisor == 0 {
                    return Err(VmError::DivideError);
                }
                let dividend =
                    ((vm.reg16(REG_EDX) as u32) << 16) | (vm.reg16(REG_EAX) as u32);
                let quotient = dividend / divisor;
                if quotient > u16::MAX as u32 {
                    return Err(VmError::DivideError);
                }
                let remainder = dividend % divisor;
                vm.set_reg16(REG_EAX, quotient as u16);
                vm.set_reg16(REG_EDX, remainder as u16);
            } else {
                let divisor = read_rm32(vm, &modrm, prefixes.segment_base)?;
                if divisor == 0 {
                    return Err(VmError::DivideError);
                }
                let dividend = ((vm.reg32(REG_EDX) as u64) << 32) | (vm.reg32(REG_EAX) as u64);
                let quotient = dividend / divisor as u64;
                if quotient > u32::MAX as u64 {
                    return Err(VmError::DivideError);
                }
                let remainder = dividend % divisor as u64;
                vm.set_reg32(REG_EAX, quotient as u32);
                vm.set_reg32(REG_EDX, remainder as u32);
            }
            vm.set_eip(cursor + 1 + modrm.len as u32);
        }
        7 => {
            if prefixes.operand_size_16 {
                let divisor = read_rm16(vm, &modrm, prefixes.segment_base)? as i16 as i32;
                if divisor == 0 {
                    return Err(VmError::DivideError);
                }
                let high = vm.reg16(REG_EDX) as i16 as i32;
                let low = vm.reg16(REG_EAX) as i16 as i32;
                let dividend = (high << 16) | (low & 0xFFFF);
                let quotient = dividend / divisor;
                if quotient < i16::MIN as i32 || quotient > i16::MAX as i32 {
                    return Err(VmError::DivideError);
                }
                let remainder = dividend % divisor;
                vm.set_reg16(REG_EAX, quotient as u16);
                vm.set_reg16(REG_EDX, remainder as u16);
            } else {
                let divisor = read_rm32(vm, &modrm, prefixes.segment_base)? as i32 as i64;
                if divisor == 0 {
                    return Err(VmError::DivideError);
                }
                let high = vm.reg32(REG_EDX) as i32 as i64;
                let low = vm.reg32(REG_EAX) as i64;
                let dividend = (high << 32) | (low & 0xFFFF_FFFF);
                let quotient = dividend / divisor;
                if quotient < i32::MIN as i64 || quotient > i32::MAX as i64 {
                    return Err(VmError::DivideError);
                }
                let remainder = dividend % divisor;
                vm.set_reg32(REG_EAX, quotient as u32);
                vm.set_reg32(REG_EDX, remainder as u32);
            }
            vm.set_eip(cursor + 1 + modrm.len as u32);
        }
        _ => return Err(VmError::UnsupportedInstruction(0xF7)),
    }
    Ok(())
}
