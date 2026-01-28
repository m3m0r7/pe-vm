//! String function stubs for MSVCR100.dll.
#![allow(dead_code)]

use crate::vm::Vm;

const DLL: &str = "MSVCR100.dll";
const EINVAL: u32 = 22;
const ERANGE: u32 = 34;
const STRUNCATE: u32 = 80;

const MAX_C_STRING: usize = 0x10000;

// String functions (implement a small useful subset, leave the rest as stubs)
fn strlen_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr,) = vm_args!(vm, sp; u32);
    if ptr == 0 {
        return 0;
    }
    let mut len = 0u32;
    loop {
        let byte = vm.read_u8(ptr.wrapping_add(len)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        len = len.wrapping_add(1);
    }
    len
}

fn strnlen_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, max_len) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || max_len == 0 {
        return 0;
    }
    let mut len = 0u32;
    while len < max_len {
        let byte = vm.read_u8(ptr.wrapping_add(len)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        len = len.wrapping_add(1);
    }
    len
}

fn strcpy_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src) = vm_args!(vm, sp; u32, u32);
    if dest == 0 || src == 0 {
        return dest;
    }
    let mut buf = read_c_string_bytes(vm, src, MAX_C_STRING);
    buf.push(0);
    let _ = vm.write_bytes(dest, &buf);
    update_atl_string_len(vm, dest, buf.len().saturating_sub(1));
    dest
}

fn strncpy_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, sp; u32, u32, u32);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let mut buf = Vec::with_capacity(count as usize);
    let mut idx = 0u32;
    while idx < count {
        let byte = vm.read_u8(src.wrapping_add(idx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        buf.push(byte);
        idx = idx.wrapping_add(1);
    }
    while idx < count {
        buf.push(0);
        idx = idx.wrapping_add(1);
    }
    let _ = vm.write_bytes(dest, &buf);
    let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    update_atl_string_len(vm, dest, len);
    dest
}

fn strcat_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src) = vm_args!(vm, sp; u32, u32);
    if dest == 0 || src == 0 {
        return dest;
    }
    let dest_len = strlen_bytes(vm, dest) as u32;
    let src_bytes = read_c_string_bytes(vm, src, MAX_C_STRING);
    let _ = vm.write_bytes(dest.wrapping_add(dest_len), &src_bytes);
    let _ = vm.write_u8(dest.wrapping_add(dest_len + src_bytes.len() as u32), 0);
    update_atl_string_len(vm, dest, dest_len as usize + src_bytes.len());
    dest
}

fn strncat_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, sp; u32, u32, u32);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let dest_len = strlen_bytes(vm, dest) as u32;
    let mut src_bytes = read_c_string_bytes(vm, src, count as usize);
    if src_bytes.len() > count as usize {
        src_bytes.truncate(count as usize);
    }
    let _ = vm.write_bytes(dest.wrapping_add(dest_len), &src_bytes);
    let _ = vm.write_u8(dest.wrapping_add(dest_len + src_bytes.len() as u32), 0);
    update_atl_string_len(vm, dest, dest_len as usize + src_bytes.len());
    dest
}

fn read_c_string_bytes(vm: &Vm, ptr: u32, max_len: usize) -> Vec<u8> {
    if ptr == 0 || max_len == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for idx in 0..max_len.min(MAX_C_STRING) {
        let byte = vm.read_u8(ptr.wrapping_add(idx as u32)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        out.push(byte);
    }
    out
}

fn strlen_bytes(vm: &Vm, ptr: u32) -> usize {
    if ptr == 0 {
        return 0;
    }
    let mut len = 0usize;
    while len < MAX_C_STRING {
        let byte = vm.read_u8(ptr.wrapping_add(len as u32)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        len += 1;
    }
    len
}

fn trace_cmp(vm: &Vm, left: u32, right: u32, name: &str) {
    if std::env::var("PE_VM_TRACE_CMP").is_ok() {
        let left_bytes = read_c_string_bytes(vm, left, 128);
        let right_bytes = read_c_string_bytes(vm, right, 128);
        let left_text = String::from_utf8_lossy(&left_bytes);
        let right_text = String::from_utf8_lossy(&right_bytes);
        if left_text.starts_with('-')
            || right_text.starts_with('-')
            || left_text.contains("version")
            || right_text.contains("version")
        {
            eprintln!("[pe_vm] {name} left={left_text:?} right={right_text:?}");
        }
    }
}

fn strcmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right) = vm_args!(vm, sp; u32, u32);
    trace_cmp(vm, left, right, "strcmp");
    let mut idx = 0u32;
    loop {
        let a = vm.read_u8(left.wrapping_add(idx)).unwrap_or(0);
        let b = vm.read_u8(right.wrapping_add(idx)).unwrap_or(0);
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
}

fn strncmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right, count) = vm_args!(vm, sp; u32, u32, u32);
    trace_cmp(vm, left, right, "strncmp");
    let mut idx = 0u32;
    while idx < count {
        let a = vm.read_u8(left.wrapping_add(idx)).unwrap_or(0);
        let b = vm.read_u8(right.wrapping_add(idx)).unwrap_or(0);
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn stricmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right) = vm_args!(vm, sp; u32, u32);
    trace_cmp(vm, left, right, "stricmp");
    let mut idx = 0u32;
    loop {
        let a = vm
            .read_u8(left.wrapping_add(idx))
            .unwrap_or(0)
            .to_ascii_lowercase();
        let b = vm
            .read_u8(right.wrapping_add(idx))
            .unwrap_or(0)
            .to_ascii_lowercase();
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
}

fn strnicmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right, count) = vm_args!(vm, sp; u32, u32, u32);
    trace_cmp(vm, left, right, "strnicmp");
    let mut idx = 0u32;
    while idx < count {
        let a = vm
            .read_u8(left.wrapping_add(idx))
            .unwrap_or(0)
            .to_ascii_lowercase();
        let b = vm
            .read_u8(right.wrapping_add(idx))
            .unwrap_or(0)
            .to_ascii_lowercase();
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn ismbblead_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ch,) = vm_args!(vm, sp; u32);
    let byte = (ch & 0xFF) as u8;
    if matches!(byte, 0x81..=0x9F | 0xE0..=0xFC) {
        1
    } else {
        0
    }
}

fn mbscmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right) = vm_args!(vm, sp; u32, u32);
    let mut idx = 0u32;
    loop {
        let a = vm.read_u8(left.wrapping_add(idx)).unwrap_or(0);
        let b = vm.read_u8(right.wrapping_add(idx)).unwrap_or(0);
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
}

fn mbsstr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (hay_ptr, needle_ptr) = vm_args!(vm, sp; u32, u32);
    if hay_ptr == 0 {
        return 0;
    }
    if needle_ptr == 0 {
        return hay_ptr;
    }
    let needle = read_c_string_bytes(vm, needle_ptr, MAX_C_STRING);
    if needle.is_empty() {
        return hay_ptr;
    }
    let mut hidx = 0u32;
    loop {
        let byte = vm.read_u8(hay_ptr.wrapping_add(hidx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        if byte == needle[0] {
            let mut matched = true;
            for (offset, nbyte) in needle.iter().enumerate() {
                let hbyte = vm
                    .read_u8(hay_ptr.wrapping_add(hidx + offset as u32))
                    .unwrap_or(0);
                if hbyte != *nbyte {
                    matched = false;
                    break;
                }
            }
            if matched {
                return hay_ptr.wrapping_add(hidx);
            }
        }
        hidx = hidx.wrapping_add(1);
    }
    0
}

// Leave seldom-used string/locale functions as stubs.
fn strcpy_s_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, dest_size, src) = vm_args!(vm, sp; u32, usize, u32);
    if dest == 0 || dest_size == 0 {
        return EINVAL;
    }
    if src == 0 {
        let _ = vm.write_u8(dest, 0);
        return EINVAL;
    }
    let mut bytes = Vec::new();
    let mut idx = 0usize;
    let mut truncated = true;
    while idx < dest_size {
        let byte = vm.read_u8(src.wrapping_add(idx as u32)).unwrap_or(0);
        if byte == 0 {
            truncated = false;
            break;
        }
        bytes.push(byte);
        idx += 1;
    }
    if truncated {
        let _ = vm.write_u8(dest, 0);
        return ERANGE;
    }
    let _ = vm.write_bytes(dest, &bytes);
    let _ = vm.write_u8(dest.wrapping_add(bytes.len() as u32), 0);
    update_atl_string_len(vm, dest, bytes.len());
    0
}

fn strncpy_s_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, dest_size, src, count) = vm_args!(vm, sp; u32, usize, u32, usize);
    if dest == 0 || dest_size == 0 {
        return EINVAL;
    }
    if src == 0 {
        let _ = vm.write_u8(dest, 0);
        return EINVAL;
    }
    let truncate = count == u32::MAX as usize;
    let max_copy = if truncate {
        dest_size.saturating_sub(1)
    } else {
        count.min(dest_size.saturating_sub(1))
    };
    let bytes = read_c_string_bytes(vm, src, max_copy);
    let _ = vm.write_bytes(dest, &bytes);
    let _ = vm.write_u8(dest.wrapping_add(bytes.len() as u32), 0);
    update_atl_string_len(vm, dest, bytes.len());
    if truncate && bytes.len() == max_copy {
        STRUNCATE
    } else {
        0
    }
}

fn strcat_s_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, dest_size, src) = vm_args!(vm, sp; u32, usize, u32);
    if dest == 0 || dest_size == 0 {
        return EINVAL;
    }
    if src == 0 {
        let _ = vm.write_u8(dest, 0);
        return EINVAL;
    }
    let dest_len = strlen_bytes(vm, dest);
    if dest_len >= dest_size {
        let _ = vm.write_u8(dest, 0);
        return ERANGE;
    }
    let remaining = dest_size.saturating_sub(dest_len + 1);
    let bytes = read_c_string_bytes(vm, src, remaining);
    let _ = vm.write_bytes(dest.wrapping_add(dest_len as u32), &bytes);
    let _ = vm.write_u8(dest.wrapping_add((dest_len + bytes.len()) as u32), 0);
    update_atl_string_len(vm, dest, dest_len + bytes.len());
    if bytes.len() == remaining {
        STRUNCATE
    } else {
        0
    }
}

fn strncat_s_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, dest_size, src, count) = vm_args!(vm, sp; u32, usize, u32, usize);
    if dest == 0 || dest_size == 0 {
        return EINVAL;
    }
    if src == 0 {
        let _ = vm.write_u8(dest, 0);
        return EINVAL;
    }
    let dest_len = strlen_bytes(vm, dest);
    if dest_len >= dest_size {
        let _ = vm.write_u8(dest, 0);
        return ERANGE;
    }
    let truncate = count == u32::MAX as usize;
    let max_append = count.min(dest_size.saturating_sub(dest_len + 1));
    let mut bytes = read_c_string_bytes(vm, src, max_append);
    if bytes.len() > max_append {
        bytes.truncate(max_append);
    }
    let _ = vm.write_bytes(dest.wrapping_add(dest_len as u32), &bytes);
    let _ = vm.write_u8(dest.wrapping_add((dest_len + bytes.len()) as u32), 0);
    update_atl_string_len(vm, dest, dest_len + bytes.len());
    if truncate && bytes.len() == max_append && max_append < count {
        STRUNCATE
    } else {
        0
    }
}
define_stub_fn!(DLL, strcoll_impl, 0);
define_stub_fn!(DLL, strcoll_l_impl, 0);
define_stub_fn!(DLL, stricoll_impl, 0);
define_stub_fn!(DLL, stricoll_l_impl, 0);
define_stub_fn!(DLL, strncoll_impl, 0);
define_stub_fn!(DLL, strncoll_l_impl, 0);
define_stub_fn!(DLL, strnicoll_impl, 0);
define_stub_fn!(DLL, strnicoll_l_impl, 0);
fn strchr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, ch) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 {
        return 0;
    }
    let target = (ch & 0xFF) as u8;
    let mut idx = 0u32;
    loop {
        let byte = vm.read_u8(ptr.wrapping_add(idx)).unwrap_or(0);
        if byte == target {
            return ptr.wrapping_add(idx);
        }
        if byte == 0 {
            break;
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn strrchr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, ch) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 {
        return 0;
    }
    let target = (ch & 0xFF) as u8;
    let mut idx = 0u32;
    let mut last = 0u32;
    loop {
        let byte = vm.read_u8(ptr.wrapping_add(idx)).unwrap_or(0);
        if byte == target {
            last = ptr.wrapping_add(idx);
        }
        if byte == 0 {
            break;
        }
        idx = idx.wrapping_add(1);
    }
    last
}

fn strstr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (hay_ptr, needle_ptr) = vm_args!(vm, sp; u32, u32);
    if hay_ptr == 0 {
        return 0;
    }
    if needle_ptr == 0 {
        return hay_ptr;
    }
    // Read needle into a buffer
    let mut needle = Vec::new();
    let mut nidx = 0u32;
    loop {
        let byte = vm.read_u8(needle_ptr.wrapping_add(nidx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        needle.push(byte);
        nidx = nidx.wrapping_add(1);
    }
    if needle.is_empty() {
        return hay_ptr;
    }
    let mut hidx = 0u32;
    loop {
        let byte = vm.read_u8(hay_ptr.wrapping_add(hidx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        if byte == needle[0] {
            let mut matched = true;
            for (offset, nbyte) in needle.iter().enumerate() {
                let hbyte = vm
                    .read_u8(hay_ptr.wrapping_add(hidx + offset as u32))
                    .unwrap_or(0);
                if hbyte != *nbyte {
                    matched = false;
                    break;
                }
            }
            if matched {
                return hay_ptr.wrapping_add(hidx);
            }
        }
        hidx = hidx.wrapping_add(1);
    }
    0
}

fn strpbrk_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, accept_ptr) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || accept_ptr == 0 {
        return 0;
    }
    let mut table = [false; 256];
    let mut aidx = 0u32;
    loop {
        let byte = vm.read_u8(accept_ptr.wrapping_add(aidx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        table[byte as usize] = true;
        aidx = aidx.wrapping_add(1);
    }
    let mut idx = 0u32;
    loop {
        let byte = vm.read_u8(ptr.wrapping_add(idx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        if table[byte as usize] {
            return ptr.wrapping_add(idx);
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn strspn_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, accept_ptr) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || accept_ptr == 0 {
        return 0;
    }
    let mut table = [false; 256];
    let mut aidx = 0u32;
    loop {
        let byte = vm.read_u8(accept_ptr.wrapping_add(aidx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        table[byte as usize] = true;
        aidx = aidx.wrapping_add(1);
    }
    let mut count = 0u32;
    loop {
        let byte = vm.read_u8(ptr.wrapping_add(count)).unwrap_or(0);
        if byte == 0 || !table[byte as usize] {
            break;
        }
        count = count.wrapping_add(1);
    }
    count
}

fn strcspn_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, reject_ptr) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || reject_ptr == 0 {
        return 0;
    }
    let mut table = [false; 256];
    let mut ridx = 0u32;
    loop {
        let byte = vm.read_u8(reject_ptr.wrapping_add(ridx)).unwrap_or(0);
        if byte == 0 {
            break;
        }
        table[byte as usize] = true;
        ridx = ridx.wrapping_add(1);
    }
    let mut count = 0u32;
    loop {
        let byte = vm.read_u8(ptr.wrapping_add(count)).unwrap_or(0);
        if byte == 0 || table[byte as usize] {
            break;
        }
        count = count.wrapping_add(1);
    }
    count
}

define_stub_fn!(DLL, strtok_impl, 0);
define_stub_fn!(DLL, strtok_s_impl, 0);
define_stub_fn!(DLL, strdup_impl, 0);
define_stub_fn!(DLL, strlwr_impl, 0);
define_stub_fn!(DLL, strlwr_s_impl, 0);
define_stub_fn!(DLL, strlwr_s_l_impl, 0);
define_stub_fn!(DLL, strupr_impl, 0);
define_stub_fn!(DLL, strupr_s_impl, 0);
define_stub_fn!(DLL, strupr_s_l_impl, 0);
define_stub_fn!(DLL, strrev_impl, 0);
define_stub_fn!(DLL, strset_impl, 0);
define_stub_fn!(DLL, strset_s_impl, 0);
define_stub_fn!(DLL, strnset_impl, 0);
define_stub_fn!(DLL, strnset_s_impl, 0);
define_stub_fn!(DLL, strxfrm_impl, 0);
define_stub_fn!(DLL, strxfrm_l_impl, 0);
define_stub_fn!(DLL, strerror_impl, 0);
define_stub_fn!(DLL, strerror_s_impl, 0);
define_stub_fn!(DLL, strerror_l_impl, 0);

// Wide string functions
fn wcslen_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr,) = vm_args!(vm, sp; u32);
    if ptr == 0 {
        return 0;
    }
    let mut len = 0u32;
    loop {
        let unit = vm.read_u16(ptr.wrapping_add(len * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        len = len.wrapping_add(1);
    }
    len
}

fn wcsnlen_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, max_len) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || max_len == 0 {
        return 0;
    }
    let mut len = 0u32;
    while len < max_len {
        let unit = vm.read_u16(ptr.wrapping_add(len * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        len = len.wrapping_add(1);
    }
    len
}

fn wcscpy_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src) = vm_args!(vm, sp; u32, u32);
    if dest == 0 || src == 0 {
        return dest;
    }
    let mut idx = 0u32;
    loop {
        let unit = vm.read_u16(src.wrapping_add(idx * 2)).unwrap_or(0);
        let _ = vm.write_u16(dest.wrapping_add(idx * 2), unit);
        idx = idx.wrapping_add(1);
        if unit == 0 {
            break;
        }
    }
    dest
}

fn wcsncpy_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, sp; u32, u32, u32);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let mut idx = 0u32;
    while idx < count {
        let unit = vm.read_u16(src.wrapping_add(idx * 2)).unwrap_or(0);
        let _ = vm.write_u16(dest.wrapping_add(idx * 2), unit);
        idx = idx.wrapping_add(1);
        if unit == 0 {
            // pad remaining with zeros
            while idx < count {
                let _ = vm.write_u16(dest.wrapping_add(idx * 2), 0);
                idx = idx.wrapping_add(1);
            }
            break;
        }
    }
    dest
}

fn wcscat_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src) = vm_args!(vm, sp; u32, u32);
    if dest == 0 || src == 0 {
        return dest;
    }
    let dest_len = wcslen_impl(vm, sp);
    let mut idx = 0u32;
    loop {
        let unit = vm.read_u16(src.wrapping_add(idx * 2)).unwrap_or(0);
        let _ = vm.write_u16(dest.wrapping_add((dest_len + idx) * 2), unit);
        idx = idx.wrapping_add(1);
        if unit == 0 {
            break;
        }
    }
    dest
}

fn wcsncmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right, count) = vm_args!(vm, sp; u32, u32, u32);
    let mut idx = 0u32;
    while idx < count {
        let a = vm.read_u16(left.wrapping_add(idx * 2)).unwrap_or(0);
        let b = vm.read_u16(right.wrapping_add(idx * 2)).unwrap_or(0);
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn wcscmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right) = vm_args!(vm, sp; u32, u32);
    let mut idx = 0u32;
    loop {
        let a = vm.read_u16(left.wrapping_add(idx * 2)).unwrap_or(0);
        let b = vm.read_u16(right.wrapping_add(idx * 2)).unwrap_or(0);
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
}

fn wcsicmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right) = vm_args!(vm, sp; u32, u32);
    let mut idx = 0u32;
    loop {
        let a = to_lower_u16(vm.read_u16(left.wrapping_add(idx * 2)).unwrap_or(0));
        let b = to_lower_u16(vm.read_u16(right.wrapping_add(idx * 2)).unwrap_or(0));
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
}

fn wcsnicmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right, count) = vm_args!(vm, sp; u32, u32, u32);
    let mut idx = 0u32;
    while idx < count {
        let a = to_lower_u16(vm.read_u16(left.wrapping_add(idx * 2)).unwrap_or(0));
        let b = to_lower_u16(vm.read_u16(right.wrapping_add(idx * 2)).unwrap_or(0));
        if a != b || a == 0 || b == 0 {
            return (a as i32 - b as i32) as u32;
        }
        idx = idx.wrapping_add(1);
    }
    0
}

// Leave seldom-used wide variants as stubs.
define_stub_fn!(DLL, wcscpy_s_impl, 0);
define_stub_fn!(DLL, wcsncpy_s_impl, 0);
define_stub_fn!(DLL, wcscat_s_impl, 0);
fn wcsncat_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, sp; u32, u32, u32);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let dest_len = wcslen_impl(vm, sp);
    let mut idx = 0u32;
    while idx < count {
        let unit = vm.read_u16(src.wrapping_add(idx * 2)).unwrap_or(0);
        let _ = vm.write_u16(dest.wrapping_add((dest_len + idx) * 2), unit);
        idx = idx.wrapping_add(1);
        if unit == 0 {
            return dest;
        }
    }
    let _ = vm.write_u16(dest.wrapping_add((dest_len + count) * 2), 0);
    dest
}

define_stub_fn!(DLL, wcsncat_s_impl, 0);
define_stub_fn!(DLL, wcsicmp_l_impl, 0);
define_stub_fn!(DLL, wcsnicmp_l_impl, 0);
define_stub_fn!(DLL, wcscoll_impl, 0);
define_stub_fn!(DLL, wcscoll_l_impl, 0);
define_stub_fn!(DLL, wcsicoll_impl, 0);
define_stub_fn!(DLL, wcsicoll_l_impl, 0);
define_stub_fn!(DLL, wcsncoll_impl, 0);
define_stub_fn!(DLL, wcsncoll_l_impl, 0);
define_stub_fn!(DLL, wcsnicoll_impl, 0);
define_stub_fn!(DLL, wcsnicoll_l_impl, 0);

fn wcschr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, ch) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 {
        return 0;
    }
    let target = (ch & 0xFFFF) as u16;
    let mut idx = 0u32;
    loop {
        let unit = vm.read_u16(ptr.wrapping_add(idx * 2)).unwrap_or(0);
        if unit == target {
            return ptr.wrapping_add(idx * 2);
        }
        if unit == 0 {
            break;
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn wcsrchr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, ch) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 {
        return 0;
    }
    let target = (ch & 0xFFFF) as u16;
    let mut idx = 0u32;
    let mut last = 0u32;
    loop {
        let unit = vm.read_u16(ptr.wrapping_add(idx * 2)).unwrap_or(0);
        if unit == target {
            last = ptr.wrapping_add(idx * 2);
        }
        if unit == 0 {
            break;
        }
        idx = idx.wrapping_add(1);
    }
    last
}

fn wcsstr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (hay_ptr, needle_ptr) = vm_args!(vm, sp; u32, u32);
    if hay_ptr == 0 {
        return 0;
    }
    if needle_ptr == 0 {
        return hay_ptr;
    }
    let mut needle = Vec::new();
    let mut nidx = 0u32;
    loop {
        let unit = vm.read_u16(needle_ptr.wrapping_add(nidx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        needle.push(unit);
        nidx = nidx.wrapping_add(1);
    }
    if needle.is_empty() {
        return hay_ptr;
    }
    let mut hidx = 0u32;
    loop {
        let unit = vm.read_u16(hay_ptr.wrapping_add(hidx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        if unit == needle[0] {
            let mut matched = true;
            for (offset, nunit) in needle.iter().enumerate() {
                let hunit = vm
                    .read_u16(hay_ptr.wrapping_add((hidx + offset as u32) * 2))
                    .unwrap_or(0);
                if hunit != *nunit {
                    matched = false;
                    break;
                }
            }
            if matched {
                return hay_ptr.wrapping_add(hidx * 2);
            }
        }
        hidx = hidx.wrapping_add(1);
    }
    0
}

fn wcspbrk_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, accept_ptr) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || accept_ptr == 0 {
        return 0;
    }
    let mut accept = Vec::new();
    let mut aidx = 0u32;
    loop {
        let unit = vm.read_u16(accept_ptr.wrapping_add(aidx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        accept.push(unit);
        aidx = aidx.wrapping_add(1);
    }
    let mut idx = 0u32;
    loop {
        let unit = vm.read_u16(ptr.wrapping_add(idx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        if accept.contains(&unit) {
            return ptr.wrapping_add(idx * 2);
        }
        idx = idx.wrapping_add(1);
    }
    0
}

fn wcsspn_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, accept_ptr) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || accept_ptr == 0 {
        return 0;
    }
    let mut accept = Vec::new();
    let mut aidx = 0u32;
    loop {
        let unit = vm.read_u16(accept_ptr.wrapping_add(aidx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        accept.push(unit);
        aidx = aidx.wrapping_add(1);
    }
    let mut count = 0u32;
    loop {
        let unit = vm.read_u16(ptr.wrapping_add(count * 2)).unwrap_or(0);
        if unit == 0 || !accept.contains(&unit) {
            break;
        }
        count = count.wrapping_add(1);
    }
    count
}

fn wcscspn_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, reject_ptr) = vm_args!(vm, sp; u32, u32);
    if ptr == 0 || reject_ptr == 0 {
        return 0;
    }
    let mut reject = Vec::new();
    let mut ridx = 0u32;
    loop {
        let unit = vm.read_u16(reject_ptr.wrapping_add(ridx * 2)).unwrap_or(0);
        if unit == 0 {
            break;
        }
        reject.push(unit);
        ridx = ridx.wrapping_add(1);
    }
    let mut count = 0u32;
    loop {
        let unit = vm.read_u16(ptr.wrapping_add(count * 2)).unwrap_or(0);
        if unit == 0 || reject.contains(&unit) {
            break;
        }
        count = count.wrapping_add(1);
    }
    count
}

define_stub_fn!(DLL, wcstok_impl, 0);
define_stub_fn!(DLL, wcstok_s_impl, 0);
define_stub_fn!(DLL, wcsdup_impl, 0);
define_stub_fn!(DLL, wcslwr_impl, 0);
define_stub_fn!(DLL, wcslwr_s_impl, 0);
define_stub_fn!(DLL, wcslwr_s_l_impl, 0);
define_stub_fn!(DLL, wcsupr_impl, 0);
define_stub_fn!(DLL, wcsupr_s_impl, 0);
define_stub_fn!(DLL, wcsupr_s_l_impl, 0);
define_stub_fn!(DLL, wcsrev_impl, 0);
define_stub_fn!(DLL, wcsset_impl, 0);
define_stub_fn!(DLL, wcsset_s_impl, 0);
define_stub_fn!(DLL, wcsnset_impl, 0);
define_stub_fn!(DLL, wcsnset_s_impl, 0);
define_stub_fn!(DLL, wcsxfrm_impl, 0);
define_stub_fn!(DLL, wcsxfrm_l_impl, 0);
define_stub_fn!(DLL, wcserror_impl, 0);
define_stub_fn!(DLL, wcserror_s_impl, 0);

fn to_lower_u16(value: u16) -> u16 {
    if (value as u8).is_ascii_uppercase() {
        (value as u8 + 32) as u16
    } else {
        value
    }
}

fn is_heap_addr(vm: &Vm, addr: u32) -> bool {
    if addr < vm.base {
        return false;
    }
    let offset = addr - vm.base;
    let heap_start = vm.heap_start as u32;
    let heap_end = vm.heap_end as u32;
    offset >= heap_start && offset < heap_end
}

fn update_atl_string_len(vm: &mut Vm, data_ptr: u32, len: usize) {
    if data_ptr < 12 || !is_heap_addr(vm, data_ptr) {
        return;
    }
    if update_atl_string_len_atl(vm, data_ptr, len) {
        return;
    }
    update_atl_string_len_mfc(vm, data_ptr, len);
}

fn update_atl_string_len_atl(vm: &mut Vm, data_ptr: u32, len: usize) -> bool {
    if data_ptr < 16 {
        return false;
    }
    let header_ptr = data_ptr.wrapping_sub(16);
    if !is_heap_addr(vm, header_ptr) {
        return false;
    }
    let mgr_ptr = vm.read_u32(header_ptr).unwrap_or(0);
    let alloc_len = vm.read_u32(header_ptr.wrapping_add(8)).unwrap_or(0);
    let refs = vm.read_u32(header_ptr.wrapping_add(12)).unwrap_or(0) as i32;

    let mgr_matches = vm
        .atl_string_mgr
        .map(|mgr| mgr.object == mgr_ptr)
        .unwrap_or(false);
    let mgr_in_vm = mgr_ptr != 0 && vm.contains_addr(mgr_ptr);
    let alloc_ok = alloc_len > 0 && alloc_len <= 0x0010_0000 && (len as u32) <= alloc_len;
    let refs_ok = refs == -1 || (0..=0x7FFF).contains(&refs);
    let end_ok = vm.contains_addr(data_ptr.wrapping_add(alloc_len).wrapping_add(1));

    if !(mgr_matches || (mgr_in_vm && alloc_ok && refs_ok && end_ok)) {
        return false;
    }

    let new_len = (len as u32).min(alloc_len);
    let _ = vm.write_u32(header_ptr.wrapping_add(4), new_len);
    if std::env::var("PE_VM_TRACE_ATL").is_ok() {
        eprintln!(
            "[pe_vm] ATL CString len update data=0x{data_ptr:08X} header=0x{header_ptr:08X} len={len} alloc={alloc_len} mgr=0x{mgr_ptr:08X} refs={refs}"
        );
    }
    true
}

fn update_atl_string_len_mfc(vm: &mut Vm, data_ptr: u32, len: usize) {
    if data_ptr < 12 || !is_heap_addr(vm, data_ptr) {
        return;
    }
    let header_ptr = data_ptr.wrapping_sub(12);
    if !is_heap_addr(vm, header_ptr) {
        return;
    }
    let refs = vm.read_u32(header_ptr).unwrap_or(0) as i32;
    let current_len = vm.read_u32(header_ptr.wrapping_add(4)).unwrap_or(0);
    let alloc_len = vm.read_u32(header_ptr.wrapping_add(8)).unwrap_or(0);

    let alloc_ok = alloc_len > 0
        && alloc_len <= 0x0010_0000
        && (len as u32) <= alloc_len
        && alloc_len >= current_len;
    let refs_ok = refs == -1 || (0..=0x7FFF).contains(&refs);
    let end_ok = vm.contains_addr(data_ptr.wrapping_add(alloc_len).wrapping_add(1));

    if !(alloc_ok && refs_ok && end_ok) {
        return;
    }

    let new_len = (len as u32).min(alloc_len);
    let _ = vm.write_u32(header_ptr.wrapping_add(4), new_len);
    if std::env::var("PE_VM_TRACE_ATL").is_ok() {
        eprintln!(
            "[pe_vm] MFC CString len update data=0x{data_ptr:08X} header=0x{header_ptr:08X} len={len} alloc={alloc_len} refs={refs}"
        );
    }
}

// Memory functions
fn memcpy_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, sp; u32, u32, usize);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let trace_mem = std::env::var("PE_VM_TRACE_MEM").is_ok();
    let buf = read_bytes_fast(vm, src, count).unwrap_or_else(|| {
        let mut buf = Vec::with_capacity(count);
        for i in 0..count {
            buf.push(vm.read_u8(src.wrapping_add(i as u32)).unwrap_or(0));
        }
        buf
    });
    if trace_mem {
        let preview = buf
            .iter()
            .take(32)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "[pe_vm] memcpy dest=0x{dest:08X} src=0x{src:08X} count={count} preview={preview}"
        );
    }
    let _ = vm.write_bytes(dest, &buf);
    dest
}

fn memcpy_s_impl(vm: &mut Vm, sp: u32) -> u32 {
    // dest, dest_size, src, count
    let (dest, dest_size, src, count) = vm_args!(vm, sp; u32, usize, u32, usize);
    if dest == 0 || src == 0 || count == 0 || dest_size == 0 {
        return dest;
    }
    let to_copy = count.min(dest_size);
    let trace_mem = std::env::var("PE_VM_TRACE_MEM").is_ok();
    let buf = read_bytes_fast(vm, src, to_copy).unwrap_or_else(|| {
        let mut buf = Vec::with_capacity(to_copy);
        for i in 0..to_copy {
            buf.push(vm.read_u8(src.wrapping_add(i as u32)).unwrap_or(0));
        }
        buf
    });
    if trace_mem {
        let preview = buf
            .iter()
            .take(32)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "[pe_vm] memcpy_s dest=0x{dest:08X} src=0x{src:08X} count={to_copy} preview={preview}"
        );
    }
    let _ = vm.write_bytes(dest, &buf);
    dest
}

fn memmove_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, sp; u32, u32, usize);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let trace_mem = std::env::var("PE_VM_TRACE_MEM").is_ok();
    // Use a temporary buffer to handle overlap correctly.
    let buf = read_bytes_fast(vm, src, count).unwrap_or_else(|| {
        let mut buf = Vec::with_capacity(count);
        for i in 0..count {
            buf.push(vm.read_u8(src.wrapping_add(i as u32)).unwrap_or(0));
        }
        buf
    });
    if trace_mem {
        let preview = buf
            .iter()
            .take(32)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "[pe_vm] memmove dest=0x{dest:08X} src=0x{src:08X} count={count} preview={preview}"
        );
    }
    let _ = vm.write_bytes(dest, &buf);
    dest
}

fn memmove_s_impl(vm: &mut Vm, sp: u32) -> u32 {
    // dest, dest_size, src, count
    let (dest, dest_size, src, count) = vm_args!(vm, sp; u32, usize, u32, usize);
    if dest == 0 || src == 0 || count == 0 || dest_size == 0 {
        return dest;
    }
    let to_copy = count.min(dest_size);
    let trace_mem = std::env::var("PE_VM_TRACE_MEM").is_ok();
    let buf = read_bytes_fast(vm, src, to_copy).unwrap_or_else(|| {
        let mut buf = Vec::with_capacity(to_copy);
        for i in 0..to_copy {
            buf.push(vm.read_u8(src.wrapping_add(i as u32)).unwrap_or(0));
        }
        buf
    });
    if trace_mem {
        let preview = buf
            .iter()
            .take(32)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "[pe_vm] memmove_s dest=0x{dest:08X} src=0x{src:08X} count={to_copy} preview={preview}"
        );
    }
    let _ = vm.write_bytes(dest, &buf);
    dest
}

fn memset_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, value, count) = vm_args!(vm, sp; u32, u32, usize);
    if dest == 0 || count == 0 {
        return dest;
    }
    let byte = (value & 0xFF) as u8;
    if std::env::var("PE_VM_TRACE_MEM").is_ok() {
        eprintln!("[pe_vm] memset dest=0x{dest:08X} value=0x{byte:02X} count={count}");
    }
    let _ = vm.memset(dest, byte, count);
    dest
}

fn memcmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right, count) = vm_args!(vm, sp; u32, u32, usize);
    if count == 0 {
        return 0;
    }
    for i in 0..count {
        let a = vm.read_u8(left.wrapping_add(i as u32)).unwrap_or(0);
        let b = vm.read_u8(right.wrapping_add(i as u32)).unwrap_or(0);
        if a != b {
            return (a as i32 - b as i32) as u32;
        }
    }
    0
}

fn memchr_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (ptr, value, count) = vm_args!(vm, sp; u32, u32, usize);
    let target = (value & 0xFF) as u8;
    if ptr == 0 {
        return 0;
    }
    for i in 0..count {
        if vm.read_u8(ptr.wrapping_add(i as u32)).unwrap_or(0) == target {
            return ptr.wrapping_add(i as u32);
        }
    }
    0
}

fn read_bytes_fast(vm: &Vm, addr: u32, len: usize) -> Option<Vec<u8>> {
    if len == 0 {
        return Some(Vec::new());
    }
    if addr < vm.base {
        return None;
    }
    let offset = addr.wrapping_sub(vm.base) as usize;
    let end = offset.checked_add(len)?;
    if end > vm.memory.len() {
        return None;
    }
    Some(vm.memory[offset..end].to_vec())
}

fn memccpy_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (dest, src, value, count) = vm_args!(vm, sp; u32, u32, u32, usize);
    if dest == 0 || src == 0 || count == 0 {
        return 0;
    }
    let target = (value & 0xFF) as u8;
    let mut out_next = 0;
    for i in 0..count {
        let byte = vm.read_u8(src.wrapping_add(i as u32)).unwrap_or(0);
        let _ = vm.write_u8(dest.wrapping_add(i as u32), byte);
        if byte == target {
            out_next = dest.wrapping_add(i as u32 + 1);
            break;
        }
    }
    out_next
}

fn memicmp_impl(vm: &mut Vm, sp: u32) -> u32 {
    let (left, right, count) = vm_args!(vm, sp; u32, u32, usize);
    if count == 0 {
        return 0;
    }
    for i in 0..count {
        let a = vm
            .read_u8(left.wrapping_add(i as u32))
            .unwrap_or(0)
            .to_ascii_lowercase();
        let b = vm
            .read_u8(right.wrapping_add(i as u32))
            .unwrap_or(0)
            .to_ascii_lowercase();
        if a != b {
            return (a as i32 - b as i32) as u32;
        }
    }
    0
}

fn memicmp_l_impl(vm: &mut Vm, sp: u32) -> u32 {
    // Locale is ignored; behave like memicmp.
    memicmp_impl(vm, sp)
}

// Wide memory functions
define_stub_fn!(DLL, wmemcpy_s_impl, 0);
define_stub_fn!(DLL, wmemmove_s_impl, 0);

pub fn register(vm: &mut Vm) {
    // Standard C string functions
    vm.register_import(DLL, "strcpy", strcpy_impl);
    vm.register_import(DLL, "strcpy_s", strcpy_s_impl);
    vm.register_import(DLL, "strncpy", strncpy_impl);
    vm.register_import(DLL, "strncpy_s", strncpy_s_impl);
    vm.register_import(DLL, "strcat", strcat_impl);
    vm.register_import(DLL, "strcat_s", strcat_s_impl);
    vm.register_import(DLL, "strncat", strncat_impl);
    vm.register_import(DLL, "strncat_s", strncat_s_impl);
    vm.register_import(DLL, "strcmp", strcmp_impl);
    vm.register_import(DLL, "strncmp", strncmp_impl);
    vm.register_import(DLL, "_stricmp", stricmp_impl);
    vm.register_import(DLL, "_stricmp_l", stricmp_impl);
    vm.register_import(DLL, "_strnicmp", strnicmp_impl);
    vm.register_import(DLL, "_strnicmp_l", strnicmp_impl);
    vm.register_import(DLL, "strcoll", strcoll_impl);
    vm.register_import(DLL, "_strcoll_l", strcoll_l_impl);
    vm.register_import(DLL, "_stricoll", stricoll_impl);
    vm.register_import(DLL, "_stricoll_l", stricoll_l_impl);
    vm.register_import(DLL, "_strncoll", strncoll_impl);
    vm.register_import(DLL, "_strncoll_l", strncoll_l_impl);
    vm.register_import(DLL, "_strnicoll", strnicoll_impl);
    vm.register_import(DLL, "_strnicoll_l", strnicoll_l_impl);
    vm.register_import(DLL, "strlen", strlen_impl);
    vm.register_import(DLL, "strnlen", strnlen_impl);
    vm.register_import(DLL, "strchr", strchr_impl);
    vm.register_import(DLL, "strrchr", strrchr_impl);
    vm.register_import(DLL, "strstr", strstr_impl);
    vm.register_import(DLL, "strpbrk", strpbrk_impl);
    vm.register_import(DLL, "strspn", strspn_impl);
    vm.register_import(DLL, "strcspn", strcspn_impl);
    vm.register_import(DLL, "strtok", strtok_impl);
    vm.register_import(DLL, "strtok_s", strtok_s_impl);
    vm.register_import(DLL, "_strdup", strdup_impl);
    vm.register_import(DLL, "_strlwr", strlwr_impl);
    vm.register_import(DLL, "_strlwr_s", strlwr_s_impl);
    vm.register_import(DLL, "_strlwr_s_l", strlwr_s_l_impl);
    vm.register_import(DLL, "_strupr", strupr_impl);
    vm.register_import(DLL, "_strupr_s", strupr_s_impl);
    vm.register_import(DLL, "_strupr_s_l", strupr_s_l_impl);
    vm.register_import(DLL, "_strrev", strrev_impl);
    vm.register_import(DLL, "_strset", strset_impl);
    vm.register_import(DLL, "_strset_s", strset_s_impl);
    vm.register_import(DLL, "_strnset", strnset_impl);
    vm.register_import(DLL, "_strnset_s", strnset_s_impl);
    vm.register_import(DLL, "strxfrm", strxfrm_impl);
    vm.register_import(DLL, "_strxfrm_l", strxfrm_l_impl);
    vm.register_import(DLL, "strerror", strerror_impl);
    vm.register_import(DLL, "strerror_s", strerror_s_impl);
    vm.register_import(DLL, "__strncnt", strlen_impl);
    vm.register_import(DLL, "_ismbblead", ismbblead_impl);
    vm.register_import(DLL, "_mbscmp", mbscmp_impl);
    vm.register_import(DLL, "_mbsstr", mbsstr_impl);

    // Wide string functions
    vm.register_import(DLL, "wcscpy", wcscpy_impl);
    vm.register_import(DLL, "wcscpy_s", wcscpy_s_impl);
    vm.register_import(DLL, "wcsncpy", wcsncpy_impl);
    vm.register_import(DLL, "wcsncpy_s", wcsncpy_s_impl);
    vm.register_import(DLL, "wcscat", wcscat_impl);
    vm.register_import(DLL, "wcscat_s", wcscat_s_impl);
    vm.register_import(DLL, "wcsncat", wcsncat_impl);
    vm.register_import(DLL, "wcsncat_s", wcsncat_s_impl);
    vm.register_import(DLL, "wcscmp", wcscmp_impl);
    vm.register_import(DLL, "wcsncmp", wcsncmp_impl);
    vm.register_import(DLL, "_wcsicmp", wcsicmp_impl);
    vm.register_import(DLL, "_wcsicmp_l", wcsicmp_l_impl);
    vm.register_import(DLL, "_wcsnicmp", wcsnicmp_impl);
    vm.register_import(DLL, "_wcsnicmp_l", wcsnicmp_l_impl);
    vm.register_import(DLL, "wcscoll", wcscoll_impl);
    vm.register_import(DLL, "_wcscoll_l", wcscoll_l_impl);
    vm.register_import(DLL, "_wcsicoll", wcsicoll_impl);
    vm.register_import(DLL, "_wcsicoll_l", wcsicoll_l_impl);
    vm.register_import(DLL, "_wcsncoll", wcsncoll_impl);
    vm.register_import(DLL, "_wcsncoll_l", wcsncoll_l_impl);
    vm.register_import(DLL, "_wcsnicoll", wcsnicoll_impl);
    vm.register_import(DLL, "_wcsnicoll_l", wcsnicoll_l_impl);
    vm.register_import(DLL, "wcslen", wcslen_impl);
    vm.register_import(DLL, "wcsnlen", wcsnlen_impl);
    vm.register_import(DLL, "wcschr", wcschr_impl);
    vm.register_import(DLL, "wcsrchr", wcsrchr_impl);
    vm.register_import(DLL, "wcsstr", wcsstr_impl);
    vm.register_import(DLL, "wcspbrk", wcspbrk_impl);
    vm.register_import(DLL, "wcsspn", wcsspn_impl);
    vm.register_import(DLL, "wcscspn", wcscspn_impl);
    vm.register_import(DLL, "wcstok", wcstok_impl);
    vm.register_import(DLL, "wcstok_s", wcstok_s_impl);
    vm.register_import(DLL, "_wcsdup", wcsdup_impl);
    vm.register_import(DLL, "_wcslwr", wcslwr_impl);
    vm.register_import(DLL, "_wcslwr_s", wcslwr_s_impl);
    vm.register_import(DLL, "_wcslwr_s_l", wcslwr_s_l_impl);
    vm.register_import(DLL, "_wcslwr_l", wcslwr_impl);
    vm.register_import(DLL, "_wcsupr", wcsupr_impl);
    vm.register_import(DLL, "_wcsupr_s", wcsupr_s_impl);
    vm.register_import(DLL, "_wcsupr_s_l", wcsupr_s_l_impl);
    vm.register_import(DLL, "_wcsupr_l", wcsupr_impl);
    vm.register_import(DLL, "_wcsrev", wcsrev_impl);
    vm.register_import(DLL, "_wcsset", wcsset_impl);
    vm.register_import(DLL, "_wcsset_s", wcsset_s_impl);
    vm.register_import(DLL, "_wcsnset", wcsnset_impl);
    vm.register_import(DLL, "_wcsnset_s", wcsnset_s_impl);
    vm.register_import(DLL, "wcsxfrm", wcsxfrm_impl);
    vm.register_import(DLL, "_wcsxfrm_l", wcsxfrm_l_impl);
    vm.register_import(DLL, "__wcserror", wcserror_impl);
    vm.register_import(DLL, "__wcserror_s", wcserror_s_impl);
    vm.register_import(DLL, "_wcserror", wcserror_impl);
    vm.register_import(DLL, "_wcserror_s", wcserror_s_impl);
    vm.register_import(DLL, "__wcsncnt", wcslen_impl);

    // Memory functions
    vm.register_import(DLL, "memcpy", memcpy_impl);
    vm.register_import(DLL, "memcpy_s", memcpy_s_impl);
    vm.register_import(DLL, "memmove", memmove_impl);
    vm.register_import(DLL, "memmove_s", memmove_s_impl);
    vm.register_import(DLL, "memset", memset_impl);
    vm.register_import(DLL, "memcmp", memcmp_impl);
    vm.register_import(DLL, "memchr", memchr_impl);
    vm.register_import(DLL, "_memccpy", memccpy_impl);
    vm.register_import(DLL, "_memicmp", memicmp_impl);
    vm.register_import(DLL, "_memicmp_l", memicmp_l_impl);
    vm.register_import(DLL, "wmemcpy_s", wmemcpy_s_impl);
    vm.register_import(DLL, "wmemmove_s", wmemmove_s_impl);
}
