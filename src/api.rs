//! High-level API wrapper for PE loading and execution.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::pe::{ExportSymbol, PeFile, ResourceDirectory};
use crate::vm::{Architecture, ExecuteOptions, Os, Value, Vm, VmConfig, VmError};

static NEXT_EXECUTOR_PID: AtomicU32 = AtomicU32::new(1);

#[derive(Debug, Clone)]
pub struct Pe {
    file: PeFile,
    image: Vec<u8>,
}

impl Pe {
    pub fn load(vm: &mut Vm, path: impl AsRef<Path>) -> Result<Self, VmError> {
        let guest_path = path.as_ref().to_string_lossy();
        let host_path = vm.map_path(&guest_path);
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] pe load guest={guest_path} host={host_path}");
        }
        let image = std::fs::read(&host_path)?;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] pe read bytes={}", image.len());
        }
        let file = PeFile::parse(&image)?;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!(
                "[pe_vm] pe parsed image_base=0x{:08X} entry_rva=0x{:08X}",
                file.optional_header.image_base,
                file.optional_header.address_of_entry_point
            );
        }
        vm.load_image(&file, &image)?;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] pe image loaded");
        }
        vm.set_image_path(guest_path.to_string());
        vm.resolve_imports(&file)?;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] pe imports resolved");
        }
        vm.run_tls_callbacks(&file, vm.base(), 1)?;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] pe tls callbacks done");
        }
        Ok(Self { file, image })
    }

    pub fn symbols(&self) -> &[ExportSymbol] {
        &self.file.exports
    }

    pub fn resources(&self) -> Option<&ResourceDirectory> {
        self.file.directories.resource.as_ref()
    }

    pub fn file(&self) -> &PeFile {
        &self.file
    }

    pub fn image(&self) -> &[u8] {
        &self.image
    }

    pub fn default_path_mapping() -> crate::vm::PathMapping {
        let mut paths = crate::vm::PathMapping::new();
        if let Some(settings) = crate::settings::load_default_settings() {
            crate::settings::apply_settings_paths(&mut paths, &settings);
        }
        if paths.is_empty() {
            paths = crate::settings::default_path_mapping();
        }
        paths
    }
}

pub struct SymbolExecutor<'a> {
    vm: &'a mut Vm,
    pe: &'a Pe,
    symbol: String,
}

impl<'a> SymbolExecutor<'a> {
    pub fn new(vm: &'a mut Vm, pe: &'a Pe) -> Self {
        Self {
            vm,
            pe,
            symbol: String::new(),
        }
    }

    pub fn load(self, name: &str) -> Self {
        let mut executor = self;
        executor.symbol = name.to_string();
        executor
    }

    pub fn execute(&mut self, values: &[Value], options: ExecuteOptions) -> Result<u32, VmError> {
        self.vm
            .execute_export_with_values(self.pe.file(), &self.symbol, values, options)
    }
}

#[derive(Debug, Clone)]
pub struct Executor {
    exe_path: String,
    args: Vec<String>,
    config: VmConfig,
    state: Arc<Mutex<ExecutorState>>,
}

#[derive(Debug, Clone)]
struct ExecutorState {
    pid: u32,
    exit_code: Option<u32>,
    running: bool,
    stdout: Vec<u8>,
}

pub struct ExecutorHandle {
    state: Arc<Mutex<ExecutorState>>,
    join: Option<JoinHandle<Result<u32, VmError>>>,
}

impl Executor {
    pub fn new(path: impl Into<String>) -> Result<Self, VmError> {
        let config = VmConfig::from_default_settings()?;
        Ok(Self::with_config(path, config))
    }

    pub fn with_config(path: impl Into<String>, config: VmConfig) -> Self {
        let pid = alloc_executor_pid();
        Self {
            exe_path: path.into(),
            args: Vec::new(),
            config: config.os(Os::Windows).architecture(Architecture::X86),
            state: Arc::new(Mutex::new(ExecutorState {
                pid,
                exit_code: None,
                running: false,
                stdout: Vec::new(),
            })),
        }
    }

    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = args.into_iter().map(Into::into).collect();
        self
    }

    pub fn set_args<I, S>(&mut self, args: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = args.into_iter().map(Into::into).collect();
    }

    pub fn pid(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pid
    }

    pub fn status_code(&self) -> Option<u32> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .exit_code
    }

    pub fn stdout(&self) -> String {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        String::from_utf8_lossy(&guard.stdout).to_string()
    }

    pub fn run(&mut self) -> Result<u32, VmError> {
        {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.running = true;
            state.exit_code = None;
            state.stdout.clear();
        }
        let pid = self.pid();
        run_executor(
            &self.exe_path,
            &self.args,
            self.config.clone(),
            pid,
            self.state.clone(),
        )
    }

    pub fn run_async(&mut self) -> Result<ExecutorHandle, VmError> {
        {
            let mut state = self
                .state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if state.running {
                return Err(VmError::InvalidConfig("executor already running"));
            }
            state.running = true;
            state.exit_code = None;
            state.stdout.clear();
        }
        let exe_path = self.exe_path.clone();
        let args = self.args.clone();
        let config = self.config.clone();
        let state = self.state.clone();
        let pid = self.pid();
        let join = std::thread::spawn(move || run_executor(&exe_path, &args, config, pid, state));
        Ok(ExecutorHandle {
            state: self.state.clone(),
            join: Some(join),
        })
    }
}

impl ExecutorHandle {
    pub fn pid(&self) -> u32 {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pid
    }

    pub fn status_code(&self) -> Option<u32> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .exit_code
    }

    pub fn join(&mut self) -> Result<u32, VmError> {
        let Some(handle) = self.join.take() else {
            return Err(VmError::InvalidConfig("executor already joined"));
        };
        match handle.join() {
            Ok(result) => result,
            Err(_) => Err(VmError::InvalidConfig("executor thread panicked")),
        }
    }
}

fn run_executor(
    exe_path: &str,
    args: &[String],
    config: VmConfig,
    pid: u32,
    state: Arc<Mutex<ExecutorState>>,
) -> Result<u32, VmError> {
    let mut captured_stdout: Vec<u8> = Vec::new();
    let result = (|| {
        let mapped_args = map_args_to_guest(args, &config);
        let mut vm = Vm::new(config)?;
        vm.set_process_id(pid);
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] executor config execution_limit={}", vm.execution_limit());
        }
        let guest_exe_path = prepare_exe_path(&mut vm, exe_path)?;
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] executor load exe={guest_exe_path}");
        }
        let cmdline = build_cmdline(&guest_exe_path, &mapped_args);
        vm.set_env_entry("PE_VM_COMMAND_LINE".to_string(), Some(cmdline.clone()));
        vm.set_env_entry("PE_VM_CMDLINE".to_string(), Some(cmdline));
        let pe = Pe::load(&mut vm, &guest_exe_path)?;
        let file = pe.file();
        let entry = file
            .optional_header
            .image_base
            .wrapping_add(file.optional_header.address_of_entry_point);
        if std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] executor entry=0x{entry:08X} image_base=0x{:08X}", file.optional_header.image_base);
        }
        let exit = vm.execute_entry_with_values(entry, &[], ExecuteOptions::new());
        if let Ok(buffer) = vm.stdout_buffer().lock() {
            captured_stdout = buffer.clone();
        }
        exit
    })();
    let mut guard = state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.running = false;
    guard.stdout = captured_stdout;
    if let Ok(exit) = result {
        guard.exit_code = Some(exit);
    }
    result
}

fn alloc_executor_pid() -> u32 {
    loop {
        let pid = NEXT_EXECUTOR_PID.fetch_add(1, Ordering::SeqCst);
        if pid != 0 {
            return pid;
        }
    }
}

fn build_cmdline(exe_path: &str, args: &[String]) -> String {
    let mut cmdline = quote_arg(exe_path);
    for arg in args {
        cmdline.push(' ');
        cmdline.push_str(&quote_arg(arg));
    }
    cmdline
}

fn map_args_to_guest(args: &[String], config: &VmConfig) -> Vec<String> {
    args.iter()
        .map(|arg| map_arg_to_guest(arg, config))
        .collect()
}

fn map_arg_to_guest(arg: &str, config: &VmConfig) -> String {
    if arg.is_empty() || arg.starts_with('-') || arg.contains("://") {
        return arg.to_string();
    }
    if !arg.contains('/') && !arg.contains('\\') && !Path::new(arg).is_absolute() {
        return arg.to_string();
    }
    let Ok(host_path) = resolve_host_path(arg) else {
        return arg.to_string();
    };
    if let Some(mapped) = map_host_path_to_guest(config, &host_path) {
        return mapped;
    }
    arg.to_string()
}

fn map_host_path_to_guest(config: &VmConfig, host_path: &Path) -> Option<String> {
    let paths = config.paths_ref();
    if paths.is_empty() {
        return None;
    }
    let cwd = std::env::current_dir().ok()?;
    let host_abs = if host_path.is_absolute() {
        host_path.to_path_buf()
    } else {
        cwd.join(host_path)
    };
    let mut best: Option<(std::path::PathBuf, String)> = None;
    for (guest_prefix, host_prefix) in paths {
        let mut host_prefix_path = std::path::PathBuf::from(host_prefix);
        if !host_prefix_path.is_absolute() {
            host_prefix_path = cwd.join(&host_prefix_path);
        }
        if host_abs.starts_with(&host_prefix_path) {
            let better = match &best {
                None => true,
                Some((best_path, _)) => host_prefix_path.as_os_str().len() > best_path.as_os_str().len(),
            };
            if better {
                best = Some((host_prefix_path, guest_prefix.clone()));
            }
        }
    }
    let (host_prefix_path, guest_prefix) = best?;
    let remainder = host_abs.strip_prefix(&host_prefix_path).ok()?;
    let remainder = remainder.to_string_lossy().replace('/', "\\");
    let guest_prefix = guest_prefix.replace('/', "\\");
    let guest_prefix = guest_prefix.trim_end_matches(['\\', '/']);
    let remainder = remainder.trim_start_matches(['\\', '/']);
    if remainder.is_empty() {
        Some(guest_prefix.to_string())
    } else {
        Some(format!("{guest_prefix}\\{remainder}"))
    }
}

fn quote_arg(arg: &str) -> String {
    if arg.contains(' ') || arg.contains('\t') {
        format!("\"{}\"", arg.replace('\"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn prepare_exe_path(vm: &mut Vm, exe_path: &str) -> Result<String, VmError> {
    if looks_like_guest_path(exe_path) {
        return Ok(exe_path.to_string());
    }
    let host_path = resolve_host_path(exe_path)?;
    if let Some(mapped) = map_host_path_to_guest(vm.config(), &host_path) {
        return Ok(mapped);
    }
    let exe_name = host_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(VmError::InvalidConfig("invalid exe path"))?;
    let exe_dir = host_path
        .parent()
        .ok_or(VmError::InvalidConfig("invalid exe path"))?;
    let guest_root = "C:\\pe_vm_exe";
    vm.insert_path_mapping(
        guest_root.to_string(),
        exe_dir.to_string_lossy().to_string(),
    );
    Ok(format!("{guest_root}\\{exe_name}"))
}

fn looks_like_guest_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.get(1) == Some(&b':') || path.starts_with("\\\\") || path.starts_with("//")
}

fn resolve_host_path(path: &str) -> Result<std::path::PathBuf, VmError> {
    let path = Path::new(path);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let cwd = std::env::current_dir().map_err(VmError::Io)?;
    Ok(cwd.join(path))
}
