//! Process/thread function stubs for MSVCR100.dll.
#![allow(dead_code, non_snake_case)]

use crate::vm::Vm;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const DLL: &str = "MSVCR100.dll";

fn command_line(vm: &Vm) -> String {
    vm.env_value("PE_VM_COMMAND_LINE")
        .or_else(|| vm.env_value("PE_VM_CMDLINE"))
        .map(|value| value.to_string())
        .unwrap_or_else(|| "pe_vm.exe".to_string())
}

fn alloc_string_a(vm: &mut Vm, value: &str) -> u32 {
    let mut bytes = value.as_bytes().to_vec();
    bytes.push(0);
    vm.alloc_bytes(&bytes, 1).unwrap_or(0)
}

fn alloc_string_w(vm: &mut Vm, value: &str) -> u32 {
    let mut utf16: Vec<u16> = value.encode_utf16().collect();
    utf16.push(0);
    let mut bytes = Vec::with_capacity(utf16.len() * 2);
    for unit in utf16 {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    vm.alloc_bytes(&bytes, 2).unwrap_or(0)
}

fn alloc_u32_ptr(vm: &mut Vm, value: u32) -> u32 {
    vm.alloc_bytes(&value.to_le_bytes(), 4).unwrap_or(0)
}

fn build_argv_a(vm: &mut Vm) -> (usize, u32) {
    let line = command_line(vm);
    let args = parse_command_line(&line);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] __argv (A) line={line:?} args={args:?}");
    }
    let mut argv_ptrs = Vec::with_capacity(args.len().saturating_add(1));
    for arg in args.iter() {
        let ptr = alloc_string_a(vm, arg);
        argv_ptrs.push(ptr);
    }
    argv_ptrs.push(0);
    let mut argv_bytes = Vec::with_capacity(argv_ptrs.len() * 4);
    for ptr in argv_ptrs {
        argv_bytes.extend_from_slice(&ptr.to_le_bytes());
    }
    let argv_ptr = vm.alloc_bytes(&argv_bytes, 4).unwrap_or(0);
    (args.len(), argv_ptr)
}

fn build_argv_w(vm: &mut Vm) -> (usize, u32) {
    let line = command_line(vm);
    let args = parse_command_line(&line);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] __argv (W) line={line:?} args={args:?}");
    }
    let mut argv_ptrs = Vec::with_capacity(args.len().saturating_add(1));
    for arg in args.iter() {
        let ptr = alloc_string_w(vm, arg);
        argv_ptrs.push(ptr);
    }
    argv_ptrs.push(0);
    let mut argv_bytes = Vec::with_capacity(argv_ptrs.len() * 4);
    for ptr in argv_ptrs {
        argv_bytes.extend_from_slice(&ptr.to_le_bytes());
    }
    let argv_ptr = vm.alloc_bytes(&argv_bytes, 4).unwrap_or(0);
    (args.len(), argv_ptr)
}

fn program_path(vm: &Vm) -> String {
    vm.image_path()
        .map(|value| value.to_string())
        .unwrap_or_else(|| vm.default_module_path())
}

// Process functions
fn getpid_impl(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.process_id()
}
define_stub_fn!(DLL, execl_impl, 0);
define_stub_fn!(DLL, execle_impl, 0);
define_stub_fn!(DLL, execlp_impl, 0);
define_stub_fn!(DLL, execlpe_impl, 0);
define_stub_fn!(DLL, execv_impl, 0);
define_stub_fn!(DLL, execve_impl, 0);
define_stub_fn!(DLL, execvp_impl, 0);
define_stub_fn!(DLL, execvpe_impl, 0);
define_stub_fn!(DLL, wexecl_impl, 0);
define_stub_fn!(DLL, wexecle_impl, 0);
define_stub_fn!(DLL, wexeclp_impl, 0);
define_stub_fn!(DLL, wexeclpe_impl, 0);
define_stub_fn!(DLL, wexecv_impl, 0);
define_stub_fn!(DLL, wexecve_impl, 0);
define_stub_fn!(DLL, wexecvp_impl, 0);
define_stub_fn!(DLL, wexecvpe_impl, 0);
define_stub_fn!(DLL, spawnl_impl, 0);
define_stub_fn!(DLL, spawnle_impl, 0);
define_stub_fn!(DLL, spawnlp_impl, 0);
define_stub_fn!(DLL, spawnlpe_impl, 0);
define_stub_fn!(DLL, spawnv_impl, 0);
define_stub_fn!(DLL, spawnve_impl, 0);
define_stub_fn!(DLL, spawnvp_impl, 0);
define_stub_fn!(DLL, spawnvpe_impl, 0);
define_stub_fn!(DLL, wspawnl_impl, 0);
define_stub_fn!(DLL, wspawnle_impl, 0);
define_stub_fn!(DLL, wspawnlp_impl, 0);
define_stub_fn!(DLL, wspawnlpe_impl, 0);
define_stub_fn!(DLL, wspawnv_impl, 0);
define_stub_fn!(DLL, wspawnve_impl, 0);
define_stub_fn!(DLL, wspawnvp_impl, 0);
define_stub_fn!(DLL, wspawnvpe_impl, 0);
define_stub_fn!(DLL, cwait_impl, 0);
define_stub_fn!(DLL, popen_impl, 0);
define_stub_fn!(DLL, wpopen_impl, 0);
define_stub_fn!(DLL, pclose_impl, 0);
define_stub_fn!(DLL, loaddll_impl, 0);
define_stub_fn!(DLL, unloaddll_impl, 0);
define_stub_fn!(DLL, getdllprocaddr_impl, 0);
define_stub_fn!(DLL, beep_impl, 0);
define_stub_fn!(DLL, sleep_impl, 0);

// Thread functions
fn beginthread_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (start, stack_size, arg) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if start == 0 {
        if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
            eprintln!(
                "[pe_vm] _beginthread ignored (start=0) stack_size=0x{stack_size:08X} arg=0x{arg:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        return 0;
    }
    if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
        eprintln!(
            "[pe_vm] _beginthread start=0x{start:08X} stack_size=0x{stack_size:08X} arg=0x{arg:08X} eip=0x{:08X}",
            vm.eip()
        );
    }
    vm.queue_thread(start, arg, stack_size, false)
}

fn beginthreadex_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (security, stack_size, start, arg, init_flag, thread_id_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    if start == 0 {
        if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
            eprintln!(
                "[pe_vm] _beginthreadex ignored (start=0) security=0x{security:08X} stack_size=0x{stack_size:08X} arg=0x{arg:08X} flags=0x{init_flag:08X} thread_id_ptr=0x{thread_id_ptr:08X} eip=0x{:08X}",
                vm.eip()
            );
        }
        return 0;
    }
    if std::env::var("PE_VM_TRACE_THREADS").is_ok() {
        eprintln!(
            "[pe_vm] _beginthreadex start=0x{start:08X} security=0x{security:08X} stack_size=0x{stack_size:08X} arg=0x{arg:08X} flags=0x{init_flag:08X} thread_id_ptr=0x{thread_id_ptr:08X} eip=0x{:08X}",
            vm.eip()
        );
    }
    let suspended = (init_flag & 0x00000004) != 0;
    let handle = vm.queue_thread(start, arg, stack_size, suspended);
    if thread_id_ptr != 0 {
        let _ = vm.write_u32(thread_id_ptr, handle);
    }
    handle
}
fn endthread_impl(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.regs.eax = 0;
    vm.regs.eip = 0;
    0
}

fn endthreadex_impl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (exit_code,) = vm_args!(vm, stack_ptr; u32);
    vm.regs.eax = exit_code;
    vm.regs.eip = 0;
    exit_code
}
fn threadhandle_impl(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.thread_id()
}

fn threadid_impl(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.thread_id()
}

// Global variables
fn argc(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (argc, _) = build_argv_a(vm);
    argc as u32
}

fn argv(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_, argv_ptr) = build_argv_a(vm);
    argv_ptr
}

fn wargv(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_, argv_ptr) = build_argv_w(vm);
    argv_ptr
}

fn environ(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_u32_ptr(vm, 0)
}

fn wenviron(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_u32_ptr(vm, 0)
}

fn pgmptr(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let path = program_path(vm);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] _pgmptr: {path}");
    }
    alloc_string_a(vm, &path)
}

fn wpgmptr(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let path = program_path(vm);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] _wpgmptr: {path}");
    }
    alloc_string_w(vm, &path)
}

fn acmdln(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let line = command_line(vm);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] _acmdln: {line}");
    }
    alloc_string_a(vm, &line)
}

fn wcmdln(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let line = command_line(vm);
    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] _wcmdln: {line}");
    }
    alloc_string_w(vm, &line)
}

fn p_argc(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (argc, _) = build_argv_a(vm);
    alloc_u32_ptr(vm, argc as u32)
}

fn p_argv(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_, argv_ptr) = build_argv_a(vm);
    alloc_u32_ptr(vm, argv_ptr)
}

fn p_wargv(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_, argv_ptr) = build_argv_w(vm);
    alloc_u32_ptr(vm, argv_ptr)
}

fn p_environ(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let env_ptr = environ(vm, 0);
    alloc_u32_ptr(vm, env_ptr)
}

fn p_wenviron(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let env_ptr = wenviron(vm, 0);
    alloc_u32_ptr(vm, env_ptr)
}

fn p_pgmptr(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let ptr = pgmptr(vm, 0);
    alloc_u32_ptr(vm, ptr)
}

fn p_wpgmptr(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let ptr = wpgmptr(vm, 0);
    alloc_u32_ptr(vm, ptr)
}

fn p_acmdln(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let ptr = acmdln(vm, 0);
    alloc_u32_ptr(vm, ptr)
}

fn p_wcmdln(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let ptr = wcmdln(vm, 0);
    alloc_u32_ptr(vm, ptr)
}

define_stub_fn!(DLL, initenv, 0);
define_stub_fn!(DLL, winitenv, 0);
fn commode(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.alloc_bytes(&0u32.to_le_bytes(), 4).unwrap_or(0)
}

fn fmode(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.alloc_bytes(&0u32.to_le_bytes(), 4).unwrap_or(0)
}

fn p_commode(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let ptr = commode(vm, 0);
    alloc_u32_ptr(vm, ptr)
}

fn p_fmode(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let ptr = fmode(vm, 0);
    alloc_u32_ptr(vm, ptr)
}

fn p_mb_cur_max(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    alloc_u32_ptr(vm, 1)
}
define_stub_fn!(DLL, osplatform, 0);
define_stub_fn!(DLL, osver, 0);
define_stub_fn!(DLL, winver, 0);
define_stub_fn!(DLL, winmajor, 0);
define_stub_fn!(DLL, winminor, 0);
fn set_app_type(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}
fn set_flsgetvalue(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn fls_getvalue(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (index,) = vm_args!(vm, stack_ptr; u32);
    vm.tls_get(index)
}

fn fls_setvalue(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (index, value) = vm_args!(vm, stack_ptr; u32, u32);
    if vm.tls_set(index, value) {
        1
    } else {
        0
    }
}

fn get_flsindex(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    crt_tls_index(vm)
}

fn get_tlsindex(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    crt_tls_index(vm)
}

fn crt_tls_index(vm: &mut Vm) -> u32 {
    static TLS_INDEX: OnceLock<Mutex<HashMap<usize, u32>>> = OnceLock::new();
    let key = vm as *const Vm as usize;
    let mut guard = TLS_INDEX
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("crt tls index");
    if let Some(index) = guard.get(&key) {
        return *index;
    }
    let index = vm.tls_alloc();
    guard.insert(key, index);
    index
}
fn getmainargs(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (argc_ptr, argv_ptr_ptr, env_ptr, _expand, _startup) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let (argc, argv_ptr) = build_argv_a(vm);
    if std::env::var("PE_VM_TRACE").is_ok() {
        let ret_addr = vm.read_u32(stack_ptr).unwrap_or(0);
        eprintln!("[pe_vm] __getmainargs argc={argc} argv=0x{argv_ptr:08X}");
        eprintln!("[pe_vm] __getmainargs return_eip=0x{ret_addr:08X}");
    }
    if argc_ptr != 0 {
        let _ = vm.write_u32(argc_ptr, argc as u32);
    }
    if argv_ptr_ptr != 0 {
        let _ = vm.write_u32(argv_ptr_ptr, argv_ptr);
    }
    if env_ptr != 0 {
        let _ = vm.write_u32(env_ptr, 0);
    }
    0
}

fn wgetmainargs(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (argc_ptr, argv_ptr_ptr, env_ptr, _expand, _startup) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let (argc, argv_ptr) = build_argv_w(vm);
    if std::env::var("PE_VM_TRACE").is_ok() {
        let ret_addr = vm.read_u32(stack_ptr).unwrap_or(0);
        eprintln!("[pe_vm] __wgetmainargs argc={argc} argv=0x{argv_ptr:08X}");
        eprintln!("[pe_vm] __wgetmainargs return_eip=0x{ret_addr:08X}");
    }
    if argc_ptr != 0 {
        let _ = vm.write_u32(argc_ptr, argc as u32);
    }
    if argv_ptr_ptr != 0 {
        let _ = vm.write_u32(argv_ptr_ptr, argv_ptr);
    }
    if env_ptr != 0 {
        let _ = vm.write_u32(env_ptr, 0);
    }
    0
}

fn parse_command_line(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let chars = line.chars();
    for ch in chars {
        match ch {
            '"' => in_quotes = !in_quotes,
            ' ' | '\t' if !in_quotes => {
                if !current.is_empty() {
                    args.push(current);
                    current = String::new();
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    if args.is_empty() {
        args.push("pe_vm.exe".to_string());
    }
    args
}
define_stub_fn!(DLL, configure_narrow_argv, 0);
define_stub_fn!(DLL, configure_wide_argv, 0);
define_stub_fn!(DLL, crt_rtc_init, 0);
define_stub_fn!(DLL, crt_rtc_initw, 0);
define_stub_fn!(DLL, report_gsfailure, 0);
define_stub_fn!(DLL, get_osplatform, 0);
define_stub_fn!(DLL, get_osver, 0);
define_stub_fn!(DLL, get_winver, 0);
define_stub_fn!(DLL, get_winmajor, 0);
define_stub_fn!(DLL, get_winminor, 0);
define_stub_fn!(DLL, unDName, 0);
define_stub_fn!(DLL, unDNameEx, 0);
define_stub_fn!(DLL, unDNameHelper, 0);

pub fn register(vm: &mut Vm) {
    // Process functions
    vm.register_import(DLL, "_getpid", getpid_impl);
    vm.register_import(DLL, "_execl", execl_impl);
    vm.register_import(DLL, "_execle", execle_impl);
    vm.register_import(DLL, "_execlp", execlp_impl);
    vm.register_import(DLL, "_execlpe", execlpe_impl);
    vm.register_import(DLL, "_execv", execv_impl);
    vm.register_import(DLL, "_execve", execve_impl);
    vm.register_import(DLL, "_execvp", execvp_impl);
    vm.register_import(DLL, "_execvpe", execvpe_impl);
    vm.register_import(DLL, "_wexecl", wexecl_impl);
    vm.register_import(DLL, "_wexecle", wexecle_impl);
    vm.register_import(DLL, "_wexeclp", wexeclp_impl);
    vm.register_import(DLL, "_wexeclpe", wexeclpe_impl);
    vm.register_import(DLL, "_wexecv", wexecv_impl);
    vm.register_import(DLL, "_wexecve", wexecve_impl);
    vm.register_import(DLL, "_wexecvp", wexecvp_impl);
    vm.register_import(DLL, "_wexecvpe", wexecvpe_impl);
    vm.register_import(DLL, "_spawnl", spawnl_impl);
    vm.register_import(DLL, "_spawnle", spawnle_impl);
    vm.register_import(DLL, "_spawnlp", spawnlp_impl);
    vm.register_import(DLL, "_spawnlpe", spawnlpe_impl);
    vm.register_import(DLL, "_spawnv", spawnv_impl);
    vm.register_import(DLL, "_spawnve", spawnve_impl);
    vm.register_import(DLL, "_spawnvp", spawnvp_impl);
    vm.register_import(DLL, "_spawnvpe", spawnvpe_impl);
    vm.register_import(DLL, "_wspawnl", wspawnl_impl);
    vm.register_import(DLL, "_wspawnle", wspawnle_impl);
    vm.register_import(DLL, "_wspawnlp", wspawnlp_impl);
    vm.register_import(DLL, "_wspawnlpe", wspawnlpe_impl);
    vm.register_import(DLL, "_wspawnv", wspawnv_impl);
    vm.register_import(DLL, "_wspawnve", wspawnve_impl);
    vm.register_import(DLL, "_wspawnvp", wspawnvp_impl);
    vm.register_import(DLL, "_wspawnvpe", wspawnvpe_impl);
    vm.register_import(DLL, "_cwait", cwait_impl);
    vm.register_import(DLL, "_popen", popen_impl);
    vm.register_import(DLL, "_wpopen", wpopen_impl);
    vm.register_import(DLL, "_pclose", pclose_impl);
    vm.register_import(DLL, "_loaddll", loaddll_impl);
    vm.register_import(DLL, "_unloaddll", unloaddll_impl);
    vm.register_import(DLL, "_getdllprocaddr", getdllprocaddr_impl);
    vm.register_import(DLL, "_beep", beep_impl);
    vm.register_import(DLL, "_sleep", sleep_impl);

    // Thread functions
    vm.register_import(DLL, "_beginthread", beginthread_impl);
    vm.register_import(DLL, "_beginthreadex", beginthreadex_impl);
    vm.register_import(DLL, "_endthread", endthread_impl);
    vm.register_import(DLL, "_endthreadex", endthreadex_impl);
    vm.register_import(DLL, "__threadhandle", threadhandle_impl);
    vm.register_import(DLL, "__threadid", threadid_impl);

    // Global variables
    vm.register_import(DLL, "__argc", argc);
    vm.register_import(DLL, "__argv", argv);
    vm.register_import(DLL, "__wargv", wargv);
    vm.register_import(DLL, "_environ", environ);
    vm.register_import(DLL, "_wenviron", wenviron);
    vm.register_import(DLL, "_pgmptr", pgmptr);
    vm.register_import(DLL, "_wpgmptr", wpgmptr);
    vm.register_import(DLL, "_acmdln", acmdln);
    vm.register_import(DLL, "_wcmdln", wcmdln);
    vm.register_import(DLL, "__initenv", initenv);
    vm.register_import(DLL, "__winitenv", winitenv);
    vm.register_import(DLL, "_commode", commode);
    vm.register_import(DLL, "_fmode", fmode);
    vm.register_import(DLL, "__p___argc", p_argc);
    vm.register_import(DLL, "__p___argv", p_argv);
    vm.register_import(DLL, "__p___wargv", p_wargv);
    vm.register_import(DLL, "__p__environ", p_environ);
    vm.register_import(DLL, "__p__wenviron", p_wenviron);
    vm.register_import(DLL, "__p__pgmptr", p_pgmptr);
    vm.register_import(DLL, "__p__wpgmptr", p_wpgmptr);
    vm.register_import(DLL, "__p__acmdln", p_acmdln);
    vm.register_import(DLL, "__p__wcmdln", p_wcmdln);
    vm.register_import(DLL, "__p___initenv", initenv);
    vm.register_import(DLL, "__p___winitenv", winitenv);
    vm.register_import(DLL, "__p__commode", p_commode);
    vm.register_import(DLL, "__p__fmode", p_fmode);
    vm.register_import(DLL, "__p___mb_cur_max", p_mb_cur_max);
    vm.register_import(DLL, "___fls_getvalue@4", fls_getvalue);
    vm.register_import(DLL, "___fls_setvalue@8", fls_setvalue);
    vm.register_import(DLL, "__set_app_type", set_app_type);
    vm.register_import(DLL, "__set_flsgetvalue", set_flsgetvalue);
    vm.register_import(DLL, "__get_flsindex", get_flsindex);
    vm.register_import(DLL, "__get_tlsindex", get_tlsindex);
    vm.register_import(DLL, "__getmainargs", getmainargs);
    vm.register_import(DLL, "__wgetmainargs", wgetmainargs);
    vm.register_import(DLL, "_configure_narrow_argv", configure_narrow_argv);
    vm.register_import(DLL, "_configure_wide_argv", configure_wide_argv);
    vm.register_import(DLL, "_CRT_RTC_INIT", crt_rtc_init);
    vm.register_import(DLL, "_CRT_RTC_INITW", crt_rtc_initw);
    vm.register_import(DLL, "__report_gsfailure", report_gsfailure);
    vm.register_import(DLL, "_get_osplatform", get_osplatform);
    vm.register_import(DLL, "_get_osver", get_osver);
    vm.register_import(DLL, "_get_winver", get_winver);
    vm.register_import(DLL, "_get_winmajor", get_winmajor);
    vm.register_import(DLL, "_get_winminor", get_winminor);
    vm.register_import(DLL, "__unDName", unDName);
    vm.register_import(DLL, "__unDNameEx", unDNameEx);
    vm.register_import(DLL, "__unDNameHelper", unDNameHelper);
}
