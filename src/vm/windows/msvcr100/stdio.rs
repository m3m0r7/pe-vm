//! Standard I/O support for MSVCR100.dll (minimal subset used by the VM).

use crate::vm::Vm;
use crate::{read_str_arg, read_wide_or_utf16le_str, vm_args};

const DLL: &str = "MSVCR100.dll";
const FILE_STRUCT_SIZE: usize = 12;
const FLAG_EOF: u32 = 0x1;
const FLAG_ERROR: u32 = 0x2;
const FLAG_UNGET: u32 = 0x4;

fn parse_mode(mode: &str) -> (bool, bool, bool, bool, bool) {
    let mut readable = false;
    let mut writable = false;
    let mut create = false;
    let mut truncate = false;
    let mut append = false;
    match mode.chars().next().unwrap_or('r') {
        'r' => readable = true,
        'w' => {
            writable = true;
            create = true;
            truncate = true;
        }
        'a' => {
            writable = true;
            create = true;
            append = true;
        }
        _ => {}
    }
    if mode.contains('+') {
        readable = true;
        writable = true;
    }
    (readable, writable, create, truncate, append)
}

fn read_file_handle(vm: &Vm, file_ptr: u32) -> Option<u32> {
    if file_ptr == 0 {
        None
    } else {
        vm.read_u32(file_ptr).ok()
    }
}

fn get_flags(vm: &Vm, file_ptr: u32) -> u32 {
    vm.read_u32(file_ptr.wrapping_add(4)).unwrap_or(0)
}

fn set_flags(vm: &mut Vm, file_ptr: u32, mask: u32, value: bool) {
    if file_ptr == 0 {
        return;
    }
    let mut flags = get_flags(vm, file_ptr);
    if value {
        flags |= mask;
    } else {
        flags &= !mask;
    }
    let _ = vm.write_u32(file_ptr.wrapping_add(4), flags);
}

fn clear_error_flags(vm: &mut Vm, file_ptr: u32) {
    set_flags(vm, file_ptr, FLAG_EOF | FLAG_ERROR, false);
}

fn take_unget(vm: &mut Vm, file_ptr: u32) -> Option<u8> {
    if get_flags(vm, file_ptr) & FLAG_UNGET == 0 {
        return None;
    }
    let ch = vm.read_u32(file_ptr.wrapping_add(8)).ok().unwrap_or(0) as u8;
    set_flags(vm, file_ptr, FLAG_UNGET, false);
    let _ = vm.write_u32(file_ptr.wrapping_add(8), 0xFFFF_FFFF);
    Some(ch)
}

fn set_unget(vm: &mut Vm, file_ptr: u32, ch: u8) {
    let _ = vm.write_u32(file_ptr.wrapping_add(8), ch as u32);
    set_flags(vm, file_ptr, FLAG_UNGET, true);
    set_flags(vm, file_ptr, FLAG_EOF, false);
}

fn alloc_file(vm: &mut Vm, handle: u32) -> u32 {
    let file_ptr = vm.heap_alloc(FILE_STRUCT_SIZE);
    if file_ptr != 0 {
        let _ = vm.write_u32(file_ptr, handle);
        let _ = vm.write_u32(file_ptr.wrapping_add(4), 0);
        let _ = vm.write_u32(file_ptr.wrapping_add(8), 0xFFFF_FFFF);
    }
    file_ptr
}

fn read_bytes(vm: &Vm, ptr: u32, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len);
    for i in 0..len {
        out.push(vm.read_u8(ptr.wrapping_add(i as u32)).unwrap_or(0));
    }
    out
}

fn read_stream_into(vm: &mut Vm, file_ptr: u32, buf_ptr: u32, len: usize) -> usize {
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return 0;
    };
    if len == 0 {
        return 0;
    }

    let mut written = 0usize;
    if let Some(ch) = take_unget(vm, file_ptr) {
        let _ = vm.write_u8(buf_ptr, ch);
        written = 1;
        if len == 1 {
            return written;
        }
    }

    let remaining = len - written;
    let Some(bytes) = vm.file_read(handle, remaining) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return written;
    };
    if bytes.is_empty() {
        set_flags(vm, file_ptr, FLAG_EOF, true);
        return written;
    }
    let _ = vm.write_bytes(buf_ptr.wrapping_add(written as u32), &bytes);
    if bytes.len() < remaining {
        set_flags(vm, file_ptr, FLAG_EOF, true);
    }
    written + bytes.len()
}

fn read_c_string(vm: &Vm, ptr: u32) -> String {
    if ptr == 0 {
        return String::new();
    }
    let mut out = Vec::new();
    let mut cursor = ptr;
    for _ in 0..0x10000 {
        let byte = vm.read_u8(cursor).unwrap_or(0);
        if byte == 0 {
            break;
        }
        out.push(byte);
        cursor = cursor.wrapping_add(1);
    }
    String::from_utf8_lossy(&out).to_string()
}

fn format_signed(value: i64, width: usize, zero_pad: bool) -> String {
    if width == 0 {
        format!("{value}")
    } else if zero_pad {
        format!("{value:0width$}")
    } else {
        format!("{value:width$}")
    }
}

fn format_unsigned(value: u64, width: usize, zero_pad: bool) -> String {
    if width == 0 {
        format!("{value}")
    } else if zero_pad {
        format!("{value:0width$}")
    } else {
        format!("{value:width$}")
    }
}

fn format_hex(value: u64, width: usize, zero_pad: bool, upper: bool) -> String {
    let text = if width == 0 {
        if upper {
            format!("{value:X}")
        } else {
            format!("{value:x}")
        }
    } else if zero_pad {
        if upper {
            format!("{value:0width$X}")
        } else {
            format!("{value:0width$x}")
        }
    } else if upper {
        format!("{value:width$X}")
    } else {
        format!("{value:width$x}")
    };
    text
}

fn format_from_args(vm: &Vm, fmt_ptr: u32, mut arg_ptr: u32, allow_wide: bool) -> String {
    let fmt = read_c_string(vm, fmt_ptr);
    let trace_fmt = std::env::var("PE_VM_TRACE_PRINTF")
        .map(|v| v != "0")
        .unwrap_or(false);
    let mut arg_index = 0usize;
    let mut out = String::new();
    let mut iter = fmt.as_bytes().iter().peekable();
    while let Some(&ch) = iter.next() {
        if ch != b'%' {
            out.push(ch as char);
            continue;
        }
        if let Some(&b'%') = iter.peek() {
            iter.next();
            out.push('%');
            continue;
        }

        let mut zero_pad = false;
        let mut width = 0usize;
        if let Some(&b'0') = iter.peek() {
            zero_pad = true;
            iter.next();
        }
        while let Some(&digit) = iter.peek() {
            if digit.is_ascii_digit() {
                width = width * 10 + (digit - b'0') as usize;
                iter.next();
            } else {
                break;
            }
        }
        let mut long_mod = false;
        let mut long_long = false;
        if let Some(&b'l') = iter.peek() {
            iter.next();
            long_mod = true;
            if let Some(&b'l') = iter.peek() {
                iter.next();
                long_long = true;
            }
        }

        let spec = iter.next().copied().unwrap_or(0);
        match spec {
            b's' => {
                let ptr = vm.read_u32(arg_ptr).unwrap_or(0);
                arg_ptr = arg_ptr.wrapping_add(4);
                let text = if long_mod && allow_wide {
                    read_wide_or_utf16le_str!(vm, ptr)
                } else {
                    read_c_string(vm, ptr)
                };
                if trace_fmt {
                    eprintln!(
                        "[pe_vm] msvcr100 printf fmt={fmt} idx={arg_index} %%s ptr=0x{ptr:08X} text={text:?}"
                    );
                }
                out.push_str(&text);
            }
            b'S' => {
                let ptr = vm.read_u32(arg_ptr).unwrap_or(0);
                arg_ptr = arg_ptr.wrapping_add(4);
                let text = if allow_wide {
                    read_wide_or_utf16le_str!(vm, ptr)
                } else {
                    read_c_string(vm, ptr)
                };
                if trace_fmt {
                    eprintln!(
                        "[pe_vm] msvcr100 printf fmt={fmt} idx={arg_index} %%S ptr=0x{ptr:08X} text={text:?}"
                    );
                }
                out.push_str(&text);
            }
            b'c' => {
                let value = vm.read_u32(arg_ptr).unwrap_or(0) as u8;
                arg_ptr = arg_ptr.wrapping_add(4);
                out.push(value as char);
            }
            b'd' | b'i' => {
                let value = if long_long {
                    vm.read_u64(arg_ptr).unwrap_or(0) as i64
                } else {
                    vm.read_u32(arg_ptr).unwrap_or(0) as i32 as i64
                };
                arg_ptr = arg_ptr.wrapping_add(if long_long { 8 } else { 4 });
                if trace_fmt {
                    eprintln!(
                        "[pe_vm] msvcr100 printf fmt={fmt} idx={arg_index} %{ch} value={value}",
                        ch = spec as char
                    );
                }
                out.push_str(&format_signed(value, width, zero_pad));
            }
            b'u' => {
                let value = if long_long {
                    vm.read_u64(arg_ptr).unwrap_or(0)
                } else {
                    vm.read_u32(arg_ptr).unwrap_or(0) as u64
                };
                arg_ptr = arg_ptr.wrapping_add(if long_long { 8 } else { 4 });
                if trace_fmt {
                    eprintln!(
                        "[pe_vm] msvcr100 printf fmt={fmt} idx={arg_index} %{ch} value={value}",
                        ch = spec as char
                    );
                }
                out.push_str(&format_unsigned(value, width, zero_pad));
            }
            b'x' | b'X' => {
                let value = if long_long {
                    vm.read_u64(arg_ptr).unwrap_or(0)
                } else {
                    vm.read_u32(arg_ptr).unwrap_or(0) as u64
                };
                arg_ptr = arg_ptr.wrapping_add(if long_long { 8 } else { 4 });
                if trace_fmt {
                    eprintln!(
                        "[pe_vm] msvcr100 printf fmt={fmt} idx={arg_index} %{ch} value={value}",
                        ch = spec as char
                    );
                }
                out.push_str(&format_hex(value, width, zero_pad, spec == b'X'));
            }
            _ => {}
        }
        arg_index += 1;
    }
    out
}

fn format_len_from_args(vm: &Vm, fmt_ptr: u32, args_ptr: u32, allow_wide: bool) -> usize {
    format_from_args(vm, fmt_ptr, args_ptr, allow_wide).len()
}

fn snprintf_common(vm: &mut Vm, buffer: u32, size: usize, fmt_ptr: u32, args_ptr: u32) -> u32 {
    if buffer == 0 || size == 0 {
        return 0;
    }
    let text = format_from_args(vm, fmt_ptr, args_ptr, true);
    let bytes = text.as_bytes();
    let max_write = size.saturating_sub(1).min(bytes.len());
    let _ = vm.write_bytes(buffer, &bytes[..max_write]);
    let _ = vm.write_u8(buffer.wrapping_add(max_write as u32), 0);
    bytes.len() as u32
}

fn fopen_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, mode_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let path = read_str_arg!(vm, path_ptr);
    let mode = read_str_arg!(vm, mode_ptr);
    if path.is_empty() {
        return 0;
    }
    let (readable, writable, create, truncate, append) = parse_mode(&mode);
    let handle = match vm.file_open(&path, readable, writable, create, truncate) {
        Ok(h) => h,
        Err(_) => return 0,
    };
    if append {
        let _ = vm.file_seek(handle, 0, 2);
    }
    alloc_file(vm, handle)
}

fn fopen_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr, path_ptr, mode_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    let path = read_str_arg!(vm, path_ptr);
    let mode = read_str_arg!(vm, mode_ptr);
    if path.is_empty() || mode.is_empty() {
        return 22; // EINVAL
    }
    let (readable, writable, create, truncate, append) = parse_mode(&mode);
    let handle = match vm.file_open(&path, readable, writable, create, truncate) {
        Ok(h) => h,
        Err(_) => return 2, // ENOENT
    };
    if append {
        let _ = vm.file_seek(handle, 0, 2);
    }
    let file_ptr = alloc_file(vm, handle);
    if file_ptr == 0 {
        return 12; // ENOMEM
    }
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, file_ptr);
    }
    0
}

fn reopen_file(vm: &mut Vm, file_ptr: u32, path: &str, mode: &str) -> Option<u32> {
    let (readable, writable, create, truncate, append) = parse_mode(mode);
    if let Some(handle) = read_file_handle(vm, file_ptr) {
        let _ = vm.file_close(handle);
    }
    let handle = vm
        .file_open(path, readable, writable, create, truncate)
        .ok()?;
    if append {
        let _ = vm.file_seek(handle, 0, 2);
    }
    if file_ptr != 0 {
        let _ = vm.write_u32(file_ptr, handle);
        clear_error_flags(vm, file_ptr);
        set_flags(vm, file_ptr, FLAG_UNGET, false);
        let _ = vm.write_u32(file_ptr.wrapping_add(8), 0xFFFF_FFFF);
        Some(file_ptr)
    } else {
        let ptr = alloc_file(vm, handle);
        if ptr == 0 {
            None
        } else {
            Some(ptr)
        }
    }
}

fn freopen_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, mode_ptr, file_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let path = read_str_arg!(vm, path_ptr);
    let mode = read_str_arg!(vm, mode_ptr);
    if path.is_empty() || mode.is_empty() {
        return 0;
    }
    reopen_file(vm, file_ptr, &path, &mode).unwrap_or(0)
}

fn freopen_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr, path_ptr, mode_ptr, file_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    let path = read_str_arg!(vm, path_ptr);
    let mode = read_str_arg!(vm, mode_ptr);
    if path.is_empty() || mode.is_empty() {
        return 22;
    }
    match reopen_file(vm, file_ptr, &path, &mode) {
        Some(ptr) => {
            if out_ptr != 0 {
                let _ = vm.write_u32(out_ptr, ptr);
            }
            0
        }
        None => 2,
    }
}

fn fclose_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let ok = vm.file_close(handle);
    let _ = vm.heap_free(file_ptr);
    if ok {
        0
    } else {
        u32::MAX
    }
}

fn fflush_impl(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn fread_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, count, file_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if size == 0 || count == 0 {
        return 0;
    }
    let total = match (size as u64).checked_mul(count as u64) {
        Some(n) => n as usize,
        None => {
            set_flags(vm, file_ptr, FLAG_ERROR, true);
            return 0;
        }
    };
    let bytes_read = read_stream_into(vm, file_ptr, buf_ptr, total);
    (bytes_read / size as usize) as u32
}

fn fread_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, buf_size, size, count, file_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let total = match (size as u64).checked_mul(count as u64) {
        Some(n) => n,
        None => {
            set_flags(vm, file_ptr, FLAG_ERROR, true);
            return 0;
        }
    };
    if total > buf_size as u64 {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return 0;
    }
    let bytes_read = read_stream_into(vm, file_ptr, buf_ptr, total as usize);
    (bytes_read / size as usize) as u32
}

fn fwrite_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, count, file_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if size == 0 || count == 0 {
        return 0;
    }
    let total = match (size as u64).checked_mul(count as u64) {
        Some(n) => n as usize,
        None => {
            set_flags(vm, file_ptr, FLAG_ERROR, true);
            return 0;
        }
    };
    let data = read_bytes(vm, buf_ptr, total);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return 0;
    };
    let Some(written) = vm.file_write(handle, &data) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return 0;
    };
    (written / size as usize) as u32
}

fn read_char(vm: &mut Vm, file_ptr: u32) -> Option<u8> {
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return None;
    };
    if let Some(ch) = take_unget(vm, file_ptr) {
        return Some(ch);
    }
    let Some(bytes) = vm.file_read(handle, 1) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return None;
    };
    if bytes.is_empty() {
        set_flags(vm, file_ptr, FLAG_EOF, true);
        return None;
    }
    Some(bytes[0])
}

fn fgetc_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    match read_char(vm, file_ptr) {
        Some(ch) => ch as u32,
        None => u32::MAX,
    }
}

fn fgets_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, file_ptr) = vm_args!(vm, stack_ptr; u32, i32, u32);
    if size <= 1 {
        let _ = vm.write_u8(buf_ptr, 0);
        return buf_ptr;
    }
    let mut written = 0usize;
    while written < (size as usize - 1) {
        let Some(ch) = read_char(vm, file_ptr) else {
            break;
        };
        let _ = vm.write_u8(buf_ptr.wrapping_add(written as u32), ch);
        written += 1;
        if ch == b'\n' {
            break;
        }
    }
    let _ = vm.write_u8(buf_ptr.wrapping_add(written as u32), 0);
    if written == 0 {
        0
    } else {
        buf_ptr
    }
}

fn fputc_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ch, file_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let byte = ch as u8;
    let Some(_) = vm.file_write(handle, &[byte]) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    byte as u32
}

fn fputs_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (str_ptr, file_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let text = read_str_arg!(vm, str_ptr);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let Some(_) = vm.file_write(handle, text.as_bytes()) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    0
}

fn sprintf_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, fmt_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let args_ptr = stack_ptr.wrapping_add(12);
    snprintf_common(vm, buf_ptr, usize::MAX, fmt_ptr, args_ptr)
}

fn sprintf_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(16);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args_ptr)
}

fn sprintf_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, fmt_ptr, _locale) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(20);
    snprintf_common(vm, buf_ptr, usize::MAX, fmt_ptr, args_ptr)
}

fn sprintf_s_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr, _locale) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(24);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args_ptr)
}

fn sprintf_p_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    sprintf_impl(vm, stack_ptr)
}

fn sprintf_p_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    sprintf_l_impl(vm, stack_ptr)
}

fn snprintf_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(16);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args_ptr)
}

fn snprintf_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size_buffer, _count, fmt_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(20);
    snprintf_common(vm, buf_ptr, size_buffer as usize, fmt_ptr, args_ptr)
}

fn snprintf_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr, _locale) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(24);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args_ptr)
}

fn snprintf_s_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size_buffer, _count, fmt_ptr, _locale) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let args_ptr = stack_ptr.wrapping_add(28);
    snprintf_common(vm, buf_ptr, size_buffer as usize, fmt_ptr, args_ptr)
}

fn snprintf_c_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    snprintf_impl(vm, stack_ptr)
}

fn snprintf_c_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    snprintf_l_impl(vm, stack_ptr)
}

fn vsnprintf_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr, args) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args)
}

fn vsnprintf_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size_buffer, _count, fmt_ptr, args) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, size_buffer as usize, fmt_ptr, args)
}

fn vsnprintf_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr, _locale, args) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args)
}

fn vsnprintf_s_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size_buffer, _count, fmt_ptr, _locale, args) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, size_buffer as usize, fmt_ptr, args)
}

fn vsnprintf_c_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    vsnprintf_impl(vm, stack_ptr)
}

fn vsnprintf_c_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    vsnprintf_l_impl(vm, stack_ptr)
}

fn vsprintf_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, fmt_ptr, args) = vm_args!(vm, stack_ptr; u32, u32, u32);
    snprintf_common(vm, buf_ptr, usize::MAX, fmt_ptr, args)
}

fn vsprintf_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr, args) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args)
}

fn vsprintf_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, fmt_ptr, _locale, args) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, usize::MAX, fmt_ptr, args)
}

fn vsprintf_s_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (buf_ptr, size, fmt_ptr, _locale, args) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    snprintf_common(vm, buf_ptr, size as usize, fmt_ptr, args)
}

fn vsprintf_p_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    vsprintf_impl(vm, stack_ptr)
}

fn vsprintf_p_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    vsprintf_l_impl(vm, stack_ptr)
}

fn scprintf_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (fmt_ptr,) = vm_args!(vm, stack_ptr; u32);
    let args_ptr = stack_ptr.wrapping_add(8);
    format_len_from_args(vm, fmt_ptr, args_ptr, true) as u32
}

fn scprintf_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (fmt_ptr, _locale) = vm_args!(vm, stack_ptr; u32, u32);
    let args_ptr = stack_ptr.wrapping_add(12);
    format_len_from_args(vm, fmt_ptr, args_ptr, true) as u32
}

fn scprintf_p_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    scprintf_impl(vm, stack_ptr)
}

fn scprintf_p_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    scprintf_l_impl(vm, stack_ptr)
}

fn vscprintf_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (fmt_ptr, args_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    format_len_from_args(vm, fmt_ptr, args_ptr, true) as u32
}

fn vscprintf_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (fmt_ptr, _locale, args_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    format_len_from_args(vm, fmt_ptr, args_ptr, true) as u32
}

fn vscprintf_p_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    vscprintf_impl(vm, stack_ptr)
}

fn vscprintf_p_l_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    vscprintf_l_impl(vm, stack_ptr)
}

fn ungetc_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ch, file_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if ch == u32::MAX {
        return u32::MAX;
    }
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    if let Some(file) = vm.file_handles.get(&handle) {
        if file.cursor > 0 {
            let _ = vm.file_seek(handle, -1, 1);
        }
    }
    set_unget(vm, file_ptr, ch as u8);
    ch
}

fn fseek_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr, offset, origin) = vm_args!(vm, stack_ptr; u32, i32, u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    set_flags(vm, file_ptr, FLAG_UNGET, false);
    set_flags(vm, file_ptr, FLAG_EOF, false);
    if vm.file_seek(handle, offset as i64, origin).is_some() {
        0
    } else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        u32::MAX
    }
}

fn fseeki64_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let file_ptr = vm.read_u32(stack_ptr.wrapping_add(4)).unwrap_or(0);
    let offset = vm.read_u64(stack_ptr.wrapping_add(8)).unwrap_or(0) as i64;
    let origin = vm.read_u32(stack_ptr.wrapping_add(16)).unwrap_or(0);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    set_flags(vm, file_ptr, FLAG_UNGET, false);
    set_flags(vm, file_ptr, FLAG_EOF, false);
    if vm.file_seek(handle, offset as i64, origin).is_some() {
        0
    } else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        u32::MAX
    }
}

fn ftell_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let Some(file) = vm.file_handles.get(&handle) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let mut pos = file.cursor as i64;
    if get_flags(vm, file_ptr) & FLAG_UNGET != 0 && pos > 0 {
        pos -= 1;
    }
    pos as u32
}

fn ftelli64_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let Some(file) = vm.file_handles.get(&handle) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let mut pos = file.cursor as i64;
    if get_flags(vm, file_ptr) & FLAG_UNGET != 0 && pos > 0 {
        pos -= 1;
    }
    let value = pos as u64;
    vm.regs.edx = (value >> 32) as u32;
    value as u32
}

fn fsetpos_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr, pos_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let pos = vm.read_u64(pos_ptr).unwrap_or(0) as i64;
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    if vm.file_seek(handle, pos, 0).is_some() {
        clear_error_flags(vm, file_ptr);
        set_flags(vm, file_ptr, FLAG_UNGET, false);
        0
    } else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        u32::MAX
    }
}

fn fgetpos_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr, pos_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let Some(file) = vm.file_handles.get(&handle) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let mut pos = file.cursor as u64;
    if get_flags(vm, file_ptr) & FLAG_UNGET != 0 && pos > 0 {
        pos -= 1;
    }
    let _ = vm.write_u64(pos_ptr, pos);
    0
}

fn rewind_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    let Some(handle) = read_file_handle(vm, file_ptr) else {
        set_flags(vm, file_ptr, FLAG_ERROR, true);
        return u32::MAX;
    };
    let _ = vm.file_seek(handle, 0, 0);
    clear_error_flags(vm, file_ptr);
    set_flags(vm, file_ptr, FLAG_UNGET, false);
    let _ = vm.write_u32(file_ptr.wrapping_add(8), 0xFFFF_FFFF);
    0
}

fn feof_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    if get_flags(vm, file_ptr) & FLAG_EOF != 0 {
        1
    } else {
        0
    }
}

fn ferror_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    if get_flags(vm, file_ptr) & FLAG_ERROR != 0 {
        1
    } else {
        0
    }
}

fn clearerr_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    clear_error_flags(vm, file_ptr);
    0
}

fn clearerr_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (file_ptr,) = vm_args!(vm, stack_ptr; u32);
    if file_ptr == 0 {
        22
    } else {
        clear_error_flags(vm, file_ptr);
        0
    }
}

// Unused/wide/temporary helpers remain stubbed
define_stub_fn!(DLL, fgetwc_impl, 0);
define_stub_fn!(DLL, fgetws_impl, 0);
define_stub_fn!(DLL, fputwc_impl, 0);
define_stub_fn!(DLL, fputws_impl, 0);
define_stub_fn!(DLL, ungetwc_impl, 0);
define_stub_fn!(DLL, setbuf_impl, 0);
define_stub_fn!(DLL, setvbuf_impl, 0);
define_stub_fn!(DLL, tmpfile_impl, 0);
define_stub_fn!(DLL, tmpfile_s_impl, 0);
define_stub_fn!(DLL, tmpnam_impl, 0);
define_stub_fn!(DLL, tmpnam_s_impl, 0);
define_stub_fn!(DLL, tempnam_impl, 0);
define_stub_fn!(DLL, wtmpnam_impl, 0);
define_stub_fn!(DLL, wtmpnam_s_impl, 0);
define_stub_fn!(DLL, wtempnam_impl, 0);
define_stub_fn!(DLL, remove_impl, 0);
define_stub_fn!(DLL, rename_impl, 0);
define_stub_fn!(DLL, wremove_impl, 0);
define_stub_fn!(DLL, wrename_impl, 0);
define_stub_fn!(DLL, perror_impl, 0);
define_stub_fn!(DLL, wperror_impl, 0);

// Console I/O
define_stub_fn!(DLL, getc_impl, 0);
define_stub_fn!(DLL, getchar_impl, 0);
define_stub_fn!(DLL, gets_impl, 0);
define_stub_fn!(DLL, gets_s_impl, 0);
define_stub_fn!(DLL, putc_impl, 0);
define_stub_fn!(DLL, putchar_impl, 0);
define_stub_fn!(DLL, puts_impl, 0);
define_stub_fn!(DLL, getwc_impl, 0);
define_stub_fn!(DLL, getwchar_impl, 0);
define_stub_fn!(DLL, putwc_impl, 0);
define_stub_fn!(DLL, putwchar_impl, 0);
define_stub_fn!(DLL, getch_impl, 0);
define_stub_fn!(DLL, getche_impl, 0);
define_stub_fn!(DLL, ungetch_impl, 0);
define_stub_fn!(DLL, getwch_impl, 0);
define_stub_fn!(DLL, getwche_impl, 0);
define_stub_fn!(DLL, ungetwch_impl, 0);
define_stub_fn!(DLL, kbhit_impl, 0);
define_stub_fn!(DLL, cgets_impl, 0);
define_stub_fn!(DLL, cgets_s_impl, 0);
define_stub_fn!(DLL, cgetws_impl, 0);
define_stub_fn!(DLL, cgetws_s_impl, 0);
define_stub_fn!(DLL, cputs_impl, 0);
define_stub_fn!(DLL, cputws_impl, 0);
define_stub_fn!(DLL, getch_nolock_impl, 0);
define_stub_fn!(DLL, getche_nolock_impl, 0);
define_stub_fn!(DLL, ungetch_nolock_impl, 0);
define_stub_fn!(DLL, getwch_nolock_impl, 0);
define_stub_fn!(DLL, getwche_nolock_impl, 0);
define_stub_fn!(DLL, ungetwch_nolock_impl, 0);
define_stub_fn!(DLL, getc_nolock_impl, 0);
define_stub_fn!(DLL, putc_nolock_impl, 0);
define_stub_fn!(DLL, ungetc_nolock_impl, 0);
define_stub_fn!(DLL, getwc_nolock_impl, 0);
define_stub_fn!(DLL, putwc_nolock_impl, 0);
define_stub_fn!(DLL, ungetwc_nolock_impl, 0);

// Printf family
define_stub_fn!(DLL, printf_impl, 0);
define_stub_fn!(DLL, printf_s_impl, 0);
define_stub_fn!(DLL, printf_l_impl, 0);
define_stub_fn!(DLL, printf_s_l_impl, 0);
define_stub_fn!(DLL, printf_p_impl, 0);
define_stub_fn!(DLL, printf_p_l_impl, 0);
define_stub_fn!(DLL, wprintf_impl, 0);
define_stub_fn!(DLL, wprintf_s_impl, 0);
define_stub_fn!(DLL, wprintf_l_impl, 0);
define_stub_fn!(DLL, wprintf_s_l_impl, 0);
define_stub_fn!(DLL, wprintf_p_impl, 0);
define_stub_fn!(DLL, wprintf_p_l_impl, 0);
define_stub_fn!(DLL, fprintf_impl, 0);
define_stub_fn!(DLL, fprintf_s_impl, 0);
define_stub_fn!(DLL, fprintf_l_impl, 0);
define_stub_fn!(DLL, fprintf_s_l_impl, 0);
define_stub_fn!(DLL, fprintf_p_impl, 0);
define_stub_fn!(DLL, fprintf_p_l_impl, 0);
define_stub_fn!(DLL, fwprintf_impl, 0);
define_stub_fn!(DLL, fwprintf_s_impl, 0);
define_stub_fn!(DLL, fwprintf_l_impl, 0);
define_stub_fn!(DLL, fwprintf_s_l_impl, 0);
define_stub_fn!(DLL, fwprintf_p_impl, 0);
define_stub_fn!(DLL, fwprintf_p_l_impl, 0);
define_stub_fn!(DLL, swprintf_impl, 0);
define_stub_fn!(DLL, swprintf_s_impl, 0);
define_stub_fn!(DLL, swprintf_c_impl, 0);
define_stub_fn!(DLL, swprintf_c_l_impl, 0);
define_stub_fn!(DLL, swprintf_l_impl, 0);
define_stub_fn!(DLL, swprintf_s_l_impl, 0);
define_stub_fn!(DLL, swprintf_p_impl, 0);
define_stub_fn!(DLL, swprintf_p_l_impl, 0);
define_stub_fn!(DLL, snwprintf_impl, 0);
define_stub_fn!(DLL, snwprintf_s_impl, 0);
define_stub_fn!(DLL, snwprintf_l_impl, 0);
define_stub_fn!(DLL, snwprintf_s_l_impl, 0);
// length-only printf helpers
define_stub_fn!(DLL, scwprintf_impl, 0);
define_stub_fn!(DLL, scwprintf_l_impl, 0);
define_stub_fn!(DLL, scwprintf_p_impl, 0);
define_stub_fn!(DLL, scwprintf_p_l_impl, 0);
define_stub_fn!(DLL, cprintf_impl, 0);
define_stub_fn!(DLL, cprintf_l_impl, 0);
define_stub_fn!(DLL, cprintf_s_impl, 0);
define_stub_fn!(DLL, cprintf_s_l_impl, 0);
define_stub_fn!(DLL, cprintf_p_impl, 0);
define_stub_fn!(DLL, cprintf_p_l_impl, 0);
define_stub_fn!(DLL, cwprintf_impl, 0);
define_stub_fn!(DLL, cwprintf_l_impl, 0);
define_stub_fn!(DLL, cwprintf_s_impl, 0);
define_stub_fn!(DLL, cwprintf_s_l_impl, 0);
define_stub_fn!(DLL, cwprintf_p_impl, 0);
define_stub_fn!(DLL, cwprintf_p_l_impl, 0);

// Vprintf family
define_stub_fn!(DLL, vprintf_impl, 0);
define_stub_fn!(DLL, vprintf_s_impl, 0);
define_stub_fn!(DLL, vprintf_l_impl, 0);
define_stub_fn!(DLL, vprintf_s_l_impl, 0);
define_stub_fn!(DLL, vprintf_p_impl, 0);
define_stub_fn!(DLL, vprintf_p_l_impl, 0);
define_stub_fn!(DLL, vwprintf_impl, 0);
define_stub_fn!(DLL, vwprintf_s_impl, 0);
define_stub_fn!(DLL, vwprintf_l_impl, 0);
define_stub_fn!(DLL, vwprintf_s_l_impl, 0);
define_stub_fn!(DLL, vwprintf_p_impl, 0);
define_stub_fn!(DLL, vwprintf_p_l_impl, 0);
define_stub_fn!(DLL, vfprintf_impl, 0);
define_stub_fn!(DLL, vfprintf_s_impl, 0);
define_stub_fn!(DLL, vfprintf_l_impl, 0);
define_stub_fn!(DLL, vfprintf_s_l_impl, 0);
define_stub_fn!(DLL, vfprintf_p_impl, 0);
define_stub_fn!(DLL, vfprintf_p_l_impl, 0);
define_stub_fn!(DLL, vfwprintf_impl, 0);
define_stub_fn!(DLL, vfwprintf_s_impl, 0);
define_stub_fn!(DLL, vfwprintf_l_impl, 0);
define_stub_fn!(DLL, vfwprintf_s_l_impl, 0);
define_stub_fn!(DLL, vfwprintf_p_impl, 0);
define_stub_fn!(DLL, vfwprintf_p_l_impl, 0);
define_stub_fn!(DLL, vswprintf_impl, 0);
define_stub_fn!(DLL, vswprintf_s_impl, 0);
define_stub_fn!(DLL, vswprintf_c_impl, 0);
define_stub_fn!(DLL, vswprintf_c_l_impl, 0);
define_stub_fn!(DLL, vswprintf_l_impl, 0);
define_stub_fn!(DLL, vswprintf_s_l_impl, 0);
define_stub_fn!(DLL, vswprintf_p_impl, 0);
define_stub_fn!(DLL, vswprintf_p_l_impl, 0);
define_stub_fn!(DLL, vsnwprintf_impl, 0);
define_stub_fn!(DLL, vsnwprintf_s_impl, 0);
define_stub_fn!(DLL, vsnwprintf_l_impl, 0);
define_stub_fn!(DLL, vsnwprintf_s_l_impl, 0);
define_stub_fn!(DLL, vscwprintf_impl, 0);
define_stub_fn!(DLL, vscwprintf_l_impl, 0);
define_stub_fn!(DLL, vscwprintf_p_impl, 0);
define_stub_fn!(DLL, vscwprintf_p_l_impl, 0);
define_stub_fn!(DLL, vcprintf_impl, 0);
define_stub_fn!(DLL, vcprintf_l_impl, 0);
define_stub_fn!(DLL, vcprintf_s_impl, 0);
define_stub_fn!(DLL, vcprintf_s_l_impl, 0);
define_stub_fn!(DLL, vcprintf_p_impl, 0);
define_stub_fn!(DLL, vcprintf_p_l_impl, 0);
define_stub_fn!(DLL, vcwprintf_impl, 0);
define_stub_fn!(DLL, vcwprintf_l_impl, 0);
define_stub_fn!(DLL, vcwprintf_s_impl, 0);
define_stub_fn!(DLL, vcwprintf_s_l_impl, 0);
define_stub_fn!(DLL, vcwprintf_p_impl, 0);
define_stub_fn!(DLL, vcwprintf_p_l_impl, 0);

// Scanf family
define_stub_fn!(DLL, scanf_impl, 0);
define_stub_fn!(DLL, scanf_s_impl, 0);
define_stub_fn!(DLL, scanf_l_impl, 0);
define_stub_fn!(DLL, scanf_s_l_impl, 0);
define_stub_fn!(DLL, wscanf_impl, 0);
define_stub_fn!(DLL, wscanf_s_impl, 0);
define_stub_fn!(DLL, wscanf_l_impl, 0);
define_stub_fn!(DLL, wscanf_s_l_impl, 0);
define_stub_fn!(DLL, fscanf_impl, 0);
define_stub_fn!(DLL, fscanf_s_impl, 0);
define_stub_fn!(DLL, fscanf_l_impl, 0);
define_stub_fn!(DLL, fscanf_s_l_impl, 0);
define_stub_fn!(DLL, fwscanf_impl, 0);
define_stub_fn!(DLL, fwscanf_s_impl, 0);
define_stub_fn!(DLL, fwscanf_l_impl, 0);
define_stub_fn!(DLL, fwscanf_s_l_impl, 0);
define_stub_fn!(DLL, sscanf_impl, 0);
define_stub_fn!(DLL, sscanf_s_impl, 0);
define_stub_fn!(DLL, sscanf_l_impl, 0);
define_stub_fn!(DLL, sscanf_s_l_impl, 0);
define_stub_fn!(DLL, swscanf_impl, 0);
define_stub_fn!(DLL, swscanf_s_impl, 0);
define_stub_fn!(DLL, swscanf_l_impl, 0);
define_stub_fn!(DLL, swscanf_s_l_impl, 0);
define_stub_fn!(DLL, cscanf_impl, 0);
define_stub_fn!(DLL, cscanf_s_impl, 0);
define_stub_fn!(DLL, cscanf_l_impl, 0);
define_stub_fn!(DLL, cscanf_s_l_impl, 0);
define_stub_fn!(DLL, cwscanf_impl, 0);
define_stub_fn!(DLL, cwscanf_s_impl, 0);
define_stub_fn!(DLL, cwscanf_l_impl, 0);
define_stub_fn!(DLL, cwscanf_s_l_impl, 0);

// IOB functions
define_stub_fn!(DLL, iob_func, 0);
define_stub_fn!(DLL, lock_file, 0);
define_stub_fn!(DLL, unlock_file, 0);
define_stub_fn!(DLL, fileno, 0);
define_stub_fn!(DLL, fdopen, 0);
define_stub_fn!(DLL, wfdopen, 0);
define_stub_fn!(DLL, setmode, 0);
define_stub_fn!(DLL, filbuf, 0);
define_stub_fn!(DLL, flsbuf, 0);
define_stub_fn!(DLL, getmaxstdio, 0);
define_stub_fn!(DLL, setmaxstdio, 0);

pub fn register(vm: &mut Vm) {
    // File I/O
    vm.register_import(DLL, "fopen", fopen_impl);
    vm.register_import(DLL, "fopen_s", fopen_s_impl);
    vm.register_import(DLL, "freopen", freopen_impl);
    vm.register_import(DLL, "freopen_s", freopen_s_impl);
    vm.register_import(DLL, "fclose", fclose_impl);
    vm.register_import(DLL, "fflush", fflush_impl);
    vm.register_import(DLL, "fread", fread_impl);
    vm.register_import(DLL, "fread_s", fread_s_impl);
    vm.register_import(DLL, "fwrite", fwrite_impl);
    vm.register_import(DLL, "fgetc", fgetc_impl);
    vm.register_import(DLL, "fgets", fgets_impl);
    vm.register_import(DLL, "fputc", fputc_impl);
    vm.register_import(DLL, "fputs", fputs_impl);
    vm.register_import(DLL, "fgetwc", fgetwc_impl);
    vm.register_import(DLL, "fgetws", fgetws_impl);
    vm.register_import(DLL, "fputwc", fputwc_impl);
    vm.register_import(DLL, "fputws", fputws_impl);
    vm.register_import(DLL, "ungetc", ungetc_impl);
    vm.register_import(DLL, "ungetwc", ungetwc_impl);
    vm.register_import(DLL, "fseek", fseek_impl);
    vm.register_import(DLL, "_fseeki64", fseeki64_impl);
    vm.register_import(DLL, "ftell", ftell_impl);
    vm.register_import(DLL, "_ftelli64", ftelli64_impl);
    vm.register_import(DLL, "fsetpos", fsetpos_impl);
    vm.register_import(DLL, "fgetpos", fgetpos_impl);
    vm.register_import(DLL, "rewind", rewind_impl);
    vm.register_import(DLL, "feof", feof_impl);
    vm.register_import(DLL, "ferror", ferror_impl);
    vm.register_import(DLL, "clearerr", clearerr_impl);
    vm.register_import(DLL, "clearerr_s", clearerr_s_impl);
    vm.register_import(DLL, "setbuf", setbuf_impl);
    vm.register_import(DLL, "setvbuf", setvbuf_impl);
    vm.register_import(DLL, "tmpfile", tmpfile_impl);
    vm.register_import(DLL, "tmpfile_s", tmpfile_s_impl);
    vm.register_import(DLL, "tmpnam", tmpnam_impl);
    vm.register_import(DLL, "tmpnam_s", tmpnam_s_impl);
    vm.register_import(DLL, "_tempnam", tempnam_impl);
    vm.register_import(DLL, "_wtmpnam", wtmpnam_impl);
    vm.register_import(DLL, "_wtmpnam_s", wtmpnam_s_impl);
    vm.register_import(DLL, "_wtempnam", wtempnam_impl);
    vm.register_import(DLL, "remove", remove_impl);
    vm.register_import(DLL, "rename", rename_impl);
    vm.register_import(DLL, "_wremove", wremove_impl);
    vm.register_import(DLL, "_wrename", wrename_impl);
    vm.register_import(DLL, "perror", perror_impl);
    vm.register_import(DLL, "_wperror", wperror_impl);

    // Console I/O
    vm.register_import(DLL, "getc", getc_impl);
    vm.register_import(DLL, "getchar", getchar_impl);
    vm.register_import(DLL, "gets", gets_impl);
    vm.register_import(DLL, "gets_s", gets_s_impl);
    vm.register_import(DLL, "putc", putc_impl);
    vm.register_import(DLL, "putchar", putchar_impl);
    vm.register_import(DLL, "puts", puts_impl);
    vm.register_import(DLL, "getwc", getwc_impl);
    vm.register_import(DLL, "getwchar", getwchar_impl);
    vm.register_import(DLL, "putwc", putwc_impl);
    vm.register_import(DLL, "putwchar", putwchar_impl);
    vm.register_import(DLL, "_getch", getch_impl);
    vm.register_import(DLL, "_getche", getche_impl);
    vm.register_import(DLL, "_ungetch", ungetch_impl);
    vm.register_import(DLL, "_getwch", getwch_impl);
    vm.register_import(DLL, "_getwche", getwche_impl);
    vm.register_import(DLL, "_ungetwch", ungetwch_impl);
    vm.register_import(DLL, "_kbhit", kbhit_impl);
    vm.register_import(DLL, "_cgets", cgets_impl);
    vm.register_import(DLL, "_cgets_s", cgets_s_impl);
    vm.register_import(DLL, "_cgetws", cgetws_impl);
    vm.register_import(DLL, "_cgetws_s", cgetws_s_impl);
    vm.register_import(DLL, "_cputs", cputs_impl);
    vm.register_import(DLL, "_cputws", cputws_impl);
    vm.register_import(DLL, "_getch_nolock", getch_nolock_impl);
    vm.register_import(DLL, "_getche_nolock", getche_nolock_impl);
    vm.register_import(DLL, "_ungetch_nolock", ungetch_nolock_impl);
    vm.register_import(DLL, "_getwch_nolock", getwch_nolock_impl);
    vm.register_import(DLL, "_getwche_nolock", getwche_nolock_impl);
    vm.register_import(DLL, "_ungetwch_nolock", ungetwch_nolock_impl);
    vm.register_import(DLL, "_getc_nolock", getc_nolock_impl);
    vm.register_import(DLL, "_putc_nolock", putc_nolock_impl);
    vm.register_import(DLL, "_ungetc_nolock", ungetc_nolock_impl);
    vm.register_import(DLL, "_getwc_nolock", getwc_nolock_impl);
    vm.register_import(DLL, "_putwc_nolock", putwc_nolock_impl);
    vm.register_import(DLL, "_ungetwc_nolock", ungetwc_nolock_impl);

    // Printf family
    vm.register_import(DLL, "printf", printf_impl);
    vm.register_import(DLL, "printf_s", printf_s_impl);
    vm.register_import(DLL, "_printf_l", printf_l_impl);
    vm.register_import(DLL, "_printf_s_l", printf_s_l_impl);
    vm.register_import(DLL, "_printf_p", printf_p_impl);
    vm.register_import(DLL, "_printf_p_l", printf_p_l_impl);
    vm.register_import(DLL, "wprintf", wprintf_impl);
    vm.register_import(DLL, "wprintf_s", wprintf_s_impl);
    vm.register_import(DLL, "_wprintf_l", wprintf_l_impl);
    vm.register_import(DLL, "_wprintf_s_l", wprintf_s_l_impl);
    vm.register_import(DLL, "_wprintf_p", wprintf_p_impl);
    vm.register_import(DLL, "_wprintf_p_l", wprintf_p_l_impl);
    vm.register_import(DLL, "fprintf", fprintf_impl);
    vm.register_import(DLL, "fprintf_s", fprintf_s_impl);
    vm.register_import(DLL, "_fprintf_l", fprintf_l_impl);
    vm.register_import(DLL, "_fprintf_s_l", fprintf_s_l_impl);
    vm.register_import(DLL, "_fprintf_p", fprintf_p_impl);
    vm.register_import(DLL, "_fprintf_p_l", fprintf_p_l_impl);
    vm.register_import(DLL, "fwprintf", fwprintf_impl);
    vm.register_import(DLL, "fwprintf_s", fwprintf_s_impl);
    vm.register_import(DLL, "_fwprintf_l", fwprintf_l_impl);
    vm.register_import(DLL, "_fwprintf_s_l", fwprintf_s_l_impl);
    vm.register_import(DLL, "_fwprintf_p", fwprintf_p_impl);
    vm.register_import(DLL, "_fwprintf_p_l", fwprintf_p_l_impl);
    vm.register_import(DLL, "sprintf", sprintf_impl);
    vm.register_import(DLL, "sprintf_s", sprintf_s_impl);
    vm.register_import(DLL, "_sprintf_l", sprintf_l_impl);
    vm.register_import(DLL, "_sprintf_s_l", sprintf_s_l_impl);
    vm.register_import(DLL, "_sprintf_p", sprintf_p_impl);
    vm.register_import(DLL, "_sprintf_p_l", sprintf_p_l_impl);
    vm.register_import(DLL, "_swprintf", swprintf_impl);
    vm.register_import(DLL, "swprintf_s", swprintf_s_impl);
    vm.register_import(DLL, "_swprintf_c", swprintf_c_impl);
    vm.register_import(DLL, "_swprintf_c_l", swprintf_c_l_impl);
    vm.register_import(DLL, "_swprintf_l", swprintf_l_impl);
    vm.register_import(DLL, "_swprintf_s_l", swprintf_s_l_impl);
    vm.register_import(DLL, "_swprintf_p", swprintf_p_impl);
    vm.register_import(DLL, "_swprintf_p_l", swprintf_p_l_impl);
    vm.register_import(DLL, "_snprintf", snprintf_impl);
    vm.register_import(DLL, "_snprintf_s", snprintf_s_impl);
    vm.register_import(DLL, "_snprintf_l", snprintf_l_impl);
    vm.register_import(DLL, "_snprintf_s_l", snprintf_s_l_impl);
    vm.register_import(DLL, "_snprintf_c", snprintf_c_impl);
    vm.register_import(DLL, "_snprintf_c_l", snprintf_c_l_impl);
    vm.register_import(DLL, "_snwprintf", snwprintf_impl);
    vm.register_import(DLL, "_snwprintf_s", snwprintf_s_impl);
    vm.register_import(DLL, "_snwprintf_l", snwprintf_l_impl);
    vm.register_import(DLL, "_snwprintf_s_l", snwprintf_s_l_impl);
    vm.register_import(DLL, "_scprintf", scprintf_impl);
    vm.register_import(DLL, "_scprintf_l", scprintf_l_impl);
    vm.register_import(DLL, "_scprintf_p", scprintf_p_impl);
    vm.register_import(DLL, "_scprintf_p_l", scprintf_p_l_impl);
    vm.register_import(DLL, "_scwprintf", scwprintf_impl);
    vm.register_import(DLL, "_scwprintf_l", scwprintf_l_impl);
    vm.register_import(DLL, "_scwprintf_p", scwprintf_p_impl);
    vm.register_import(DLL, "_scwprintf_p_l", scwprintf_p_l_impl);
    vm.register_import(DLL, "_cprintf", cprintf_impl);
    vm.register_import(DLL, "_cprintf_l", cprintf_l_impl);
    vm.register_import(DLL, "_cprintf_s", cprintf_s_impl);
    vm.register_import(DLL, "_cprintf_s_l", cprintf_s_l_impl);
    vm.register_import(DLL, "_cprintf_p", cprintf_p_impl);
    vm.register_import(DLL, "_cprintf_p_l", cprintf_p_l_impl);
    vm.register_import(DLL, "_cwprintf", cwprintf_impl);
    vm.register_import(DLL, "_cwprintf_l", cwprintf_l_impl);
    vm.register_import(DLL, "_cwprintf_s", cwprintf_s_impl);
    vm.register_import(DLL, "_cwprintf_s_l", cwprintf_s_l_impl);
    vm.register_import(DLL, "_cwprintf_p", cwprintf_p_impl);
    vm.register_import(DLL, "_cwprintf_p_l", cwprintf_p_l_impl);

    // Vprintf family
    vm.register_import(DLL, "vprintf", vprintf_impl);
    vm.register_import(DLL, "vprintf_s", vprintf_s_impl);
    vm.register_import(DLL, "_vprintf_l", vprintf_l_impl);
    vm.register_import(DLL, "_vprintf_s_l", vprintf_s_l_impl);
    vm.register_import(DLL, "_vprintf_p", vprintf_p_impl);
    vm.register_import(DLL, "_vprintf_p_l", vprintf_p_l_impl);
    vm.register_import(DLL, "vwprintf", vwprintf_impl);
    vm.register_import(DLL, "vwprintf_s", vwprintf_s_impl);
    vm.register_import(DLL, "_vwprintf_l", vwprintf_l_impl);
    vm.register_import(DLL, "_vwprintf_s_l", vwprintf_s_l_impl);
    vm.register_import(DLL, "_vwprintf_p", vwprintf_p_impl);
    vm.register_import(DLL, "_vwprintf_p_l", vwprintf_p_l_impl);
    vm.register_import(DLL, "vfprintf", vfprintf_impl);
    vm.register_import(DLL, "vfprintf_s", vfprintf_s_impl);
    vm.register_import(DLL, "_vfprintf_l", vfprintf_l_impl);
    vm.register_import(DLL, "_vfprintf_s_l", vfprintf_s_l_impl);
    vm.register_import(DLL, "_vfprintf_p", vfprintf_p_impl);
    vm.register_import(DLL, "_vfprintf_p_l", vfprintf_p_l_impl);
    vm.register_import(DLL, "vfwprintf", vfwprintf_impl);
    vm.register_import(DLL, "vfwprintf_s", vfwprintf_s_impl);
    vm.register_import(DLL, "_vfwprintf_l", vfwprintf_l_impl);
    vm.register_import(DLL, "_vfwprintf_s_l", vfwprintf_s_l_impl);
    vm.register_import(DLL, "_vfwprintf_p", vfwprintf_p_impl);
    vm.register_import(DLL, "_vfwprintf_p_l", vfwprintf_p_l_impl);
    vm.register_import(DLL, "vsprintf", vsprintf_impl);
    vm.register_import(DLL, "vsprintf_s", vsprintf_s_impl);
    vm.register_import(DLL, "_vsprintf_l", vsprintf_l_impl);
    vm.register_import(DLL, "_vsprintf_s_l", vsprintf_s_l_impl);
    vm.register_import(DLL, "_vsprintf_p", vsprintf_p_impl);
    vm.register_import(DLL, "_vsprintf_p_l", vsprintf_p_l_impl);
    vm.register_import(DLL, "_vswprintf", vswprintf_impl);
    vm.register_import(DLL, "vswprintf_s", vswprintf_s_impl);
    vm.register_import(DLL, "_vswprintf_c", vswprintf_c_impl);
    vm.register_import(DLL, "_vswprintf_c_l", vswprintf_c_l_impl);
    vm.register_import(DLL, "_vswprintf_l", vswprintf_l_impl);
    vm.register_import(DLL, "_vswprintf_s_l", vswprintf_s_l_impl);
    vm.register_import(DLL, "_vswprintf_p", vswprintf_p_impl);
    vm.register_import(DLL, "_vswprintf_p_l", vswprintf_p_l_impl);
    vm.register_import(DLL, "__vswprintf_l", vswprintf_l_impl);
    vm.register_import(DLL, "_vsnprintf", vsnprintf_impl);
    vm.register_import(DLL, "_vsnprintf_s", vsnprintf_s_impl);
    vm.register_import(DLL, "_vsnprintf_l", vsnprintf_l_impl);
    vm.register_import(DLL, "_vsnprintf_s_l", vsnprintf_s_l_impl);
    vm.register_import(DLL, "_vsnprintf_c", vsnprintf_c_impl);
    vm.register_import(DLL, "_vsnprintf_c_l", vsnprintf_c_l_impl);
    vm.register_import(DLL, "_vsnwprintf", vsnwprintf_impl);
    vm.register_import(DLL, "_vsnwprintf_s", vsnwprintf_s_impl);
    vm.register_import(DLL, "_vsnwprintf_l", vsnwprintf_l_impl);
    vm.register_import(DLL, "_vsnwprintf_s_l", vsnwprintf_s_l_impl);
    vm.register_import(DLL, "_vscprintf", vscprintf_impl);
    vm.register_import(DLL, "_vscprintf_l", vscprintf_l_impl);
    vm.register_import(DLL, "_vscprintf_p", vscprintf_p_impl);
    vm.register_import(DLL, "_vscprintf_p_l", vscprintf_p_l_impl);
    vm.register_import(DLL, "_vscwprintf", vscwprintf_impl);
    vm.register_import(DLL, "_vscwprintf_l", vscwprintf_l_impl);
    vm.register_import(DLL, "_vscwprintf_p", vscwprintf_p_impl);
    vm.register_import(DLL, "_vscwprintf_p_l", vscwprintf_p_l_impl);
    vm.register_import(DLL, "_vcprintf", vcprintf_impl);
    vm.register_import(DLL, "_vcprintf_l", vcprintf_l_impl);
    vm.register_import(DLL, "_vcprintf_s", vcprintf_s_impl);
    vm.register_import(DLL, "_vcprintf_s_l", vcprintf_s_l_impl);
    vm.register_import(DLL, "_vcprintf_p", vcprintf_p_impl);
    vm.register_import(DLL, "_vcprintf_p_l", vcprintf_p_l_impl);
    vm.register_import(DLL, "_vcwprintf", vcwprintf_impl);
    vm.register_import(DLL, "_vcwprintf_l", vcwprintf_l_impl);
    vm.register_import(DLL, "_vcwprintf_s", vcwprintf_s_impl);
    vm.register_import(DLL, "_vcwprintf_s_l", vcwprintf_s_l_impl);
    vm.register_import(DLL, "_vcwprintf_p", vcwprintf_p_impl);
    vm.register_import(DLL, "_vcwprintf_p_l", vcwprintf_p_l_impl);

    // Scanf family
    vm.register_import(DLL, "scanf", scanf_impl);
    vm.register_import(DLL, "scanf_s", scanf_s_impl);
    vm.register_import(DLL, "_scanf_l", scanf_l_impl);
    vm.register_import(DLL, "_scanf_s_l", scanf_s_l_impl);
    vm.register_import(DLL, "wscanf", wscanf_impl);
    vm.register_import(DLL, "wscanf_s", wscanf_s_impl);
    vm.register_import(DLL, "_wscanf_l", wscanf_l_impl);
    vm.register_import(DLL, "_wscanf_s_l", wscanf_s_l_impl);
    vm.register_import(DLL, "fscanf", fscanf_impl);
    vm.register_import(DLL, "fscanf_s", fscanf_s_impl);
    vm.register_import(DLL, "_fscanf_l", fscanf_l_impl);
    vm.register_import(DLL, "_fscanf_s_l", fscanf_s_l_impl);
    vm.register_import(DLL, "fwscanf", fwscanf_impl);
    vm.register_import(DLL, "fwscanf_s", fwscanf_s_impl);
    vm.register_import(DLL, "_fwscanf_l", fwscanf_l_impl);
    vm.register_import(DLL, "_fwscanf_s_l", fwscanf_s_l_impl);
    vm.register_import(DLL, "sscanf", sscanf_impl);
    vm.register_import(DLL, "sscanf_s", sscanf_s_impl);
    vm.register_import(DLL, "_sscanf_l", sscanf_l_impl);
    vm.register_import(DLL, "_sscanf_s_l", sscanf_s_l_impl);
    vm.register_import(DLL, "swscanf", swscanf_impl);
    vm.register_import(DLL, "swscanf_s", swscanf_s_impl);
    vm.register_import(DLL, "_swscanf_l", swscanf_l_impl);
    vm.register_import(DLL, "_swscanf_s_l", swscanf_s_l_impl);
    vm.register_import(DLL, "_cscanf", cscanf_impl);
    vm.register_import(DLL, "_cscanf_s", cscanf_s_impl);
    vm.register_import(DLL, "_cscanf_l", cscanf_l_impl);
    vm.register_import(DLL, "_cscanf_s_l", cscanf_s_l_impl);
    vm.register_import(DLL, "_cwscanf", cwscanf_impl);
    vm.register_import(DLL, "_cwscanf_s", cwscanf_s_impl);
    vm.register_import(DLL, "_cwscanf_l", cwscanf_l_impl);
    vm.register_import(DLL, "_cwscanf_s_l", cwscanf_s_l_impl);

    // IOB/file functions
    vm.register_import(DLL, "__iob_func", iob_func);
    vm.register_import(DLL, "__p__iob", iob_func);
    vm.register_import(DLL, "_lock_file", lock_file);
    vm.register_import(DLL, "_unlock_file", unlock_file);
    vm.register_import(DLL, "_fileno", fileno);
    vm.register_import(DLL, "_fdopen", fdopen);
    vm.register_import(DLL, "_wfdopen", wfdopen);
    vm.register_import(DLL, "_setmode", setmode);
    vm.register_import(DLL, "_filbuf", filbuf);
    vm.register_import(DLL, "_flsbuf", flsbuf);
    vm.register_import(DLL, "_getmaxstdio", getmaxstdio);
    vm.register_import(DLL, "_setmaxstdio", setmaxstdio);
}
