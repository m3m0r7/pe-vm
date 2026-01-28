use crate::vm::Vm;

pub(crate) fn parity_even(value: u8) -> bool {
    value.count_ones().is_multiple_of(2)
}

pub(crate) fn update_flags_logic32(vm: &mut Vm, result: u32) {
    let zf = result == 0;
    let sf = (result & 0x8000_0000) != 0;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, false, false, pf);
}

pub(crate) fn update_flags_logic8(vm: &mut Vm, result: u8) {
    let zf = result == 0;
    let sf = (result & 0x80) != 0;
    let pf = parity_even(result);
    vm.set_flags(zf, sf, false, false, pf);
}

pub(crate) fn update_flags_logic16(vm: &mut Vm, result: u16) {
    // Operand-size override uses 16-bit flags.
    let zf = result == 0;
    let sf = (result & 0x8000) != 0;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, false, false, pf);
}

pub(crate) fn update_flags_add16(vm: &mut Vm, a: u16, b: u16, result: u16) {
    let sign = 0x8000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ result) & (b ^ result) & sign) != 0;
    let cf = (a as u32 + b as u32) > 0xFFFF;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_add32(vm: &mut Vm, a: u32, b: u32, result: u32) {
    let sign = 0x8000_0000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ result) & (b ^ result) & sign) != 0;
    let cf = (a as u64 + b as u64) > 0xFFFF_FFFF;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_inc32(vm: &mut Vm, value: u32, result: u32) {
    let sign = 0x8000_0000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = value == 0x7FFF_FFFF;
    let cf = vm.cf();
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_sub32(vm: &mut Vm, a: u32, b: u32, result: u32) {
    let sign = 0x8000_0000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ b) & (a ^ result) & sign) != 0;
    let cf = a < b;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_sub32_with_cf(vm: &mut Vm, a: u32, b: u32, result: u32, cf: bool) {
    let sign = 0x8000_0000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ b) & (a ^ result) & sign) != 0;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_sub16_with_cf(vm: &mut Vm, a: u16, b: u16, result: u16, cf: bool) {
    let sign = 0x8000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ b) & (a ^ result) & sign) != 0;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_dec32(vm: &mut Vm, value: u32, result: u32) {
    let sign = 0x8000_0000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = value == 0x8000_0000;
    let cf = vm.cf();
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_sub16(vm: &mut Vm, a: u16, b: u16, result: u16) {
    let sign = 0x8000;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ b) & (a ^ result) & sign) != 0;
    let cf = a < b;
    let pf = parity_even(result as u8);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_add8(vm: &mut Vm, a: u8, b: u8, result: u8) {
    let sign = 0x80;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ result) & (b ^ result) & sign) != 0;
    let cf = (a as u16 + b as u16) > 0xFF;
    let pf = parity_even(result);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_inc8(vm: &mut Vm, value: u8, result: u8) {
    let sign = 0x80;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = value == 0x7F;
    let cf = vm.cf();
    let pf = parity_even(result);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_sub8(vm: &mut Vm, a: u8, b: u8, result: u8) {
    let sign = 0x80;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ b) & (a ^ result) & sign) != 0;
    let cf = a < b;
    let pf = parity_even(result);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_dec8(vm: &mut Vm, value: u8, result: u8) {
    let sign = 0x80;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = value == 0x80;
    let cf = vm.cf();
    let pf = parity_even(result);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn update_flags_sub8_with_cf(vm: &mut Vm, a: u8, b: u8, result: u8, cf: bool) {
    let sign = 0x80;
    let zf = result == 0;
    let sf = (result & sign) != 0;
    let of = ((a ^ b) & (a ^ result) & sign) != 0;
    let pf = parity_even(result);
    vm.set_flags(zf, sf, of, cf, pf);
}

pub(crate) fn pack_eflags(vm: &Vm) -> u32 {
    let mut value = 1u32 << 1;
    if vm.cf() {
        value |= 1;
    }
    if vm.pf() {
        value |= 1 << 2;
    }
    if vm.zf() {
        value |= 1 << 6;
    }
    if vm.sf() {
        value |= 1 << 7;
    }
    if vm.df() {
        value |= 1 << 10;
    }
    if vm.of() {
        value |= 1 << 11;
    }
    value
}

pub(crate) fn unpack_eflags(vm: &mut Vm, value: u32) {
    let cf = (value & 1) != 0;
    let pf = (value & (1 << 2)) != 0;
    let zf = (value & (1 << 6)) != 0;
    let sf = (value & (1 << 7)) != 0;
    let df = (value & (1 << 10)) != 0;
    let of = (value & (1 << 11)) != 0;
    vm.set_flags(zf, sf, of, cf, pf);
    vm.set_df(df);
}
