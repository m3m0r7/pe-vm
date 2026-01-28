//! x86 mov and lea instruction handlers.

use std::sync::OnceLock;

use crate::vm::{Vm, VmError, REG_AL, REG_EAX, REG_ECX, REG_EDI, REG_ESI};

use super::core::{
    calc_ea, decode_modrm, read_rm16, read_rm32, read_rm8, segment_value, update_flags_sub16,
    update_flags_sub32, update_flags_sub8, write_rm16, write_rm32, write_rm8, Prefixes,
};

pub(crate) fn mov_rm8_r8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    let value = vm.reg8(modrm.reg);
    write_rm8(vm, &modrm, prefixes.segment_base, value)?;
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn mov_rm32_r32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if prefixes.operand_size_16 {
        let value = vm.reg16(modrm.reg);
        write_rm16(vm, &modrm, prefixes.segment_base, value)?;
    } else {
        let value = vm.reg32(modrm.reg);
        write_rm32(vm, &modrm, prefixes.segment_base, value)?;
    }
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn mov_r8_rm8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    let value = read_rm8(vm, &modrm, prefixes.segment_base)?;
    vm.set_reg8(modrm.reg, value);
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn mov_r32_rm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if prefixes.operand_size_16 {
        let value = read_rm16(vm, &modrm, prefixes.segment_base)?;
        vm.set_reg16(modrm.reg, value);
    } else {
        let value = read_rm32(vm, &modrm, prefixes.segment_base)?;
        vm.set_reg32(modrm.reg, value);
    }
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn mov_seg_to_rm16(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    if !prefixes.operand_size_16 {
        return Err(VmError::UnsupportedInstruction(0x8C));
    }
    let modrm = decode_modrm(vm, cursor + 1)?;
    let value = segment_value(modrm.reg);
    write_rm16(vm, &modrm, prefixes.segment_base, value)?;
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn lea(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    let addr = calc_ea(vm, &modrm, prefixes.segment_base)?;
    vm.set_reg32(modrm.reg, addr);
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn mov_r8_imm8(vm: &mut Vm, cursor: u32, _prefixes: Prefixes) -> Result<(), VmError> {
    let opcode = vm.read_u8(cursor)?;
    let reg = opcode - 0xB0;
    let imm = vm.read_u8(cursor + 1)?;
    vm.set_reg8(reg, imm);
    vm.set_eip(cursor + 2);
    Ok(())
}

pub(crate) fn mov_r32_imm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let opcode = vm.read_u8(cursor)?;
    let reg = opcode - 0xB8;
    if prefixes.operand_size_16 {
        let imm = vm.read_u16(cursor + 1)?;
        vm.set_reg16(reg, imm);
        vm.set_eip(cursor + 3);
    } else {
        let imm = vm.read_u32(cursor + 1)?;
        vm.set_reg32(reg, imm);
        vm.set_eip(cursor + 5);
    }
    Ok(())
}

pub(crate) fn mov_rm8_imm8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if modrm.reg != 0 {
        return Err(VmError::UnsupportedInstruction(0xC6));
    }
    let imm = vm.read_u8(cursor + 1 + modrm.len as u32)?;
    write_rm8(vm, &modrm, prefixes.segment_base, imm)?;
    vm.set_eip(cursor + 1 + modrm.len as u32 + 1);
    Ok(())
}

pub(crate) fn mov_rm32_imm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if modrm.reg != 0 {
        return Err(VmError::UnsupportedInstruction(0xC7));
    }
    if prefixes.operand_size_16 {
        let imm = vm.read_u16(cursor + 1 + modrm.len as u32)?;
        write_rm16(vm, &modrm, prefixes.segment_base, imm)?;
        vm.set_eip(cursor + 1 + modrm.len as u32 + 2);
    } else {
        let imm = vm.read_u32(cursor + 1 + modrm.len as u32)?;
        write_rm32(vm, &modrm, prefixes.segment_base, imm)?;
        vm.set_eip(cursor + 1 + modrm.len as u32 + 4);
    }
    Ok(())
}

pub(crate) fn mov_moffs_to_eax(
    vm: &mut Vm,
    cursor: u32,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let addr = vm.read_u32(cursor + 1)?.wrapping_add(prefixes.segment_base);
    if prefixes.operand_size_16 {
        let value = vm.read_u16(addr)?;
        vm.set_reg16(0, value);
    } else {
        let value = vm.read_u32(addr)?;
        vm.set_reg32(REG_EAX, value);
    }
    vm.set_eip(cursor + 5);
    Ok(())
}

pub(crate) fn mov_moffs_to_al(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let addr = vm.read_u32(cursor + 1)?.wrapping_add(prefixes.segment_base);
    let value = vm.read_u8(addr)?;
    vm.set_reg8(REG_AL, value);
    vm.set_eip(cursor + 5);
    Ok(())
}

pub(crate) fn mov_al_to_moffs(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let addr = vm.read_u32(cursor + 1)?.wrapping_add(prefixes.segment_base);
    let value = vm.reg8(REG_AL);
    vm.write_u8(addr, value)?;
    vm.set_eip(cursor + 5);
    Ok(())
}

pub(crate) fn mov_eax_to_moffs(
    vm: &mut Vm,
    cursor: u32,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let addr = vm.read_u32(cursor + 1)?.wrapping_add(prefixes.segment_base);
    if prefixes.operand_size_16 {
        let value = vm.reg16(0);
        vm.write_u16(addr, value)?;
    } else {
        let value = vm.reg32(REG_EAX);
        vm.write_u32(addr, value)?;
    }
    vm.set_eip(cursor + 5);
    Ok(())
}

pub(crate) fn movsd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let size = if prefixes.operand_size_16 { 2u32 } else { 4u32 };
    let repeats = prefixes.rep;
    let count = if repeats { vm.reg32(REG_ECX) } else { 1 };
    if repeats && std::env::var("PE_VM_TRACE_REP").is_ok() {
        eprintln!(
            "[pe_vm] rep movs size={size} count={count} esi=0x{:08X} edi=0x{:08X}",
            vm.reg32(REG_ESI),
            vm.reg32(REG_EDI)
        );
    }
    if repeats && try_fast_rep_movs(vm, cursor, size, count) {
        return Ok(());
    }
    let mut src = vm.reg32(REG_ESI);
    let mut dst = vm.reg32(REG_EDI);
    for _ in 0..count {
        if size == 2 {
            let value = vm.read_u16(src)?;
            vm.write_u16(dst, value)?;
            if vm.df() {
                src = src.wrapping_sub(2);
                dst = dst.wrapping_sub(2);
            } else {
                src = src.wrapping_add(2);
                dst = dst.wrapping_add(2);
            }
        } else {
            let value = vm.read_u32(src)?;
            vm.write_u32(dst, value)?;
            if vm.df() {
                src = src.wrapping_sub(4);
                dst = dst.wrapping_sub(4);
            } else {
                src = src.wrapping_add(4);
                dst = dst.wrapping_add(4);
            }
        }
    }
    vm.set_reg32(REG_ESI, src);
    vm.set_reg32(REG_EDI, dst);
    if repeats {
        vm.set_reg32(REG_ECX, 0);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn cmpsb(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    cmps_common(vm, cursor, prefixes, 1)
}

pub(crate) fn cmpsd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let size = if prefixes.operand_size_16 { 2 } else { 4 };
    cmps_common(vm, cursor, prefixes, size)
}

pub(crate) fn movsb(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let repeats = prefixes.rep;
    let count = if repeats { vm.reg32(REG_ECX) } else { 1 };
    if repeats && std::env::var("PE_VM_TRACE_REP").is_ok() {
        eprintln!(
            "[pe_vm] rep movsb count={count} esi=0x{:08X} edi=0x{:08X}",
            vm.reg32(REG_ESI),
            vm.reg32(REG_EDI)
        );
    }
    if repeats && try_fast_rep_movs(vm, cursor, 1, count) {
        return Ok(());
    }
    let mut src = vm.reg32(REG_ESI);
    let mut dst = vm.reg32(REG_EDI);
    for _ in 0..count {
        let value = vm.read_u8(src)?;
        vm.write_u8(dst, value)?;
        if vm.df() {
            src = src.wrapping_sub(1);
            dst = dst.wrapping_sub(1);
        } else {
            src = src.wrapping_add(1);
            dst = dst.wrapping_add(1);
        }
    }
    vm.set_reg32(REG_ESI, src);
    vm.set_reg32(REG_EDI, dst);
    if repeats {
        vm.set_reg32(REG_ECX, 0);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

fn cmps_common(vm: &mut Vm, cursor: u32, prefixes: Prefixes, size: u32) -> Result<(), VmError> {
    let repeats = prefixes.rep || prefixes.repne;
    let mut remaining = if repeats { vm.reg32(REG_ECX) } else { 1 };
    let mut esi = vm.reg32(REG_ESI);
    let mut edi = vm.reg32(REG_EDI);
    while remaining > 0 {
        match size {
            1 => {
                let src = vm.read_u8(esi)?;
                let dst = vm.read_u8(edi)?;
                let result = dst.wrapping_sub(src);
                update_flags_sub8(vm, dst, src, result);
            }
            2 => {
                let src = vm.read_u16(esi)?;
                let dst = vm.read_u16(edi)?;
                let result = dst.wrapping_sub(src);
                update_flags_sub16(vm, dst, src, result);
            }
            4 => {
                let src = vm.read_u32(esi)?;
                let dst = vm.read_u32(edi)?;
                let result = dst.wrapping_sub(src);
                update_flags_sub32(vm, dst, src, result);
            }
            _ => unreachable!(),
        }
        if vm.df() {
            esi = esi.wrapping_sub(size);
            edi = edi.wrapping_sub(size);
        } else {
            esi = esi.wrapping_add(size);
            edi = edi.wrapping_add(size);
        }
        remaining = remaining.wrapping_sub(1);
        if !repeats {
            break;
        }
        let condition = if prefixes.rep { vm.zf() } else { !vm.zf() };
        if !condition || remaining == 0 {
            break;
        }
    }
    if repeats {
        vm.set_reg32(REG_ECX, remaining);
    }
    vm.set_reg32(REG_ESI, esi);
    vm.set_reg32(REG_EDI, edi);
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn lodsb(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let count = if prefixes.rep { vm.reg32(REG_ECX) } else { 1 };
    let mut src = vm.reg32(REG_ESI);
    for _ in 0..count {
        let value = vm.read_u8(src)?;
        vm.set_reg8(REG_AL, value);
        if vm.df() {
            src = src.wrapping_sub(1);
        } else {
            src = src.wrapping_add(1);
        }
    }
    vm.set_reg32(REG_ESI, src);
    if prefixes.rep {
        vm.set_reg32(REG_ECX, 0);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn lodsd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let size = if prefixes.operand_size_16 { 2 } else { 4 };
    let count = if prefixes.rep { vm.reg32(REG_ECX) } else { 1 };
    let mut src = vm.reg32(REG_ESI);
    for _ in 0..count {
        if size == 2 {
            let value = vm.read_u16(src)?;
            vm.set_reg16(REG_EAX, value);
            if vm.df() {
                src = src.wrapping_sub(2);
            } else {
                src = src.wrapping_add(2);
            }
        } else {
            let value = vm.read_u32(src)?;
            vm.set_reg32(REG_EAX, value);
            if vm.df() {
                src = src.wrapping_sub(4);
            } else {
                src = src.wrapping_add(4);
            }
        }
    }
    vm.set_reg32(REG_ESI, src);
    if prefixes.rep {
        vm.set_reg32(REG_ECX, 0);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn stosb(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let repeats = prefixes.rep;
    let count = if repeats { vm.reg32(REG_ECX) } else { 1 };
    if repeats && std::env::var("PE_VM_TRACE_REP").is_ok() {
        eprintln!(
            "[pe_vm] rep stosb count={count} edi=0x{:08X}",
            vm.reg32(REG_EDI)
        );
    }
    if repeats && try_fast_rep_stos(vm, cursor, 1, count, vm.reg8(REG_AL) as u32) {
        return Ok(());
    }
    let mut dst = vm.reg32(REG_EDI);
    let value = vm.reg8(REG_AL);
    for _ in 0..count {
        vm.write_u8(dst, value)?;
        if vm.df() {
            dst = dst.wrapping_sub(1);
        } else {
            dst = dst.wrapping_add(1);
        }
    }
    vm.set_reg32(REG_EDI, dst);
    if repeats {
        vm.set_reg32(REG_ECX, 0);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn stosd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let size = if prefixes.operand_size_16 { 2u32 } else { 4u32 };
    let repeats = prefixes.rep;
    let count = if repeats { vm.reg32(REG_ECX) } else { 1 };
    let mut dst = vm.reg32(REG_EDI);
    let value32 = vm.reg32(REG_EAX);
    if repeats && std::env::var("PE_VM_TRACE_REP").is_ok() {
        eprintln!(
            "[pe_vm] rep stos size={size} count={count} edi=0x{:08X}",
            dst
        );
    }
    if repeats && try_fast_rep_stos(vm, cursor, size, count, value32) {
        return Ok(());
    }
    for _ in 0..count {
        if size == 2 {
            vm.write_u16(dst, value32 as u16)?;
            if vm.df() {
                dst = dst.wrapping_sub(2);
            } else {
                dst = dst.wrapping_add(2);
            }
        } else {
            vm.write_u32(dst, value32)?;
            if vm.df() {
                dst = dst.wrapping_sub(4);
            } else {
                dst = dst.wrapping_add(4);
            }
        }
    }
    vm.set_reg32(REG_EDI, dst);
    if repeats {
        vm.set_reg32(REG_ECX, 0);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

fn try_fast_rep_movs(vm: &mut Vm, cursor: u32, size: u32, count: u32) -> bool {
    if trace_addr_enabled() {
        return false;
    }
    if count == 0 {
        vm.set_reg32(REG_ECX, 0);
        vm.set_eip(cursor + 1);
        return true;
    }
    let len_bytes = match rep_len_bytes(count, size) {
        Some(len) => len,
        None => return false,
    };
    let df = vm.df();
    let (src_start, src_next) = match rep_start_and_next(vm.reg32(REG_ESI), size, count, df) {
        Some(values) => values,
        None => return false,
    };
    let (dst_start, dst_next) = match rep_start_and_next(vm.reg32(REG_EDI), size, count, df) {
        Some(values) => values,
        None => return false,
    };
    let src_offset = match range_to_offset(vm, src_start, len_bytes) {
        Some(offset) => offset,
        None => return false,
    };
    let dst_offset = match range_to_offset(vm, dst_start, len_bytes) {
        Some(offset) => offset,
        None => return false,
    };
    let len = len_bytes as usize;
    vm.memory
        .copy_within(src_offset..src_offset + len, dst_offset);
    vm.set_reg32(REG_ESI, src_next);
    vm.set_reg32(REG_EDI, dst_next);
    vm.set_reg32(REG_ECX, 0);
    vm.set_eip(cursor + 1);
    true
}

fn try_fast_rep_stos(vm: &mut Vm, cursor: u32, size: u32, count: u32, value: u32) -> bool {
    if trace_addr_enabled() {
        return false;
    }
    if count == 0 {
        vm.set_reg32(REG_ECX, 0);
        vm.set_eip(cursor + 1);
        return true;
    }
    let len_bytes = match rep_len_bytes(count, size) {
        Some(len) => len,
        None => return false,
    };
    let (dst_start, dst_next) = match rep_start_and_next(vm.reg32(REG_EDI), size, count, vm.df()) {
        Some(values) => values,
        None => return false,
    };
    let dst_offset = match range_to_offset(vm, dst_start, len_bytes) {
        Some(offset) => offset,
        None => return false,
    };
    let len = len_bytes as usize;
    let dst_slice = &mut vm.memory[dst_offset..dst_offset + len];
    match size {
        1 => dst_slice.fill(value as u8),
        2 => fill_pattern(dst_slice, &(value as u16).to_le_bytes()),
        4 => fill_pattern(dst_slice, &value.to_le_bytes()),
        _ => return false,
    }
    vm.set_reg32(REG_EDI, dst_next);
    vm.set_reg32(REG_ECX, 0);
    vm.set_eip(cursor + 1);
    true
}

fn rep_len_bytes(count: u32, size: u32) -> Option<u64> {
    (count as u64).checked_mul(size as u64)
}

fn rep_start_and_next(addr: u32, size: u32, count: u32, df: bool) -> Option<(u32, u32)> {
    if count == 0 {
        return Some((addr, addr));
    }
    let total = (count as u64).checked_mul(size as u64)?;
    if df {
        let offset = total.checked_sub(size as u64)?;
        let start = (addr as u64).checked_sub(offset)?;
        let next = (addr as u64).checked_sub(total)?;
        if start > u32::MAX as u64 || next > u32::MAX as u64 {
            return None;
        }
        Some((start as u32, next as u32))
    } else {
        let next = (addr as u64).checked_add(total)?;
        if next > u32::MAX as u64 {
            return None;
        }
        Some((addr, next as u32))
    }
}

fn range_to_offset(vm: &Vm, addr: u32, len: u64) -> Option<usize> {
    if len > usize::MAX as u64 {
        return None;
    }
    let base = vm.base as u64;
    let addr64 = addr as u64;
    if addr64 < base {
        return None;
    }
    let offset = addr64 - base;
    if offset > usize::MAX as u64 {
        return None;
    }
    let end = offset.checked_add(len)?;
    if end > vm.memory.len() as u64 {
        return None;
    }
    Some(offset as usize)
}

fn fill_pattern(dst: &mut [u8], pattern: &[u8]) {
    if pattern.is_empty() {
        return;
    }
    if pattern.iter().all(|byte| *byte == pattern[0]) {
        dst.fill(pattern[0]);
        return;
    }
    for chunk in dst.chunks_exact_mut(pattern.len()) {
        chunk.copy_from_slice(pattern);
    }
}

fn trace_addr_enabled() -> bool {
    static TRACE_ADDR: OnceLock<bool> = OnceLock::new();
    *TRACE_ADDR.get_or_init(|| std::env::var("PE_VM_TRACE_ADDR").is_ok())
}

pub(crate) fn scasb(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    scas_common(vm, cursor, prefixes, 1)
}

pub(crate) fn scasd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let size = if prefixes.operand_size_16 { 2 } else { 4 };
    scas_common(vm, cursor, prefixes, size)
}

fn scas_common(vm: &mut Vm, cursor: u32, prefixes: Prefixes, size: u32) -> Result<(), VmError> {
    let repeats = prefixes.rep || prefixes.repne;
    if repeats && size == 1 && try_fast_rep_scasb(vm, cursor, prefixes) {
        return Ok(());
    }
    let mut remaining = if repeats { vm.reg32(REG_ECX) } else { 1 };
    let mut edi = vm.reg32(REG_EDI);
    while remaining > 0 {
        match size {
            1 => {
                let dst = vm.read_u8(edi)?;
                let src = vm.reg8(REG_AL);
                let result = dst.wrapping_sub(src);
                update_flags_sub8(vm, dst, src, result);
            }
            2 => {
                let dst = vm.read_u16(edi)?;
                let src = vm.reg16(REG_EAX);
                let result = dst.wrapping_sub(src);
                update_flags_sub16(vm, dst, src, result);
            }
            4 => {
                let dst = vm.read_u32(edi)?;
                let src = vm.reg32(REG_EAX);
                let result = dst.wrapping_sub(src);
                update_flags_sub32(vm, dst, src, result);
            }
            _ => unreachable!(),
        }
        if vm.df() {
            edi = edi.wrapping_sub(size);
        } else {
            edi = edi.wrapping_add(size);
        }
        remaining = remaining.wrapping_sub(1);
        if !repeats {
            break;
        }
        let condition = if prefixes.rep { vm.zf() } else { !vm.zf() };
        if !condition || remaining == 0 {
            break;
        }
    }
    if repeats {
        vm.set_reg32(REG_ECX, remaining);
    }
    vm.set_reg32(REG_EDI, edi);
    vm.set_eip(cursor + 1);
    Ok(())
}

fn try_fast_rep_scasb(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> bool {
    if trace_addr_enabled() {
        return false;
    }
    if vm.df() {
        return false;
    }
    if !prefixes.rep && !prefixes.repne {
        return false;
    }
    let count = vm.reg32(REG_ECX);
    if count == 0 {
        vm.set_eip(cursor + 1);
        return true;
    }
    let edi = vm.reg32(REG_EDI);
    if edi < vm.base {
        return false;
    }
    let len = count as usize;
    let offset = (edi - vm.base) as usize;
    let end = offset.saturating_add(len);
    if end > vm.memory.len() {
        return false;
    }
    let target = vm.reg8(REG_AL);
    let slice = &vm.memory[offset..end];
    let (iter_count, last_byte) = if prefixes.rep {
        match slice.iter().position(|byte| *byte != target) {
            Some(pos) => (pos + 1, slice[pos]),
            None => (len, slice[len - 1]),
        }
    } else {
        match slice.iter().position(|byte| *byte == target) {
            Some(pos) => (pos + 1, slice[pos]),
            None => (len, slice[len - 1]),
        }
    };
    let remaining = count.wrapping_sub(iter_count as u32);
    let new_edi = edi.wrapping_add(iter_count as u32);
    let result = last_byte.wrapping_sub(target);
    update_flags_sub8(vm, last_byte, target, result);
    vm.set_reg32(REG_ECX, remaining);
    vm.set_reg32(REG_EDI, new_edi);
    vm.set_eip(cursor + 1);
    true
}

pub(crate) fn movzx_rm8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let value = read_rm8(vm, &modrm, prefixes.segment_base)? as u32;
    vm.set_reg32(modrm.reg, value);
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn movzx_rm16(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let value = read_rm16(vm, &modrm, prefixes.segment_base)? as u32;
    vm.set_reg32(modrm.reg, value);
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn movsx_rm8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let value = read_rm8(vm, &modrm, prefixes.segment_base)? as i8 as i32 as u32;
    vm.set_reg32(modrm.reg, value);
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}

pub(crate) fn movsx_rm16(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 2)?;
    let value = read_rm16(vm, &modrm, prefixes.segment_base)? as i16 as i32 as u32;
    vm.set_reg32(modrm.reg, value);
    vm.set_eip(cursor + 2 + modrm.len as u32);
    Ok(())
}
