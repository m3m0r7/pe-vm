//! Minimal CLR loader scaffold.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::pe::{ClrMetadata, ClrMethodBody, ClrMethodDef, PeFile};
use crate::vm::{Vm, VmError};

mod il;

const COMIMAGE_FLAGS_NATIVE_ENTRYPOINT: u32 = 0x10;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct ManagedAssembly {
    pub(crate) name: String,
    pub(crate) image: Vec<u8>,
    pub(crate) pe: PeFile,
    pub(crate) metadata: ClrMetadata,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) enum ClrValue {
    I32(i32),
    I64(i64),
    Ref(u32),
    Str(String),
    Array(Rc<RefCell<Vec<ClrValue>>>),
    Void,
}

#[derive(Debug, Clone)]
pub(crate) enum ClrObjectKind {
    Plain,
    StringBuilder(String),
    Stream { data: Vec<u8>, pos: usize },
    ProcessStartInfo {
        file: String,
        args: String,
        dir: String,
    },
    Process {
        exit_code: Option<i32>,
        start_info: Option<u32>,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct ClrObject {
    pub(crate) kind: ClrObjectKind,
    pub(crate) fields: HashMap<u32, ClrValue>,
}

pub(crate) struct ClrRuntime {
    pub(crate) assemblies: HashMap<String, ManagedAssembly>,
    pub(crate) main_name: Option<String>,
    pub(crate) next_object_id: u32,
    pub(crate) objects: HashMap<u32, ClrObject>,
    pub(crate) statics: HashMap<u32, ClrValue>,
}

impl Default for ClrRuntime {
    fn default() -> Self {
        Self {
            assemblies: HashMap::new(),
            main_name: None,
            next_object_id: 1,
            objects: HashMap::new(),
            statics: HashMap::new(),
        }
    }
}

impl ClrRuntime {
    pub(crate) fn load_main(vm: &Vm) -> Result<Self, VmError> {
        let module = vm
            .main_module
            .and_then(|handle| vm.modules.iter().find(|m| m.base == handle))
            .or_else(|| vm.modules.first())
            .ok_or(VmError::NoImage)?;
        let host_path = if !module.host_path.is_empty() {
            module.host_path.clone()
        } else if let Some(path) = vm.image_path() {
            vm.map_path(path)
        } else {
            return Err(VmError::InvalidConfig("missing host path for CLR image"));
        };
        let image = std::fs::read(&host_path)?;
        let pe = module.pe.clone();
        let metadata = pe
            .clr_metadata(&image)?
            .ok_or(VmError::InvalidConfig("missing CLR metadata"))?;
        let mut runtime = ClrRuntime::default();
        let name = module.name.clone();
        runtime
            .assemblies
            .insert(name.clone(), ManagedAssembly { name: name.clone(), image, pe, metadata });
        runtime.main_name = Some(name);
        Ok(runtime)
    }

    pub(crate) fn main_assembly(&self) -> Result<&ManagedAssembly, VmError> {
        let name = self
            .main_name
            .as_ref()
            .ok_or(VmError::InvalidConfig("missing CLR main assembly"))?;
        self.assemblies
            .get(name)
            .ok_or(VmError::InvalidConfig("missing CLR assembly"))
    }

    pub(crate) fn alloc_object(&mut self, kind: ClrObjectKind) -> u32 {
        let id = self.next_object_id;
        self.next_object_id = self.next_object_id.wrapping_add(1);
        self.objects.insert(
            id,
            ClrObject {
                kind,
                fields: HashMap::new(),
            },
        );
        id
    }

    pub(crate) fn set_object_kind(&mut self, id: u32, kind: ClrObjectKind) {
        if let Some(obj) = self.objects.get_mut(&id) {
            obj.kind = kind;
        }
    }

    pub(crate) fn object_kind_mut(&mut self, id: u32) -> Option<&mut ClrObjectKind> {
        self.objects.get_mut(&id).map(|obj| &mut obj.kind)
    }

    pub(crate) fn load_field(&self, obj: u32, token: u32) -> ClrValue {
        self.objects
            .get(&obj)
            .and_then(|obj| obj.fields.get(&token).cloned())
            .unwrap_or(ClrValue::Void)
    }

    pub(crate) fn store_field(&mut self, obj: u32, token: u32, value: ClrValue) {
        if let Some(obj) = self.objects.get_mut(&obj) {
            obj.fields.insert(token, value);
        }
    }

    pub(crate) fn load_static(&self, token: u32) -> ClrValue {
        self.statics.get(&token).cloned().unwrap_or(ClrValue::Void)
    }

    pub(crate) fn store_static(&mut self, token: u32, value: ClrValue) {
        self.statics.insert(token, value);
    }
}

pub(crate) fn execute_managed_entry(vm: &mut Vm) -> Result<u32, VmError> {
    let mut runtime = ClrRuntime::load_main(vm)?;
    let assembly = runtime.main_assembly()?;
    let clr = assembly
        .pe
        .directories
        .clr
        .as_ref()
        .ok_or(VmError::InvalidConfig("missing CLR header"))?;
    if clr.flags & COMIMAGE_FLAGS_NATIVE_ENTRYPOINT != 0 {
        let entry_rva = clr.entry_point_token;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!(
                "[pe_vm] CLR native entrypoint RVA=0x{entry_rva:08X} image=0x{:08X}",
                assembly.pe.optional_header.image_base
            );
        }
        let entry = assembly.pe.optional_header.image_base.wrapping_add(entry_rva);
        vm.execute(entry)?;
        return Ok(vm.regs.eax);
    }
    il::execute_entry(vm, &mut runtime)
}

fn trace_entry(method: &ClrMethodDef, body: &ClrMethodBody) {
    eprintln!(
        "[pe_vm] CLR entry method token=0x{:08X} name={} rva=0x{:08X} max_stack={} code_len={}",
        method.token,
        method.name,
        method.rva,
        body.max_stack,
        body.code.len()
    );
}
