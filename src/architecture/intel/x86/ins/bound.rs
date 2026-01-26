//! x86 BOUND instruction handler.

use crate::vm::{Vm, VmError};

use super::core::{calc_ea, decode_modrm, Prefixes};

pub(crate) fn bound(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let modrm = decode_modrm(vm, cursor + 1)?;
    if modrm.mod_bits == 3 {
        return Err(VmError::UnsupportedInstruction(0x62));
    }
    let addr = calc_ea(vm, &modrm, prefixes.segment_base)?;
    if prefixes.operand_size_16 {
        let lower = vm.read_u16(addr)? as i16 as i32;
        let upper = vm.read_u16(addr + 2)? as i16 as i32;
        let index = vm.reg16(modrm.reg) as i16 as i32;
        if index < lower || index > upper {
            return Err(VmError::BoundsCheck);
        }
    } else {
        let lower = vm.read_u32(addr)? as i32;
        let upper = vm.read_u32(addr + 4)? as i32;
        let index = vm.reg32(modrm.reg) as i32;
        if index < lower || index > upper {
            return Err(VmError::BoundsCheck);
        }
    }
    vm.set_eip(cursor + 1 + modrm.len as u32);
    Ok(())
}
