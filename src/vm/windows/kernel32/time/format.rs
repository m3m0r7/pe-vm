use crate::vm::Vm;
use crate::vm_args;

use super::helpers::{now_parts, read_system_time, write_utf16, SystemTimeParts};

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetDateFormatW",
        crate::vm::stdcall_args(6),
        get_date_format_w,
    );
    vm.register_import_stdcall(
        "KERNEL32.dll",
        "GetTimeFormatW",
        crate::vm::stdcall_args(6),
        get_time_format_w,
    );
}

fn get_date_format_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_locale, _flags, time_ptr, _format, out_ptr, out_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let out_len = out_len as usize;
    let parts = if time_ptr == 0 {
        now_parts()
    } else {
        read_system_time(vm, time_ptr)
    };
    let format = if _format == 0 {
        String::new()
    } else {
        read_wstr_arg!(vm, _format)
    };
    let text = if format.is_empty() {
        format!("{:04}-{:02}-{:02}", parts.year, parts.month, parts.day)
    } else {
        format_date(&parts, &format)
    };
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] GetDateFormatW time=0x{time_ptr:08X} fmt={format:?} -> {text:?} (y={} m={} d={})",
            parts.year,
            parts.month,
            parts.day
        );
    }
    write_utf16(vm, out_ptr, out_len, &text)
}

fn get_time_format_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_locale, _flags, time_ptr, _format, out_ptr, out_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let out_len = out_len as usize;
    let parts = if time_ptr == 0 {
        now_parts()
    } else {
        read_system_time(vm, time_ptr)
    };
    let format = if _format == 0 {
        String::new()
    } else {
        read_wstr_arg!(vm, _format)
    };
    let text = if format.is_empty() {
        format!("{:02}:{:02}:{:02}", parts.hour, parts.minute, parts.second)
    } else {
        format_time(&parts, &format)
    };
    if std::env::var("PE_VM_TRACE_TIME").is_ok() {
        eprintln!(
            "[pe_vm] GetTimeFormatW time=0x{time_ptr:08X} fmt={format:?} -> {text:?} (h={} m={} s={})",
            parts.hour,
            parts.minute,
            parts.second
        );
    }
    write_utf16(vm, out_ptr, out_len, &text)
}

fn format_date(parts: &SystemTimeParts, pattern: &str) -> String {
    let mut out = String::new();
    let bytes = pattern.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    out.push(bytes[i] as char);
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'\'' {
                    i += 1;
                }
            }
            b'y' => {
                let count = consume_run(bytes, i, b'y');
                if count >= 4 {
                    out.push_str(&format!("{:04}", parts.year));
                } else {
                    out.push_str(&format!("{:02}", (parts.year % 100).abs()));
                }
                i += count;
            }
            b'M' => {
                let count = consume_run(bytes, i, b'M');
                if count >= 2 {
                    out.push_str(&format!("{:02}", parts.month));
                } else {
                    out.push_str(&format!("{}", parts.month));
                }
                i += count;
            }
            b'd' => {
                let count = consume_run(bytes, i, b'd');
                if count >= 2 {
                    out.push_str(&format!("{:02}", parts.day));
                } else {
                    out.push_str(&format!("{}", parts.day));
                }
                i += count;
            }
            byte => {
                out.push(byte as char);
                i += 1;
            }
        }
    }
    out
}

fn format_time(parts: &SystemTimeParts, pattern: &str) -> String {
    let mut out = String::new();
    let bytes = pattern.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    out.push(bytes[i] as char);
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'\'' {
                    i += 1;
                }
            }
            b'H' => {
                let count = consume_run(bytes, i, b'H');
                if count >= 2 {
                    out.push_str(&format!("{:02}", parts.hour));
                } else {
                    out.push_str(&format!("{}", parts.hour));
                }
                i += count;
            }
            b'h' => {
                let count = consume_run(bytes, i, b'h');
                let mut hour = parts.hour % 12;
                if hour == 0 {
                    hour = 12;
                }
                if count >= 2 {
                    out.push_str(&format!("{:02}", hour));
                } else {
                    out.push_str(&format!("{}", hour));
                }
                i += count;
            }
            b'm' => {
                let count = consume_run(bytes, i, b'm');
                if count >= 2 {
                    out.push_str(&format!("{:02}", parts.minute));
                } else {
                    out.push_str(&format!("{}", parts.minute));
                }
                i += count;
            }
            b's' => {
                let count = consume_run(bytes, i, b's');
                if count >= 2 {
                    out.push_str(&format!("{:02}", parts.second));
                } else {
                    out.push_str(&format!("{}", parts.second));
                }
                i += count;
            }
            b't' => {
                let count = consume_run(bytes, i, b't');
                let is_pm = parts.hour >= 12;
                let marker = if count >= 2 {
                    if is_pm { "PM" } else { "AM" }
                } else if is_pm {
                    "P"
                } else {
                    "A"
                };
                out.push_str(marker);
                i += count;
            }
            byte => {
                out.push(byte as char);
                i += 1;
            }
        }
    }
    out
}

fn consume_run(bytes: &[u8], start: usize, byte: u8) -> usize {
    let mut count = 0usize;
    let mut idx = start;
    while idx < bytes.len() && bytes[idx] == byte {
        count += 1;
        idx += 1;
    }
    count.max(1)
}
