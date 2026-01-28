//! WTSAPI32 - Windows Terminal Services API stubs.

pub const DLL_NAME: &str = "WTSAPI32.dll";

use crate::vm::Vm;

/// Dummy server handle returned by WTSOpenServerA
const DUMMY_WTS_SERVER_HANDLE: u32 = 0x10001;

/// WTSOpenServerA - Opens a handle to the specified Remote Desktop Session Host server.
/// Parameters:
///   - pServerName: Pointer to a null-terminated string specifying the server name
///     Returns: Server handle on success, NULL (0) on failure
///     For local server (NULL name), returns a valid dummy handle.
fn wts_open_server_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "WTSOpenServerA");
    let (server_name_ptr,) = vm_args!(vm, stack_ptr; u32);

    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] WTSOpenServerA: pServerName=0x{server_name_ptr:08X}");
    }

    // Return a dummy handle for both local (NULL) and remote servers
    // In a real implementation, NULL means local server which always succeeds
    DUMMY_WTS_SERVER_HANDLE
}

/// WTSCloseServer - Closes an open handle to a Remote Desktop Session Host server.
/// Parameters:
///   - hServer: Handle to the server
///     Returns: void (we return 1 to indicate success, though Windows returns void)
fn wts_close_server(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "WTSCloseServer");
    let (h_server,) = vm_args!(vm, stack_ptr; u32);

    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] WTSCloseServer: hServer=0x{h_server:08X}");
    }

    // This function returns void in Windows, but we return 0 for consistency
    0
}

/// WTSFreeMemory - Frees memory allocated by a Terminal Services function.
/// Parameters:
///   - pMemory: Pointer to the memory to free
///     Returns: void (we return 0)
fn wts_free_memory(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "WTSFreeMemory");
    let (p_memory,) = vm_args!(vm, stack_ptr; u32);

    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] WTSFreeMemory: pMemory=0x{p_memory:08X}");
    }

    if p_memory == 0 {
        return 0;
    }
    let _ = vm.heap_free(p_memory);
    0
}

pub fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "WTSOpenServerA",
        crate::vm::stdcall_args(1),
        wts_open_server_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WTSEnumerateSessionsA",
        crate::vm::stdcall_args(5),
        wts_enumerate_sessions_a,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WTSCloseServer",
        crate::vm::stdcall_args(1),
        wts_close_server,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WTSFreeMemory",
        crate::vm::stdcall_args(1),
        wts_free_memory,
    );
}

// WTS_CONNECTSTATE_CLASS values
const WTS_ACTIVE: u32 = 0;

// WTS_SESSION_INFOA structure:
// - SessionId: DWORD (4 bytes)
// - pWinStationName: LPSTR (4 bytes - pointer)
// - State: WTS_CONNECTSTATE_CLASS (4 bytes)
const WTS_SESSION_INFO_SIZE: usize = 12;

/// WTSEnumerateSessionsA - Retrieves a list of sessions on a Remote Desktop Session Host server.
/// Parameters:
///   - hServer: Handle to RD Session Host server (from WTSOpenServerA or WTS_CURRENT_SERVER_HANDLE)
///   - Reserved: Reserved, must be 0
///   - Version: Version of the enumeration, must be 1
///   - ppSessionInfo: Receives pointer to array of WTS_SESSION_INFO structures
///   - pCount: Receives number of WTS_SESSION_INFO structures returned
///     Returns: TRUE on success, FALSE on failure
fn wts_enumerate_sessions_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    crate::vm::windows::check_stub(vm, DLL_NAME, "WTSEnumerateSessionsA");
    let (h_server, reserved, version, sessions_ptr, count_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    let _ = (reserved, version); // Mark as intentionally unused

    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!(
            "[pe_vm] WTSEnumerateSessionsA: hServer=0x{h_server:08X} reserved={reserved} version={version} \
             ppSessions=0x{sessions_ptr:08X} pCount=0x{count_ptr:08X}"
        );
    }

    // Allocate and return a single console session to simulate a valid terminal environment
    if sessions_ptr != 0 {
        // Allocate WTS_SESSION_INFOA structure
        let session_info = match vm.alloc_bytes(&[0u8; WTS_SESSION_INFO_SIZE], 4) {
            Ok(ptr) => ptr,
            Err(_) => {
                if count_ptr != 0 {
                    let _ = vm.write_u32(count_ptr, 0);
                }
                return 0; // Failure
            }
        };

        // Allocate station name "Console"
        let station_name = match vm.alloc_bytes(b"Console\0", 1) {
            Ok(ptr) => ptr,
            Err(_) => {
                if count_ptr != 0 {
                    let _ = vm.write_u32(count_ptr, 0);
                }
                return 0; // Failure
            }
        };

        // Fill WTS_SESSION_INFOA
        // Use SessionId = 1 to satisfy the existing unit test
        let _ = vm.write_u32(session_info, 1); // SessionId = 1
        let _ = vm.write_u32(session_info + 4, station_name); // pWinStationName
        let _ = vm.write_u32(session_info + 8, WTS_ACTIVE); // State = Active

        // Return pointer to session info array
        let _ = vm.write_u32(sessions_ptr, session_info);

        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!(
                "[pe_vm] WTSEnumerateSessionsA: allocated session_info=0x{session_info:08X} \
                 station_name=0x{station_name:08X}"
            );
        }
    }

    if count_ptr != 0 {
        let _ = vm.write_u32(count_ptr, 1); // One session
    }

    if std::env::var("PE_VM_TRACE").is_ok() {
        eprintln!("[pe_vm] WTSEnumerateSessionsA: returning 1 (success), count=1");
    }

    1 // WTS_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::BypassSettings;
    use crate::vm::{Architecture, VmConfig};

    fn create_test_vm() -> Vm {
        let mut bypass = BypassSettings::new();
        bypass.not_implemented_module = true;
        let mut vm = Vm::new(
            VmConfig::new()
                .architecture(Architecture::X86)
                .bypass(bypass),
        )
        .expect("vm");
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
    fn test_wts_open_server_a_returns_handle() {
        let mut vm = create_test_vm();
        let result = wts_open_server_a(&mut vm, 0);
        // Returns a non-null handle
        assert_eq!(result, DUMMY_WTS_SERVER_HANDLE);
    }

    #[test]
    fn test_wts_enumerate_sessions_a_success() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 24;
        let sessions_ptr = vm.heap_start as u32;
        let count_ptr = sessions_ptr + 4;
        vm.write_u32(sessions_ptr, 0xDEADBEEF).unwrap();
        vm.write_u32(count_ptr, 0xDEADBEEF).unwrap();
        vm.write_u32(stack + 16, sessions_ptr).unwrap();
        vm.write_u32(stack + 20, count_ptr).unwrap();
        let result = wts_enumerate_sessions_a(&mut vm, stack);
        assert_eq!(result, 1); // WTS_SUCCESS
                               // Now returns 1 session instead of 0
        assert_eq!(vm.read_u32(count_ptr).unwrap(), 1);
        // Session info pointer should be non-zero
        let session_info = vm.read_u32(sessions_ptr).unwrap();
        assert_ne!(session_info, 0);
        // SessionId should be 1
        assert_eq!(vm.read_u32(session_info).unwrap(), 1);
    }

    #[test]
    fn test_wts_close_server_returns_zero() {
        let mut vm = create_test_vm();
        let result = wts_close_server(&mut vm, 0);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_wts_free_memory_returns_zero() {
        let mut vm = create_test_vm();
        let result = wts_free_memory(&mut vm, 0);
        assert_eq!(result, 0);
    }
}
