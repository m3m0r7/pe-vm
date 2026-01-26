use crate::vm::*;

impl Vm {
    pub(crate) fn set_last_com_out_params(&mut self, params: Vec<ComOutParam>) {
        self.release_last_com_out_params();
        self.last_com_out_params = params;
    }

    pub fn last_com_out_params(&self) -> &[ComOutParam] {
        &self.last_com_out_params
    }

    pub fn clear_last_com_out_params(&mut self) {
        self.release_last_com_out_params();
    }

    pub fn take_last_com_out_params(&mut self) -> Vec<ComOutParam> {
        std::mem::take(&mut self.last_com_out_params)
    }

    pub fn read_bstr(&self, ptr: u32) -> Result<String, VmError> {
        // Delegate to the OLEAUT32 BSTR reader for convenience in examples.
        windows::oleaut32::read_bstr(self, ptr)
    }

    fn release_last_com_out_params(&mut self) {
        if self.last_com_out_params.is_empty() {
            return;
        }
        let params = std::mem::take(&mut self.last_com_out_params);
        for param in &params {
            free_com_out_param(self, param);
        }
    }
}

const VT_BSTR: u16 = 8;
const VT_DISPATCH: u16 = 9;
const VT_VARIANT: u16 = 12;
const VT_UNKNOWN: u16 = 13;
const VT_ARRAY: u16 = 0x2000;
const VT_BYREF: u16 = 0x4000;

fn free_com_out_param(vm: &mut Vm, param: &ComOutParam) {
    let vt = param.vt;
    let byref = (vt & VT_BYREF) != 0;
    let base_vt = vt & !VT_BYREF;
    if (vt & VT_ARRAY) != 0 {
        let array_ptr = if byref {
            vm.read_u32(param.ptr).unwrap_or(0)
        } else {
            param.ptr
        };
        free_safearray(vm, array_ptr);
        if byref {
            free_if_heap(vm, param.ptr);
        }
        return;
    }
    if base_vt == VT_BSTR {
        let bstr_ptr = if byref {
            vm.read_u32(param.ptr).unwrap_or(0)
        } else {
            param.ptr
        };
        free_bstr(vm, bstr_ptr);
        if byref {
            free_if_heap(vm, param.ptr);
        }
        return;
    }
    if base_vt == VT_VARIANT {
        let var_ptr = param.ptr;
        free_variant_buffer(vm, var_ptr);
        return;
    }
    if base_vt == VT_DISPATCH || base_vt == VT_UNKNOWN {
        let obj_ptr = if byref {
            vm.read_u32(param.ptr).unwrap_or(0)
        } else {
            param.ptr
        };
        release_com_interface(vm, obj_ptr);
        if byref {
            free_if_heap(vm, param.ptr);
        }
        return;
    }
    free_if_heap(vm, param.ptr);
}

fn free_variant_buffer(vm: &mut Vm, ptr: u32) {
    if ptr == 0 || vm.heap_size(ptr).is_none() {
        return;
    }
    let vt = vm.read_u16(ptr).unwrap_or(0);
    if (vt & VT_ARRAY) != 0 {
        if (vt & VT_BYREF) == 0 {
            let array_ptr = vm.read_u32(ptr + 8).unwrap_or(0);
            free_safearray(vm, array_ptr);
        }
    } else if (vt & VT_BYREF) == 0 {
        let base = vt & !VT_BYREF;
        let value = vm.read_u32(ptr + 8).unwrap_or(0);
        if base == VT_BSTR {
            free_bstr(vm, value);
        } else if base == VT_DISPATCH || base == VT_UNKNOWN {
            release_com_interface(vm, value);
        }
    }
    let _ = vm.heap_free(ptr);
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
