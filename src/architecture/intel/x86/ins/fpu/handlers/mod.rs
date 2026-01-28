//! FPU instruction handlers

mod fadd;
mod fdiv;
mod fild;
mod fistp;
mod fld;
mod fldcw;
mod fmul;
mod fstcw;
mod fstp;
mod fsub;
mod misc;

use crate::vm::{Vm, VmError, REG_EAX};

use crate::architecture::intel::x86::ins::core::{calc_ea, decode_modrm, ModRm, Prefixes};

/// FPU instructions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FpuInstruction {
    /// FADD m64real (DC /0)
    Fadd,
    /// FADD m32real (D8 /0)
    FaddM32,
    /// FADDP ST(i), ST(0) (DE C0+i)
    Faddp,
    /// FMUL m64real (DC /1)
    Fmul,
    /// FMUL m32real (D8 /1)
    FmulM32,
    /// FADD ST(i), ST(0) (DC C0+i)
    FaddSt,
    /// FMUL ST(i), ST(0) (DC C8+i)
    FmulSt,
    /// FADD ST(0), ST(i) (D8 C0+i)
    FaddSt0,
    /// FMUL ST(0), ST(i) (D8 C8+i)
    FmulSt0,
    /// FCOM ST(0), ST(i) (D8 D0+i)
    FcomSt0,
    /// FCOMP ST(0), ST(i) (D8 D8+i)
    FcompSt0,
    /// FSUB ST(0), ST(i) (D8 E0+i)
    FsubSt0,
    /// FSUBR ST(0), ST(i) (D8 E8+i)
    FsubrSt0,
    /// FCOM ST(i) (DC D0+i)
    FcomSt,
    /// FCOMP ST(i) (DC D8+i)
    FcompSt,
    /// FSUB ST(i), ST(0) (DC E0+i)
    FsubSt,
    /// FSUBR ST(i), ST(0) (DC E8+i)
    FsubrSt,
    /// FDIV ST(i), ST(0) (DC F0+i)
    FdivSt,
    /// FDIVR ST(i), ST(0) (DC F8+i)
    FdivrSt,
    /// FMULP ST(i), ST(0) (DE C8+i)
    Fmulp,
    /// FCOM m32real (D8 /2)
    FcomM32,
    /// FCOMP m32real (D8 /3)
    FcompM32,
    /// FDIV ST(0), ST(i) (D8 F0+i)
    Fdiv,
    /// FDIVR ST(0), ST(i) (D8 F8+i)
    Fdivr,
    /// FDIV m32real (D8 /6)
    FdivM32,
    /// FDIVR m32real (D8 /7)
    FdivrM32,
    /// FCOM m64real (DC /2)
    FcomM64,
    /// FCOMP m64real (DC /3)
    FcompM64,
    /// FSUB m64real (DC /4)
    FsubM64,
    /// FSUBR m64real (DC /5)
    FsubrM64,
    /// FDIV m64real (DC /6)
    FdivM64,
    /// FDIVR m64real (DC /7)
    FdivrM64,
    /// FSUB m32real (D8 /4)
    FsubM32,
    /// FSUBR m32real (D8 /5)
    FsubrM32,
    /// FSUBP ST(i), ST(0) (DE E8+i)
    Fsubp,
    /// FSUBRP ST(i), ST(0) (DE E0+i)
    Fsubrp,
    /// FDIVP ST(i), ST(0) (DE F8+i)
    Fdivp,
    /// FDIVRP ST(i), ST(0) (DE F0+i)
    Fdivrp,
    /// FLD m64real (DD /0)
    Fld,
    /// FLD m32real (D9 /0)
    FldM32,
    /// FLD m80real (DB /5)
    FldM80,
    /// FLD ST(i) (D9 C0+i)
    FldSt,
    /// FLD1 (D9 E8)
    Fld1,
    /// FLDL2T (D9 E9)
    Fldl2t,
    /// FLDL2E (D9 EA)
    Fldl2e,
    /// FLDPI (D9 EB)
    Fldpi,
    /// FLDLG2 (D9 EC)
    Fldlg2,
    /// FLDLN2 (D9 ED)
    Fldln2,
    /// FLDZ (D9 EE)
    Fldz,
    /// FST m32real (D9 /2)
    FstM32,
    /// FST m64real (DD /2)
    FstM64,
    /// FSTP m32real (D9 /3)
    FstpM32,
    /// FSTP m64real (DD /3)
    Fstp,
    /// FSTP m80real (DB /7)
    FstpM80,
    /// FIADD m16int (DE /0)
    FiaddM16,
    /// FIMUL m16int (DE /1)
    FimulM16,
    /// FICOM m16int (DE /2)
    FicomM16,
    /// FICOMP m16int (DE /3)
    FicompM16,
    /// FISUB m16int (DE /4)
    FisubM16,
    /// FISUBR m16int (DE /5)
    FisubrM16,
    /// FIDIV m16int (DE /6)
    FidivM16,
    /// FIDIVR m16int (DE /7)
    FidivrM16,
    /// FSTP ST(i) (DD D8+i)
    FstpSt,
    /// FILD m32int (DB /0)
    Fild,
    /// FILD m64int (DF /5)
    FildM64,
    /// FIST m32int (DB /2)
    Fist,
    /// FISTP m32int (DB /3)
    Fistp,
    /// FISTP m64int (DF /7)
    FistpM64,
    /// FLDCW m2byte (D9 /5)
    Fldcw,
    /// FSTCW m2byte (D9 /7)
    Fstcw,
    /// FCHS - Change sign of ST(0) (D9 E0)
    Fchs,
    /// FABS - Absolute value of ST(0) (D9 E1)
    Fabs,
    /// FXAM - Examine ST(0) (D9 E5)
    Fxam,
    /// FXCH ST(i) (D9 C8+i)
    Fxch,
    /// FNCLEX/FCLEX - Clear FPU exception flags (DB E2)
    Fnclex,
    /// FNINIT/FINIT - Initialize FPU (DB E3)
    Fninit,
    /// FRNDINT - Round to integer (D9 FC)
    Frndint,
    /// FSQRT - Square root (D9 FA)
    Fsqrt,
    /// FSCALE - Scale by power of two (D9 FD)
    Fscale,
    /// F2XM1 - Compute 2^x - 1 (D9 F0)
    F2xm1,
    /// FYL2X - Compute y * log2(x) and pop (D9 F1)
    Fyl2x,
    /// FPTAN - Compute tan and push 1.0 (D9 F2)
    Fptan,
    /// FPATAN - Compute arctan and pop (D9 F3)
    Fpatan,
    /// FXTRACT - Extract exponent and significand (D9 F4)
    Fxtract,
    /// FPREM1 - Partial remainder (D9 F5)
    Fprem1,
    /// FDECSTP - Decrement stack top pointer (D9 F6)
    Fdecstp,
    /// FINCSTP - Increment stack top pointer (D9 F7)
    Fincstp,
    /// FPREM - Partial remainder (D9 F8)
    Fprem,
    /// FYL2XP1 - Compute y * log2(x+1) and pop (D9 F9)
    Fyl2xp1,
    /// FSINCOS - Compute sine/cosine and push (D9 FB)
    Fsincos,
    /// FSIN - Sine (D9 FE)
    Fsin,
    /// FCOS - Cosine (D9 FF)
    Fcos,
    /// FUCOMPP - Unordered compare ST(0) with ST(1), pop twice (DA E9)
    Fucompp,
    /// FCOMPP - Compare ST(0) with ST(1), pop twice (DE D9)
    Fcompp,
    /// FUCOMIP ST(0), ST(i) (DF E8+i)
    Fucomip,
    /// FCOMIP ST(0), ST(i) (DF F0+i)
    Fcomip,
    /// FUCOMI ST(0), ST(i) (DB E8+i)
    Fucomi,
    /// FCOMI ST(0), ST(i) (DB F0+i)
    Fcomi,
    /// FCMOVB ST(0), ST(i) (DA C0+i)
    Fcmovb,
    /// FCMOVE ST(0), ST(i) (DA C8+i)
    Fcmove,
    /// FCMOVBE ST(0), ST(i) (DA D0+i)
    Fcmovbe,
    /// FCMOVU ST(0), ST(i) (DA D8+i)
    Fcmovu,
    /// FCMOVNB ST(0), ST(i) (DB C0+i)
    Fcmovnb,
    /// FCMOVNE ST(0), ST(i) (DB C8+i)
    Fcmovne,
    /// FCMOVNBE ST(0), ST(i) (DB D0+i)
    Fcmovnbe,
    /// FCMOVNU ST(0), ST(i) (DB D8+i)
    Fcmovnu,
    /// FNSTSW AX - Store status word in AX (DF E0)
    Fnstsw,
}

impl FpuInstruction {
    /// Decode FPU instruction from opcode and modrm
    fn decode(opcode: u8, modrm: &ModRm) -> Option<Self> {
        match opcode {
            0xD8 => {
                if modrm.mod_bits == 3 {
                    match modrm.reg {
                        0 => Some(Self::FaddSt0),
                        1 => Some(Self::FmulSt0),
                        2 => Some(Self::FcomSt0),
                        3 => Some(Self::FcompSt0),
                        4 => Some(Self::FsubSt0),
                        5 => Some(Self::FsubrSt0),
                        6 => Some(Self::Fdiv),
                        7 => Some(Self::Fdivr),
                        _ => None,
                    }
                } else {
                    match modrm.reg {
                        0 => Some(Self::FaddM32),
                        1 => Some(Self::FmulM32),
                        2 => Some(Self::FcomM32),
                        3 => Some(Self::FcompM32),
                        4 => Some(Self::FsubM32),
                        5 => Some(Self::FsubrM32),
                        6 => Some(Self::FdivM32),
                        7 => Some(Self::FdivrM32),
                        _ => None,
                    }
                }
            }
            0xD9 => {
                if modrm.mod_bits == 3 {
                    match (modrm.reg, modrm.rm) {
                        (0, _) => Some(Self::FldSt),
                        (1, _) => Some(Self::Fxch),
                        (4, 0) => Some(Self::Fchs),
                        (4, 1) => Some(Self::Fabs),
                        (4, 5) => Some(Self::Fxam),
                        (5, 0) => Some(Self::Fld1),
                        (5, 1) => Some(Self::Fldl2t),
                        (5, 2) => Some(Self::Fldl2e),
                        (5, 3) => Some(Self::Fldpi),
                        (5, 4) => Some(Self::Fldlg2),
                        (5, 5) => Some(Self::Fldln2),
                        (5, 6) => Some(Self::Fldz),
                        (6, 0) => Some(Self::F2xm1),
                        (6, 1) => Some(Self::Fyl2x),
                        (6, 2) => Some(Self::Fptan),
                        (6, 3) => Some(Self::Fpatan),
                        (6, 4) => Some(Self::Fxtract),
                        (6, 5) => Some(Self::Fprem1),
                        (6, 6) => Some(Self::Fdecstp),
                        (6, 7) => Some(Self::Fincstp),
                        (7, 0) => Some(Self::Fprem),
                        (7, 1) => Some(Self::Fyl2xp1),
                        (7, 2) => Some(Self::Fsqrt),
                        (7, 3) => Some(Self::Fsincos),
                        (7, 4) => Some(Self::Frndint),
                        (7, 5) => Some(Self::Fscale),
                        (7, 6) => Some(Self::Fsin),
                        (7, 7) => Some(Self::Fcos),
                        _ => None,
                    }
                } else {
                    match modrm.reg {
                        0 => Some(Self::FldM32),
                        2 => Some(Self::FstM32),
                        3 => Some(Self::FstpM32),
                        5 => Some(Self::Fldcw),
                        7 => Some(Self::Fstcw),
                        _ => None,
                    }
                }
            }
            0xDB => {
                // Register mode (mod_bits == 3) has different encoding
                if modrm.mod_bits == 3 {
                    // DB E0-E7 range: Check full modrm byte
                    // DB E2 = FNCLEX (reg=4, rm=2)
                    // DB E3 = FNINIT (reg=4, rm=3)
                    match (modrm.reg, modrm.rm) {
                        (0, _) => Some(Self::Fcmovnb),
                        (1, _) => Some(Self::Fcmovne),
                        (2, _) => Some(Self::Fcmovnbe),
                        (3, _) => Some(Self::Fcmovnu),
                        (4, 2) => Some(Self::Fnclex),
                        (4, 3) => Some(Self::Fninit),
                        (5, _) => Some(Self::Fucomi),
                        (6, _) => Some(Self::Fcomi),
                        _ => None,
                    }
                } else {
                    // Memory mode
                    match modrm.reg {
                        0 => Some(Self::Fild),
                        2 => Some(Self::Fist),
                        3 => Some(Self::Fistp),
                        5 => Some(Self::FldM80),
                        7 => Some(Self::FstpM80),
                        _ => None,
                    }
                }
            }
            0xDA if modrm.mod_bits == 3 => match modrm.reg {
                0 => Some(Self::Fcmovb),
                1 => Some(Self::Fcmove),
                2 => Some(Self::Fcmovbe),
                3 => Some(Self::Fcmovu),
                5 => {
                    if modrm.rm == 1 {
                        Some(Self::Fucompp)
                    } else {
                        None
                    }
                }
                _ => None,
            },
            0xDC => {
                if modrm.mod_bits == 3 {
                    match modrm.reg {
                        0 => Some(Self::FaddSt),
                        1 => Some(Self::FmulSt),
                        2 => Some(Self::FcomSt),
                        3 => Some(Self::FcompSt),
                        4 => Some(Self::FsubSt),
                        5 => Some(Self::FsubrSt),
                        6 => Some(Self::FdivSt),
                        7 => Some(Self::FdivrSt),
                        _ => None,
                    }
                } else {
                    match modrm.reg {
                        0 => Some(Self::Fadd),
                        1 => Some(Self::Fmul),
                        2 => Some(Self::FcomM64),
                        3 => Some(Self::FcompM64),
                        4 => Some(Self::FsubM64),
                        5 => Some(Self::FsubrM64),
                        6 => Some(Self::FdivM64),
                        7 => Some(Self::FdivrM64),
                        _ => None,
                    }
                }
            }
            0xDD => {
                if modrm.mod_bits == 3 {
                    match modrm.reg {
                        3 => Some(Self::FstpSt),
                        _ => None,
                    }
                } else {
                    match modrm.reg {
                        0 => Some(Self::Fld),
                        2 => Some(Self::FstM64),
                        3 => Some(Self::Fstp),
                        _ => None,
                    }
                }
            }
            0xDE => {
                if modrm.mod_bits == 3 {
                    match modrm.reg {
                        0 => Some(Self::Faddp),
                        1 => Some(Self::Fmulp),
                        3 => {
                            if modrm.rm == 1 {
                                Some(Self::Fcompp)
                            } else {
                                None
                            }
                        }
                        4 => Some(Self::Fsubrp),
                        5 => Some(Self::Fsubp),
                        6 => Some(Self::Fdivrp),
                        7 => Some(Self::Fdivp),
                        _ => None,
                    }
                } else {
                    match modrm.reg {
                        0 => Some(Self::FiaddM16),
                        1 => Some(Self::FimulM16),
                        2 => Some(Self::FicomM16),
                        3 => Some(Self::FicompM16),
                        4 => Some(Self::FisubM16),
                        5 => Some(Self::FisubrM16),
                        6 => Some(Self::FidivM16),
                        7 => Some(Self::FidivrM16),
                        _ => None,
                    }
                }
            }
            0xDF => {
                if modrm.mod_bits == 3 {
                    match modrm.reg {
                        4 => {
                            if modrm.rm == 0 {
                                Some(Self::Fnstsw)
                            } else {
                                None
                            }
                        }
                        5 => Some(Self::Fucomip),
                        6 => Some(Self::Fcomip),
                        _ => None,
                    }
                } else {
                    match modrm.reg {
                        5 => Some(Self::FildM64),
                        7 => Some(Self::FistpM64),
                        _ => None,
                    }
                }
            }
            _ => None,
        }
    }
}

pub(super) fn read_f32(vm: &Vm, addr: u32) -> Result<f64, VmError> {
    let bits = vm.read_u32(addr)?;
    Ok(f32::from_bits(bits) as f64)
}

pub(super) fn read_f64(vm: &Vm, addr: u32) -> Result<f64, VmError> {
    let bits = vm.read_u64(addr)?;
    Ok(f64::from_bits(bits))
}

pub(super) fn read_f80(vm: &Vm, addr: u32) -> Result<f64, VmError> {
    let sig = vm.read_u64(addr)?;
    let se = vm.read_u16(addr + 8)?;
    let sign = (se >> 15) & 1;
    let exp = se & 0x7FFF;
    let mut value = if exp == 0 {
        if sig == 0 {
            0.0
        } else {
            let mant = sig as f64 / (2.0_f64).powi(63);
            mant * (2.0_f64).powi(-16382)
        }
    } else if exp == 0x7FFF {
        if sig & 0x7FFF_FFFF_FFFF_FFFF == 0 {
            f64::INFINITY
        } else {
            f64::NAN
        }
    } else {
        let exp2 = exp as i32 - 16383;
        let mant = sig as f64 / (2.0_f64).powi(63);
        mant * (2.0_f64).powi(exp2)
    };
    if sign == 1 {
        value = -value;
    }
    Ok(value)
}

pub(super) fn write_f32(vm: &mut Vm, addr: u32, value: f64) -> Result<(), VmError> {
    vm.write_u32(addr, (value as f32).to_bits())
}

pub(super) fn write_f64(vm: &mut Vm, addr: u32, value: f64) -> Result<(), VmError> {
    vm.write_u64(addr, value.to_bits())
}

pub(super) fn write_f80(vm: &mut Vm, addr: u32, value: f64) -> Result<(), VmError> {
    let sign_bit = if value.is_sign_negative() { 1u16 } else { 0u16 };
    let mut exp_ext: u16 = 0;
    let mut sig: u64 = 0;
    if value.is_nan() {
        exp_ext = 0x7FFF;
        sig = 0xC000_0000_0000_0000;
    } else if value.is_infinite() {
        exp_ext = 0x7FFF;
        sig = 0x8000_0000_0000_0000;
    } else if value == 0.0 {
        exp_ext = 0;
        sig = 0;
    } else {
        let bits = value.abs().to_bits();
        let exp = ((bits >> 52) & 0x7FF) as i32;
        let frac = bits & 0x000F_FFFF_FFFF_FFFF;
        if exp == 0 {
            let mut frac_val = frac;
            let mut exp2 = -1022;
            while frac_val != 0 && (frac_val & (1u64 << 52)) == 0 {
                frac_val <<= 1;
                exp2 -= 1;
            }
            if frac_val != 0 {
                let mantissa = (1u64 << 52) | (frac_val & 0x000F_FFFF_FFFF_FFFF);
                let exp_ext_i = exp2 + 16383;
                exp_ext = exp_ext_i as u16;
                sig = mantissa << 11;
            }
        } else {
            let exp2 = exp - 1023;
            let exp_ext_i = exp2 + 16383;
            exp_ext = exp_ext_i as u16;
            let mantissa = (1u64 << 52) | frac;
            sig = mantissa << 11;
        }
    }
    let se = exp_ext | (sign_bit << 15);
    vm.write_u64(addr, sig)?;
    vm.write_u16(addr + 8, se)?;
    Ok(())
}

pub(super) fn read_i32(vm: &Vm, addr: u32) -> Result<i32, VmError> {
    Ok(vm.read_u32(addr)? as i32)
}

pub(super) fn read_i16(vm: &Vm, addr: u32) -> Result<i16, VmError> {
    Ok(vm.read_u16(addr)? as i16)
}

pub(super) fn read_i64(vm: &Vm, addr: u32) -> Result<i64, VmError> {
    Ok(vm.read_u64(addr)? as i64)
}

pub(super) fn write_i64(vm: &mut Vm, addr: u32, value: i64) -> Result<(), VmError> {
    vm.write_u64(addr, value as u64)
}

fn round_ties_even(value: f64) -> f64 {
    if !value.is_finite() {
        return value;
    }
    let abs = value.abs();
    if abs >= (1u64 << 53) as f64 {
        return value.round();
    }
    let int_part = abs.floor();
    let frac = abs - int_part;
    if frac == 0.5 {
        let even = (int_part as u64).is_multiple_of(2);
        let adjusted = if even { int_part } else { int_part + 1.0 };
        adjusted.copysign(value)
    } else {
        value.round()
    }
}

pub(super) fn round_fpu(value: f64, control_word: u16) -> f64 {
    let mode = (control_word >> 10) & 0x3;
    match mode {
        0 => round_ties_even(value),
        1 => value.floor(),
        2 => value.ceil(),
        3 => value.trunc(),
        _ => value,
    }
}

pub(super) fn mem_address(vm: &Vm, modrm: &ModRm, segment: u32) -> Result<u32, VmError> {
    if modrm.mod_bits == 3 {
        return Err(VmError::UnsupportedInstruction(0));
    }
    calc_ea(vm, modrm, segment)
}

fn st0_or_zero(vm: &mut Vm) -> Result<f64, VmError> {
    match vm.fpu_st(0) {
        Ok(value) => Ok(value),
        Err(VmError::FpuStackUnderflow) => {
            vm.fpu_push(0.0)?;
            Ok(0.0)
        }
        Err(err) => Err(err),
    }
}

pub(crate) fn exec(vm: &mut Vm, cursor: u32, prefixes: Prefixes) -> Result<(), VmError> {
    let opcode = vm.read_u8(cursor)?;
    let modrm = decode_modrm(vm, cursor + 1)?;
    let next = cursor + 1 + modrm.len as u32;

    let instruction =
        FpuInstruction::decode(opcode, &modrm).ok_or(VmError::UnsupportedInstruction(opcode))?;

    match instruction {
        FpuInstruction::Fadd => fadd::fadd_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FaddM32 => fadd::fadd_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Faddp => fadd::faddp(vm, &modrm)?,
        FpuInstruction::Fmul => fmul::fmul_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FmulM32 => fmul::fmul_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fmulp => fmul::fmulp(vm, &modrm)?,
        FpuInstruction::FaddSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(idx, sti + st0)?;
        }
        FpuInstruction::FmulSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(idx, sti * st0)?;
        }
        FpuInstruction::FaddSt0 => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(0, st0 + sti)?;
        }
        FpuInstruction::FmulSt0 => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(0, st0 * sti)?;
        }
        FpuInstruction::FcomSt0 | FpuInstruction::FcompSt0 => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match st0.partial_cmp(&sti) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            if matches!(instruction, FpuInstruction::FcompSt0) {
                let _ = vm.fpu_pop()?;
            }
        }
        FpuInstruction::FsubSt0 => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(0, st0 - sti)?;
        }
        FpuInstruction::FsubrSt0 => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(0, sti - st0)?;
        }
        FpuInstruction::FcomSt | FpuInstruction::FcompSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match st0.partial_cmp(&sti) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            if matches!(instruction, FpuInstruction::FcompSt) {
                let _ = vm.fpu_pop()?;
            }
        }
        FpuInstruction::FsubSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(idx, sti - st0)?;
        }
        FpuInstruction::FsubrSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(idx, st0 - sti)?;
        }
        FpuInstruction::FdivSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(idx, sti / st0)?;
        }
        FpuInstruction::FdivrSt => {
            let idx = modrm.rm as usize;
            let st0 = vm.fpu_st(0)?;
            let sti = vm.fpu_st(idx)?;
            vm.fpu_set_st(idx, st0 / sti)?;
        }
        FpuInstruction::FcomM32 | FpuInstruction::FcompM32 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_f32(vm, addr)?;
            let st0 = vm.fpu_st(0)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match st0.partial_cmp(&operand) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            if matches!(instruction, FpuInstruction::FcompM32) {
                let _ = vm.fpu_pop()?;
            }
        }
        FpuInstruction::FcomM64 | FpuInstruction::FcompM64 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_f64(vm, addr)?;
            let st0 = vm.fpu_st(0)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match st0.partial_cmp(&operand) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            if matches!(instruction, FpuInstruction::FcompM64) {
                let _ = vm.fpu_pop()?;
            }
        }
        FpuInstruction::Fdiv => fdiv::fdiv(vm, &modrm)?,
        FpuInstruction::Fdivr => fdiv::fdivr(vm, &modrm)?,
        FpuInstruction::Fdivp => fdiv::fdivp(vm, &modrm)?,
        FpuInstruction::Fdivrp => fdiv::fdivrp(vm, &modrm)?,
        FpuInstruction::FdivM32 => fdiv::fdiv_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FdivrM32 => fdiv::fdivr_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FdivM64 => fdiv::fdiv_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FdivrM64 => fdiv::fdivr_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FsubM32 => fsub::fsub_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FsubrM32 => fsub::fsubr_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FsubM64 => fsub::fsub_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FsubrM64 => fsub::fsubr_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fsubp => fsub::fsubp(vm, &modrm)?,
        FpuInstruction::Fsubrp => fsub::fsubrp(vm, &modrm)?,
        FpuInstruction::Fld => fld::fld_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FldM32 => fld::fld_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FldM80 => fld::fld_m80(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FldSt => fld::fld_st(vm, &modrm)?,
        FpuInstruction::Fld1 => fld::fld_const(vm, 1.0)?,
        FpuInstruction::Fldl2t => fld::fld_const(vm, 3.321_928_094_887_362_3)?,
        FpuInstruction::Fldl2e => fld::fld_const(vm, 1.442_695_040_888_963_4)?,
        FpuInstruction::Fldpi => fld::fld_const(vm, std::f64::consts::PI)?,
        FpuInstruction::Fldlg2 => fld::fld_const(vm, 0.301_029_995_663_981_2)?,
        FpuInstruction::Fldln2 => fld::fld_const(vm, std::f64::consts::LN_2)?,
        FpuInstruction::Fldz => fld::fld_const(vm, 0.0)?,
        FpuInstruction::FstM32 => fstp::fst_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FstM64 => fstp::fst_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FstpM32 => fstp::fstp_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fstp => fstp::fstp_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FstpM80 => fstp::fstp_m80(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FstpSt => fstp::fstp_st(vm, &modrm)?,
        FpuInstruction::FiaddM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            vm.fpu_set_st(0, st0 + operand)?;
        }
        FpuInstruction::FimulM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            vm.fpu_set_st(0, st0 * operand)?;
        }
        FpuInstruction::FicomM16 | FpuInstruction::FicompM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match st0.partial_cmp(&operand) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            if matches!(instruction, FpuInstruction::FicompM16) {
                let _ = vm.fpu_pop()?;
            }
        }
        FpuInstruction::FisubM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            vm.fpu_set_st(0, st0 - operand)?;
        }
        FpuInstruction::FisubrM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            vm.fpu_set_st(0, operand - st0)?;
        }
        FpuInstruction::FidivM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            vm.fpu_set_st(0, st0 / operand)?;
        }
        FpuInstruction::FidivrM16 => {
            let addr = mem_address(vm, &modrm, prefixes.segment_base)?;
            let operand = read_i16(vm, addr)? as f64;
            let st0 = st0_or_zero(vm)?;
            vm.fpu_set_st(0, operand / st0)?;
        }
        FpuInstruction::Fchs => misc::fchs(vm)?,
        FpuInstruction::Fabs => misc::fabs(vm)?,
        FpuInstruction::Fxam => {
            let status = vm.fpu_status();
            let mut next = status & !(C0 | C1 | C2 | C3);
            match vm.fpu_st(0) {
                Ok(value) => {
                    if value.is_sign_negative() {
                        next |= C1;
                    }
                    match value.classify() {
                        std::num::FpCategory::Normal => {}
                        std::num::FpCategory::Zero => {
                            next |= C3;
                        }
                        std::num::FpCategory::Subnormal => {
                            next |= C3 | C2;
                        }
                        std::num::FpCategory::Infinite => {
                            next |= C0;
                        }
                        std::num::FpCategory::Nan => {
                            next |= C2;
                        }
                    }
                }
                Err(VmError::FpuStackUnderflow) => {
                    next |= C3 | C0;
                }
                Err(err) => return Err(err),
            }
            vm.fpu_set_status(next);
        }
        FpuInstruction::Fxch => misc::fxch(vm, &modrm)?,
        FpuInstruction::Fild => fild::fild_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FildM64 => fild::fild_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fist => fistp::fist_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fistp => fistp::fistp_m32(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::FistpM64 => fistp::fistp_m64(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fldcw => fldcw::fldcw(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fstcw => fstcw::fstcw(vm, &modrm, prefixes.segment_base)?,
        FpuInstruction::Fnclex => {
            // Clear FPU exception flags - clear exception bits in status word
            let status = vm.fpu_status();
            vm.fpu_set_status(status & 0xFF00); // Clear lower 8 bits (exception flags)
        }
        FpuInstruction::Fninit => {
            // Initialize FPU
            vm.fpu_reset();
        }
        FpuInstruction::Frndint => {
            let value = vm.fpu_st(0)?;
            if std::env::var("PE_VM_TRACE_FPU").is_ok() {
                eprintln!("[pe_vm] FRNDINT value={value} eip=0x{:08X}", vm.eip());
            }
            let rounded = round_fpu(value, vm.fpu_control());
            vm.fpu_set_st(0, rounded)?;
        }
        FpuInstruction::Fsqrt => {
            let value = vm.fpu_st(0)?;
            vm.fpu_set_st(0, value.sqrt())?;
        }
        FpuInstruction::Fscale => {
            let st0 = vm.fpu_st(0)?;
            let st1 = vm.fpu_st(1)?;
            let exp = st1.trunc() as i32;
            let scaled = st0 * (2.0_f64).powi(exp);
            vm.fpu_set_st(0, scaled)?;
        }
        FpuInstruction::F2xm1 => misc::f2xm1(vm)?,
        FpuInstruction::Fyl2x => misc::fyl2x(vm)?,
        FpuInstruction::Fptan => misc::fptan(vm)?,
        FpuInstruction::Fpatan => misc::fpatan(vm)?,
        FpuInstruction::Fxtract => misc::fxtract(vm)?,
        FpuInstruction::Fprem1 => misc::fprem1(vm)?,
        FpuInstruction::Fdecstp => misc::fdecstp(vm)?,
        FpuInstruction::Fincstp => misc::fincstp(vm)?,
        FpuInstruction::Fprem => misc::fprem(vm)?,
        FpuInstruction::Fyl2xp1 => misc::fyl2xp1(vm)?,
        FpuInstruction::Fsincos => misc::fsincos(vm)?,
        FpuInstruction::Fsin => misc::fsin(vm)?,
        FpuInstruction::Fcos => misc::fcos(vm)?,
        FpuInstruction::Fucompp => {
            let left = vm.fpu_st(0)?;
            let right = vm.fpu_st(1)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match left.partial_cmp(&right) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            let _ = vm.fpu_pop()?;
            let _ = vm.fpu_pop()?;
        }
        FpuInstruction::Fcompp => {
            let left = vm.fpu_st(0)?;
            let right = vm.fpu_st(1)?;
            let status = vm.fpu_status();
            let cleared = status & !(C0 | C1 | C2 | C3);
            let next = match left.partial_cmp(&right) {
                Some(std::cmp::Ordering::Less) => cleared | C0,
                Some(std::cmp::Ordering::Equal) => cleared | C3,
                Some(std::cmp::Ordering::Greater) => cleared,
                None => cleared | (C0 | C2 | C3),
            };
            vm.fpu_set_status(next);
            let _ = vm.fpu_pop()?;
            let _ = vm.fpu_pop()?;
        }
        FpuInstruction::Fucomip | FpuInstruction::Fcomip => {
            let idx = modrm.rm as usize;
            let left = vm.fpu_st(0)?;
            let right = vm.fpu_st(idx)?;
            let (cf, zf, pf) = match left.partial_cmp(&right) {
                Some(std::cmp::Ordering::Less) => (true, false, false),
                Some(std::cmp::Ordering::Equal) => (false, true, false),
                Some(std::cmp::Ordering::Greater) => (false, false, false),
                None => (true, true, true),
            };
            let sf = vm.sf();
            let of = vm.of();
            vm.set_flags(zf, sf, of, cf, pf);
            let _ = vm.fpu_pop()?;
        }
        FpuInstruction::Fucomi | FpuInstruction::Fcomi => {
            let idx = modrm.rm as usize;
            let left = vm.fpu_st(0)?;
            let right = vm.fpu_st(idx)?;
            let (cf, zf, pf) = match left.partial_cmp(&right) {
                Some(std::cmp::Ordering::Less) => (true, false, false),
                Some(std::cmp::Ordering::Equal) => (false, true, false),
                Some(std::cmp::Ordering::Greater) => (false, false, false),
                None => (true, true, true),
            };
            let sf = vm.sf();
            let of = vm.of();
            vm.set_flags(zf, sf, of, cf, pf);
        }
        FpuInstruction::Fcmovb
        | FpuInstruction::Fcmove
        | FpuInstruction::Fcmovbe
        | FpuInstruction::Fcmovu
        | FpuInstruction::Fcmovnb
        | FpuInstruction::Fcmovne
        | FpuInstruction::Fcmovnbe
        | FpuInstruction::Fcmovnu => {
            let idx = modrm.rm as usize;
            let cf = vm.cf();
            let zf = vm.zf();
            let pf = vm.pf();
            let should_move = match instruction {
                FpuInstruction::Fcmovb => cf,
                FpuInstruction::Fcmove => zf,
                FpuInstruction::Fcmovbe => cf || zf,
                FpuInstruction::Fcmovu => pf,
                FpuInstruction::Fcmovnb => !cf,
                FpuInstruction::Fcmovne => !zf,
                FpuInstruction::Fcmovnbe => !cf && !zf,
                FpuInstruction::Fcmovnu => !pf,
                _ => false,
            };
            if should_move {
                let sti = vm.fpu_st(idx)?;
                vm.fpu_set_st(0, sti)?;
            }
        }
        FpuInstruction::Fnstsw => {
            let status = vm.fpu_status();
            vm.set_reg16(REG_EAX, status);
        }
    }

    vm.set_eip(next);
    Ok(())
}

const C0: u16 = 1 << 8;
const C1: u16 = 1 << 9;
const C2: u16 = 1 << 10;
const C3: u16 = 1 << 14;
