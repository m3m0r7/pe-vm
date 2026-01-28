//! Low-level I/O for MSVCR100.dll (minimal subset used by the VM).

use crate::vm::Vm;

const DLL: &str = "MSVCR100.dll";
const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5;
const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4;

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

fn open_with_flags(vm: &mut Vm, path: &str, oflag: u32) -> Result<u32, u32> {
    if path.is_empty() {
        return Err(22); // EINVAL
    }
    let access = oflag & 0x3;
    let readable = access != 0x1; // not O_WRONLY
    let writable = access != 0x0; // not O_RDONLY
    let create = (oflag & 0x100) != 0 || (oflag & 0x200) != 0;
    let truncate = (oflag & 0x200) != 0;
    let append = (oflag & 0x8) != 0;
    match vm.file_open(path, readable, writable, create, truncate) {
        Ok(handle) => {
            if append {
                let _ = vm.file_seek(handle, 0, 2);
            }
            Ok(handle)
        }
        Err(_) => Err(2), // ENOENT
    }
}

fn get_osfhandle_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (fd,) = vm_args!(vm, stack_ptr; u32);
    match fd {
        0 => STD_INPUT_HANDLE,
        1 => STD_OUTPUT_HANDLE,
        2 => STD_ERROR_HANDLE,
        _ => fd,
    }
}

fn open_osfhandle_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, _flags) = vm_args!(vm, stack_ptr; u32, u32);
    match handle {
        STD_INPUT_HANDLE => 0,
        STD_OUTPUT_HANDLE => 1,
        STD_ERROR_HANDLE => 2,
        _ => handle,
    }
}

fn stat_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, stat_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    let path = read_c_string(vm, path_ptr);
    let exists = vm.file_exists(&path);
    if stat_ptr != 0 {
        let _ = vm.memset(stat_ptr, 0, 64);
    }
    if exists {
        0
    } else {
        u32::MAX
    }
}

fn open_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // int _open(const char *path, int oflag, int pmode)
    let (path_ptr, oflag, _pmode) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let path = read_c_string(vm, path_ptr);
    let result = open_with_flags(vm, &path, oflag).unwrap_or(u32::MAX);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] _open path={path:?} oflag=0x{oflag:08X} -> 0x{result:08X}"
        );
    }
    result
}

fn wopen_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, oflag, _pmode) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let result = open_with_flags(vm, &path, oflag).unwrap_or(u32::MAX);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] _wopen path={path:?} oflag=0x{oflag:08X} -> 0x{result:08X}"
        );
    }
    result
}

fn sopen_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, oflag, _shflag, _pmode) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let path = read_c_string(vm, path_ptr);
    let result = open_with_flags(vm, &path, oflag).unwrap_or(u32::MAX);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] _sopen path={path:?} oflag=0x{oflag:08X} -> 0x{result:08X}"
        );
    }
    result
}

fn sopen_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr, path_ptr, oflag, _shflag, _pmode) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, u32::MAX);
    }
    let path = read_c_string(vm, path_ptr);
    let result = match open_with_flags(vm, &path, oflag) {
        Ok(handle) => {
            if out_ptr != 0 {
                let _ = vm.write_u32(out_ptr, handle);
            }
            0
        }
        Err(code) => code,
    };
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] _sopen_s path={path:?} oflag=0x{oflag:08X} -> {result}"
        );
    }
    result
}

fn wsopen_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, oflag, _shflag, _pmode) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let result = open_with_flags(vm, &path, oflag).unwrap_or(u32::MAX);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] _wsopen path={path:?} oflag=0x{oflag:08X} -> 0x{result:08X}"
        );
    }
    result
}

fn wsopen_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr, path_ptr, oflag, _shflag, _pmode) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, u32::MAX);
    }
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let result = match open_with_flags(vm, &path, oflag) {
        Ok(handle) => {
            if out_ptr != 0 {
                let _ = vm.write_u32(out_ptr, handle);
            }
            0
        }
        Err(code) => code,
    };
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!(
            "[pe_vm] _wsopen_s path={path:?} oflag=0x{oflag:08X} -> {result}"
        );
    }
    result
}

fn creat_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, _pmode) = vm_args!(vm, stack_ptr; u32, u32);
    let path = read_c_string(vm, path_ptr);
    let oflag = 0x100 | 0x200 | 0x1; // O_CREAT | O_TRUNC | O_WRONLY
    let result = open_with_flags(vm, &path, oflag).unwrap_or(u32::MAX);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] _creat path={path:?} -> 0x{result:08X}");
    }
    result
}

fn wcreat_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, _pmode) = vm_args!(vm, stack_ptr; u32, u32);
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    let oflag = 0x100 | 0x200 | 0x1; // O_CREAT | O_TRUNC | O_WRONLY
    let result = open_with_flags(vm, &path, oflag).unwrap_or(u32::MAX);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_FILE").is_ok() {
        eprintln!("[pe_vm] _wcreat path={path:?} -> 0x{result:08X}");
    }
    result
}

fn close_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if handle <= 2 {
        return 0;
    }
    if vm.file_close(handle) {
        0
    } else {
        u32::MAX
    }
}

fn read_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buf_ptr, count) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if count == 0 {
        return 0;
    }
    if handle == 0 {
        return 0;
    }
    let Some(bytes) = vm.file_read(handle, count as usize) else {
        return u32::MAX;
    };
    let _ = vm.write_bytes(buf_ptr, &bytes);
    bytes.len() as u32
}

fn write_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buf_ptr, count) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if count == 0 {
        return 0;
    }
    let mut data = Vec::with_capacity(count as usize);
    for i in 0..count {
        data.push(vm.read_u8(buf_ptr.wrapping_add(i)).unwrap_or(0));
    }
    if handle == 1 || handle == 2 {
        vm.write_stdout(&String::from_utf8_lossy(&data));
        return count;
    }
    vm.file_write(handle, &data).unwrap_or(0) as u32
}

fn lseek_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, offset, origin) = vm_args!(vm, stack_ptr; u32, i32, u32);
    match vm.file_seek(handle, offset as i64, origin) {
        Some(pos) => pos as u32,
        None => u32::MAX,
    }
}

fn lseeki64_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let handle = vm.read_u32(stack_ptr.wrapping_add(4)).unwrap_or(0);
    let offset = vm.read_u64(stack_ptr.wrapping_add(8)).unwrap_or(0) as i64;
    let origin = vm.read_u32(stack_ptr.wrapping_add(16)).unwrap_or(0);
    match vm.file_seek(handle, offset, origin) {
        Some(pos) => {
            vm.regs.edx = (pos >> 32) as u32;
            pos as u32
        }
        None => {
            vm.regs.edx = u32::MAX;
            u32::MAX
        }
    }
}

fn tell_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    vm.file_handles
        .get(&handle)
        .map(|f| f.cursor as u32)
        .unwrap_or(u32::MAX)
}

fn telli64_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    let pos = vm.file_handles.get(&handle).map(|f| f.cursor as u64);
    match pos {
        Some(value) => {
            vm.regs.edx = (value >> 32) as u32;
            value as u32
        }
        None => {
            vm.regs.edx = u32::MAX;
            u32::MAX
        }
    }
}

fn access_common(vm: &mut Vm, path: &str, _mode: i32, errno_style: bool) -> u32 {
    if path.is_empty() {
        return if errno_style { 22 } else { u32::MAX };
    }
    if vm.file_exists(path) {
        0
    } else if errno_style {
        2 // ENOENT
    } else {
        u32::MAX
    }
}

fn access_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, mode) = vm_args!(vm, stack_ptr; u32, i32);
    let path = read_c_string(vm, path_ptr);
    access_common(vm, &path, mode, false)
}

fn access_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, mode) = vm_args!(vm, stack_ptr; u32, i32);
    let path = read_c_string(vm, path_ptr);
    access_common(vm, &path, mode, true)
}

fn waccess_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, mode) = vm_args!(vm, stack_ptr; u32, i32);
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    access_common(vm, &path, mode, false)
}

fn waccess_s_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (path_ptr, mode) = vm_args!(vm, stack_ptr; u32, i32);
    let path = read_wide_or_utf16le_str!(vm, path_ptr);
    access_common(vm, &path, mode, true)
}
define_stub_fn!(DLL, dup_impl, 0);
define_stub_fn!(DLL, dup2_impl, 0);
define_stub_fn!(DLL, eof_impl, 0);
define_stub_fn!(DLL, commit_impl, 0);
define_stub_fn!(DLL, chsize_impl, 0);
define_stub_fn!(DLL, chsize_s_impl, 0);
define_stub_fn!(DLL, filelength_impl, 0);
define_stub_fn!(DLL, filelengthi64_impl, 0);
define_stub_fn!(DLL, locking_impl, 0);
define_stub_fn!(DLL, isatty_impl, 0);
define_stub_fn!(DLL, setmode_impl, 0);
define_stub_fn!(DLL, umask_impl, 0);
define_stub_fn!(DLL, umask_s_impl, 0);
define_stub_fn!(DLL, unlink_impl, 0);
define_stub_fn!(DLL, wunlink_impl, 0);
define_stub_fn!(DLL, chmod_impl, 0);
define_stub_fn!(DLL, wchmod_impl, 0);
define_stub_fn!(DLL, mktemp_impl, 0);
define_stub_fn!(DLL, mktemp_s_impl, 0);
define_stub_fn!(DLL, wmktemp_impl, 0);
define_stub_fn!(DLL, wmktemp_s_impl, 0);
define_stub_fn!(DLL, pipe_impl, 0);
define_stub_fn!(DLL, getcwd_impl, 0);
define_stub_fn!(DLL, wgetcwd_impl, 0);
define_stub_fn!(DLL, getdcwd_impl, 0);
define_stub_fn!(DLL, wgetdcwd_impl, 0);
define_stub_fn!(DLL, getdcwd_nolock_impl, 0);
define_stub_fn!(DLL, wgetdcwd_nolock_impl, 0);
define_stub_fn!(DLL, chdir_impl, 0);
define_stub_fn!(DLL, wchdir_impl, 0);
define_stub_fn!(DLL, mkdir_impl, 0);
define_stub_fn!(DLL, wmkdir_impl, 0);
define_stub_fn!(DLL, rmdir_impl, 0);
define_stub_fn!(DLL, wrmdir_impl, 0);
define_stub_fn!(DLL, getdrive_impl, 0);
define_stub_fn!(DLL, chdrive_impl, 0);

// File find
define_stub_fn!(DLL, findfirst32_impl, 0);
define_stub_fn!(DLL, findfirst32i64_impl, 0);
define_stub_fn!(DLL, findfirst64_impl, 0);
define_stub_fn!(DLL, findfirst64i32_impl, 0);
define_stub_fn!(DLL, findnext32_impl, 0);
define_stub_fn!(DLL, findnext32i64_impl, 0);
define_stub_fn!(DLL, findnext64_impl, 0);
define_stub_fn!(DLL, findnext64i32_impl, 0);
define_stub_fn!(DLL, findclose_impl, 0);
define_stub_fn!(DLL, wfindfirst32_impl, 0);
define_stub_fn!(DLL, wfindfirst32i64_impl, 0);
define_stub_fn!(DLL, wfindfirst64_impl, 0);
define_stub_fn!(DLL, wfindfirst64i32_impl, 0);
define_stub_fn!(DLL, wfindnext32_impl, 0);
define_stub_fn!(DLL, wfindnext32i64_impl, 0);
define_stub_fn!(DLL, wfindnext64_impl, 0);
define_stub_fn!(DLL, wfindnext64i32_impl, 0);

// File stat
define_stub_fn!(DLL, stat32_impl, 0);
define_stub_fn!(DLL, stat32i64_impl, 0);
define_stub_fn!(DLL, stat64_impl, 0);
define_stub_fn!(DLL, stat64i32_impl, 0);
define_stub_fn!(DLL, wstat32_impl, 0);
define_stub_fn!(DLL, wstat32i64_impl, 0);
define_stub_fn!(DLL, wstat64_impl, 0);
define_stub_fn!(DLL, wstat64i32_impl, 0);
define_stub_fn!(DLL, fstat32_impl, 0);
define_stub_fn!(DLL, fstat32i64_impl, 0);
define_stub_fn!(DLL, fstat64_impl, 0);
define_stub_fn!(DLL, fstat64i32_impl, 0);

// Pioinfo
define_stub_fn!(DLL, pioinfo, 0);
define_stub_fn!(DLL, badioinfo, 0);

pub fn register(vm: &mut Vm) {
    // Low-level file I/O
    vm.register_import(DLL, "_get_osfhandle", get_osfhandle_impl);
    vm.register_import(DLL, "_open_osfhandle", open_osfhandle_impl);
    vm.register_import(DLL, "_open", open_impl);
    vm.register_import(DLL, "_wopen", wopen_impl);
    vm.register_import(DLL, "_sopen", sopen_impl);
    vm.register_import(DLL, "_sopen_s", sopen_s_impl);
    vm.register_import(DLL, "_wsopen", wsopen_impl);
    vm.register_import(DLL, "_wsopen_s", wsopen_s_impl);
    vm.register_import(DLL, "_creat", creat_impl);
    vm.register_import(DLL, "_wcreat", wcreat_impl);
    vm.register_import(DLL, "_close", close_impl);
    vm.register_import(DLL, "_read", read_impl);
    vm.register_import(DLL, "_write", write_impl);
    vm.register_import(DLL, "_lseek", lseek_impl);
    vm.register_import(DLL, "_lseeki64", lseeki64_impl);
    vm.register_import(DLL, "_tell", tell_impl);
    vm.register_import(DLL, "_telli64", telli64_impl);
    vm.register_import(DLL, "_dup", dup_impl);
    vm.register_import(DLL, "_dup2", dup2_impl);
    vm.register_import(DLL, "_eof", eof_impl);
    vm.register_import(DLL, "_commit", commit_impl);
    vm.register_import(DLL, "_chsize", chsize_impl);
    vm.register_import(DLL, "_chsize_s", chsize_s_impl);
    vm.register_import(DLL, "_filelength", filelength_impl);
    vm.register_import(DLL, "_filelengthi64", filelengthi64_impl);
    vm.register_import(DLL, "_locking", locking_impl);
    vm.register_import(DLL, "_isatty", isatty_impl);
    vm.register_import(DLL, "_setmode", setmode_impl);
    vm.register_import(DLL, "_umask", umask_impl);
    vm.register_import(DLL, "_umask_s", umask_s_impl);
    vm.register_import(DLL, "_unlink", unlink_impl);
    vm.register_import(DLL, "_wunlink", wunlink_impl);
    vm.register_import(DLL, "_access", access_impl);
    vm.register_import(DLL, "_access_s", access_s_impl);
    vm.register_import(DLL, "_waccess", waccess_impl);
    vm.register_import(DLL, "_waccess_s", waccess_s_impl);
    vm.register_import(DLL, "_chmod", chmod_impl);
    vm.register_import(DLL, "_wchmod", wchmod_impl);
    vm.register_import(DLL, "_mktemp", mktemp_impl);
    vm.register_import(DLL, "_mktemp_s", mktemp_s_impl);
    vm.register_import(DLL, "_wmktemp", wmktemp_impl);
    vm.register_import(DLL, "_wmktemp_s", wmktemp_s_impl);
    vm.register_import(DLL, "_pipe", pipe_impl);
    vm.register_import(DLL, "_getcwd", getcwd_impl);
    vm.register_import(DLL, "_wgetcwd", wgetcwd_impl);
    vm.register_import(DLL, "_getdcwd", getdcwd_impl);
    vm.register_import(DLL, "_wgetdcwd", wgetdcwd_impl);
    vm.register_import(DLL, "_getdcwd_nolock", getdcwd_nolock_impl);
    vm.register_import(DLL, "_wgetdcwd_nolock", wgetdcwd_nolock_impl);
    vm.register_import(DLL, "_chdir", chdir_impl);
    vm.register_import(DLL, "_wchdir", wchdir_impl);
    vm.register_import(DLL, "_mkdir", mkdir_impl);
    vm.register_import(DLL, "_wmkdir", wmkdir_impl);
    vm.register_import(DLL, "_rmdir", rmdir_impl);
    vm.register_import(DLL, "_wrmdir", wrmdir_impl);
    vm.register_import(DLL, "_getdrive", getdrive_impl);
    vm.register_import(DLL, "_chdrive", chdrive_impl);

    vm.register_import(DLL, "_stat", stat_impl);

    // File find
    vm.register_import(DLL, "_findfirst32", findfirst32_impl);
    vm.register_import(DLL, "_findfirst32i64", findfirst32i64_impl);
    vm.register_import(DLL, "_findfirst64", findfirst64_impl);
    vm.register_import(DLL, "_findfirst64i32", findfirst64i32_impl);
    vm.register_import(DLL, "_findnext32", findnext32_impl);
    vm.register_import(DLL, "_findnext32i64", findnext32i64_impl);
    vm.register_import(DLL, "_findnext64", findnext64_impl);
    vm.register_import(DLL, "_findnext64i32", findnext64i32_impl);
    vm.register_import(DLL, "_findclose", findclose_impl);
    vm.register_import(DLL, "_wfindfirst32", wfindfirst32_impl);
    vm.register_import(DLL, "_wfindfirst32i64", wfindfirst32i64_impl);
    vm.register_import(DLL, "_wfindfirst64", wfindfirst64_impl);
    vm.register_import(DLL, "_wfindfirst64i32", wfindfirst64i32_impl);
    vm.register_import(DLL, "_wfindnext32", wfindnext32_impl);
    vm.register_import(DLL, "_wfindnext32i64", wfindnext32i64_impl);
    vm.register_import(DLL, "_wfindnext64", wfindnext64_impl);
    vm.register_import(DLL, "_wfindnext64i32", wfindnext64i32_impl);

    // File stat
    vm.register_import(DLL, "_stat32", stat32_impl);
    vm.register_import(DLL, "_stat32i64", stat32i64_impl);
    vm.register_import(DLL, "_stat64", stat64_impl);
    vm.register_import(DLL, "_stat64i32", stat64i32_impl);
    vm.register_import(DLL, "_wstat32", wstat32_impl);
    vm.register_import(DLL, "_wstat32i64", wstat32i64_impl);
    vm.register_import(DLL, "_wstat64", wstat64_impl);
    vm.register_import(DLL, "_wstat64i32", wstat64i32_impl);
    vm.register_import(DLL, "_fstat32", fstat32_impl);
    vm.register_import(DLL, "_fstat32i64", fstat32i64_impl);
    vm.register_import(DLL, "_fstat64", fstat64_impl);
    vm.register_import(DLL, "_fstat64i32", fstat64i32_impl);

    // Internal pioinfo
    vm.register_import(DLL, "__pioinfo", pioinfo);
    vm.register_import(DLL, "__badioinfo", badioinfo);
}
