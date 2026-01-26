//! SafeArray helpers.

use crate::vm::Vm;

use super::constants::{E_INVALIDARG, S_OK, VT_BSTR, VT_I1, VT_I4, VT_UI1, VT_UI4, VT_VARIANT};

const SAFEARRAY_HEADER_SIZE: usize = 16;
const SAFEARRAY_BOUND_SIZE: usize = 8;

// SafeArrayCreate(vt, cDims, rgsabound)
pub(super) fn safe_array_create(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (vt, dims, bounds_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let vt = vt as u16;
    let dims = dims as usize;
    if dims == 0 || bounds_ptr == 0 {
        return 0;
    }
    let mut bounds = Vec::with_capacity(dims);
    for idx in 0..dims {
        let base = bounds_ptr + (idx as u32) * SAFEARRAY_BOUND_SIZE as u32;
        let c_elements = vm.read_u32(base).unwrap_or(0);
        let lbound = vm.read_u32(base + 4).unwrap_or(0);
        bounds.push((c_elements, lbound));
    }
    let cb_elements = element_size(vt);
    let total_elems = bounds
        .iter()
        .map(|(count, _)| *count as u64)
        .product::<u64>();
    let total_bytes = cb_elements as u64 * total_elems;
    let data_ptr = if total_bytes == 0 {
        0
    } else {
        match vm.alloc_bytes(&vec![0u8; total_bytes as usize], 1) {
            Ok(ptr) => ptr,
            Err(_) => return 0,
        }
    };
    let struct_size = SAFEARRAY_HEADER_SIZE + SAFEARRAY_BOUND_SIZE * dims;
    let array_ptr = match vm.alloc_bytes(&vec![0u8; struct_size], 4) {
        Ok(ptr) => ptr,
        Err(_) => return 0,
    };
    let _ = vm.write_u16(array_ptr, dims as u16);
    let _ = vm.write_u16(array_ptr + 2, 0);
    let _ = vm.write_u32(array_ptr + 4, cb_elements as u32);
    let _ = vm.write_u32(array_ptr + 8, 0);
    let _ = vm.write_u32(array_ptr + 12, data_ptr);
    for (idx, (count, lbound)) in bounds.iter().enumerate() {
        let offset = array_ptr + SAFEARRAY_HEADER_SIZE as u32 + (idx as u32) * 8;
        let _ = vm.write_u32(offset, *count);
        let _ = vm.write_u32(offset + 4, *lbound);
    }
    array_ptr
}

// SafeArrayAccessData(psa, ppvData)
pub(super) fn safe_array_access_data(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (array_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if array_ptr == 0 || out_ptr == 0 {
        return E_INVALIDARG;
    }
    let data_ptr = vm.read_u32(array_ptr + 12).unwrap_or(0);
    let locks = vm.read_u32(array_ptr + 8).unwrap_or(0);
    let _ = vm.write_u32(array_ptr + 8, locks.wrapping_add(1));
    let _ = vm.write_u32(out_ptr, data_ptr);
    S_OK
}

// SafeArrayUnaccessData(psa)
pub(super) fn safe_array_unaccess_data(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (array_ptr,) = vm_args!(vm, stack_ptr; u32);
    if array_ptr == 0 {
        return E_INVALIDARG;
    }
    let locks = vm.read_u32(array_ptr + 8).unwrap_or(0);
    let next = locks.saturating_sub(1);
    let _ = vm.write_u32(array_ptr + 8, next);
    S_OK
}

// SafeArrayDestroy(psa)
pub(super) fn safe_array_destroy(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (array_ptr,) = vm_args!(vm, stack_ptr; u32);
    if array_ptr == 0 {
        return E_INVALIDARG;
    }
    let data_ptr = vm.read_u32(array_ptr + 12).unwrap_or(0);
    if data_ptr != 0 {
        let _ = vm.heap_free(data_ptr);
    }
    let _ = vm.heap_free(array_ptr);
    S_OK
}

fn element_size(vt: u16) -> usize {
    match vt {
        VT_I1 | VT_UI1 => 1,
        VT_I4 | VT_UI4 => 4,
        VT_BSTR => 4,
        VT_VARIANT => 16,
        _ => 4,
    }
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
    fn test_safe_array_create_and_access() {
        let mut vm = create_test_vm();
        let bounds_ptr = vm.heap_start as u32;
        vm.write_u32(bounds_ptr, 4).unwrap(); // cElements
        vm.write_u32(bounds_ptr + 4, 0).unwrap(); // lLbound
        let stack = vm.stack_top - 16;
        vm_set_args!(vm, stack; VT_UI1 as u32, 1u32, bounds_ptr);
        let array_ptr = safe_array_create(&mut vm, stack);
        assert_ne!(array_ptr, 0);

        let out_ptr = bounds_ptr + 8;
        vm_set_args!(vm, stack; array_ptr, out_ptr);
        let result = safe_array_access_data(&mut vm, stack);
        assert_eq!(result, S_OK);
        let data_ptr = vm.read_u32(out_ptr).unwrap();
        assert_ne!(data_ptr, 0);

        vm_set_args!(vm, stack; array_ptr);
        let result = safe_array_unaccess_data(&mut vm, stack);
        assert_eq!(result, S_OK);
    }

    #[test]
    fn test_safe_array_access_invalid() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm_set_args!(vm, stack; 0u32, 0u32);
        let result = safe_array_access_data(&mut vm, stack);
        assert_eq!(result, E_INVALIDARG);
    }
}
