//! x86 executor and instruction registry.

mod ins;
#[cfg(test)]
mod tests;

use std::sync::OnceLock;

use crate::vm::{Vm, VmError};

use ins::{build_instruction_set, parse_prefixes, InstructionSet, Prefixes};

#[derive(Clone, Copy)]
pub struct X86Executor;

#[derive(Clone, Copy)]
pub(crate) enum SegmentOverride {
    None,
    Fs,
    Gs,
}

#[derive(Clone, Copy)]
pub(crate) struct DecodedPrefixes {
    pub(crate) segment: SegmentOverride,
    pub(crate) operand_size_16: bool,
    pub(crate) rep: bool,
    pub(crate) repne: bool,
}

impl X86Executor {
    pub fn new() -> Self {
        Self
    }

    pub fn step(&self, vm: &mut Vm) -> Result<(), VmError> {
        let (cursor, prefixes) = parse_prefixes(vm, vm.eip())?;
        let opcode = vm.read_u8(cursor)?;
        instruction_set().execute(opcode, vm, cursor, prefixes)
    }

    pub(crate) fn execute_decoded(
        &self,
        vm: &mut Vm,
        cursor: u32,
        opcode: u8,
        prefixes: DecodedPrefixes,
    ) -> Result<(), VmError> {
        let mut resolved = Prefixes::default();
        resolved.operand_size_16 = prefixes.operand_size_16;
        resolved.rep = prefixes.rep;
        resolved.repne = prefixes.repne;
        resolved.segment_base = match prefixes.segment {
            SegmentOverride::None => 0,
            SegmentOverride::Fs => vm.fs_base(),
            SegmentOverride::Gs => vm.gs_base(),
        };
        instruction_set().execute(opcode, vm, cursor, resolved)
    }

    pub(crate) fn supported_opcodes(&self) -> (Vec<u8>, Vec<u8>) {
        (
            instruction_set().supported_opcodes(),
            ins::supported_extended_opcodes(),
        )
    }
}

fn instruction_set() -> &'static InstructionSet {
    static INSTRUCTIONS: OnceLock<InstructionSet> = OnceLock::new();
    INSTRUCTIONS.get_or_init(build_instruction_set)
}
