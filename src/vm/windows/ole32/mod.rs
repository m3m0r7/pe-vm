//! Minimal OLE32 stubs for COM hosting.

pub const DLL_NAME: &str = "ole32.dll";

mod stream;

use crate::vm::windows::com::object::vtable_fn;
use crate::vm::windows::com::runtime::instance::{create_instance_with_iid, detect_thiscall};
use crate::vm::windows::com::runtime::loader;
use crate::vm::windows::{get_registry, registry::RegistryValue};
use crate::vm::{Value, Vm, VmError};

use super::guid::{format_guid, parse_guid};

const S_OK: u32 = 0;
const E_INVALIDARG: u32 = 0x8007_0057;
const E_NOTIMPL: u32 = 0x8000_4001;
const E_NOINTERFACE: u32 = 0x8000_4002;
const CLASS_E_CLASSNOTAVAILABLE: u32 = 0x8004_0111;
const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;
const CO_E_CLASSSTRING: u32 = 0x8004_010F;
const CLSCTX_INPROC_SERVER: u32 = 0x0000_0001;
const IID_ICLASSFACTORY: &str = "{00000001-0000-0000-C000-000000000046}";

pub fn register(vm: &mut Vm) {
    stream::register_stream_imports(vm);
    vm.register_import_stdcall(
        DLL_NAME,
        "CLSIDFromString",
        crate::vm::stdcall_args(2),
        clsid_from_string,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CLSIDFromProgID",
        crate::vm::stdcall_args(2),
        clsid_from_progid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "StringFromGUID2",
        crate::vm::stdcall_args(3),
        string_from_guid2,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoCreateInstance",
        crate::vm::stdcall_args(5),
        co_create_instance,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoGetClassObject",
        crate::vm::stdcall_args(5),
        co_get_class_object,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoTaskMemAlloc",
        crate::vm::stdcall_args(1),
        co_task_mem_alloc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoTaskMemRealloc",
        crate::vm::stdcall_args(2),
        co_task_mem_realloc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoTaskMemFree",
        crate::vm::stdcall_args(1),
        co_task_mem_free,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoInitialize",
        crate::vm::stdcall_args(1),
        co_initialize,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoUninitialize",
        crate::vm::stdcall_args(0),
        co_uninitialize,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoRegisterClassObject",
        crate::vm::stdcall_args(5),
        co_register_class_object,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoRevokeClassObject",
        crate::vm::stdcall_args(1),
        co_revoke_class_object,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoResumeClassObjects",
        crate::vm::stdcall_args(0),
        co_resume_class_objects,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoAddRefServerProcess",
        crate::vm::stdcall_args(0),
        co_add_ref_server_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoReleaseServerProcess",
        crate::vm::stdcall_args(0),
        co_release_server_process,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateDataAdviseHolder",
        crate::vm::stdcall_args(1),
        create_data_advise_holder,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReadClassStm",
        crate::vm::stdcall_args(2),
        read_class_stm,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WriteClassStm",
        crate::vm::stdcall_args(2),
        write_class_stm,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleInitialize",
        crate::vm::stdcall_args(1),
        ole_initialize,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleUninitialize",
        crate::vm::stdcall_args(0),
        ole_uninitialize,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleSaveToStream",
        crate::vm::stdcall_args(2),
        ole_save_to_stream,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleLockRunning",
        crate::vm::stdcall_args(3),
        ole_lock_running,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateOleAdviseHolder",
        crate::vm::stdcall_args(1),
        create_ole_advise_holder,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleRegGetUserType",
        crate::vm::stdcall_args(3),
        ole_reg_get_user_type,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleRegGetMiscStatus",
        crate::vm::stdcall_args(3),
        ole_reg_get_misc_status,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleRegEnumVerbs",
        crate::vm::stdcall_args(2),
        ole_reg_enum_verbs,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CreateStreamOnHGlobal",
        crate::vm::stdcall_args(3),
        create_stream_on_hglobal,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoCreateGuid",
        crate::vm::stdcall_args(1),
        co_create_guid,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoGetMalloc",
        crate::vm::stdcall_args(2),
        co_get_malloc,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "CoLockObjectExternal",
        crate::vm::stdcall_args(3),
        co_lock_object_external,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "DoDragDrop",
        crate::vm::stdcall_args(4),
        do_drag_drop,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleFlushClipboard",
        crate::vm::stdcall_args(0),
        ole_flush_clipboard,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleGetClipboard",
        crate::vm::stdcall_args(1),
        ole_get_clipboard,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleIsCurrentClipboard",
        crate::vm::stdcall_args(1),
        ole_is_current_clipboard,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "OleSetClipboard",
        crate::vm::stdcall_args(1),
        ole_set_clipboard,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RegisterDragDrop",
        crate::vm::stdcall_args(2),
        register_drag_drop,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ReleaseStgMedium",
        crate::vm::stdcall_args(1),
        release_stg_medium,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "RevokeDragDrop",
        crate::vm::stdcall_args(1),
        revoke_drag_drop,
    );
}

// CLSIDFromString(lpsz, pclsid)
fn clsid_from_string(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (str_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if str_ptr == 0 || out_ptr == 0 {
        return E_INVALIDARG;
    }
    let text = read_utf16_z(vm, str_ptr).unwrap_or_default();
    let text = String::from_utf16_lossy(&text);
    let Some(bytes) = parse_guid(&text) else {
        return CO_E_CLASSSTRING;
    };
    if vm.write_bytes(out_ptr, &bytes).is_err() {
        return E_INVALIDARG;
    }
    S_OK
}

// CLSIDFromProgID(lpszProgID, pclsid)
fn clsid_from_progid(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (progid_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if progid_ptr == 0 || out_ptr == 0 {
        return E_INVALIDARG;
    }
    let progid = read_utf16_z(vm, progid_ptr).unwrap_or_default();
    let progid = String::from_utf16_lossy(&progid);
    let Some(registry) = get_registry(vm) else {
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let key = format!(r"HKCR\{progid}\CLSID");
    let clsid = match registry.get(&key) {
        Ok(Some(RegistryValue::String(value))) => value,
        _ => return CLASS_E_CLASSNOTAVAILABLE,
    };
    let Some(bytes) = parse_guid(clsid) else {
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    if vm.write_bytes(out_ptr, &bytes).is_err() {
        return E_INVALIDARG;
    }
    S_OK
}

// StringFromGUID2(rguid, lpsz, cchMax)
fn string_from_guid2(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (guid_ptr, out_ptr, max_len) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let max_len = max_len as usize;
    if guid_ptr == 0 || out_ptr == 0 || max_len == 0 {
        return 0;
    }
    let guid = match read_guid(vm, guid_ptr) {
        Ok(value) => value,
        Err(_) => return 0,
    };
    let text = format_guid(&guid);
    let utf16: Vec<u16> = text.encode_utf16().collect();
    if utf16.len() + 1 > max_len {
        return 0;
    }
    for (i, unit) in utf16.iter().enumerate() {
        let _ = vm.write_u16(out_ptr + (i as u32) * 2, *unit);
    }
    let _ = vm.write_u16(out_ptr + (utf16.len() as u32) * 2, 0);
    (utf16.len() + 1) as u32
}

// CoCreateInstance(...)
fn co_create_instance(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (clsid_ptr, outer, clsctx, riid_ptr, out_ptr) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    if clsid_ptr == 0 || riid_ptr == 0 || out_ptr == 0 {
        if out_ptr != 0 {
            let _ = _vm.write_u32(out_ptr, 0);
        }
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    if outer != 0 {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_NOAGGREGATION;
    }
    if clsctx != 0 && (clsctx & CLSCTX_INPROC_SERVER) == 0 {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let clsid = match read_guid(_vm, clsid_ptr) {
        Ok(value) => format_guid(&value),
        Err(_) => return E_INVALIDARG,
    };
    let (_, dll_path, _host_path) = match loader::resolve_inproc_path(_vm, &clsid) {
        Ok(value) => value,
        Err(_) => {
            let _ = _vm.write_u32(out_ptr, 0);
            return CLASS_E_CLASSNOTAVAILABLE;
        }
    };
    let module_base = match _vm.load_module_from_path(&dll_path) {
        Ok(base) => base,
        Err(_) => {
            let _ = _vm.write_u32(out_ptr, 0);
            return CLASS_E_CLASSNOTAVAILABLE;
        }
    };
    let Some(module) = _vm.module_by_handle(module_base) else {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let Some(rva) = module.pe.export_rva("DllGetClassObject") else {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let entry = module_base.wrapping_add(rva);
    let mut iid_factory_ptr = 0u32;
    let mut factory_out = 0u32;
    let mut class_factory = 0u32;
    let result = (|| -> Result<u32, u32> {
        let Some(iid_factory_bytes) = parse_guid(IID_ICLASSFACTORY) else {
            let _ = _vm.write_u32(out_ptr, 0);
            return Err(E_INVALIDARG);
        };
        iid_factory_ptr = match _vm.alloc_bytes(&iid_factory_bytes, 4) {
            Ok(ptr) => ptr,
            Err(_) => {
                let _ = _vm.write_u32(out_ptr, 0);
                return Err(E_INVALIDARG);
            }
        };
        factory_out = match _vm.alloc_bytes(&[0u8; 4], 4) {
            Ok(ptr) => ptr,
            Err(_) => {
                let _ = _vm.write_u32(out_ptr, 0);
                return Err(E_INVALIDARG);
            }
        };
        let hr = match _vm.execute_at_with_stack(
            entry,
            &[
                Value::U32(clsid_ptr),
                Value::U32(iid_factory_ptr),
                Value::U32(factory_out),
            ],
        ) {
            Ok(value) => value,
            Err(_) => {
                let _ = _vm.write_u32(out_ptr, 0);
                return Err(CLASS_E_CLASSNOTAVAILABLE);
            }
        };
        if hr != 0 {
            let _ = _vm.write_u32(out_ptr, 0);
            return Err(hr);
        }
        class_factory = _vm.read_u32(factory_out).unwrap_or(0);
        if class_factory == 0 {
            let _ = _vm.write_u32(out_ptr, 0);
            return Err(CLASS_E_CLASSNOTAVAILABLE);
        }
        let create_instance = match vtable_fn(_vm, class_factory, 3) {
            Ok(ptr) => ptr,
            Err(_) => {
                let _ = _vm.write_u32(out_ptr, 0);
                return Err(CLASS_E_CLASSNOTAVAILABLE);
            }
        };
        let create_thiscall = detect_thiscall(_vm, create_instance);
        let riid = match read_guid(_vm, riid_ptr) {
            Ok(value) => format_guid(&value),
            Err(_) => {
                let _ = _vm.write_u32(out_ptr, 0);
                return Err(E_INVALIDARG);
            }
        };
        let (hr, instance_ptr) = match create_instance_with_iid(
            _vm,
            create_instance,
            class_factory,
            &riid,
            create_thiscall,
        ) {
            Ok(value) => value,
            Err(err) => {
                let _ = _vm.write_u32(out_ptr, 0);
                return Err(match err {
                    VmError::Com(code) => code,
                    _ => CLASS_E_CLASSNOTAVAILABLE,
                });
            }
        };
        if hr != 0 || instance_ptr == 0 {
            let _ = _vm.write_u32(out_ptr, 0);
            return Err(if hr != 0 { hr } else { E_NOINTERFACE });
        }
        let _ = _vm.write_u32(out_ptr, instance_ptr);
        Ok(S_OK)
    })();
    free_if_heap(_vm, iid_factory_ptr);
    free_if_heap(_vm, factory_out);
    if class_factory != 0 {
        release_interface(_vm, class_factory);
    }
    match result {
        Ok(code) => code,
        Err(code) => code,
    }
}

// CoGetClassObject(...)
fn co_get_class_object(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (clsid_ptr, clsctx, _server_info, riid_ptr, out_ptr) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    if clsid_ptr == 0 || riid_ptr == 0 || out_ptr == 0 {
        if out_ptr != 0 {
            let _ = _vm.write_u32(out_ptr, 0);
        }
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    if clsctx != 0 && (clsctx & CLSCTX_INPROC_SERVER) == 0 {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let clsid = match read_guid(_vm, clsid_ptr) {
        Ok(value) => format_guid(&value),
        Err(_) => return E_INVALIDARG,
    };
    let (_, dll_path, _host_path) = match loader::resolve_inproc_path(_vm, &clsid) {
        Ok(value) => value,
        Err(_) => {
            let _ = _vm.write_u32(out_ptr, 0);
            return CLASS_E_CLASSNOTAVAILABLE;
        }
    };
    let module_base = match _vm.load_module_from_path(&dll_path) {
        Ok(base) => base,
        Err(_) => {
            let _ = _vm.write_u32(out_ptr, 0);
            return CLASS_E_CLASSNOTAVAILABLE;
        }
    };
    let Some(module) = _vm.module_by_handle(module_base) else {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let Some(rva) = module.pe.export_rva("DllGetClassObject") else {
        let _ = _vm.write_u32(out_ptr, 0);
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let entry = module_base.wrapping_add(rva);
    match _vm.execute_at_with_stack(
        entry,
        &[Value::U32(clsid_ptr), Value::U32(riid_ptr), Value::U32(out_ptr)],
    ) {
        Ok(value) => value,
        Err(_) => {
            let _ = _vm.write_u32(out_ptr, 0);
            CLASS_E_CLASSNOTAVAILABLE
        }
    }
}

// CoTaskMemAlloc(size)
fn co_task_mem_alloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (size,) = vm_args!(vm, stack_ptr; u32);
    vm.heap_alloc(size as usize)
}

// CoTaskMemRealloc(ptr, size)
fn co_task_mem_realloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (ptr, size) = vm_args!(vm, stack_ptr; u32, u32);
    vm.heap_realloc(ptr, size as usize)
}

// CoTaskMemFree(ptr)
fn co_task_mem_free(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (ptr,) = vm_args!(_vm, _stack_ptr; u32);
    if ptr == 0 {
        return 0;
    }
    let _ = _vm.heap_free(ptr);
    0
}

fn co_initialize(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

fn co_uninitialize(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

fn co_register_class_object(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_clsid, _unk, _ctx, _flags, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 1);
    }
    S_OK
}

fn co_revoke_class_object(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

fn co_resume_class_objects(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

fn co_add_ref_server_process(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

fn co_release_server_process(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    1
}

// CreateDataAdviseHolder(...)
fn create_data_advise_holder(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

// ReadClassStm(...)
fn read_class_stm(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

// WriteClassStm(...)
fn write_class_stm(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

// OleInitialize(...)
fn ole_initialize(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

// OleUninitialize()
fn ole_uninitialize(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    0
}

// OleSaveToStream(...)
fn ole_save_to_stream(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

// OleLockRunning(...)
fn ole_lock_running(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

// CreateOleAdviseHolder(...)
fn create_ole_advise_holder(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

// OleRegGetUserType(...)
fn ole_reg_get_user_type(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    S_OK
}

// OleRegGetMiscStatus(...)
fn ole_reg_get_misc_status(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, _, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    S_OK
}

// OleRegEnumVerbs(...)
fn ole_reg_enum_verbs(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    S_OK
}

// CreateStreamOnHGlobal(...)
fn create_stream_on_hglobal(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    stream::create_stream_on_hglobal(_vm, _stack_ptr)
}

fn co_create_guid(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (guid_ptr,) = vm_args!(vm, stack_ptr; u32);
    if guid_ptr == 0 {
        return E_INVALIDARG;
    }
    let bytes = next_guid_bytes();
    for (idx, byte) in bytes.iter().enumerate() {
        let _ = vm.write_u8(guid_ptr + idx as u32, *byte);
    }
    S_OK
}

fn co_get_malloc(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_ctx, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    S_OK
}

fn co_lock_object_external(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_unk, _lock, _last_release) = vm_args!(_vm, _stack_ptr; u32, u32, u32);
    S_OK
}

fn do_drag_drop(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_data, _source, _ok_effects, effect_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if effect_ptr != 0 {
        let _ = vm.write_u32(effect_ptr, 0);
    }
    S_OK
}

fn ole_flush_clipboard(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

fn ole_get_clipboard(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    S_OK
}

fn ole_is_current_clipboard(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_data,) = vm_args!(_vm, _stack_ptr; u32);
    S_OK
}

fn ole_set_clipboard(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_data,) = vm_args!(_vm, _stack_ptr; u32);
    S_OK
}

fn register_drag_drop(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd, _target) = vm_args!(_vm, _stack_ptr; u32, u32);
    S_OK
}

fn release_stg_medium(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_medium,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn revoke_drag_drop(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_hwnd,) = vm_args!(_vm, _stack_ptr; u32);
    S_OK
}

use std::sync::{Mutex, OnceLock};

fn next_guid_bytes() -> [u8; 16] {
    static STATE: OnceLock<Mutex<u64>> = OnceLock::new();
    let mut guard = STATE
        .get_or_init(|| {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos() as u64;
            Mutex::new(seed ^ 0xDEAD_BEEF_CAFE_BABE)
        })
        .lock()
        .expect("guid rng");
    let mut out = [0u8; 16];
    for chunk in out.chunks_mut(8) {
        *guard ^= *guard << 13;
        *guard ^= *guard >> 7;
        *guard ^= *guard << 17;
        let value = *guard;
        chunk.copy_from_slice(&value.to_le_bytes());
    }
    out
}

// Read a null-terminated UTF-16 string.
fn read_utf16_z(vm: &Vm, ptr: u32) -> Result<Vec<u16>, VmError> {
    let mut out = Vec::new();
    let mut cursor = ptr;
    for _ in 0..0x10000 {
        let value = vm.read_u16(cursor)?;
        if value == 0 {
            break;
        }
        out.push(value);
        cursor = cursor.wrapping_add(2);
    }
    Ok(out)
}

// Read GUID bytes from VM memory.
fn read_guid(vm: &Vm, ptr: u32) -> Result<[u8; 16], VmError> {
    let mut out = [0u8; 16];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = vm.read_u8(ptr + i as u32)?;
    }
    Ok(out)
}

fn release_interface(vm: &mut Vm, obj_ptr: u32) {
    if obj_ptr == 0 || !vm.contains_addr(obj_ptr) {
        return;
    }
    let Ok(entry) = vtable_fn(vm, obj_ptr, 2) else {
        return;
    };
    if detect_thiscall(vm, entry) {
        let _ = vm.execute_at_with_stack_with_ecx(entry, obj_ptr, &[]);
    } else {
        let _ = vm.execute_at_with_stack(entry, &[Value::U32(obj_ptr)]);
    }
}

fn free_if_heap(vm: &mut Vm, ptr: u32) {
    if ptr == 0 {
        return;
    }
    if vm.heap_size(ptr).is_some() {
        let _ = vm.heap_free(ptr);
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

    #[test]
    fn test_co_create_instance_returns_class_not_available() {
        let mut vm = create_test_vm();
        let result = co_create_instance(&mut vm, 0);
        assert_eq!(result, CLASS_E_CLASSNOTAVAILABLE);
    }

    #[test]
    fn test_co_get_class_object_returns_class_not_available() {
        let mut vm = create_test_vm();
        let result = co_get_class_object(&mut vm, 0);
        assert_eq!(result, CLASS_E_CLASSNOTAVAILABLE);
    }

    #[test]
    fn test_co_task_mem_alloc_returns_pointer() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 8;
        vm.write_u32(stack + 4, 100).unwrap(); // size = 100
        let result = co_task_mem_alloc(&mut vm, stack);
        assert_ne!(result, 0);
    }

    #[test]
    fn test_co_task_mem_free_returns_zero() {
        let mut vm = create_test_vm();
        let result = co_task_mem_free(&mut vm, 0);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_ole_initialize_returns_s_ok() {
        let mut vm = create_test_vm();
        let result = ole_initialize(&mut vm, 0);
        assert_eq!(result, S_OK);
    }

    #[test]
    fn test_ole_uninitialize_returns_zero() {
        let mut vm = create_test_vm();
        let result = ole_uninitialize(&mut vm, 0);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_clsid_from_string_null_ptr_returns_invalid_arg() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 12;
        vm_set_args!(vm, stack; 0u32, 0u32);
        let result = clsid_from_string(&mut vm, stack);
        assert_eq!(result, E_INVALIDARG);
    }

    #[test]
    fn test_string_from_guid2_null_ptr_returns_zero() {
        let mut vm = create_test_vm();
        let stack = vm.stack_top - 16;
        vm_set_args!(vm, stack; 0u32, 0u32, 0u32);
        let result = string_from_guid2(&mut vm, stack);
        assert_eq!(result, 0);
    }

    #[test]
    fn test_read_utf16_z_empty() {
        let mut vm = create_test_vm();
        let ptr = vm.heap_start as u32;
        // Write null terminator
        let _ = vm.write_u16(ptr, 0);
        let result = read_utf16_z(&vm, ptr).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_read_guid() {
        let mut vm = create_test_vm();
        let ptr = vm.heap_start as u32;
        let guid_bytes: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        vm.write_bytes(ptr, &guid_bytes).unwrap();
        let result = read_guid(&vm, ptr).unwrap();
        assert_eq!(result, guid_bytes);
    }
}
