//! x86 stack instruction handlers.

use crate::vm::{
    Vm, VmError, REG_EAX, REG_EBP, REG_EBX, REG_ECX, REG_EDI, REG_EDX, REG_ESI, REG_ESP,
};

use super::core::{
    decode_modrm, pack_eflags, read_rm16, read_rm32, unpack_eflags, write_rm16, write_rm32, ModRm,
    Prefixes,
};

fn push16(vm: &mut Vm, value: u16) -> Result<(), VmError> {
    let new_esp = vm.reg32(REG_ESP).wrapping_sub(2);
    vm.write_u16(new_esp, value)?;
    vm.set_reg32(REG_ESP, new_esp);
    Ok(())
}

fn pop16(vm: &mut Vm) -> Result<u16, VmError> {
    let value = vm.read_u16(vm.reg32(REG_ESP))?;
    vm.set_reg32(REG_ESP, vm.reg32(REG_ESP).wrapping_add(2));
    Ok(value)
}

pub(crate) fn push_reg(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let opcode = vm.read_u8(cursor)?;
    let reg = opcode - 0x50;
    if prefixes.operand_size_16 {
        let value = vm.reg16(reg);
        push16(vm, value)?;
    } else {
        let value = vm.reg32(reg);
        vm.push(value)?;
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn pop_reg(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let opcode = vm.read_u8(cursor)?;
    let reg = opcode - 0x58;
    if prefixes.operand_size_16 {
        let value = pop16(vm)?;
        vm.set_reg16(reg, value);
    } else {
        let value = vm.pop()?;
        vm.set_reg32(reg, value);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn push_imm8(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let imm = vm.read_u8(cursor + 1)? as i8 as i32 as u32;
    if prefixes.operand_size_16 {
        push16(vm, imm as u16)?;
    } else {
        vm.push(imm)?;
    }
    vm.set_eip(cursor + 2);
    Ok(())
}

pub(crate) fn push_imm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    if prefixes.operand_size_16 {
        let imm = vm.read_u16(cursor + 1)? as i16 as u16;
        push16(vm, imm)?;
        vm.set_eip(cursor + 3);
        return Ok(());
    }
    let imm = vm.read_u32(cursor + 1)?;
    vm.push(imm)?;
    vm.set_eip(cursor + 5);
    Ok(())
}

pub(crate) fn pop_rm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if modrm.reg != 0 {
        return Err(VmError::UnsupportedInstruction(0x8F));
    }
    if prefixes.operand_size_16 {
        let value = pop16(vm)?;
        write_rm16(vm, &modrm, prefixes.segment_base, value)?;
    } else {
        let value = vm.pop()?;
        write_rm32(vm, &modrm, prefixes.segment_base, value)?;
    }
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}

pub(crate) fn push_rm32(vm: &mut Vm, modrm: &ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    if prefixes.operand_size_16 {
        let value = read_rm16(vm, modrm, prefixes.segment_base)?;
        push16(vm, value)?;
    } else {
        let value = read_rm32(vm, modrm, prefixes.segment_base)?;
        vm.push(value)?;
    }
    Ok(())
}

pub(crate) fn pushfd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let flags = pack_eflags(vm);
    if prefixes.operand_size_16 {
        push16(vm, flags as u16)?;
    } else {
        vm.push(flags)?;
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn popfd(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let flags = if prefixes.operand_size_16 {
        pop16(vm)? as u32
    } else {
        vm.pop()?
    };
    unpack_eflags(vm, flags);
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn leave(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    if prefixes.operand_size_16 {
        let bp = vm.reg16(REG_EBP) as u32;
        vm.set_reg32(REG_ESP, (vm.reg32(REG_ESP) & 0xFFFF_0000) | bp);
        let value = pop16(vm)? as u32;
        vm.set_reg16(REG_EBP, value as u16);
    } else {
        let ebp = vm.reg32(REG_EBP);
        vm.set_reg32(REG_ESP, ebp);
        let value = vm.pop()?;
        vm.set_reg32(REG_EBP, value);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn pusha(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    if prefixes.operand_size_16 {
        let sp = vm.reg16(REG_ESP);
        push16(vm, vm.reg16(REG_EAX))?;
        push16(vm, vm.reg16(REG_ECX))?;
        push16(vm, vm.reg16(REG_EDX))?;
        push16(vm, vm.reg16(REG_EBX))?;
        push16(vm, sp)?;
        push16(vm, vm.reg16(REG_EBP))?;
        push16(vm, vm.reg16(REG_ESI))?;
        push16(vm, vm.reg16(REG_EDI))?;
    } else {
        let esp = vm.reg32(REG_ESP);
        vm.push(vm.reg32(REG_EAX))?;
        vm.push(vm.reg32(REG_ECX))?;
        vm.push(vm.reg32(REG_EDX))?;
        vm.push(vm.reg32(REG_EBX))?;
        vm.push(esp)?;
        vm.push(vm.reg32(REG_EBP))?;
        vm.push(vm.reg32(REG_ESI))?;
        vm.push(vm.reg32(REG_EDI))?;
    }
    vm.set_eip(cursor + 1);
    Ok(())
}

pub(crate) fn popa(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    if prefixes.operand_size_16 {
        let di = pop16(vm)?;
        let si = pop16(vm)?;
        let bp = pop16(vm)?;
        let _ = pop16(vm)?; // skip SP
        let bx = pop16(vm)?;
        let dx = pop16(vm)?;
        let cx = pop16(vm)?;
        let ax = pop16(vm)?;
        vm.set_reg16(REG_EDI, di);
        vm.set_reg16(REG_ESI, si);
        vm.set_reg16(REG_EBP, bp);
        vm.set_reg16(REG_EBX, bx);
        vm.set_reg16(REG_EDX, dx);
        vm.set_reg16(REG_ECX, cx);
        vm.set_reg16(REG_EAX, ax);
    } else {
        let edi = vm.pop()?;
        let esi = vm.pop()?;
        let ebp = vm.pop()?;
        let _ = vm.pop()?; // skip ESP
        let ebx = vm.pop()?;
        let edx = vm.pop()?;
        let ecx = vm.pop()?;
        let eax = vm.pop()?;
        vm.set_reg32(REG_EDI, edi);
        vm.set_reg32(REG_ESI, esi);
        vm.set_reg32(REG_EBP, ebp);
        vm.set_reg32(REG_EBX, ebx);
        vm.set_reg32(REG_EDX, edx);
        vm.set_reg32(REG_ECX, ecx);
        vm.set_reg32(REG_EAX, eax);
    }
    vm.set_eip(cursor + 1);
    Ok(())
}
