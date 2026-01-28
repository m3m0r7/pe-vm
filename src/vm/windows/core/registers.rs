use crate::vm::*;
use std::sync::OnceLock;

// Register index helpers to avoid repeating match ladders.
macro_rules! reg32_read {
    ($regs:expr, $index:expr) => {
        match $index {
            REG_EAX => $regs.eax,
            REG_ECX => $regs.ecx,
            REG_EDX => $regs.edx,
            REG_EBX => $regs.ebx,
            REG_ESP => $regs.esp,
            REG_EBP => $regs.ebp,
            REG_ESI => $regs.esi,
            _ => $regs.edi,
        }
    };
}

macro_rules! reg32_write {
    ($regs:expr, $index:expr, $value:expr) => {
        match $index {
            REG_EAX => $regs.eax = $value,
            REG_ECX => $regs.ecx = $value,
            REG_EDX => $regs.edx = $value,
            REG_EBX => $regs.ebx = $value,
            REG_ESP => $regs.esp = $value,
            REG_EBP => $regs.ebp = $value,
            REG_ESI => $regs.esi = $value,
            _ => $regs.edi = $value,
        }
    };
}

macro_rules! reg8_read {
    ($regs:expr, $index:expr) => {
        match $index {
            REG_AL => $regs.eax as u8,
            REG_CL => $regs.ecx as u8,
            REG_DL => $regs.edx as u8,
            REG_BL => $regs.ebx as u8,
            REG_AH => ($regs.eax >> 8) as u8,
            REG_CH => ($regs.ecx >> 8) as u8,
            REG_DH => ($regs.edx >> 8) as u8,
            REG_BH => ($regs.ebx >> 8) as u8,
            _ => ($regs.ebx >> 8) as u8,
        }
    };
}

macro_rules! reg8_write {
    ($regs:expr, $index:expr, $value:expr) => {
        match $index {
            REG_AL => $regs.eax = ($regs.eax & 0xFFFF_FF00) | $value as u32,
            REG_CL => $regs.ecx = ($regs.ecx & 0xFFFF_FF00) | $value as u32,
            REG_DL => $regs.edx = ($regs.edx & 0xFFFF_FF00) | $value as u32,
            REG_BL => $regs.ebx = ($regs.ebx & 0xFFFF_FF00) | $value as u32,
            REG_AH => $regs.eax = ($regs.eax & 0xFFFF_00FF) | (($value as u32) << 8),
            REG_CH => $regs.ecx = ($regs.ecx & 0xFFFF_00FF) | (($value as u32) << 8),
            REG_DH => $regs.edx = ($regs.edx & 0xFFFF_00FF) | (($value as u32) << 8),
            REG_BH => $regs.ebx = ($regs.ebx & 0xFFFF_00FF) | (($value as u32) << 8),
            _ => $regs.ebx = ($regs.ebx & 0xFFFF_00FF) | (($value as u32) << 8),
        }
    };
}

impl Vm {
    pub(crate) fn eip(&self) -> u32 {
        self.regs.eip
    }

    pub(crate) fn set_eip(&mut self, value: u32) {
        if let Some(targets) = trace_eip_set_targets() {
            if targets.contains(&value) {
                eprintln!(
                    "[pe_vm] set_eip from=0x{:08X} to=0x{:08X} tid=0x{:08X}",
                    self.regs.eip,
                    value,
                    self.thread_id()
                );
            }
        }
        self.regs.eip = value;
    }

    pub(crate) fn reg32(&self, index: u8) -> u32 {
        reg32_read!(self.regs, index)
    }

    pub(crate) fn set_reg32(&mut self, index: u8, value: u32) {
        reg32_write!(self.regs, index, value);
    }

    pub(crate) fn reg16(&self, index: u8) -> u16 {
        self.reg32(index) as u16
    }

    pub(crate) fn set_reg16(&mut self, index: u8, value: u16) {
        let reg = self.reg32(index);
        let next = (reg & 0xFFFF_0000) | value as u32;
        self.set_reg32(index, next);
    }

    pub(crate) fn reg8(&self, index: u8) -> u8 {
        reg8_read!(self.regs, index)
    }

    pub(crate) fn set_reg8(&mut self, index: u8, value: u8) {
        reg8_write!(self.regs, index, value);
    }

    pub(crate) fn xmm(&self, index: u8) -> [u8; 16] {
        self.xmm[index as usize]
    }

    pub(crate) fn set_xmm(&mut self, index: u8, value: [u8; 16]) {
        self.xmm[index as usize] = value;
    }

    pub(crate) fn zf(&self) -> bool {
        self.flags.zf
    }

    pub(crate) fn sf(&self) -> bool {
        self.flags.sf
    }

    pub(crate) fn of(&self) -> bool {
        self.flags.of
    }

    pub(crate) fn cf(&self) -> bool {
        self.flags.cf
    }

    pub(crate) fn pf(&self) -> bool {
        self.flags.pf
    }

    pub(crate) fn df(&self) -> bool {
        self.flags.df
    }

    pub(crate) fn set_df(&mut self, df: bool) {
        self.flags.df = df;
    }

    pub(crate) fn set_flags(&mut self, zf: bool, sf: bool, of: bool, cf: bool, pf: bool) {
        let df = self.flags.df;
        self.flags = Flags {
            cf,
            pf,
            zf,
            sf,
            of,
            df,
        };
    }

    pub(crate) fn fs_base(&self) -> u32 {
        self.fs_base
    }

    pub(crate) fn gs_base(&self) -> u32 {
        self.gs_base
    }
}

fn trace_eip_set_targets() -> Option<Vec<u32>> {
    static TRACE_SET: OnceLock<Option<Vec<u32>>> = OnceLock::new();
    TRACE_SET
        .get_or_init(|| {
            let raw = std::env::var("PE_VM_TRACE_EIP_SET").ok()?;
            let mut list = Vec::new();
            for token in raw.split(|ch: char| ch == ',' || ch.is_whitespace()) {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }
                if let Some(value) = parse_trace_eip_set(token) {
                    list.push(value);
                }
            }
            if list.is_empty() {
                None
            } else {
                Some(list)
            }
        })
        .clone()
}

fn parse_trace_eip_set(value: &str) -> Option<u32> {
    let trimmed = value.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16).ok();
    }
    if let Ok(parsed) = trimmed.parse::<u32>() {
        return Some(parsed);
    }
    u32::from_str_radix(trimmed, 16).ok()
}
