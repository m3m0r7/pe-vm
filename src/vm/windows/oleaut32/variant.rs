//! VARIANT helpers.

use crate::vm::{Value, Vm, VmError};

use super::bstr::{alloc_bstr, read_bstr};
use super::constants::{
    DISP_E_TYPEMISMATCH, E_INVALIDARG, S_OK, VARIANT_SIZE, VT_ARRAY, VT_BOOL, VT_BSTR, VT_BYREF,
    VT_DISPATCH, VT_EMPTY, VT_I4, VT_UI4, VT_UNKNOWN, VT_VARIANT,
};

fn write_variant_bool(vm: &mut Vm, dest: u32, value: u32) -> Result<(), VmError> {
    vm.write_u16(dest, VT_BOOL)?;
    vm.write_u16(dest + 2, 0)?;
    vm.write_u16(dest + 4, 0)?;
    vm.write_u16(dest + 6, 0)?;
    vm.write_u16(dest + 8, value as u16)?;
    vm.write_u16(dest + 10, 0)?;
    vm.write_u32(dest + 12, 0)?;
    Ok(())
}

// VariantInit(ptr)
pub(super) fn variant_init(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr == 0 {
        return E_INVALIDARG;
    }
    let _ = vm.write_bytes(ptr, &[0u8; VARIANT_SIZE]);
    S_OK
}

// VariantClear(ptr)
pub(super) fn variant_clear(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr == 0 {
        return E_INVALIDARG;
    }
    let vt = vm.read_u16(ptr).unwrap_or(VT_EMPTY);
    clear_variant_contents(vm, ptr, vt);
    let _ = vm.write_bytes(ptr, &[0u8; VARIANT_SIZE]);
    S_OK
}

// VariantCopy(dest, src)
pub(super) fn variant_copy(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest, src) = vm_args!(vm, stack_ptr; u32, u32);
    if dest == 0 || src == 0 {
        return E_INVALIDARG;
    }
    if dest == src {
        return S_OK;
    }
    let src_vt = vm.read_u16(src).unwrap_or(VT_EMPTY);
    let write = match src_vt {
        VT_EMPTY => Ok(VariantWrite::U32(VT_EMPTY, 0)),
        VT_I4 | VT_UI4 => {
            let value = vm.read_u32(src + 8).unwrap_or(0);
            Ok(VariantWrite::U32(src_vt, value))
        }
        VT_BOOL => {
            let value = vm.read_u16(src + 8).unwrap_or(0) as u32;
            Ok(VariantWrite::Bool(value))
        }
        VT_BSTR => {
            let ptr = vm.read_u32(src + 8).unwrap_or(0);
            let text = read_bstr(vm, ptr).unwrap_or_default();
            alloc_bstr(vm, &text).map(|bstr| VariantWrite::U32(VT_BSTR, bstr))
        }
        VT_DISPATCH | VT_UNKNOWN => {
            let obj_ptr = vm.read_u32(src + 8).unwrap_or(0);
            addref_com_interface(vm, obj_ptr);
            Ok(VariantWrite::U32(src_vt, obj_ptr))
        }
        _ => Err(VmError::InvalidConfig("variant copy unsupported")),
    };
    match write {
        Ok(write) => {
            let dest_vt = vm.read_u16(dest).unwrap_or(VT_EMPTY);
            clear_variant_contents(vm, dest, dest_vt);
            if apply_variant_write(vm, dest, write).is_ok() {
                S_OK
            } else {
                E_INVALIDARG
            }
        }
        Err(_) => E_INVALIDARG,
    }
}

// VariantChangeType(dest, src, flags, vt)
pub(super) fn variant_change_type(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest, src, _, vt) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let vt = vt as u16;
    if dest == 0 || src == 0 {
        return E_INVALIDARG;
    }
    let src_vt = vm.read_u16(src).unwrap_or(VT_EMPTY);
    let src_u32 = vm.read_u32(src + 8).unwrap_or(0);
    let src_u16 = vm.read_u16(src + 8).unwrap_or(0) as u32;
    let src_text = if src_vt == VT_BSTR {
        read_bstr(vm, src_u32).unwrap_or_default()
    } else {
        String::new()
    };
    let write = match (src_vt, vt) {
        (VT_I4, VT_I4) | (VT_UI4, VT_UI4) => {
            Ok(VariantWrite::U32(vt, src_u32))
        }
        (VT_BSTR, VT_I4) | (VT_BSTR, VT_UI4) => {
            let parsed = src_text.trim().parse::<u32>().unwrap_or(0);
            Ok(VariantWrite::U32(vt, parsed))
        }
        (VT_I4, VT_BOOL) | (VT_UI4, VT_BOOL) => {
            let value = src_u32 != 0;
            Ok(VariantWrite::Bool(if value { 0xFFFF } else { 0 }))
        }
        (VT_BSTR, VT_BSTR) => {
            alloc_bstr(vm, &src_text).map(|bstr| VariantWrite::U32(vt, bstr))
        }
        (VT_I4, VT_BSTR) | (VT_UI4, VT_BSTR) => {
            let text = format!("{src_u32}");
            alloc_bstr(vm, &text).map(|bstr| VariantWrite::U32(vt, bstr))
        }
        (VT_EMPTY, VT_BSTR) => {
            alloc_bstr(vm, "").map(|bstr| VariantWrite::U32(vt, bstr))
        }
        (VT_BOOL, VT_BOOL) => {
            Ok(VariantWrite::Bool(src_u16))
        }
        (VT_BOOL, VT_I4) | (VT_BOOL, VT_UI4) => {
            let value = if src_u16 != 0 { 1 } else { 0 };
            Ok(VariantWrite::U32(vt, value))
        }
        (VT_BSTR, VT_BOOL) => {
            let normalized = src_text.trim().to_ascii_lowercase();
            let value = matches!(normalized.as_str(), "1" | "true" | "yes" | "on" | "-1");
            Ok(VariantWrite::Bool(if value { 0xFFFF } else { 0 }))
        }
        (VT_BOOL, VT_BSTR) => {
            let flag = src_u16 != 0;
            let text = if flag { "True" } else { "False" };
            alloc_bstr(vm, text).map(|bstr| VariantWrite::U32(vt, bstr))
        }
        _ => Err(VmError::InvalidConfig("variant change type unsupported")),
    };
    match write {
        Ok(write) => {
            if dest == src {
                clear_variant_contents(vm, dest, src_vt);
            } else {
                let dest_vt = vm.read_u16(dest).unwrap_or(VT_EMPTY);
                clear_variant_contents(vm, dest, dest_vt);
            }
            if apply_variant_write(vm, dest, write).is_ok() {
                S_OK
            } else {
                DISP_E_TYPEMISMATCH
            }
        }
        Err(_) => DISP_E_TYPEMISMATCH,
    }
}

// Write a VARIANT with a 32-bit value.
pub(super) fn write_variant_u32(
    vm: &mut Vm,
    dest: u32,
    vt: u16,
    value: u32,
) -> Result<(), VmError> {
    vm.write_u16(dest, vt)?;
    vm.write_u16(dest + 2, 0)?;
    vm.write_u16(dest + 4, 0)?;
    vm.write_u16(dest + 6, 0)?;
    vm.write_u32(dest + 8, value)?;
    vm.write_u32(dest + 12, 0)?;
    Ok(())
}

enum VariantWrite {
    U32(u16, u32),
    Bool(u32),
}

fn apply_variant_write(vm: &mut Vm, dest: u32, write: VariantWrite) -> Result<(), VmError> {
    match write {
        VariantWrite::U32(vt, value) => write_variant_u32(vm, dest, vt, value),
        VariantWrite::Bool(value) => write_variant_bool(vm, dest, value),
    }
}

fn clear_variant_contents(vm: &mut Vm, ptr: u32, vt: u16) {
    if ptr == 0 {
        return;
    }
    if (vt & VT_ARRAY) != 0 {
        let array_ptr = if (vt & VT_BYREF) != 0 {
            let value_ptr = vm.read_u32(ptr + 8).unwrap_or(0);
            vm.read_u32(value_ptr).unwrap_or(0)
        } else {
            vm.read_u32(ptr + 8).unwrap_or(0)
        };
        free_safearray(vm, array_ptr);
        return;
    }
    let base = vt & !VT_BYREF;
    if (vt & VT_BYREF) != 0 {
        let value_ptr = vm.read_u32(ptr + 8).unwrap_or(0);
        match base {
            VT_BSTR => {
                let bstr_ptr = vm.read_u32(value_ptr).unwrap_or(0);
                free_bstr(vm, bstr_ptr);
            }
            VT_VARIANT => {
                clear_variant_ref(vm, value_ptr);
            }
            VT_DISPATCH | VT_UNKNOWN => {
                let obj_ptr = vm.read_u32(value_ptr).unwrap_or(0);
                release_com_interface(vm, obj_ptr);
            }
            _ => {}
        }
        return;
    }
    match base {
        VT_BSTR => {
            let bstr_ptr = vm.read_u32(ptr + 8).unwrap_or(0);
            free_bstr(vm, bstr_ptr);
        }
        VT_VARIANT => {
            let value_ptr = vm.read_u32(ptr + 8).unwrap_or(0);
            clear_variant_ref(vm, value_ptr);
            free_if_heap(vm, value_ptr);
        }
        VT_DISPATCH | VT_UNKNOWN => {
            let obj_ptr = vm.read_u32(ptr + 8).unwrap_or(0);
            release_com_interface(vm, obj_ptr);
        }
        _ => {}
    }
}

fn clear_variant_ref(vm: &mut Vm, ptr: u32) {
    if ptr == 0 {
        return;
    }
    let vt = vm.read_u16(ptr).unwrap_or(VT_EMPTY);
    clear_variant_contents(vm, ptr, vt);
    let _ = vm.write_bytes(ptr, &[0u8; VARIANT_SIZE]);
}

fn free_safearray(vm: &mut Vm, array_ptr: u32) {
    if array_ptr == 0 || vm.heap_size(array_ptr).is_none() {
        return;
    }
    let data_ptr = vm.read_u32(array_ptr + 12).unwrap_or(0);
    if data_ptr != 0 {
        free_if_heap(vm, data_ptr);
    }
    let _ = vm.heap_free(array_ptr);
}

fn free_bstr(vm: &mut Vm, bstr_ptr: u32) {
    if bstr_ptr < 4 {
        return;
    }
    let base = bstr_ptr - 4;
    free_if_heap(vm, base);
}

fn free_if_heap(vm: &mut Vm, ptr: u32) {
    if ptr == 0 {
        return;
    }
    if vm.heap_size(ptr).is_some() {
        let _ = vm.heap_free(ptr);
    }
}

fn addref_com_interface(vm: &mut Vm, obj_ptr: u32) {
    if obj_ptr == 0 || !vm.contains_addr(obj_ptr) {
        return;
    }
    let vtable_ptr = vm.read_u32(obj_ptr).unwrap_or(0);
    if vtable_ptr == 0 || !vm.contains_addr(vtable_ptr) {
        return;
    }
    let entry = vtable_ptr.wrapping_add(4);
    let addref_ptr = vm.read_u32(entry).unwrap_or(0);
    if addref_ptr == 0 || !vm.contains_addr(addref_ptr) {
        return;
    }
    if detect_thiscall(vm, addref_ptr) {
        let _ = vm.execute_at_with_stack_with_ecx(addref_ptr, obj_ptr, &[]);
    } else {
        let _ = vm.execute_at_with_stack(addref_ptr, &[Value::U32(obj_ptr)]);
    }
}

fn release_com_interface(vm: &mut Vm, obj_ptr: u32) {
    if obj_ptr == 0 || !vm.contains_addr(obj_ptr) {
        return;
    }
    let vtable_ptr = vm.read_u32(obj_ptr).unwrap_or(0);
    if vtable_ptr == 0 || !vm.contains_addr(vtable_ptr) {
        return;
    }
    let entry = vtable_ptr.wrapping_add(8);
    let release_ptr = vm.read_u32(entry).unwrap_or(0);
    if release_ptr == 0 || !vm.contains_addr(release_ptr) {
        return;
    }
    if detect_thiscall(vm, release_ptr) {
        let _ = vm.execute_at_with_stack_with_ecx(release_ptr, obj_ptr, &[]);
    } else {
        let _ = vm.execute_at_with_stack(release_ptr, &[Value::U32(obj_ptr)]);
    }
}

fn detect_thiscall(vm: &Vm, entry: u32) -> bool {
    let mut bytes = [0u8; 160];
    for (idx, slot) in bytes.iter_mut().enumerate() {
        *slot = vm.read_u8(entry.wrapping_add(idx as u32)).unwrap_or(0);
    }

    for idx in 0..bytes.len().saturating_sub(3) {
        if bytes[idx] == 0x8B
            && bytes[idx + 1] == 0x44
            && bytes[idx + 2] == 0x24
            && bytes[idx + 3] == 0x04
        {
            return false;
        }
        if bytes[idx] == 0xFF
            && bytes[idx + 1] == 0x74
            && bytes[idx + 2] == 0x24
            && bytes[idx + 3] == 0x04
        {
            return false;
        }
    }
    for idx in 0..bytes.len().saturating_sub(2) {
        if bytes[idx] == 0x8B && bytes[idx + 1] == 0x45 && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0x8B && bytes[idx + 1] == 0x75 && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0x8B && bytes[idx + 1] == 0x4D && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0x8B && bytes[idx + 1] == 0x55 && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0x8B && bytes[idx + 1] == 0x5D && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0x8B && bytes[idx + 1] == 0x7D && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0xFF && bytes[idx + 1] == 0x75 && bytes[idx + 2] == 0x08 {
            return false;
        }
        if bytes[idx] == 0x8D && bytes[idx + 1] == 0x45 && bytes[idx + 2] == 0x08 {
            return false;
        }
    }

    for idx in 0..bytes.len().saturating_sub(1) {
        let opcode = bytes[idx];
        if !matches!(opcode, 0x8B | 0x89 | 0x8A | 0x8D) {
            continue;
        }
        let modrm = bytes[idx + 1];
        let mod_bits = modrm & 0xC0;
        let rm = modrm & 0x07;
        if mod_bits != 0xC0 && rm == 0x01 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vm::{Architecture, VmConfig};

    fn create_test_vm() -> Vm {
        let mut vm = Vm::new(VmConfig::new().architecture(Architecture::X86)).expect("vm");
        vm.memory = vec![0u8; 0x10000];
        vm.base = 0x1000;
        vm.stack_top = 0x1000 + 0x10000 - 4;
        vm.regs.esp = vm.stack_top;
        vm.heap_start = 0x2000;
        vm.heap_end = 0x8000;
        vm.heap_cursor = vm.heap_start;
        vm
    }

    #[test]
    fn test_variant_init_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 0).unwrap();
        let result = variant_init(&mut vm, stack);
        assert_eq!(result, E_INVALIDARG);
    }

    #[test]
    fn test_variant_init_success() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let variant_ptr = vm.heap_start as u32;
        // Fill with non-zero to verify it gets cleared
        for i in 0..VARIANT_SIZE {
            vm.write_u8(variant_ptr + i as u32, 0xFF).unwrap();
        }
        vm.write_u32(stack + 4, variant_ptr).unwrap();
        let result = variant_init(&mut vm, stack);
        assert_eq!(result, S_OK);
        // Verify variant is zeroed
        for i in 0..VARIANT_SIZE {
            assert_eq!(vm.read_u8(variant_ptr + i as u32).unwrap(), 0);
        }
    }

    #[test]
    fn test_variant_clear_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 0).unwrap();
        let result = variant_clear(&mut vm, stack);
        assert_eq!(result, E_INVALIDARG);
    }

    #[test]
    fn test_variant_clear_success() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let variant_ptr = vm.heap_start as u32;
        // Fill with non-zero
        for i in 0..VARIANT_SIZE {
            vm.write_u8(variant_ptr + i as u32, 0xAB).unwrap();
        }
        vm.write_u32(stack + 4, variant_ptr).unwrap();
        let result = variant_clear(&mut vm, stack);
        assert_eq!(result, S_OK);
        // Verify variant is zeroed
        for i in 0..VARIANT_SIZE {
            assert_eq!(vm.read_u8(variant_ptr + i as u32).unwrap(), 0);
        }
    }

    #[test]
    fn test_write_variant_u32() {
        let mut vm = create_test_vm();
        let ptr = vm.heap_start as u32;
        write_variant_u32(&mut vm, ptr, VT_I4, 12345).unwrap();
        assert_eq!(vm.read_u16(ptr).unwrap(), VT_I4);
        assert_eq!(vm.read_u32(ptr + 8).unwrap(), 12345);
    }

    #[test]
    fn test_variant_change_type_null_ptrs() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 20;
        vm_set_args!(vm, stack; 0u32, 0u32);
        let result = variant_change_type(&mut vm, stack);
        assert_eq!(result, E_INVALIDARG);
    }

    #[test]
    fn test_variant_change_type_i4_to_i4() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 20;
        let src = vm.heap_start as u32;
        let dest = src + 32;
        // Write source variant (VT_I4 with value 42)
        vm.write_u16(src, VT_I4).unwrap();
        vm.write_u32(src + 8, 42).unwrap();
        // Setup stack
        vm_set_args!(vm, stack; dest, src, 0u32, VT_I4 as u32);
        let result = variant_change_type(&mut vm, stack);
        assert_eq!(result, S_OK);
        assert_eq!(vm.read_u16(dest).unwrap(), VT_I4);
        assert_eq!(vm.read_u32(dest + 8).unwrap(), 42);
    }

    #[test]
    fn test_variant_change_type_i4_to_bool() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 20;
        let src = vm.heap_start as u32;
        let dest = src + 32;
        vm.write_u16(src, VT_I4).unwrap();
        vm.write_u32(src + 8, 1).unwrap();
        vm_set_args!(vm, stack; dest, src, 0u32, VT_BOOL as u32);
        let result = variant_change_type(&mut vm, stack);
        assert_eq!(result, S_OK);
        assert_eq!(vm.read_u16(dest).unwrap(), VT_BOOL);
        assert_eq!(vm.read_u16(dest + 8).unwrap(), 0xFFFF);
    }

    #[test]
    fn test_variant_copy_bstr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let src = vm.heap_start as u32;
        let dest = src + 64;
        let text = "hello";
        let bstr = alloc_bstr(&mut vm, text).expect("alloc");
        vm.write_u16(src, VT_BSTR).unwrap();
        vm.write_u32(src + 8, bstr).unwrap();
        vm_set_args!(vm, stack; dest, src);
        let result = variant_copy(&mut vm, stack);
        assert_eq!(result, S_OK);
        assert_eq!(vm.read_u16(dest).unwrap(), VT_BSTR);
        let copied_ptr = vm.read_u32(dest + 8).unwrap();
        let copied = read_bstr(&vm, copied_ptr).unwrap();
        assert_eq!(copied, text);
    }
}
