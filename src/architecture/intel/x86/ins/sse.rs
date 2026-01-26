//! x86 SSE instruction helpers (minimal subset).

use crate::vm::{Vm, VmError};

use super::core::{calc_ea, decode_modrm, Prefixes};

pub(crate) fn exec_rm32(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let opcode = vm.read_u8(cursor + 1)?;
    let modrm = decode_modrm(vm, cursor + 2)?;
    match opcode {
        0x10 => {
            if prefixes.repne {
                movsd_to_xmm(vm, &modrm, prefixes)?; // MOVSD xmm, r/m64
            } else if prefixes.rep {
                movss_to_xmm(vm, &modrm, prefixes)?; // MOVSS xmm, r/m32
            } else {
                movups_to_xmm(vm, &modrm, prefixes)?; // MOVUPS xmm, r/m128
            }
        }
        0x11 => {
            if prefixes.repne {
                movsd_from_xmm(vm, &modrm, prefixes)?; // MOVSD r/m64, xmm
            } else if prefixes.rep {
                movss_from_xmm(vm, &modrm, prefixes)?; // MOVSS r/m32, xmm
            } else {
                movups_from_xmm(vm, &modrm, prefixes)?; // MOVUPS r/m128, xmm
            }
        }
        0x13 => movlps_rm_from_xmm(vm, &modrm, prefixes)?, // MOVLPS m64, xmm
        0x2A => {
            if prefixes.repne {
                cvtsi2sd(vm, &modrm, prefixes)?;
            } else if prefixes.rep {
                cvtsi2ss(vm, &modrm, prefixes)?;
            } else {
                return Err(VmError::UnsupportedInstruction(opcode));
            }
        }
        0x2C => {
            if prefixes.repne {
                cvttsd2si(vm, &modrm, prefixes)?;
            } else if prefixes.rep {
                cvttss2si(vm, &modrm, prefixes)?;
            } else {
                return Err(VmError::UnsupportedInstruction(opcode));
            }
        }
        0x28 => movaps_to_xmm(vm, &modrm, prefixes)?, // MOVAPS xmm, xmm/m128
        0x29 => movaps_from_xmm(vm, &modrm, prefixes)?, // MOVAPS xmm/m128, xmm
        0x2E => {
            if prefixes.operand_size_16 {
                comisd(vm, &modrm, prefixes)?;
            } else {
                comiss(vm, &modrm, prefixes)?;
            }
        }
        0x2F => {
            if prefixes.operand_size_16 {
                comisd(vm, &modrm, prefixes)?;
            } else {
                comiss(vm, &modrm, prefixes)?;
            }
        }
        0x58 => {
            if prefixes.repne {
                addsd(vm, &modrm, prefixes)?;
            } else if prefixes.rep {
                addss(vm, &modrm, prefixes)?;
            } else if prefixes.operand_size_16 {
                addpd(vm, &modrm, prefixes)?;
            } else {
                addps(vm, &modrm, prefixes)?;
            }
        }
        0x59 => {
            if prefixes.repne {
                mulsd(vm, &modrm, prefixes)?;
            } else if prefixes.rep {
                mulss(vm, &modrm, prefixes)?;
            } else if prefixes.operand_size_16 {
                mulpd(vm, &modrm, prefixes)?;
            } else {
                mulps(vm, &modrm, prefixes)?;
            }
        }
        0x5C => {
            if prefixes.repne {
                subsd(vm, &modrm, prefixes)?;
            } else if prefixes.rep {
                subss(vm, &modrm, prefixes)?;
            } else if prefixes.operand_size_16 {
                subpd(vm, &modrm, prefixes)?;
            } else {
                subps(vm, &modrm, prefixes)?;
            }
        }
        0x57 => xorps(vm, &modrm, prefixes)?,
        0x60 => punpcklbw(vm, &modrm, prefixes)?, // PUNPCKLBW
        0x61 => punpcklwd(vm, &modrm, prefixes)?, // PUNPCKLWD
        0x62 => punpckldq(vm, &modrm, prefixes)?, // PUNPCKLDQ
        0x66 => pcmpgtd(vm, &modrm, prefixes)?,   // PCMPGTD
        0x6E => movd_xmm_from_r32(vm, &modrm, prefixes)?, // MOVD xmm, r/m32
        0x6F => mov_xmm_from_rm(vm, &modrm, prefixes)?,
        0x70 => pshufd(
            vm,
            &modrm,
            prefixes,
            vm.read_u8(cursor + 2 + modrm.len as u32)?,
        )?, // PSHUFD
        0x73 => {
            let imm8 = vm.read_u8(cursor + 2 + modrm.len as u32)?;
            match modrm.reg {
                2 => psrlq(vm, &modrm, prefixes, imm8)?,
                3 => psrldq(vm, &modrm, prefixes, imm8)?,
                6 => psllq(vm, &modrm, prefixes, imm8)?,
                7 => pslldq(vm, &modrm, prefixes, imm8)?,
                _ => return Err(VmError::UnsupportedInstruction(opcode)),
            }
        }
        0x7E => movd_r32_from_xmm(vm, &modrm, prefixes)?, // MOVD r32, xmm
        0x7F => mov_rm_from_xmm(vm, &modrm, prefixes)?,
        0xD6 => movq_rm_from_xmm(vm, &modrm, prefixes)?,
        0xDB => pand(vm, &modrm, prefixes)?, // PAND
        0xEB => por(vm, &modrm, prefixes)?, // POR
        0xEF => pxor(vm, &modrm, prefixes)?, // PXOR
        0xD3 => psrlq_var(vm, &modrm, prefixes)?, // PSRLQ xmm, xmm/m128
        0xDF => pandn(vm, &modrm, prefixes)?, // PANDN
        0xC2 => {
            let imm8 = vm.read_u8(cursor + 2 + modrm.len as u32)?;
            if prefixes.repne {
                cmpsd(vm, &modrm, prefixes, imm8)?;
            } else if prefixes.rep {
                cmpss(vm, &modrm, prefixes, imm8)?;
            } else if prefixes.operand_size_16 {
                cmppd(vm, &modrm, prefixes, imm8)?;
            } else {
                cmpps(vm, &modrm, prefixes, imm8)?;
            }
        }
        0xF3 => psllq_var(vm, &modrm, prefixes)?, // PSLLQ xmm, xmm/m128
        0xFB => psubq(vm, &modrm, prefixes)?, // PSUBQ
        _ => return Err(VmError::UnsupportedInstruction(opcode)),
    }
    // PSHUFD has an extra immediate byte
    let extra = if opcode == 0x70 || opcode == 0x73 || opcode == 0xC2 { 1 } else { 0 };
    vm.set_eip(cursor + 2 + modrm.len as u32 + extra);
    Ok(())
}

/// MOVUPS xmm, r/m128 (0F 10) - Move unaligned packed single-precision
fn movups_to_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    // Load 128-bit value from r/m to xmm register
    mov_xmm_from_rm(vm, modrm, prefixes)
}

/// MOVUPS r/m128, xmm (0F 11) - Move unaligned packed single-precision
fn movups_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    // Store 128-bit value from xmm register to r/m
    mov_rm_from_xmm(vm, modrm, prefixes)
}

/// MOVAPS xmm, xmm/m128 (0F 28) - Move aligned packed single-precision
fn movaps_to_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    // Treat as MOVUPS; alignment is not enforced in this VM.
    mov_xmm_from_rm(vm, modrm, prefixes)
}

/// MOVAPS xmm/m128, xmm (0F 29) - Move aligned packed single-precision
fn movaps_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    // Treat as MOVUPS; alignment is not enforced in this VM.
    mov_rm_from_xmm(vm, modrm, prefixes)
}

fn movsd_to_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let low = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&src[..8]);
        u64::from_le_bytes(bytes)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.read_u64(addr)?
    };
    dst[..8].copy_from_slice(&low.to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn movsd_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let src = vm.xmm(modrm.reg);
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&src[..8]);
    if modrm.mod_bits == 3 {
        let mut dst = vm.xmm(modrm.rm);
        dst[..8].copy_from_slice(&bytes);
        vm.set_xmm(modrm.rm, dst);
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.write_u64(addr, u64::from_le_bytes(bytes))?;
    }
    Ok(())
}

fn movss_to_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let low = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&src[..4]);
        u32::from_le_bytes(bytes)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.read_u32(addr)?
    };
    dst[..4].copy_from_slice(&low.to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn movss_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let src = vm.xmm(modrm.reg);
    let mut bytes = [0u8; 4];
    bytes.copy_from_slice(&src[..4]);
    if modrm.mod_bits == 3 {
        let mut dst = vm.xmm(modrm.rm);
        dst[..4].copy_from_slice(&bytes);
        vm.set_xmm(modrm.rm, dst);
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.write_u32(addr, u32::from_le_bytes(bytes))?;
    }
    Ok(())
}

/// MOVLPS m64, xmm (0F 13) - Store low 64 bits from XMM to memory
fn movlps_rm_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    if modrm.mod_bits == 3 {
        return Ok(());
    }
    let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
    let value = vm.xmm(modrm.reg);
    vm.write_bytes(addr, &value[..8])?;
    Ok(())
}

fn xorps(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = modrm.reg;
    let mut value = vm.xmm(dst);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for (idx, slot) in value.iter_mut().enumerate() {
        *slot ^= src[idx];
    }
    vm.set_xmm(dst, value);
    Ok(())
}

fn comiss(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let left = vm.xmm(modrm.reg);
    let left_val = f32::from_bits(u32::from_le_bytes([
        left[0], left[1], left[2], left[3],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f32::from_bits(u32::from_le_bytes([src[0], src[1], src[2], src[3]]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f32::from_bits(vm.read_u32(addr)?)
    };
    set_comi_flags(vm, left_val.is_nan() || right_val.is_nan(), left_val, right_val);
    Ok(())
}

fn comisd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let left = vm.xmm(modrm.reg);
    let left_val = f64::from_bits(u64::from_le_bytes([
        left[0], left[1], left[2], left[3], left[4], left[5], left[6], left[7],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f64::from_bits(u64::from_le_bytes([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
        ]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f64::from_bits(vm.read_u64(addr)?)
    };
    set_comi_flags(vm, left_val.is_nan() || right_val.is_nan(), left_val, right_val);
    Ok(())
}

fn cvtsi2ss(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let value = if modrm.mod_bits == 3 {
        vm.reg32(modrm.rm) as i32
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.read_u32(addr)? as i32
    };
    let result = (value as f32).to_bits();
    dst[..4].copy_from_slice(&result.to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn cvtsi2sd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let value = if modrm.mod_bits == 3 {
        vm.reg32(modrm.rm) as i32
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.read_u32(addr)? as i32
    };
    let result = (value as f64).to_bits();
    dst[..8].copy_from_slice(&result.to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn cvttss2si(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let value = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f32::from_bits(u32::from_le_bytes([src[0], src[1], src[2], src[3]]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f32::from_bits(vm.read_u32(addr)?)
    };
    let int_value = if !value.is_finite() {
        i32::MIN
    } else {
        let truncated = value.trunc();
        if truncated > i32::MAX as f32 || truncated < i32::MIN as f32 {
            i32::MIN
        } else {
            truncated as i32
        }
    };
    vm.set_reg32(modrm.reg, int_value as u32);
    Ok(())
}

fn cvttsd2si(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let value = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f64::from_bits(u64::from_le_bytes([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
        ]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f64::from_bits(vm.read_u64(addr)?)
    };
    let int_value = if !value.is_finite() {
        i32::MIN
    } else {
        let truncated = value.trunc();
        if truncated > i32::MAX as f64 || truncated < i32::MIN as f64 {
            i32::MIN
        } else {
            truncated as i32
        }
    };
    vm.set_reg32(modrm.reg, int_value as u32);
    Ok(())
}

fn cmpss(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f32::from_bits(u32::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f32::from_bits(u32::from_le_bytes([src[0], src[1], src[2], src[3]]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f32::from_bits(vm.read_u32(addr)?)
    };
    let mask = if cmp_f32(imm8, left_val, right_val) {
        u32::MAX
    } else {
        0
    };
    dst[..4].copy_from_slice(&mask.to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn cmpsd(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f64::from_bits(u64::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3], dst[4], dst[5], dst[6], dst[7],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f64::from_bits(u64::from_le_bytes([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
        ]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f64::from_bits(vm.read_u64(addr)?)
    };
    let mask = if cmp_f64(imm8, left_val, right_val) {
        u64::MAX
    } else {
        0
    };
    dst[..8].copy_from_slice(&mask.to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn cmpps(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..4 {
        let offset = lane * 4;
        let left_val = f32::from_bits(u32::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
        ]));
        let right_val = f32::from_bits(u32::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
        ]));
        let mask = if cmp_f32(imm8, left_val, right_val) {
            u32::MAX
        } else {
            0
        };
        dst[offset..offset + 4].copy_from_slice(&mask.to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn cmppd(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..2 {
        let offset = lane * 8;
        let left_val = f64::from_bits(u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]));
        let right_val = f64::from_bits(u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]));
        let mask = if cmp_f64(imm8, left_val, right_val) {
            u64::MAX
        } else {
            0
        };
        dst[offset..offset + 8].copy_from_slice(&mask.to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn cmp_f32(imm8: u8, left: f32, right: f32) -> bool {
    let unordered = left.is_nan() || right.is_nan();
    match imm8 & 0x7 {
        0 => !unordered && left == right,
        1 => !unordered && left < right,
        2 => !unordered && left <= right,
        3 => unordered,
        4 => unordered || left != right,
        5 => unordered || left >= right,
        6 => unordered || left > right,
        7 => !unordered,
        _ => false,
    }
}

fn cmp_f64(imm8: u8, left: f64, right: f64) -> bool {
    let unordered = left.is_nan() || right.is_nan();
    match imm8 & 0x7 {
        0 => !unordered && left == right,
        1 => !unordered && left < right,
        2 => !unordered && left <= right,
        3 => unordered,
        4 => unordered || left != right,
        5 => unordered || left >= right,
        6 => unordered || left > right,
        7 => !unordered,
        _ => false,
    }
}

fn addss(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f32::from_bits(u32::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f32::from_bits(u32::from_le_bytes([src[0], src[1], src[2], src[3]]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f32::from_bits(vm.read_u32(addr)?)
    };
    let result = left_val + right_val;
    dst[..4].copy_from_slice(&result.to_bits().to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn addsd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f64::from_bits(u64::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3], dst[4], dst[5], dst[6], dst[7],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f64::from_bits(u64::from_le_bytes([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
        ]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f64::from_bits(vm.read_u64(addr)?)
    };
    let result = left_val + right_val;
    dst[..8].copy_from_slice(&result.to_bits().to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn addps(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..4 {
        let offset = lane * 4;
        let left_val = f32::from_bits(u32::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
        ]));
        let right_val = f32::from_bits(u32::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
        ]));
        let result = left_val + right_val;
        dst[offset..offset + 4].copy_from_slice(&result.to_bits().to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn addpd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..2 {
        let offset = lane * 8;
        let left_val = f64::from_bits(u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]));
        let right_val = f64::from_bits(u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]));
        let result = left_val + right_val;
        dst[offset..offset + 8].copy_from_slice(&result.to_bits().to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn mulss(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f32::from_bits(u32::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f32::from_bits(u32::from_le_bytes([src[0], src[1], src[2], src[3]]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f32::from_bits(vm.read_u32(addr)?)
    };
    let result = left_val * right_val;
    dst[..4].copy_from_slice(&result.to_bits().to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn mulsd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f64::from_bits(u64::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3], dst[4], dst[5], dst[6], dst[7],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f64::from_bits(u64::from_le_bytes([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
        ]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f64::from_bits(vm.read_u64(addr)?)
    };
    let result = left_val * right_val;
    dst[..8].copy_from_slice(&result.to_bits().to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn mulps(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..4 {
        let offset = lane * 4;
        let left_val = f32::from_bits(u32::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
        ]));
        let right_val = f32::from_bits(u32::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
        ]));
        let result = left_val * right_val;
        dst[offset..offset + 4].copy_from_slice(&result.to_bits().to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn mulpd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..2 {
        let offset = lane * 8;
        let left_val = f64::from_bits(u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]));
        let right_val = f64::from_bits(u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]));
        let result = left_val * right_val;
        dst[offset..offset + 8].copy_from_slice(&result.to_bits().to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn psrlq(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let shift = imm8.min(63) as u32;
    let (src, addr) = if modrm.mod_bits == 3 {
        (vm.xmm(modrm.rm), None)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        (read_m128(vm, addr)?, Some(addr))
    };
    let mut result = src;
    for lane in 0..2 {
        let offset = lane * 8;
        let value = u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]);
        let shifted = if imm8 >= 64 { 0 } else { value >> shift };
        result[offset..offset + 8].copy_from_slice(&shifted.to_le_bytes());
    }
    if let Some(addr) = addr {
        write_m128(vm, addr, &result)?;
    } else {
        vm.set_xmm(modrm.rm, result);
    }
    Ok(())
}

fn psllq(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let shift = imm8.min(63) as u32;
    let (src, addr) = if modrm.mod_bits == 3 {
        (vm.xmm(modrm.rm), None)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        (read_m128(vm, addr)?, Some(addr))
    };
    let mut result = src;
    for lane in 0..2 {
        let offset = lane * 8;
        let value = u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]);
        let shifted = if imm8 >= 64 { 0 } else { value << shift };
        result[offset..offset + 8].copy_from_slice(&shifted.to_le_bytes());
    }
    if let Some(addr) = addr {
        write_m128(vm, addr, &result)?;
    } else {
        vm.set_xmm(modrm.rm, result);
    }
    Ok(())
}

fn psrldq(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let shift = imm8.min(16) as usize;
    let (src, addr) = if modrm.mod_bits == 3 {
        (vm.xmm(modrm.rm), None)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        (read_m128(vm, addr)?, Some(addr))
    };
    let mut result = [0u8; 16];
    if shift < 16 {
        result[..16 - shift].copy_from_slice(&src[shift..]);
    }
    if let Some(addr) = addr {
        write_m128(vm, addr, &result)?;
    } else {
        vm.set_xmm(modrm.rm, result);
    }
    Ok(())
}

fn pslldq(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let shift = imm8.min(16) as usize;
    let (src, addr) = if modrm.mod_bits == 3 {
        (vm.xmm(modrm.rm), None)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        (read_m128(vm, addr)?, Some(addr))
    };
    let mut result = [0u8; 16];
    if shift < 16 {
        result[shift..].copy_from_slice(&src[..16 - shift]);
    }
    if let Some(addr) = addr {
        write_m128(vm, addr, &result)?;
    } else {
        vm.set_xmm(modrm.rm, result);
    }
    Ok(())
}

fn subss(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f32::from_bits(u32::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f32::from_bits(u32::from_le_bytes([src[0], src[1], src[2], src[3]]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f32::from_bits(vm.read_u32(addr)?)
    };
    let result = left_val - right_val;
    dst[..4].copy_from_slice(&result.to_bits().to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn subsd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let left_val = f64::from_bits(u64::from_le_bytes([
        dst[0], dst[1], dst[2], dst[3], dst[4], dst[5], dst[6], dst[7],
    ]));
    let right_val = if modrm.mod_bits == 3 {
        let src = vm.xmm(modrm.rm);
        f64::from_bits(u64::from_le_bytes([
            src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
        ]))
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        f64::from_bits(vm.read_u64(addr)?)
    };
    let result = left_val - right_val;
    dst[..8].copy_from_slice(&result.to_bits().to_le_bytes());
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn subps(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..4 {
        let offset = lane * 4;
        let left_val = f32::from_bits(u32::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
        ]));
        let right_val = f32::from_bits(u32::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
        ]));
        let result = left_val - right_val;
        dst[offset..offset + 4].copy_from_slice(&result.to_bits().to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn subpd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..2 {
        let offset = lane * 8;
        let left_val = f64::from_bits(u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]));
        let right_val = f64::from_bits(u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]));
        let result = left_val - right_val;
        dst[offset..offset + 8].copy_from_slice(&result.to_bits().to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn set_comi_flags<T: PartialOrd>(vm: &mut Vm, unordered: bool, left: T, right: T) {
    let (zf, cf, pf) = if unordered {
        (true, true, true)
    } else if left > right {
        (false, false, false)
    } else if left < right {
        (false, true, false)
    } else {
        (true, false, false)
    };
    vm.set_flags(zf, false, false, cf, pf);
}

/// PXOR - Packed XOR (0F EF)
fn pxor(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    // PXOR is essentially the same as XORPS for our purposes
    xorps(vm, modrm, prefixes)
}

fn pand(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = modrm.reg;
    let mut value = vm.xmm(dst);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for (idx, slot) in value.iter_mut().enumerate() {
        *slot &= src[idx];
    }
    vm.set_xmm(dst, value);
    Ok(())
}

fn por(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = modrm.reg;
    let mut value = vm.xmm(dst);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for (idx, slot) in value.iter_mut().enumerate() {
        *slot |= src[idx];
    }
    vm.set_xmm(dst, value);
    Ok(())
}

fn pandn(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = modrm.reg;
    let mut value = vm.xmm(dst);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for (idx, slot) in value.iter_mut().enumerate() {
        *slot = !*slot & src[idx];
    }
    vm.set_xmm(dst, value);
    Ok(())
}

fn psllq_var(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    let count = u64::from_le_bytes([
        src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
    ]);
    for lane in 0..2 {
        let offset = lane * 8;
        let value = u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]);
        let shifted = if count >= 64 { 0 } else { value << count };
        dst[offset..offset + 8].copy_from_slice(&shifted.to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn psrlq_var(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    let count = u64::from_le_bytes([
        src[0], src[1], src[2], src[3], src[4], src[5], src[6], src[7],
    ]);
    for lane in 0..2 {
        let offset = lane * 8;
        let value = u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]);
        let shifted = if count >= 64 { 0 } else { value >> count };
        dst[offset..offset + 8].copy_from_slice(&shifted.to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn psubq(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..2 {
        let offset = lane * 8;
        let left = u64::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
            dst[offset + 4],
            dst[offset + 5],
            dst[offset + 6],
            dst[offset + 7],
        ]);
        let right = u64::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
            src[offset + 4],
            src[offset + 5],
            src[offset + 6],
            src[offset + 7],
        ]);
        let result = left.wrapping_sub(right);
        dst[offset..offset + 8].copy_from_slice(&result.to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

fn pcmpgtd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let mut dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    for lane in 0..4 {
        let offset = lane * 4;
        let left = i32::from_le_bytes([
            dst[offset],
            dst[offset + 1],
            dst[offset + 2],
            dst[offset + 3],
        ]);
        let right = i32::from_le_bytes([
            src[offset],
            src[offset + 1],
            src[offset + 2],
            src[offset + 3],
        ]);
        let mask = if left > right { u32::MAX } else { 0 };
        dst[offset..offset + 4].copy_from_slice(&mask.to_le_bytes());
    }
    vm.set_xmm(modrm.reg, dst);
    Ok(())
}

/// MOVD r/m32, xmm (0F 7E) - Move doubleword from XMM to GPR/memory
fn movd_r32_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let xmm_value = vm.xmm(modrm.reg);
    // Get low 32 bits
    let value = u32::from_le_bytes([xmm_value[0], xmm_value[1], xmm_value[2], xmm_value[3]]);

    if modrm.mod_bits == 3 {
        // Move to GPR
        vm.set_reg32(modrm.rm, value);
    } else {
        // Move to memory
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.write_u32(addr, value)?;
    }
    Ok(())
}

/// MOVD xmm, r/m32 (0F 6E) - Move doubleword from GPR/memory to XMM
fn movd_xmm_from_r32(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let value = if modrm.mod_bits == 3 {
        // Move from GPR
        vm.reg32(modrm.rm)
    } else {
        // Move from memory
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        vm.read_u32(addr)?
    };

    // Zero-extend to 128 bits and store in XMM register
    let mut xmm_value = [0u8; 16];
    xmm_value[0..4].copy_from_slice(&value.to_le_bytes());
    vm.set_xmm(modrm.reg, xmm_value);
    Ok(())
}

/// PUNPCKLBW xmm, xmm/m128 (66 0F 60) - Unpack low bytes
fn punpcklbw(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };

    // Interleave low 8 bytes
    let mut result = [0u8; 16];
    for i in 0..8 {
        result[i * 2] = dst[i];
        result[i * 2 + 1] = src[i];
    }
    vm.set_xmm(modrm.reg, result);
    Ok(())
}

/// PUNPCKLWD xmm, xmm/m128 (66 0F 61) - Unpack low words
fn punpcklwd(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };

    // Interleave low 4 words (8 bytes)
    let mut result = [0u8; 16];
    for i in 0..4 {
        result[i * 4] = dst[i * 2];
        result[i * 4 + 1] = dst[i * 2 + 1];
        result[i * 4 + 2] = src[i * 2];
        result[i * 4 + 3] = src[i * 2 + 1];
    }
    vm.set_xmm(modrm.reg, result);
    Ok(())
}

/// PUNPCKLDQ xmm, xmm/m128 (66 0F 62) - Unpack low doublewords
fn punpckldq(vm: &mut Vm, modrm: &super::core::ModRm, prefixes: Prefixes) -> Result<(), VmError> {
    let dst = vm.xmm(modrm.reg);
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };

    let mut result = [0u8; 16];
    for i in 0..2 {
        let dst_offset = i * 4;
        let out_offset = i * 8;
        result[out_offset..out_offset + 4].copy_from_slice(&dst[dst_offset..dst_offset + 4]);
        result[out_offset + 4..out_offset + 8].copy_from_slice(&src[dst_offset..dst_offset + 4]);
    }
    vm.set_xmm(modrm.reg, result);
    Ok(())
}

/// PSHUFD xmm, xmm/m128, imm8 (66 0F 70) - Shuffle packed doublewords
fn pshufd(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
    imm8: u8,
) -> Result<(), VmError> {
    let src = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };

    // Get the 4 dwords from source
    let dwords: [u32; 4] = [
        u32::from_le_bytes([src[0], src[1], src[2], src[3]]),
        u32::from_le_bytes([src[4], src[5], src[6], src[7]]),
        u32::from_le_bytes([src[8], src[9], src[10], src[11]]),
        u32::from_le_bytes([src[12], src[13], src[14], src[15]]),
    ];

    // Shuffle according to imm8
    let result_dwords: [u32; 4] = [
        dwords[(imm8 & 0x03) as usize],
        dwords[((imm8 >> 2) & 0x03) as usize],
        dwords[((imm8 >> 4) & 0x03) as usize],
        dwords[((imm8 >> 6) & 0x03) as usize],
    ];

    let mut result = [0u8; 16];
    result[0..4].copy_from_slice(&result_dwords[0].to_le_bytes());
    result[4..8].copy_from_slice(&result_dwords[1].to_le_bytes());
    result[8..12].copy_from_slice(&result_dwords[2].to_le_bytes());
    result[12..16].copy_from_slice(&result_dwords[3].to_le_bytes());

    vm.set_xmm(modrm.reg, result);
    Ok(())
}

fn mov_xmm_from_rm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let value = if modrm.mod_bits == 3 {
        vm.xmm(modrm.rm)
    } else {
        let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
        read_m128(vm, addr)?
    };
    vm.set_xmm(modrm.reg, value);
    Ok(())
}

fn mov_rm_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let value = vm.xmm(modrm.reg);
    if modrm.mod_bits == 3 {
        vm.set_xmm(modrm.rm, value);
        return Ok(());
    }
    let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
    write_m128(vm, addr, &value)
}

fn movq_rm_from_xmm(
    vm: &mut Vm,
    modrm: &super::core::ModRm,
    prefixes: Prefixes,
) -> Result<(), VmError> {
    let value = vm.xmm(modrm.reg);
    if modrm.mod_bits == 3 {
        let mut dst = vm.xmm(modrm.rm);
        dst[..8].copy_from_slice(&value[..8]);
        dst[8..].fill(0);
        vm.set_xmm(modrm.rm, dst);
        return Ok(());
    }
    let addr = calc_ea(vm, modrm, prefixes.segment_base)?;
    vm.write_bytes(addr, &value[..8])
}

fn read_m128(vm: &Vm, addr: u32) -> Result<[u8; 16], VmError> {
    let mut out = [0u8; 16];
    for (idx, slot) in out.iter_mut().enumerate() {
        *slot = vm.read_u8(addr.wrapping_add(idx as u32))?;
    }
    Ok(out)
}

fn write_m128(vm: &mut Vm, addr: u32, value: &[u8; 16]) -> Result<(), VmError> {
    vm.write_bytes(addr, value)
}
