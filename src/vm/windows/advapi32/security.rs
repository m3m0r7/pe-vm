//! ADVAPI32 security/token stubs.

use crate::vm::windows::advapi32::DLL_NAME;
use crate::vm::Vm;

pub(super) fn register(vm: &mut Vm) {
    vm.register_import_stdcall(
        DLL_NAME,
        "OpenThreadToken",
        crate::vm::stdcall_args(4),
        open_thread_token,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetTokenInformation",
        crate::vm::stdcall_args(5),
        get_token_information,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "AllocateAndInitializeSid",
        crate::vm::stdcall_args(11),
        allocate_and_initialize_sid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CopySid",
        crate::vm::stdcall_args(3),
        copy_sid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "GetLengthSid",
        crate::vm::stdcall_args(1),
        get_length_sid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "EqualSid",
        crate::vm::stdcall_args(2),
        equal_sid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "FreeSid",
        crate::vm::stdcall_args(1),
        free_sid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CryptAcquireContextW",
        crate::vm::stdcall_args(5),
        crypt_acquire_context_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CryptGenRandom",
        crate::vm::stdcall_args(3),
        crypt_gen_random,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CryptReleaseContext",
        crate::vm::stdcall_args(2),
        crypt_release_context,
    );
}

fn open_thread_token(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_thread, _access, _open_as_self, token_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if token_ptr != 0 {
        let _ = vm.write_u32(token_ptr, 0);
    }
    0
}

fn get_token_information(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_token, _class, _info_ptr, _info_len, return_len_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if return_len_ptr != 0 {
        let _ = vm.write_u32(return_len_ptr, 0);
    }
    0
}

fn allocate_and_initialize_sid(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (
        _auth,
        _count,
        _sub0,
        _sub1,
        _sub2,
        _sub3,
        _sub4,
        _sub5,
        _sub6,
        _sub7,
        sid_ptr,
    ) = vm_args!(
        vm,
        stack_ptr;
        u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32
    );
    if sid_ptr != 0 {
        let _ = vm.write_u32(sid_ptr, 0);
    }
    0
}

fn copy_sid(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (dest_len, dest_ptr, src_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if dest_ptr == 0 || src_ptr == 0 {
        return 0;
    }
    let len = sid_length(vm, src_ptr);
    if len == 0 || dest_len < len {
        return 0;
    }
    for offset in 0..len {
        let byte = vm.read_u8(src_ptr + offset).unwrap_or(0);
        let _ = vm.write_u8(dest_ptr + offset, byte);
    }
    1
}

fn get_length_sid(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (sid_ptr,) = vm_args!(vm, stack_ptr; u32);
    sid_length(vm, sid_ptr)
}

fn crypt_acquire_context_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (prov_ptr, _container_ptr, _provider_ptr, _prov_type, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if prov_ptr != 0 {
        let handle = next_crypto_handle();
        let _ = vm.write_u32(prov_ptr, handle);
    }
    1
}

fn crypt_gen_random(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_prov, len, buffer_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if buffer_ptr == 0 || len == 0 {
        return 0;
    }
    let mut remaining = len as usize;
    let mut offset = 0u32;
    while remaining > 0 {
        let value = next_crypto_u32();
        for byte in value.to_le_bytes() {
            if remaining == 0 {
                break;
            }
            let _ = vm.write_u8(buffer_ptr + offset, byte);
            offset = offset.wrapping_add(1);
            remaining -= 1;
        }
    }
    1
}

fn crypt_release_context(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_prov, _flags) = vm_args!(_vm, _stack_ptr; u32, u32);
    1
}

fn equal_sid(_vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (sid1, sid2) = vm_args!(_vm, stack_ptr; u32, u32);
    (sid1 != 0 && sid1 == sid2) as u32
}

fn free_sid(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

use std::sync::{Mutex, OnceLock};

fn sid_length(vm: &Vm, sid_ptr: u32) -> u32 {
    if sid_ptr == 0 {
        return 0;
    }
    let count = vm.read_u8(sid_ptr.wrapping_add(1)).unwrap_or(0) as u32;
    8 + count.saturating_mul(4)
}

fn next_crypto_handle() -> u32 {
    static NEXT: OnceLock<Mutex<u32>> = OnceLock::new();
    let mut guard = NEXT.get_or_init(|| Mutex::new(0x9100_0000)).lock().expect("crypto handle");
    let handle = *guard;
    *guard = guard.wrapping_add(1);
    handle
}

fn next_crypto_u32() -> u32 {
    static STATE: OnceLock<Mutex<u64>> = OnceLock::new();
    let mut guard = STATE.get_or_init(|| {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Mutex::new(seed ^ 0xA5A5_5A5A_1234_5678)
    }).lock().expect("crypto rng");
    *guard ^= *guard << 13;
    *guard ^= *guard >> 7;
    *guard ^= *guard << 17;
    (*guard & 0xFFFF_FFFF) as u32
}
