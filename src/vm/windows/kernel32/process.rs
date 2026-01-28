//! Kernel32 process-related stubs.

use crate::vm::windows::kernel32::DLL_NAME;
use crate::vm::Vm;
use crate::vm::state::EventHandle;

fn exit_process(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (exit_code,) = vm_args!(vm, stack_ptr; u32);
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!(
            "[pe_vm] ExitProcess code={exit_code} at eip=0x{:08X}",
            vm.eip()
        );
    }
    let _ = vm.write_u32(stack_ptr, 0);
    exit_code
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "IsDebuggerPresent",
        crate::vm::stdcall_args(0),
        is_debugger_present,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrentProcessId",
        crate::vm::stdcall_args(0),
        get_current_process_id,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetStartupInfoA",
        crate::vm::stdcall_args(1),
        get_startup_info_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetStartupInfoW",
        crate::vm::stdcall_args(1),
        get_startup_info_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "IsProcessorFeaturePresent",
        crate::vm::stdcall_args(1),
        is_processor_feature_present,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrentThreadId",
        crate::vm::stdcall_args(0),
        get_current_thread_id,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "TerminateProcess",
        crate::vm::stdcall_args(2),
        terminate_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetCurrentProcess",
        crate::vm::stdcall_args(0),
        get_current_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetSystemInfo",
        crate::vm::stdcall_args(1),
        get_system_info,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetNativeSystemInfo",
        crate::vm::stdcall_args(1),
        get_native_system_info,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "IsWow64Process",
        crate::vm::stdcall_args(2),
        is_wow64_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ExitProcess",
        crate::vm::stdcall_args(1),
        exit_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateProcessA",
        crate::vm::stdcall_args(10),
        create_process_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateProcessW",
        crate::vm::stdcall_args(10),
        create_process_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetExitCodeProcess",
        crate::vm::stdcall_args(2),
        get_exit_code_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DuplicateHandle",
        crate::vm::stdcall_args(7),
        duplicate_handle,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetProcessAffinityMask",
        crate::vm::stdcall_args(3),
        get_process_affinity_mask,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetProcessAffinityMask",
        crate::vm::stdcall_args(2),
        set_process_affinity_mask,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetNumaHighestNodeNumber",
        crate::vm::stdcall_args(1),
        get_numa_highest_node_number,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RtlCaptureStackBackTrace",
        crate::vm::stdcall_args(4),
        rtl_capture_stack_back_trace,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenProcess",
        crate::vm::stdcall_args(3),
        open_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReadProcessMemory",
        crate::vm::stdcall_args(5),
        read_process_memory,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ProcessIdToSessionId",
        crate::vm::stdcall_args(2),
        process_id_to_session_id,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateToolhelp32Snapshot",
        crate::vm::stdcall_args(2),
        create_toolhelp32_snapshot,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "Process32First",
        crate::vm::stdcall_args(2),
        process32_first,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "Process32Next",
        crate::vm::stdcall_args(2),
        process32_next,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OutputDebugStringW",
        crate::vm::stdcall_args(1),
        output_debug_string_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OutputDebugStringA",
        crate::vm::stdcall_args(1),
        output_debug_string_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "SetHandleCount",
        crate::vm::stdcall_args(1),
        set_handle_count,
    );
}

fn is_debugger_present(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn get_current_process_id(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.process_id()
}

fn get_current_thread_id(vm: &mut Vm, _stack_ptr: u32) -> u32 {
    vm.thread_id()
}

fn alloc_signaled_event(vm: &mut Vm) -> u32 {
    let handle = vm.event_next_handle;
    vm.event_next_handle = vm.event_next_handle.wrapping_add(1);
    vm.event_handles.insert(
        handle,
        EventHandle {
            manual_reset: true,
            signaled: true,
            name: None,
        },
    );
    handle
}

fn create_process_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (
        app_ptr,
        cmd_ptr,
        _proc_attr,
        _thread_attr,
        inherit_handles,
        creation_flags,
        _env_ptr,
        dir_ptr,
        _startup_info_ptr,
        proc_info_ptr,
    ) = vm_args!(
        vm,
        stack_ptr;
        u32, u32, u32, u32, u32, u32, u32, u32, u32, u32
    );
    let app = read_str_arg!(vm, app_ptr);
    let cmd = read_str_arg!(vm, cmd_ptr);
    let dir = read_str_arg!(vm, dir_ptr);
    if std::env::var("PE_VM_TRACE_PROC").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] CreateProcessA app={app:?} cmd={cmd:?} dir={dir:?} inherit={} flags=0x{creation_flags:08X} proc_info=0x{proc_info_ptr:08X}",
            inherit_handles
        );
    }
    if std::env::var("PE_VM_FAKE_CREATE_PROCESS").is_err() {
        return 0;
    }
    let process_handle = alloc_signaled_event(vm);
    let thread_handle = alloc_signaled_event(vm);
    if proc_info_ptr != 0 {
        let _ = vm.write_u32(proc_info_ptr, process_handle);
        let _ = vm.write_u32(proc_info_ptr.wrapping_add(4), thread_handle);
        let _ = vm.write_u32(proc_info_ptr.wrapping_add(8), process_handle);
        let _ = vm.write_u32(proc_info_ptr.wrapping_add(12), thread_handle);
    }
    vm.set_last_error(0);
    1
}

fn create_process_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (
        app_ptr,
        cmd_ptr,
        _proc_attr,
        _thread_attr,
        inherit_handles,
        creation_flags,
        _env_ptr,
        dir_ptr,
        _startup_info_ptr,
        proc_info_ptr,
    ) = vm_args!(
        vm,
        stack_ptr;
        u32, u32, u32, u32, u32, u32, u32, u32, u32, u32
    );
    let app = read_wstr_arg!(vm, app_ptr);
    let cmd = read_wstr_arg!(vm, cmd_ptr);
    let dir = read_wstr_arg!(vm, dir_ptr);
    if std::env::var("PE_VM_TRACE_PROC").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] CreateProcessW app={app:?} cmd={cmd:?} dir={dir:?} inherit={} flags=0x{creation_flags:08X} proc_info=0x{proc_info_ptr:08X}",
            inherit_handles
        );
    }
    if std::env::var("PE_VM_FAKE_CREATE_PROCESS").is_err() {
        return 0;
    }
    let process_handle = alloc_signaled_event(vm);
    let thread_handle = alloc_signaled_event(vm);
    if proc_info_ptr != 0 {
        let _ = vm.write_u32(proc_info_ptr, process_handle);
        let _ = vm.write_u32(proc_info_ptr.wrapping_add(4), thread_handle);
        let _ = vm.write_u32(proc_info_ptr.wrapping_add(8), process_handle);
        let _ = vm.write_u32(proc_info_ptr.wrapping_add(12), thread_handle);
    }
    vm.set_last_error(0);
    1
}

fn get_exit_code_process(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0x103);
    }
    1
}

fn duplicate_handle(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_src_proc, src_handle, _dst_proc, target_ptr, _access, _inherit, _options) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    if target_ptr != 0 {
        let _ = vm.write_u32(target_ptr, src_handle);
    }
    1
}

fn get_process_affinity_mask(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, proc_ptr, sys_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if proc_ptr != 0 {
        let _ = vm.write_u32(proc_ptr, 1);
    }
    if sys_ptr != 0 {
        let _ = vm.write_u32(sys_ptr, 1);
    }
    1
}

fn set_process_affinity_mask(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn get_numa_highest_node_number(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    1
}

fn rtl_capture_stack_back_trace(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_skip, _capture, _out_ptr, hash_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if hash_ptr != 0 {
        let _ = vm.write_u32(hash_ptr, 0);
    }
    0
}

fn open_process(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_access, _inherit, _pid) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let handle = alloc_signaled_event(vm);
    vm.set_last_error(0);
    handle
}

fn read_process_memory(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_process, base_ptr, buffer_ptr, size, read_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if base_ptr == 0 || buffer_ptr == 0 {
        if read_ptr != 0 {
            let _ = vm.write_u32(read_ptr, 0);
        }
        return 0;
    }
    let size = size as usize;
    for offset in 0..size {
        let byte = vm.read_u8(base_ptr.wrapping_add(offset as u32)).unwrap_or(0);
        let _ = vm.write_u8(buffer_ptr.wrapping_add(offset as u32), byte);
    }
    if read_ptr != 0 {
        let _ = vm.write_u32(read_ptr, size as u32);
    }
    1
}

fn process_id_to_session_id(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_pid, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 1);
    }
    vm.set_last_error(0);
    1
}

fn create_toolhelp32_snapshot(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_flags, _pid) = vm_args!(vm, stack_ptr; u32, u32);
    let handle = alloc_signaled_event(vm);
    vm.set_last_error(0);
    handle
}

fn process32_first(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_snapshot, entry_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if entry_ptr != 0 {
        let _ = vm.write_u32(entry_ptr, 296);
        let _ = vm.write_u32(entry_ptr.wrapping_add(8), 1);
        let _ = vm.write_bytes(entry_ptr.wrapping_add(36), b"pe_vm.exe\0");
    }
    vm.set_last_error(0);
    1
}

fn process32_next(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_snapshot, _entry_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    vm.set_last_error(0);
    0
}

fn output_debug_string_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr != 0 && std::env::var("PE_VM_TRACE_DEBUGSTR").is_ok() {
        let text = read_wstr_arg!(vm, ptr);
        if !text.is_empty() {
            eprintln!("[pe_vm] OutputDebugStringW: {text}");
        }
    }
    0
}

fn output_debug_string_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(vm, stack_ptr; u32);
    if ptr != 0 && std::env::var("PE_VM_TRACE_DEBUGSTR").is_ok() {
        let text = read_str_arg!(vm, ptr);
        if !text.is_empty() {
            eprintln!("[pe_vm] OutputDebugStringA: {text}");
        }
    }
    0
}

// Processor feature constants from winnt.h
const PF_FLOATING_POINT_PRECISION_ERRATA: u32 = 0;
const PF_FLOATING_POINT_EMULATED: u32 = 1;
const PF_COMPARE_EXCHANGE_DOUBLE: u32 = 2;
const PF_MMX_INSTRUCTIONS_AVAILABLE: u32 = 3;
const PF_XMMI_INSTRUCTIONS_AVAILABLE: u32 = 6; // SSE
const PF_3DNOW_INSTRUCTIONS_AVAILABLE: u32 = 7;
const PF_RDTSC_INSTRUCTION_AVAILABLE: u32 = 8;
const PF_PAE_ENABLED: u32 = 9;
const PF_XMMI64_INSTRUCTIONS_AVAILABLE: u32 = 10; // SSE2
const PF_NX_ENABLED: u32 = 12;
const PF_SSE3_INSTRUCTIONS_AVAILABLE: u32 = 13;
const PF_COMPARE_EXCHANGE128: u32 = 14;
const PF_FASTFAIL_AVAILABLE: u32 = 23;

/// `IsProcessorFeaturePresent` checks if a processor feature is available.
///
/// Signature: BOOL WINAPI IsProcessorFeaturePresent(DWORD ProcessorFeature)
///
/// We emulate an x86 processor with common features enabled.
fn is_processor_feature_present(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (feature,) = vm_args!(vm, stack_ptr; u32);

    let result = match feature {
        PF_FLOATING_POINT_PRECISION_ERRATA => 0, // No Pentium FP bug
        PF_FLOATING_POINT_EMULATED => 0,         // Hardware FP available
        PF_COMPARE_EXCHANGE_DOUBLE => 0,         // CMPXCHG8B not emulated
        PF_MMX_INSTRUCTIONS_AVAILABLE => 0,      // MMX not emulated
        PF_XMMI_INSTRUCTIONS_AVAILABLE => 0,     // SSE not fully emulated
        PF_3DNOW_INSTRUCTIONS_AVAILABLE => 0,    // No 3DNow! (AMD only)
        PF_RDTSC_INSTRUCTION_AVAILABLE => 0,     // RDTSC not emulated
        PF_PAE_ENABLED => 0,                     // PAE not enabled in our VM
        PF_XMMI64_INSTRUCTIONS_AVAILABLE => 0,   // SSE2 not emulated
        PF_NX_ENABLED => 0,                      // NX/DEP not enforced in our VM
        PF_SSE3_INSTRUCTIONS_AVAILABLE => 0,     // SSE3 not emulated
        PF_COMPARE_EXCHANGE128 => 0,             // Not on 32-bit
        PF_FASTFAIL_AVAILABLE => 0,              // __fastfail not emulated
        _ => 0,                                  // Unknown feature
    };

    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] IsProcessorFeaturePresent(feature={}) -> {}",
            feature, result
        );
    }

    result
}

fn get_startup_info_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (info,) = vm_args!(vm, stack_ptr; u32);
    if info != 0 {
        let _ = vm.write_bytes(info, &[0u8; 68]);
        let _ = vm.write_u32(info, 68);
    }
    0
}

fn get_startup_info_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (info,) = vm_args!(vm, stack_ptr; u32);
    if info != 0 {
        let _ = vm.write_bytes(info, &[0u8; 68]);
        let _ = vm.write_u32(info, 68);
    }
    0
}

fn set_handle_count(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (count,) = vm_args!(vm, stack_ptr; u32);
    count
}

fn terminate_process(vm: &mut Vm, stack_ptr: u32) -> u32 {
    if std::env::var("PE_VM_TRACE_IMPORTS").is_ok() {
        eprintln!("[pe_vm] TerminateProcess at eip=0x{:08X}", vm.eip());
    }
    let _ = vm.write_u32(stack_ptr, 0);
    1
}

fn get_current_process(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0xFFFF_FFFF
}

fn get_system_info(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (info_ptr,) = vm_args!(vm, stack_ptr; u32);
    if info_ptr == 0 {
        return 0;
    }
    let _ = vm.write_u16(info_ptr, 0);
    let _ = vm.write_u16(info_ptr + 2, 0);
    let _ = vm.write_u32(info_ptr + 4, 0x1000);
    let _ = vm.write_u32(info_ptr + 8, 0x0001_0000);
    let _ = vm.write_u32(info_ptr + 12, 0x7FFF_0000);
    let _ = vm.write_u32(info_ptr + 16, 1);
    let _ = vm.write_u32(info_ptr + 20, 1);
    let _ = vm.write_u32(info_ptr + 24, 0x0000_0586);
    let _ = vm.write_u32(info_ptr + 28, 0x0001_0000);
    let _ = vm.write_u16(info_ptr + 32, 6);
    let _ = vm.write_u16(info_ptr + 34, 0);
    0
}

fn get_native_system_info(vm: &mut Vm, stack_ptr: u32) -> u32 {
    get_system_info(vm, stack_ptr)
}

fn is_wow64_process(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, wow64_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if wow64_ptr != 0 {
        let _ = vm.write_u32(wow64_ptr, 0);
    }
    vm.set_last_error(0);
    1
}
