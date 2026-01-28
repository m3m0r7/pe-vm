use crate::pe::PeFile;
use super::exec::block_cache_on_module_load;
use crate::vm::state::LoadedModule;
use crate::vm::{Value, Vm, VmError};

const MODULE_ALIGN: u32 = 0x1000;
const IMAGE_FILE_DLL: u16 = 0x2000;

pub(crate) fn module_filename(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let name = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    if name.is_empty() {
        "module.dll".to_string()
    } else {
        name.to_ascii_lowercase()
    }
}

pub(crate) fn module_name_from_pe(pe: &PeFile) -> String {
    pe.directories
        .export
        .as_ref()
        .and_then(|dir| dir.name.as_ref())
        .map(|name| name.to_ascii_lowercase())
        .unwrap_or_else(|| "module.dll".to_string())
}

fn normalize_module_path(path: &str) -> String {
    path.replace('/', "\\").to_ascii_lowercase()
}

fn looks_absolute_guest_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.get(1) == Some(&b':')
        || path.starts_with("\\\\")
        || path.starts_with("//")
        || path.starts_with('\\')
        || path.starts_with('/')
}

fn module_dir(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches(['\\', '/']);
    let (dir, _) = trimmed.rsplit_once(['\\', '/'])?;
    if dir.is_empty() {
        None
    } else {
        Some(dir.to_string())
    }
}

impl Vm {
    pub(crate) fn main_module_handle(&self) -> u32 {
        self.main_module.unwrap_or(self.base)
    }

    pub(crate) fn module_by_handle(&self, handle: u32) -> Option<&LoadedModule> {
        let handle = if handle == 0 {
            self.main_module_handle()
        } else {
            handle
        };
        self.modules.iter().find(|module| module.base == handle)
    }

    pub(crate) fn virtual_module_name(&self, handle: u32) -> Option<&str> {
        self.virtual_modules.get(&handle).map(|name| name.as_str())
    }

    pub(crate) fn module_handle_by_name(&self, name: &str) -> Option<u32> {
        let needle = module_filename(name);
        self.modules
            .iter()
            .find(|module| module.name.eq_ignore_ascii_case(&needle))
            .map(|module| module.base)
            .or_else(|| {
                self.virtual_modules
                    .iter()
                    .find(|(_, module_name)| module_name.eq_ignore_ascii_case(&needle))
                    .map(|(handle, _)| *handle)
            })
    }

    pub(crate) fn ensure_module_handle(&mut self, name: &str) -> Option<u32> {
        self.module_handle_by_name(name)
            .or_else(|| self.ensure_virtual_module(name))
    }

    pub(crate) fn module_handle_by_path(&self, path: &str) -> Option<u32> {
        let needle = normalize_module_path(path);
        self.modules
            .iter()
            .find(|module| normalize_module_path(&module.guest_path) == needle)
            .map(|module| module.base)
    }

    pub(crate) fn resolve_library_path(&self, name: &str) -> String {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        if looks_absolute_guest_path(trimmed) {
            return trimmed.to_string();
        }
        let base_dir = self
            .module_by_handle(self.main_module_handle())
            .and_then(|module| {
                if module.guest_path.is_empty() {
                    None
                } else {
                    module_dir(&module.guest_path)
                }
            })
            .or_else(|| self.image_path().and_then(module_dir))
            .unwrap_or_else(|| self.default_module_dir());
        let mut candidates = Vec::new();
        let mut push_candidate = |dir: &str| {
            if dir.trim().is_empty() {
                return;
            }
            let mut combined = dir.to_string();
            if !combined.ends_with(['\\', '/']) {
                combined.push('\\');
            }
            combined.push_str(trimmed);
            candidates.push(combined);
        };

        let contains_sep = trimmed.contains('\\') || trimmed.contains('/');
        if contains_sep {
            push_candidate(&base_dir);
        } else {
            push_candidate(&base_dir);
            let current_dir = if let Some(value) = self.env_value("PE_VM_CURRENT_DIR") {
                let trimmed = value.trim();
                if !trimmed.is_empty() {
                    trimmed.to_string()
                } else if let Some(path) = self.image_path() {
                    if let Some(pos) = path.rfind(['\\', '/']) {
                        if pos > 0 {
                            path[..pos].to_string()
                        } else {
                            path.to_string()
                        }
                    } else {
                        path.to_string()
                    }
                } else {
                    self.default_guest_root()
                }
            } else if let Some(path) = self.image_path() {
                if let Some(pos) = path.rfind(['\\', '/']) {
                    if pos > 0 {
                        path[..pos].to_string()
                    } else {
                        path.to_string()
                    }
                } else {
                    path.to_string()
                }
            } else {
                self.default_guest_root()
            };
            push_candidate(&current_dir);
            let windows_dir = self.default_windows_dir();
            push_candidate(&format!("{windows_dir}\\System32"));
            push_candidate(&format!("{windows_dir}\\SysWOW64"));
            push_candidate(&format!("{windows_dir}\\System"));
            if let Some(path_value) = self.env_value("PATH") {
                for entry in path_value.split(';') {
                    let entry = entry.trim();
                    if entry.is_empty() {
                        continue;
                    }
                    push_candidate(entry);
                }
            }
        }

        for candidate in &candidates {
            let host = self.map_path(candidate);
            if std::fs::metadata(&host).is_ok() {
                return candidate.clone();
            }
        }
        candidates
            .into_iter()
            .next()
            .unwrap_or_else(|| trimmed.to_string())
    }

    pub(crate) fn default_module_dir(&self) -> String {
        let root = self.default_guest_root();
        format!("{root}pe_vm")
    }

    pub(crate) fn default_module_path(&self) -> String {
        let mut dir = self.default_module_dir();
        if !dir.ends_with(['\\', '/']) {
            dir.push('\\');
        }
        dir.push_str("module.dll");
        dir
    }

    pub fn load_library(&mut self, name: &str) -> Result<u32, VmError> {
        if name.trim().is_empty() {
            return Err(VmError::InvalidConfig("library name is empty"));
        }
        if let Some(handle) = self.module_handle_by_path(name) {
            return Ok(handle);
        }
        if let Some(handle) = self.module_handle_by_name(name) {
            return Ok(handle);
        }
        let resolved = self.resolve_library_path(name);
        if let Some(handle) = self.module_handle_by_path(&resolved) {
            return Ok(handle);
        }
        match self.load_module_from_path(&resolved) {
            Ok(handle) => Ok(handle),
            Err(err) => self
                .ensure_virtual_module(&resolved)
                .ok_or(err),
        }
    }

    fn ensure_virtual_module(&mut self, name: &str) -> Option<u32> {
        let module_name = module_filename(name);
        if let Some(handle) = self.module_handle_by_name(&module_name) {
            return Some(handle);
        }
        let module_lower = module_name.to_ascii_lowercase();
        if !self.has_stub_module(&module_lower) {
            return None;
        }
        if !self.virtual_module_allowlist.contains(&module_lower) {
            crate::vm::windows::check_stub_module(self, &module_name);
        }
        let handle = self.virtual_next_handle;
        self.virtual_next_handle = self.virtual_next_handle.wrapping_add(1);
        self.virtual_modules.insert(handle, module_name);
        if std::env::var("PE_VM_TRACE_MODULES").is_ok() {
            if let Some(module_name) = self.virtual_modules.get(&handle) {
                eprintln!(
                    "[pe_vm] Module virtual tid=0x{tid:08X} name={module_name} handle=0x{handle:08X}",
                    tid = self.thread_id()
                );
            }
        }
        Some(handle)
    }

    fn has_stub_module(&self, module_lower: &str) -> bool {
        if self.has_stub_module_exact(module_lower) {
            return true;
        }
        for alias in crate::vm::windows::core::imports::import_module_aliases(module_lower) {
            let alias_lower = alias.to_ascii_lowercase();
            if self.has_stub_module_exact(&alias_lower) {
                return true;
            }
        }
        false
    }

    fn has_stub_module_exact(&self, module_lower: &str) -> bool {
        let prefix = format!("{module_lower}!");
        self.imports_by_name.keys().any(|key| key.starts_with(&prefix))
            || self
                .imports_by_ordinal
                .keys()
                .any(|key| key.starts_with(&prefix))
    }

    pub(crate) fn load_module_from_path(&mut self, guest_path: &str) -> Result<u32, VmError> {
        if self.memory.is_empty() {
            return Err(VmError::NoImage);
        }
        if let Some(handle) = self.module_handle_by_path(guest_path) {
            return Ok(handle);
        }
        let host_path = self.map_path(guest_path);
        let image = std::fs::read(&host_path)?;
        let pe = PeFile::parse(&image)?;
        let load_base = self.next_module_base();
        let loaded = pe.load_image(&image, Some(load_base))?;
        let module_base = loaded.base;
        let module_size = loaded.memory.len() as u32;
        self.map_module_memory(module_base, &loaded.memory)?;
        let module_name = if guest_path.is_empty() {
            module_name_from_pe(&pe)
        } else {
            module_filename(guest_path)
        };
        let pe_clone = pe.clone();
        self.modules.push(LoadedModule {
            name: module_name,
            guest_path: guest_path.to_string(),
            host_path,
            base: module_base,
            size: module_size,
            pe,
        });
        if let Some(tls) = pe_clone.directories.tls.as_ref() {
            let _ = self.init_tls_directory(tls, module_base, pe_clone.optional_header.image_base);
        }
        if std::env::var("PE_VM_TRACE_MODULES").is_ok() {
            if let Some(module) = self.modules.last() {
                eprintln!(
                    "[pe_vm] Module load tid=0x{tid:08X} name={} base=0x{:08X} size=0x{:X} guest={} host={}",
                    module.name,
                    module.base,
                    module.size,
                    module.guest_path,
                    module.host_path,
                    tid = self.thread_id()
                );
            }
        }
        block_cache_on_module_load(self);
        self.resolve_imports_at(&pe_clone, module_base, false)?;
        self.run_tls_callbacks(&pe_clone, module_base, 1)?;
        self.init_module_entry(module_base, &pe_clone)?;
        Ok(module_base)
    }

    fn next_module_base(&self) -> u32 {
        let end = self.base.wrapping_add(self.memory.len() as u32);
        align_up(end, MODULE_ALIGN)
    }

    fn map_module_memory(&mut self, module_base: u32, memory: &[u8]) -> Result<(), VmError> {
        if module_base < self.base {
            return Err(VmError::InvalidConfig("module base below VM base"));
        }
        let offset = (module_base - self.base) as usize;
        let end = offset.saturating_add(memory.len());
        if end > self.memory.len() {
            self.memory.resize(end, 0);
        }
        self.memory[offset..end].copy_from_slice(memory);
        Ok(())
    }

    fn init_module_entry(&mut self, module_base: u32, pe: &PeFile) -> Result<(), VmError> {
        self.call_module_entry(module_base, pe, 1)
    }

    pub(crate) fn call_module_entry(
        &mut self,
        module_base: u32,
        pe: &PeFile,
        reason: u32,
    ) -> Result<(), VmError> {
        let entry_rva = pe.optional_header.address_of_entry_point;
        if entry_rva == 0 {
            return Ok(());
        }
        let entry = module_base.wrapping_add(entry_rva);
        let result = self.execute_at_with_stack(
            entry,
            &[Value::U32(module_base), Value::U32(reason), Value::U32(0)],
        )?;
        if result == 0 {
            return Err(VmError::InvalidConfig("DllMain returned failure"));
        }
        Ok(())
    }

    pub(crate) fn run_thread_attach(&mut self) -> Result<(), VmError> {
        let modules = self.modules.clone();
        for module in modules {
            self.run_tls_callbacks(&module.pe, module.base, 2)?;
            if module.base == self.main_module_handle() {
                continue;
            }
            if (module.pe.file_header.characteristics & IMAGE_FILE_DLL) == 0 {
                continue;
            }
            let _ = self.call_module_entry(module.base, &module.pe, 2)?;
        }
        Ok(())
    }
}

fn align_up(value: u32, align: u32) -> u32 {
    if align == 0 {
        return value;
    }
    let mask = align - 1;
    if value & mask == 0 {
        value
    } else {
        value.wrapping_add(align).wrapping_sub(value & mask)
    }
}
