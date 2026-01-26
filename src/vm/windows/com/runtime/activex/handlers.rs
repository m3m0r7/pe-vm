//! ActiveX site interface handlers.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::vm::windows::guid::parse_guid;
use crate::vm::{Vm, VmError, REG_ECX};

use super::super::IID_IUNKNOWN;
use super::constants::{
    E_NOINTERFACE, E_NOTIMPL, IID_IOLECLIENTSITE, IID_IOLEINPLACEFRAME, IID_IOLEINPLACESITE,
    IID_IOLEINPLACEUIWINDOW, IID_IOLEWINDOW, S_OK,
};

#[derive(Clone, Copy)]
struct SiteObjectEntry {
    refs: u32,
    vtable: u32,
}

fn site_object_store() -> &'static Mutex<HashMap<u32, SiteObjectEntry>> {
    static STORE: OnceLock<Mutex<HashMap<u32, SiteObjectEntry>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn register_site_object(obj_ptr: u32, vtable_ptr: u32) {
    if obj_ptr == 0 {
        return;
    }
    let mut store = site_object_store().lock().expect("activex site store");
    store.entry(obj_ptr).or_insert(SiteObjectEntry {
        refs: 1,
        vtable: vtable_ptr,
    });
}

fn site_object_add_ref(vm: &mut Vm, obj_ptr: u32) -> u32 {
    if obj_ptr == 0 {
        return 0;
    }
    let mut store = site_object_store().lock().expect("activex site store");
    if let Some(entry) = store.get_mut(&obj_ptr) {
        entry.refs = entry.refs.saturating_add(1);
        return entry.refs;
    }
    if !is_site_object(vm, obj_ptr) {
        return 0;
    }
    let vtable_ptr = vm.read_u32(obj_ptr).unwrap_or(0);
    store.insert(
        obj_ptr,
        SiteObjectEntry {
            refs: 1,
            vtable: vtable_ptr,
        },
    );
    1
}

fn site_object_release(vm: &mut Vm, obj_ptr: u32) -> u32 {
    if obj_ptr == 0 {
        return 0;
    }
    let mut release_entry = None;
    {
        let mut store = site_object_store().lock().expect("activex site store");
        if let Some(entry) = store.get_mut(&obj_ptr) {
            if entry.refs > 0 {
                entry.refs -= 1;
            }
            let remaining = entry.refs;
            if remaining == 0 {
                release_entry = Some(*entry);
                store.remove(&obj_ptr);
            } else {
                return remaining;
            }
        }
    }
    let entry = match release_entry {
        Some(entry) => entry,
        None => {
            if !is_site_object(vm, obj_ptr) {
                return 0;
            }
            let vtable_ptr = vm.read_u32(obj_ptr).unwrap_or(0);
            if vtable_ptr != 0 {
                let _ = vm.heap_free(vtable_ptr);
            }
            let _ = vm.heap_free(obj_ptr);
            return 0;
        }
    };
    if entry.vtable != 0 {
        let _ = vm.heap_free(entry.vtable);
    }
    let _ = vm.heap_free(obj_ptr);
    0
}

fn is_site_object(vm: &mut Vm, ptr: u32) -> bool {
    if ptr == 0 {
        return false;
    }
    if site_object_store()
        .lock()
        .expect("activex site store")
        .contains_key(&ptr)
    {
        return vm.contains_addr(ptr);
    }
    if !vm.contains_addr(ptr) {
        return false;
    }
    let vtable_ptr = vm.read_u32(ptr).unwrap_or(0);
    if vtable_ptr == 0 || !vm.contains_addr(vtable_ptr) {
        return false;
    }
    let entry = vm.read_u32(vtable_ptr).unwrap_or(0);
    if entry == 0 {
        return false;
    }
    const SITE_QUERY_IMPORTS: [&str; 4] = [
        "pe_vm.ioleclientsite.QueryInterface",
        "pe_vm.ioleinplacesite.QueryInterface",
        "pe_vm.ioleinplaceframe.QueryInterface",
        "pe_vm.ioleinplaceuiwindow.QueryInterface",
    ];
    for name in SITE_QUERY_IMPORTS {
        if let Some(expected) = vm.resolve_dynamic_import(name) {
            if entry == expected {
                return true;
            }
        }
    }
    false
}

fn resolve_site_this(vm: &mut Vm, stack_ptr: u32) -> Option<(u32, bool)> {
    let stack_this = vm.read_u32(stack_ptr + 4).unwrap_or(0);
    if is_site_object(vm, stack_this) {
        return Some((stack_this, false));
    }
    let ecx = vm.reg32(REG_ECX);
    if is_site_object(vm, ecx) {
        return Some((ecx, true));
    }
    None
}

pub(super) fn site_query_interface(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let (iid_ptr, out_ptr) = if thiscall {
        vm_args!(vm, stack_ptr; u32, u32)
    } else {
        let (_, iid_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
        (iid_ptr, out_ptr)
    };
    if out_ptr == 0 {
        return E_NOINTERFACE;
    }
    let in_place_site = read_ptr(vm, this, 4);
    let in_place_frame = read_ptr(vm, this, 8);
    let in_place_ui = read_ptr(vm, this, 12);
    if guid_matches(vm, iid_ptr, IID_IUNKNOWN) || guid_matches(vm, iid_ptr, IID_IOLECLIENTSITE) {
        let _ = site_object_add_ref(vm, this);
        let _ = vm.write_u32(out_ptr, this);
        return S_OK;
    }
    if guid_matches(vm, iid_ptr, IID_IOLEINPLACESITE) {
        let _ = site_object_add_ref(vm, in_place_site);
        let _ = vm.write_u32(out_ptr, in_place_site);
        return S_OK;
    }
    if guid_matches(vm, iid_ptr, IID_IOLEINPLACEFRAME) {
        let _ = site_object_add_ref(vm, in_place_frame);
        let _ = vm.write_u32(out_ptr, in_place_frame);
        return S_OK;
    }
    if guid_matches(vm, iid_ptr, IID_IOLEINPLACEUIWINDOW) {
        let _ = site_object_add_ref(vm, in_place_ui);
        let _ = vm.write_u32(out_ptr, in_place_ui);
        return S_OK;
    }
    let _ = vm.write_u32(out_ptr, 0);
    E_NOINTERFACE
}

pub(super) fn in_place_site_query_interface(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let (iid_ptr, out_ptr) = if thiscall {
        vm_args!(vm, stack_ptr; u32, u32)
    } else {
        let (_, iid_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
        (iid_ptr, out_ptr)
    };
    if out_ptr == 0 {
        return E_NOINTERFACE;
    }
    let client_site = read_ptr(vm, this, 4);
    let in_place_frame = read_ptr(vm, this, 8);
    let in_place_ui = read_ptr(vm, this, 12);
    if guid_matches(vm, iid_ptr, IID_IUNKNOWN) || guid_matches(vm, iid_ptr, IID_IOLEINPLACESITE) {
        let _ = site_object_add_ref(vm, this);
        let _ = vm.write_u32(out_ptr, this);
        return S_OK;
    }
    if guid_matches(vm, iid_ptr, IID_IOLECLIENTSITE) {
        let _ = site_object_add_ref(vm, client_site);
        let _ = vm.write_u32(out_ptr, client_site);
        return S_OK;
    }
    if guid_matches(vm, iid_ptr, IID_IOLEINPLACEFRAME) {
        let _ = site_object_add_ref(vm, in_place_frame);
        let _ = vm.write_u32(out_ptr, in_place_frame);
        return S_OK;
    }
    if guid_matches(vm, iid_ptr, IID_IOLEINPLACEUIWINDOW) {
        let _ = site_object_add_ref(vm, in_place_ui);
        let _ = vm.write_u32(out_ptr, in_place_ui);
        return S_OK;
    }
    let _ = vm.write_u32(out_ptr, 0);
    E_NOINTERFACE
}

pub(super) fn in_place_ui_query_interface(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let (iid_ptr, out_ptr) = if thiscall {
        vm_args!(vm, stack_ptr; u32, u32)
    } else {
        let (_, iid_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
        (iid_ptr, out_ptr)
    };
    if out_ptr == 0 {
        return E_NOINTERFACE;
    }
    if guid_matches(vm, iid_ptr, IID_IUNKNOWN)
        || guid_matches(vm, iid_ptr, IID_IOLEINPLACEUIWINDOW)
        || guid_matches(vm, iid_ptr, IID_IOLEWINDOW)
    {
        let _ = site_object_add_ref(vm, this);
        let _ = vm.write_u32(out_ptr, this);
        return S_OK;
    }
    let _ = vm.write_u32(out_ptr, 0);
    E_NOINTERFACE
}

pub(super) fn in_place_frame_query_interface(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let (iid_ptr, out_ptr) = if thiscall {
        vm_args!(vm, stack_ptr; u32, u32)
    } else {
        let (_, iid_ptr, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
        (iid_ptr, out_ptr)
    };
    if out_ptr == 0 {
        return E_NOINTERFACE;
    }
    if guid_matches(vm, iid_ptr, IID_IUNKNOWN)
        || guid_matches(vm, iid_ptr, IID_IOLEINPLACEFRAME)
        || guid_matches(vm, iid_ptr, IID_IOLEINPLACEUIWINDOW)
        || guid_matches(vm, iid_ptr, IID_IOLEWINDOW)
    {
        let _ = site_object_add_ref(vm, this);
        let _ = vm.write_u32(out_ptr, this);
        return S_OK;
    }
    let _ = vm.write_u32(out_ptr, 0);
    E_NOINTERFACE
}

pub(super) fn site_add_ref(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let Some((this, _)) = resolve_site_this(_vm, _stack_ptr) else {
        return 0;
    };
    site_object_add_ref(_vm, this)
}

pub(super) fn site_release(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let Some((this, _)) = resolve_site_this(_vm, _stack_ptr) else {
        return 0;
    };
    site_object_release(_vm, this)
}

pub(super) fn site_save_object(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

pub(super) fn site_get_moniker(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

pub(super) fn site_get_container(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((_this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let out_ptr = if thiscall {
        let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
        out_ptr
    } else {
        let (_, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
        out_ptr
    };
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    E_NOINTERFACE
}

pub(super) fn site_show_object(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

pub(super) fn site_on_show_window(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

pub(super) fn site_request_new_object_layout(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

pub(super) fn ole_get_window(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((_this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let out_ptr = if thiscall {
        let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
        out_ptr
    } else {
        let (_, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
        out_ptr
    };
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, 0);
    }
    S_OK
}

pub(super) fn ole_context_sensitive_help(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

pub(super) fn in_place_site_get_window_context(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let (frame_out, doc_out, pos_rect, clip_rect, frame_info) = if thiscall {
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32)
    } else {
        let (_, frame_out, doc_out, pos_rect, clip_rect, frame_info) =
            vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
        (frame_out, doc_out, pos_rect, clip_rect, frame_info)
    };

    let in_place_frame = read_ptr(vm, this, 8);
    let in_place_ui = read_ptr(vm, this, 12);
    if frame_out != 0 {
        let _ = vm.write_u32(frame_out, in_place_frame);
    }
    if doc_out != 0 {
        let _ = vm.write_u32(doc_out, in_place_ui);
    }
    let _ = write_rect(vm, pos_rect);
    let _ = write_rect(vm, clip_rect);
    let _ = write_frame_info(vm, frame_info);
    S_OK
}

pub(super) fn ole_get_border(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let Some((_this, thiscall)) = resolve_site_this(vm, stack_ptr) else {
        return E_NOINTERFACE;
    };
    let out_ptr = if thiscall {
        let (out_ptr,) = vm_args!(vm, stack_ptr; u32);
        out_ptr
    } else {
        let (_, out_ptr) = vm_args!(vm, stack_ptr; u32, u32);
        out_ptr
    };
    let _ = write_rect(vm, out_ptr);
    S_OK
}

pub(super) fn ole_simple_ok(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    S_OK
}

pub(super) fn ole_translate_accelerator(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    E_NOTIMPL
}

pub(super) fn write_rect(vm: &mut Vm, ptr: u32) -> Result<(), VmError> {
    if ptr == 0 {
        return Ok(());
    }
    vm.write_u32(ptr, 0)?;
    vm.write_u32(ptr + 4, 0)?;
    vm.write_u32(ptr + 8, 0)?;
    vm.write_u32(ptr + 12, 0)?;
    Ok(())
}

pub(super) fn write_frame_info(vm: &mut Vm, ptr: u32) -> Result<(), VmError> {
    if ptr == 0 {
        return Ok(());
    }
    vm.write_u32(ptr, 20)?; // cb size
    vm.write_u32(ptr + 4, 0)?; // fMDIApp
    vm.write_u32(ptr + 8, 0)?; // hwndFrame
    vm.write_u32(ptr + 12, 0)?; // haccel
    vm.write_u32(ptr + 16, 0)?; // cAccelEntries
    Ok(())
}

fn read_ptr(vm: &Vm, base: u32, offset: u32) -> u32 {
    vm.read_u32(base.wrapping_add(offset)).unwrap_or(0)
}

fn guid_matches(vm: &Vm, ptr: u32, guid: &str) -> bool {
    let Some(expected) = parse_guid(guid) else {
        return false;
    };
    let mut actual = [0u8; 16];
    for (idx, slot) in actual.iter_mut().enumerate() {
        *slot = vm.read_u8(ptr.wrapping_add(idx as u32)).unwrap_or(0);
    }
    actual == expected
}
