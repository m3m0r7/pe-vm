//! Kernel32 console and stdio stubs.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::Vm;
use std::sync::atomic::{AtomicU32, Ordering};

const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4;
const ERROR_INVALID_HANDLE: u32 = 6;
static PIPE_COUNTER: AtomicU32 = AtomicU32::new(1);

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "GetConsoleCP",
        crate::vm::stdcall_args(0),
        get_console_cp,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetConsoleOutputCP",
        crate::vm::stdcall_args(0),
        get_console_output_cp,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetConsoleMode",
        crate::vm::stdcall_args(2),
        get_console_mode,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetConsoleMode",
        crate::vm::stdcall_args(2),
        set_console_mode,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AllocConsole",
        crate::vm::stdcall_args(0),
        alloc_console,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetStdHandle",
        crate::vm::stdcall_args(1),
        get_std_handle,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetStdHandle",
        crate::vm::stdcall_args(2),
        set_std_handle,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReadConsoleA",
        crate::vm::stdcall_args(5),
        read_console_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReadConsoleW",
        crate::vm::stdcall_args(5),
        read_console_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReadConsoleInputA",
        crate::vm::stdcall_args(4),
        read_console_input_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReadConsoleInputW",
        crate::vm::stdcall_args(4),
        read_console_input_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PeekConsoleInputA",
        crate::vm::stdcall_args(4),
        peek_console_input_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetNumberOfConsoleInputEvents",
        crate::vm::stdcall_args(2),
        get_number_of_console_input_events,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetConsoleCtrlHandler",
        crate::vm::stdcall_args(2),
        set_console_ctrl_handler,
    );
    vm.register_import_stdcall(DLL_NAME, "ReadFile", crate::vm::stdcall_args(5), read_file);
    vm.register_import_stdcall(
        DLL_NAME,
        "WriteConsoleA",
        crate::vm::stdcall_args(5),
        write_console_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WriteConsoleW",
        crate::vm::stdcall_args(5),
        write_console_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WriteFile",
        crate::vm::stdcall_args(5),
        write_file,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreatePipe",
        crate::vm::stdcall_args(4),
        create_pipe,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "PeekNamedPipe",
        crate::vm::stdcall_args(6),
        peek_named_pipe,
    );
}

fn get_console_cp(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    65001
}

fn get_console_output_cp(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    65001
}

fn get_console_mode(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, out) = vm_args!(vm, stack_ptr; u32, u32);
    if out != 0 {
        let _ = vm.write_u32(out, 0);
    }
    1
}

fn set_console_mode(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_std_handle(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (n_std_handle,) = vm_args!(vm, stack_ptr; u32);
    n_std_handle
}

fn set_std_handle(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn alloc_console(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn read_console_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, _, chars_read, _) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if chars_read != 0 {
        let _ = vm.write_u32(chars_read, 0);
    }
    1
}

fn read_console_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, _, chars_read, _) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if chars_read != 0 {
        let _ = vm.write_u32(chars_read, 0);
    }
    1
}

fn read_console_input_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _buffer, _count, read_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if read_ptr != 0 {
        let _ = vm.write_u32(read_ptr, 0);
    }
    1
}

fn read_console_input_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _buffer, _count, read_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if read_ptr != 0 {
        let _ = vm.write_u32(read_ptr, 0);
    }
    1
}

fn peek_console_input_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _buffer, _count, read_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if read_ptr != 0 {
        let _ = vm.write_u32(read_ptr, 0);
    }
    1
}

fn get_number_of_console_input_events(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    1
}

fn set_console_ctrl_handler(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn read_file(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buffer, count, bytes_read, overlapped) =
        vm_args!(vm, stack_ptr; u32, u32, usize, u32, u32);
    let mut status = 0;
    match handle {
        STD_INPUT_HANDLE => {
            if bytes_read != 0 {
                let _ = vm.write_u32(bytes_read, 0);
            }
            status = 1;
        }
        STD_OUTPUT_HANDLE | STD_ERROR_HANDLE => {
            vm.set_last_error(ERROR_INVALID_HANDLE);
            if bytes_read != 0 {
                let _ = vm.write_u32(bytes_read, 0);
            }
        }
        _ => {
            let bytes = if overlapped != 0 {
                let offset_low = vm.read_u32(overlapped.wrapping_add(8)).unwrap_or(0);
                let offset_high = vm.read_u32(overlapped.wrapping_add(12)).unwrap_or(0);
                let offset = ((offset_high as u64) << 32) | (offset_low as u64);
                let saved = vm.file_handles.get(&handle).map(|file| file.cursor);
                if !(offset_low == 0xFFFF_FFFF && offset_high == 0xFFFF_FFFF) {
                    let _ = vm.file_seek(handle, offset as i64, 0);
                }
                let bytes = vm.file_read(handle, count);
                if let Some(saved) = saved {
                    if let Some(file) = vm.file_handles.get_mut(&handle) {
                        file.cursor = saved;
                    }
                }
                bytes
            } else {
                vm.file_read(handle, count)
            };
            if let Some(bytes) = bytes {
                if buffer != 0 {
                    let _ = vm.write_bytes(buffer, &bytes);
                }
                if bytes_read != 0 {
                    let _ = vm.write_u32(bytes_read, bytes.len() as u32);
                }
                if overlapped != 0 {
                    let _ = vm.write_u32(overlapped, 0);
                    let _ = vm.write_u32(overlapped.wrapping_add(4), bytes.len() as u32);
                    let event = vm.read_u32(overlapped.wrapping_add(16)).unwrap_or(0);
                    if let Some(event) = vm.event_handles.get_mut(&event) {
                        event.signaled = true;
                    }
                }
                status = 1;
            } else {
                vm.set_last_error(ERROR_INVALID_HANDLE);
                if bytes_read != 0 {
                    let _ = vm.write_u32(bytes_read, 0);
                }
            }
        }
    }
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        let logged = if bytes_read != 0 {
            vm.read_u32(bytes_read).unwrap_or(0)
        } else {
            0
        };
        let path = vm
            .file_handles
            .get(&handle)
            .map(|file| file.path.as_str())
            .unwrap_or("");
        let ret = vm
            .read_u32(stack_ptr)
            .ok()
            .map(|addr| format!(" ret=0x{addr:08X}"))
            .unwrap_or_default();
        let ov = if overlapped != 0 {
            format!(" ov=0x{overlapped:08X}")
        } else {
            String::new()
        };
        eprintln!(
            "[pe_vm] ReadFile: handle=0x{handle:08X} buffer=0x{buffer:08X} count={count} status={status} bytes={logged} path={path}{ret}{ov}"
        );
    }
    status
}

fn write_console_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, buffer, count, written, _) = vm_args!(vm, stack_ptr; u32, u32, usize, u32, u32);
    if buffer != 0 && count > 0 {
        let bytes = read_bytes(vm, buffer, count);
        vm.write_stdout(&String::from_utf8_lossy(&bytes));
        if written != 0 {
            let _ = vm.write_u32(written, count as u32);
        }
    }
    1
}

fn write_console_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, buffer, count, written, _) = vm_args!(vm, stack_ptr; u32, u32, usize, u32, u32);
    if buffer != 0 && count > 0 {
        let text = read_wstr_len!(vm, buffer, count);
        vm.write_stdout(&text);
        if written != 0 {
            let _ = vm.write_u32(written, count as u32);
        }
    }
    1
}

fn write_file(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buffer, count, written, overlapped) =
        vm_args!(vm, stack_ptr; u32, u32, usize, u32, u32);
    if buffer == 0 || count == 0 {
        if written != 0 {
            let _ = vm.write_u32(written, 0);
        }
        return 1;
    }
    let bytes = read_bytes(vm, buffer, count);
    let status = match handle {
        STD_OUTPUT_HANDLE | STD_ERROR_HANDLE => {
            vm.write_stdout(&String::from_utf8_lossy(&bytes));
            if written != 0 {
                let _ = vm.write_u32(written, count as u32);
            }
            1
        }
        STD_INPUT_HANDLE => {
            vm.set_last_error(ERROR_INVALID_HANDLE);
            if written != 0 {
                let _ = vm.write_u32(written, 0);
            }
            0
        }
        _ => {
            let write_result = if overlapped != 0 {
                let offset_low = vm.read_u32(overlapped.wrapping_add(8)).unwrap_or(0);
                let offset_high = vm.read_u32(overlapped.wrapping_add(12)).unwrap_or(0);
                let offset = ((offset_high as u64) << 32) | (offset_low as u64);
                let saved = vm.file_handles.get(&handle).map(|file| file.cursor);
                if !(offset_low == 0xFFFF_FFFF && offset_high == 0xFFFF_FFFF) {
                    let _ = vm.file_seek(handle, offset as i64, 0);
                }
                let result = vm.file_write(handle, &bytes);
                if let Some(saved) = saved {
                    if let Some(file) = vm.file_handles.get_mut(&handle) {
                        file.cursor = saved;
                    }
                }
                result
            } else {
                vm.file_write(handle, &bytes)
            };
            match write_result {
                Some(wrote) => {
                    if written != 0 {
                        let _ = vm.write_u32(written, wrote as u32);
                    }
                    if overlapped != 0 {
                        let _ = vm.write_u32(overlapped, 0);
                        let _ = vm.write_u32(overlapped.wrapping_add(4), wrote as u32);
                        let event = vm.read_u32(overlapped.wrapping_add(16)).unwrap_or(0);
                        if let Some(event) = vm.event_handles.get_mut(&event) {
                            event.signaled = true;
                        }
                    }
                    1
                }
                None => {
                    vm.set_last_error(ERROR_INVALID_HANDLE);
                    if written != 0 {
                        let _ = vm.write_u32(written, 0);
                    }
                    0
                }
            }
        }
    };
    if std::env::var("PE_VM_TRACE").is_ok() {
        let logged = if written != 0 {
            vm.read_u32(written).unwrap_or(0)
        } else {
            0
        };
        let ov = if overlapped != 0 {
            format!(" ov=0x{overlapped:08X}")
        } else {
            String::new()
        };
        eprintln!(
            "[pe_vm] WriteFile: handle=0x{handle:08X} buffer=0x{buffer:08X} count={count} status={status} bytes={logged}{ov}"
        );
    }
    status
}

fn create_pipe(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (read_ptr, write_ptr, _attrs, _size) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if read_ptr == 0 || write_ptr == 0 {
        return 0;
    }
    let id = PIPE_COUNTER.fetch_add(1, Ordering::Relaxed).max(1);
    let base = vm.default_temp_dir();
    let guest_path = format!("{base}\\pe_vm_pipe_{id}");
    let read_handle = vm.file_open(&guest_path, true, false, true, false).ok();
    let write_handle = vm.file_open(&guest_path, false, true, true, false).ok();
    let Some(read_handle) = read_handle else {
        return 0;
    };
    let Some(write_handle) = write_handle else {
        return 0;
    };
    let _ = vm.write_u32(read_ptr, read_handle);
    let _ = vm.write_u32(write_ptr, write_handle);
    1
}

fn peek_named_pipe(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buffer, buffer_len, bytes_read_ptr, bytes_avail_ptr, bytes_left_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let mut available = 0u32;
    if let Some(file) = vm.file_handles.get(&handle) {
        if let Some(data) = vm.virtual_files.get(&file.path) {
            available = data.len().saturating_sub(file.cursor) as u32;
        }
    }
    if buffer != 0 && buffer_len > 0 {
        let count = available.min(buffer_len);
        if count > 0 {
            let _ = vm.write_u8(buffer, 0);
        }
        if bytes_read_ptr != 0 {
            let _ = vm.write_u32(bytes_read_ptr, 0);
        }
    } else if bytes_read_ptr != 0 {
        let _ = vm.write_u32(bytes_read_ptr, 0);
    }
    if bytes_avail_ptr != 0 {
        let _ = vm.write_u32(bytes_avail_ptr, available);
    }
    if bytes_left_ptr != 0 {
        let _ = vm.write_u32(bytes_left_ptr, 0);
    }
    1
}

fn read_bytes(vm: &Vm, addr: u32, len: usize) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(len);
    for offset in 0..len {
        let value = vm.read_u8(addr.wrapping_add(offset as u32)).unwrap_or(0);
        bytes.push(value);
    }
    bytes
}
