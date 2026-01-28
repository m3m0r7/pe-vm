use crate::vm::Vm;

use super::helpers::{compare_strings, read_bytes, read_string_arg};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrlenA",
        crate::vm::stdcall_args(1),
        lstrlen_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrcpyA",
        crate::vm::stdcall_args(2),
        lstrcpy_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrcatA",
        crate::vm::stdcall_args(2),
        lstrcat_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrcmpA",
        crate::vm::stdcall_args(2),
        lstrcmp_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrcmpW",
        crate::vm::stdcall_args(2),
        lstrcmp_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrcmpiA",
        crate::vm::stdcall_args(2),
        lstrcmpi_a,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "lstrcpynA",
        crate::vm::stdcall_args(3),
        lstrcpyn_a,
    );
}

fn lstrlen_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr == 0 {
        return 0;
    }
    let ret_addr = vm.read_u32(stack_ptr).unwrap_or(0);
    let bytes = read_bytes(vm, ptr, -1);
    if std::env::var("PE_VM_TRACE_STRLEN").is_ok() {
        let raw = read_raw_bytes(vm, ptr, 32);
        eprintln!(
            "[pe_vm] lstrlenA ptr=0x{ptr:08X} len={} text={:?} raw={raw} ret=0x{ret_addr:08X}",
            bytes.len(),
            render_bytes(&bytes)
        );
    }
    bytes.len() as u32
}

fn lstrcpy_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest, src) = vm_args!(vm, stack_ptr; u32, u32);
    if dest == 0 || src == 0 {
        return dest;
    }
    let text = read_bytes(vm, src, -1);
    let trace_str = std::env::var("PE_VM_TRACE_STR").is_ok();
    if std::env::var("PE_VM_TRACE").is_ok() || trace_str {
        let raw = read_raw_bytes(vm, src, 32);
        eprintln!(
            "[pe_vm] lstrcpyA dest=0x{dest:08X} src=0x{src:08X} text={:?} raw={raw}",
            render_bytes(&text)
        );
    }
    write_c_bytes(vm, dest, &text);
    dest
}

fn lstrcat_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest, src) = vm_args!(vm, stack_ptr; u32, u32);
    if dest == 0 || src == 0 {
        return dest;
    }
    let mut dest_text = read_bytes(vm, dest, -1);
    let src_text = read_bytes(vm, src, -1);
    let trace_str = std::env::var("PE_VM_TRACE_STR").is_ok();
    if std::env::var("PE_VM_TRACE").is_ok() || trace_str {
        let dest_raw = read_raw_bytes(vm, dest, 32);
        let src_raw = read_raw_bytes(vm, src, 32);
        eprintln!(
            "[pe_vm] lstrcatA dest=0x{dest:08X} src=0x{src:08X} dest_text={:?} src_text={:?} dest_raw={dest_raw} src_raw={src_raw}",
            render_bytes(&dest_text),
            render_bytes(&src_text)
        );
    }
    dest_text.extend_from_slice(&src_text);
    if std::env::var("PE_VM_TRACE").is_ok() || trace_str {
        eprintln!(
            "[pe_vm] lstrcatA dest=0x{dest:08X} result_text={:?}",
            render_bytes(&dest_text)
        );
    }
    write_c_bytes(vm, dest, &dest_text);
    dest
}

fn lstrcmp_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let left_ptr = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    let right_ptr = vm.read_u32(stack_ptr + 8).unwrap_or(0);
    let left = read_string_arg(vm, stack_ptr + 4);
    let right = read_string_arg(vm, stack_ptr + 8);
    let result = compare_strings(&left, &right) as u32;
    if std::env::var("PE_VM_TRACE_STR").is_ok() {
        let ret_addr = vm.read_u32(stack_ptr).unwrap_or(0);
        let left_raw = if left_ptr == 0 {
            String::new()
        } else {
            read_raw_bytes(vm, left_ptr, 32)
        };
        let right_raw = if right_ptr == 0 {
            String::new()
        } else {
            read_raw_bytes(vm, right_ptr, 32)
        };
        eprintln!(
            "[pe_vm] lstrcmpA left_ptr=0x{left_ptr:08X} right_ptr=0x{right_ptr:08X} left={left:?} right={right:?} left_raw={left_raw} right_raw={right_raw} result={result} ret=0x{ret_addr:08X}"
        );
    }
    result
}

fn lstrcmp_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let left = read_wstr_arg!(vm, vm.read_u32(stack_ptr + 4).unwrap_or(0));
    let right = read_wstr_arg!(vm, vm.read_u32(stack_ptr + 8).unwrap_or(0));
    let result = compare_strings(&left, &right) as u32;
    if std::env::var("PE_VM_TRACE_STR").is_ok() {
        eprintln!("[pe_vm] lstrcmpW left={left:?} right={right:?} result={result}");
    }
    result
}

fn lstrcmpi_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let left = read_string_arg(vm, stack_ptr + 4).to_ascii_lowercase();
    let right = read_string_arg(vm, stack_ptr + 8).to_ascii_lowercase();
    let result = compare_strings(&left, &right) as u32;
    if std::env::var("PE_VM_TRACE_STR").is_ok() {
        eprintln!(
            "[pe_vm] lstrcmpiA left={left:?} right={right:?} result={result}"
        );
    }
    result
}

fn lstrcpyn_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest, src, count) = vm_args!(vm, stack_ptr; u32, u32, usize);
    if dest == 0 || src == 0 || count == 0 {
        return dest;
    }
    let mut bytes = read_bytes(vm, src, -1);
    if bytes.len() >= count {
        bytes.truncate(count.saturating_sub(1));
    }
    bytes.push(0);
    let _ = vm.write_bytes(dest, &bytes);
    let trace_str = std::env::var("PE_VM_TRACE_STR").is_ok();
    if std::env::var("PE_VM_TRACE").is_ok() || trace_str {
        let src_raw = read_raw_bytes(vm, src, 32);
        let rendered = render_bytes(&bytes[..bytes.len().saturating_sub(1)]);
        eprintln!(
            "[pe_vm] lstrcpynA dest=0x{dest:08X} src=0x{src:08X} count={count} text={rendered:?} src_raw={src_raw}"
        );
    }
    update_atl_string_len(vm, dest, bytes.len().saturating_sub(1));
    dest
}

fn read_raw_bytes(vm: &Vm, ptr: u32, len: usize) -> String {
    let mut out = String::new();
    for idx in 0..len {
        let byte = vm.read_u8(ptr.wrapping_add(idx as u32)).unwrap_or(0);
        if idx > 0 {
            out.push(' ');
        }
        out.push_str(&format!("{byte:02X}"));
    }
    out
}

fn write_c_bytes(vm: &mut Vm, dest: u32, bytes: &[u8]) {
    let mut out = bytes.to_vec();
    out.push(0);
    let _ = vm.write_bytes(dest, &out);
    update_atl_string_len(vm, dest, bytes.len());
}

fn render_bytes(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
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
        && current_len <= alloc_len;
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

    fn write_string(vm: &mut Vm, addr: u32, s: &str) {
        let mut bytes = s.as_bytes().to_vec();
        bytes.push(0);
        vm.write_bytes(addr, &bytes).unwrap();
    }

    #[test]
    fn test_lstrlen_a_empty() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let str_ptr = vm.heap_start as u32;
        vm.write_u8(str_ptr, 0).unwrap(); // empty string
        vm.write_u32(stack + 4, str_ptr).unwrap();
        let len = lstrlen_a(&mut vm, stack);
        assert_eq!(len, 0);
    }

    #[test]
    fn test_lstrlen_a_hello() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        let str_ptr = vm.heap_start as u32;
        write_string(&mut vm, str_ptr, "Hello");
        vm.write_u32(stack + 4, str_ptr).unwrap();
        let len = lstrlen_a(&mut vm, stack);
        assert_eq!(len, 5);
    }

    #[test]
    fn test_lstrlen_a_null_ptr() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 0).unwrap();
        let len = lstrlen_a(&mut vm, stack);
        assert_eq!(len, 0);
    }

    #[test]
    fn test_lstrcpy_a() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let dest = vm.heap_start as u32;
        let src = dest + 64;
        write_string(&mut vm, src, "Hello");
        vm_set_args!(vm, stack; dest, src);
        let result = lstrcpy_a(&mut vm, stack);
        assert_eq!(result, dest);
        assert_eq!(read_wide_or_utf16le_str!(&vm, dest), "Hello");
    }

    #[test]
    fn test_lstrcpy_a_null_returns_dest() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let dest = vm.heap_start as u32;
        vm_set_args!(vm, stack; dest, 0u32);
        let result = lstrcpy_a(&mut vm, stack);
        assert_eq!(result, dest);
    }

    #[test]
    fn test_lstrcat_a() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let dest = vm.heap_start as u32;
        let src = dest + 64;
        write_string(&mut vm, dest, "Hello");
        write_string(&mut vm, src, "World");
        vm_set_args!(vm, stack; dest, src);
        let result = lstrcat_a(&mut vm, stack);
        assert_eq!(result, dest);
        assert_eq!(read_wide_or_utf16le_str!(&vm, dest), "HelloWorld");
    }

    #[test]
    fn test_lstrcmp_a_equal() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let s1 = vm.heap_start as u32;
        let s2 = s1 + 32;
        write_string(&mut vm, s1, "test");
        write_string(&mut vm, s2, "test");
        vm_set_args!(vm, stack; s1, s2);
        let result = lstrcmp_a(&mut vm, stack) as i32;
        assert_eq!(result, 0);
    }

    #[test]
    fn test_lstrcmp_a_less() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let s1 = vm.heap_start as u32;
        let s2 = s1 + 32;
        write_string(&mut vm, s1, "aaa");
        write_string(&mut vm, s2, "bbb");
        vm_set_args!(vm, stack; s1, s2);
        let result = lstrcmp_a(&mut vm, stack) as i32;
        assert!(result < 0);
    }

    #[test]
    fn test_lstrcmp_a_greater() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let s1 = vm.heap_start as u32;
        let s2 = s1 + 32;
        write_string(&mut vm, s1, "zzz");
        write_string(&mut vm, s2, "aaa");
        vm_set_args!(vm, stack; s1, s2);
        let result = lstrcmp_a(&mut vm, stack) as i32;
        assert!(result > 0);
    }

    #[test]
    fn test_lstrcmpi_a_case_insensitive() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        let s1 = vm.heap_start as u32;
        let s2 = s1 + 32;
        write_string(&mut vm, s1, "TEST");
        write_string(&mut vm, s2, "test");
        vm_set_args!(vm, stack; s1, s2);
        let result = lstrcmpi_a(&mut vm, stack) as i32;
        assert_eq!(result, 0);
    }

    #[test]
    fn test_lstrcpyn_a() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 16;
        let dest = vm.heap_start as u32;
        let src = dest + 64;
        write_string(&mut vm, src, "HelloWorld");
        vm_set_args!(vm, stack; dest, src, 6u32);
        let result = lstrcpyn_a(&mut vm, stack);
        assert_eq!(result, dest);
        assert_eq!(read_wide_or_utf16le_str!(&vm, dest), "Hello");
    }

    #[test]
    fn test_lstrcpyn_a_full_copy() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 16;
        let dest = vm.heap_start as u32;
        let src = dest + 64;
        write_string(&mut vm, src, "Hi");
        vm_set_args!(vm, stack; dest, src, 10u32);
        let result = lstrcpyn_a(&mut vm, stack);
        assert_eq!(result, dest);
        assert_eq!(read_wide_or_utf16le_str!(&vm, dest), "Hi");
    }
}
