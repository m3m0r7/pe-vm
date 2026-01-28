use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::architecture::intel::x86::X86Executor;
use crate::pe::ResourceDirectory;

use super::modules::module_filename;
use crate::vm::state::FpuState;
use crate::vm::*;

static NEXT_PROCESS_ID: AtomicU32 = AtomicU32::new(1);

impl Vm {
    pub fn new(config: VmConfig) -> Result<Self, VmError> {
        match config.architecture_value() {
            Architecture::X86 => {}
            Architecture::X86_64 => panic!("64-bit architecture is not supported yet"),
        }
        let os_state = match config.os_value() {
            Os::Windows => OsState::Windows(windows::WindowsState::new(&config)?),
            Os::Unix => OsState::Unix,
            Os::Mac => OsState::Mac,
        };
        let message_box_mode = MessageBoxMode::from(config.renderer_value());
        let mut vm = Self {
            config,
            os_state,
            base: 0,
            memory: Vec::new(),
            regs: Registers::default(),
            xmm: [[0u8; 16]; 8],
            flags: Flags::default(),
            host_skip_restore: false,
            stack_top: 0,
            stack_bottom: 0,
            stack_depth: 0,
            heap_start: 0,
            heap_end: 0,
            heap_cursor: 0,
            heap_allocs: HashMap::new(),
            heap_free: BTreeMap::new(),
            fs_base: 0,
            gs_base: 0,
            env: BTreeMap::new(),
            string_overlays: HashMap::new(),
            image_path: None,
            resource_dir: None,
            resource_sizes: HashMap::new(),
            dispatch_instance: None,
            last_com_out_params: Vec::new(),
            last_error: HashMap::new(),
            last_error_cache_tid: 0,
            last_error_cache_value: 0,
            errno_addr: 0,
            doserrno_addr: 0,
            main_module: None,
            modules: Vec::new(),
            virtual_modules: HashMap::new(),
            virtual_module_allowlist: HashSet::new(),
            virtual_next_handle: 0x9000_0000,
            registry_handles: HashMap::new(),
            registry_next_handle: 0x1000_0000,
            file_handles: HashMap::new(),
            file_next_handle: 0x2000,
            virtual_files: HashMap::new(),
            file_times: HashMap::new(),
            find_handles: HashMap::new(),
            find_next_handle: 0x4000_0000,
            event_handles: HashMap::new(),
            event_next_handle: 0x5000_0000,
            semaphore_handles: HashMap::new(),
            semaphore_next_handle: 0x5100_0000,
            user_timers: HashMap::new(),
            user_timer_next_id: 1,
            timer_queue_timers: HashMap::new(),
            winmm_timers: HashMap::new(),
            winmm_timer_next_id: 1,
            threadpool_timers: HashMap::new(),
            threadpool_waits: HashMap::new(),
            threadpool_next_handle: 0x8000_0000,
            init_once: HashMap::new(),
            tls_values: HashMap::new(),
            tls_templates: HashMap::new(),
            tls_next_index: 1,
            tls_array_ptr: 0,
            tls_array_len: 0,
            process_id: alloc_process_id(),
            thread_id: 1,
            unhandled_exception_filter: 0,
            message_box_mode,
            onexit_tables: BTreeMap::new(),
            default_onexit_table: 0,
            imports_by_name: HashMap::new(),
            imports_by_any: HashMap::new(),
            imports_by_ordinal: HashMap::new(),
            imports_by_iat: HashMap::new(),
            imports_by_iat_name: HashMap::new(),
            dynamic_imports: HashMap::new(),
            dynamic_import_next: 0x7000_0000,
            atl_string_mgr: None,
            pending_threads: Vec::new(),
            runnable_threads: VecDeque::new(),
            threads: HashMap::new(),
            waiting_threads: HashSet::new(),
            scheduler_active: false,
            next_thread_handle: 0x6000_0000,
            thread_messages: VecDeque::new(),
            stdout: Arc::new(Mutex::new(Vec::new())),
            executor: X86Executor::new(),
            fpu: FpuState::default(),
            call_stack: Vec::new(),
            file_mappings: HashMap::new(),
            file_mapping_next_handle: 0x3000,
            mapped_views: HashMap::new(),
        };
        vm.tls_values.insert(vm.thread_id, HashMap::new());
        vm.set_last_error(0);
        if !vm.config.env_ref().is_empty() {
            vm.set_env(vm.config.env_ref().clone());
        }
        // Register default Windows stubs up front for import resolution.
        if matches!(vm.config.os_value(), Os::Windows) {
            windows::register_default(&mut vm);
            let windows_dir = vm.default_windows_dir();
            let temp_dir = vm.default_temp_dir();
            set_env_default(&mut vm, "windir", windows_dir.clone());
            set_env_default(&mut vm, "SystemRoot", windows_dir.clone());
            set_env_default(&mut vm, "TEMP", temp_dir.clone());
            set_env_default(&mut vm, "TMP", temp_dir);
            merge_env_path(&mut vm, "Path", default_windows_path(&windows_dir));
            set_env_default(&mut vm, "ComSpec", format!("{windows_dir}\\System32\\cmd.exe"));
            set_env_default(&mut vm, "SystemDrive", "C:".to_string());
            set_env_default(&mut vm, "USERPROFILE", "C:\\Users\\Default".to_string());
        }
        Ok(vm)
    }

    pub fn config(&self) -> &VmConfig {
        &self.config
    }

    pub(crate) fn resource_dir(&self) -> Option<&ResourceDirectory> {
        self.resource_dir.as_ref()
    }

    pub fn network_allowed(&self, _host: &str) -> bool {
        // Allow all traffic unless a sandbox policy disables it.
        let Some(sandbox) = self.config.sandbox_config() else {
            return true;
        };
        sandbox.network_enabled()
    }

    pub fn insert_path_mapping(&mut self, guest: impl Into<String>, host: impl Into<String>) {
        // Allow late-bound path mappings for external callers such as the C ABI.
        self.config.paths_mut().insert(guest.into(), host.into());
    }

    pub fn set_registry(&mut self, registry: windows::registry::Registry) -> Result<(), VmError> {
        // Replace the Windows registry model after VM construction.
        let Some(target) = windows::get_registry_mut(self) else {
            return Err(VmError::InvalidConfig("registry requires Windows VM"));
        };
        *target = registry;
        Ok(())
    }

    pub(crate) fn base(&self) -> u32 {
        self.base
    }

    pub(crate) fn contains_addr(&self, addr: u32) -> bool {
        addr >= self.base && addr.wrapping_sub(self.base) < self.memory.len() as u32
    }

    pub fn set_image_path(&mut self, path: impl Into<String>) {
        let path = path.into();
        let host_path = self.map_path(&path);
        self.image_path = Some(path.clone());
        if let Some(handle) = self.main_module {
            if let Some(module) = self.modules.iter_mut().find(|module| module.base == handle) {
                module.guest_path = path.clone();
                if module.host_path.is_empty() {
                    module.host_path = host_path;
                }
                module.name = module_filename(&path);
            }
        }
    }

    pub(crate) fn image_path(&self) -> Option<&str> {
        self.image_path.as_deref()
    }

    pub(crate) fn set_dispatch_instance(&mut self, value: Option<u32>) -> Option<u32> {
        let prev = self.dispatch_instance;
        self.dispatch_instance = value;
        prev
    }

    pub(crate) fn dispatch_instance(&self) -> Option<u32> {
        self.dispatch_instance
    }
}

fn alloc_process_id() -> u32 {
    loop {
        let pid = NEXT_PROCESS_ID.fetch_add(1, Ordering::SeqCst);
        if pid != 0 {
            return pid;
        }
    }
}

fn set_env_default(vm: &mut Vm, key: &str, value: String) {
    if vm.env_value(key).is_none() {
        vm.set_env_entry(key.to_string(), Some(value));
    }
}

fn merge_env_path(vm: &mut Vm, key: &str, default_value: String) {
    let Some(existing) = vm.env_value(key).map(|value| value.to_string()) else {
        vm.set_env_entry(key.to_string(), Some(default_value));
        return;
    };
    let merged = merge_path_entries(&default_value, &existing);
    vm.set_env_entry(key.to_string(), Some(merged));
}

fn merge_path_entries(default_value: &str, extra_value: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    let mut parts = Vec::new();
    for entry in default_value.split(';').chain(extra_value.split(';')) {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = trimmed.to_ascii_lowercase();
        if seen.insert(key) {
            parts.push(trimmed.to_string());
        }
    }
    parts.join(";")
}

fn default_windows_path(windows_dir: &str) -> String {
    let system32 = format!("{windows_dir}\\System32");
    let mut parts = Vec::new();
    parts.push(system32.clone());
    parts.push(windows_dir.to_string());
    parts.push(format!("{system32}\\Wbem"));
    parts.push(format!("{system32}\\WindowsPowerShell\\v1.0\\"));
    parts.join(";")
}
