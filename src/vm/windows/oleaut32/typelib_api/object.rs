use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::vm::{Vm, VmError};

use super::super::constants::OleMethod;
use super::super::typeinfo::TYPEINFO_METHODS;
use super::super::typelib;
use super::TYPELIB_METHODS;

#[derive(Clone, Copy)]
struct TypeObjectEntry {
    refs: u32,
    vtable: u32,
}

fn type_object_store() -> &'static Mutex<HashMap<u32, TypeObjectEntry>> {
    static STORE: OnceLock<Mutex<HashMap<u32, TypeObjectEntry>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn register_type_object(obj_ptr: u32, vtable_ptr: u32) {
    if obj_ptr == 0 {
        return;
    }
    let mut store = type_object_store().lock().expect("typelib object store");
    store.entry(obj_ptr).or_insert(TypeObjectEntry {
        refs: 1,
        vtable: vtable_ptr,
    });
}

pub(crate) fn type_object_add_ref(vm: &Vm, obj_ptr: u32) -> u32 {
    if obj_ptr == 0 {
        return 0;
    }
    let mut store = type_object_store().lock().expect("typelib object store");
    if let Some(entry) = store.get_mut(&obj_ptr) {
        entry.refs = entry.refs.saturating_add(1);
        return entry.refs;
    }
    if !vm.contains_addr(obj_ptr) {
        return 0;
    }
    let vtable_ptr = vm.read_u32(obj_ptr).unwrap_or(0);
    store.insert(
        obj_ptr,
        TypeObjectEntry {
            refs: 1,
            vtable: vtable_ptr,
        },
    );
    1
}

pub(crate) fn type_object_release(vm: &mut Vm, obj_ptr: u32) -> u32 {
    if obj_ptr == 0 {
        return 0;
    }
    let mut release_entry = None;
    {
        let mut store = type_object_store().lock().expect("typelib object store");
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
            if !vm.contains_addr(obj_ptr) {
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

pub(super) fn alloc_typelib(vm: &mut Vm, lib: typelib::TypeLib) -> Result<u32, VmError> {
    register_typelib_thunks(vm);
    register_typeinfo_thunks(vm);
    let lib_id = typelib::store_typelib(lib);
    let vtable = build_vtable(vm, TYPELIB_METHODS)?;
    let obj = build_object(vm, vtable, &[lib_id])?;
    register_type_object(obj, vtable);
    Ok(obj)
}

pub(super) fn build_typeinfo_object(vm: &mut Vm, typeinfo_id: u32) -> Result<u32, VmError> {
    let vtable = build_vtable(vm, TYPEINFO_METHODS)?;
    let obj = build_object(vm, vtable, &[typeinfo_id])?;
    register_type_object(obj, vtable);
    Ok(obj)
}

fn build_vtable(vm: &mut Vm, methods: &[OleMethod]) -> Result<u32, VmError> {
    let mut bytes = Vec::with_capacity(methods.len() * 4);
    for &(name, _, _) in methods {
        let entry = vm
            .resolve_dynamic_import(name)
            .ok_or(VmError::InvalidConfig("missing import"))?;
        bytes.extend_from_slice(&entry.to_le_bytes());
    }
    vm.alloc_bytes(&bytes, 4)
}

fn build_object(vm: &mut Vm, vtable_ptr: u32, extras: &[u32]) -> Result<u32, VmError> {
    let mut bytes = Vec::with_capacity((1 + extras.len()) * 4);
    bytes.extend_from_slice(&vtable_ptr.to_le_bytes());
    for extra in extras {
        bytes.extend_from_slice(&extra.to_le_bytes());
    }
    vm.alloc_bytes(&bytes, 4)
}

fn register_typelib_thunks(vm: &mut Vm) {
    for &(name, args, func) in TYPELIB_METHODS {
        vm.register_import_any_stdcall(name, crate::vm::stdcall_args(args), func);
    }
}

fn register_typeinfo_thunks(vm: &mut Vm) {
    for &(name, args, func) in TYPEINFO_METHODS {
        vm.register_import_any_stdcall(name, crate::vm::stdcall_args(args), func);
    }
}
