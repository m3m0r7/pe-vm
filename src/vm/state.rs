use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use crate::architecture::intel::x86::X86Executor;
use crate::pe::{PeFile, ResourceDirectory};

use super::{windows, ComOutParam, MessageBoxMode, VmConfig, VmError};

// OS-specific state stored in the VM without exposing platform details.
pub(crate) enum OsState {
    Windows(windows::WindowsState),
    Unix,
    Mac,
}

pub type HostCall = fn(&mut Vm, u32) -> u32;

#[derive(Debug, Default, Clone)]
#[allow(dead_code)]
pub struct Registers {
    pub eax: u32,
    pub ecx: u32,
    pub edx: u32,
    pub ebx: u32,
    pub esp: u32,
    pub ebp: u32,
    pub esi: u32,
    pub edi: u32,
    pub eip: u32,
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Flags {
    pub(crate) cf: bool,
    pub(crate) pf: bool,
    pub(crate) zf: bool,
    pub(crate) sf: bool,
    pub(crate) of: bool,
    pub(crate) df: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FpuState {
    pub(crate) stack: [f64; 8],
    pub(crate) valid: [bool; 8],
    pub(crate) top: u8,
    pub(crate) control_word: u16,
    #[allow(dead_code)]
    pub(crate) status_word: u16,
    #[allow(dead_code)]
    pub(crate) tag_word: u16,
}

impl Default for FpuState {
    fn default() -> Self {
        Self {
            stack: [0.0; 8],
            valid: [false; 8],
            top: 0,
            control_word: 0x037F,
            status_word: 0,
            tag_word: 0xFFFF,
        }
    }
}

impl FpuState {
    fn st_index(&self, index: usize) -> usize {
        (self.top as usize + index) & 7
    }

    fn top_index(&self) -> usize {
        self.top as usize
    }
}

#[derive(Clone, Copy)]
pub(crate) struct HostFunction {
    pub(crate) func: HostCall,
    pub(crate) stack_cleanup: u32,
}

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub(crate) struct AtlStringMgr {
    pub(crate) vtable: u32,
    pub(crate) object: u32,
    pub(crate) nil_data: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingThread {
    pub(crate) handle: u32,
    pub(crate) thread_id: u32,
    pub(crate) entry: u32,
    pub(crate) param: u32,
    pub(crate) stack_size: u32,
    pub(crate) suspended: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThreadStatus {
    Ready,
    Running,
    Suspended,
    Exited,
}

#[derive(Debug, Clone)]
pub(crate) struct ThreadContext {
    pub(crate) regs: Registers,
    pub(crate) flags: Flags,
    pub(crate) xmm: [[u8; 16]; 8],
    pub(crate) fpu: FpuState,
    pub(crate) stack_top: u32,
    pub(crate) stack_bottom: u32,
    pub(crate) stack_depth: u32,
    pub(crate) fs_base: u32,
    pub(crate) gs_base: u32,
    pub(crate) tls_array_ptr: u32,
    pub(crate) tls_array_len: u32,
    pub(crate) call_stack: Vec<CallFrame>,
    pub(crate) status: ThreadStatus,
    pub(crate) exit_code: Option<u32>,
}

impl ThreadContext {
    pub(crate) fn from_vm(vm: &Vm) -> Self {
        Self {
            regs: vm.regs.clone(),
            flags: vm.flags,
            xmm: vm.xmm,
            fpu: vm.fpu.clone(),
            stack_top: vm.stack_top,
            stack_bottom: vm.stack_bottom,
            stack_depth: vm.stack_depth,
            fs_base: vm.fs_base,
            gs_base: vm.gs_base,
            tls_array_ptr: vm.tls_array_ptr,
            tls_array_len: vm.tls_array_len,
            call_stack: vm.call_stack.clone(),
            status: ThreadStatus::Running,
            exit_code: None,
        }
    }

    pub(crate) fn apply_to_vm(&self, vm: &mut Vm) {
        vm.regs = self.regs.clone();
        vm.flags = self.flags;
        vm.xmm = self.xmm;
        vm.fpu = self.fpu.clone();
        vm.stack_top = self.stack_top;
        vm.stack_bottom = self.stack_bottom;
        vm.stack_depth = self.stack_depth;
        vm.fs_base = self.fs_base;
        vm.gs_base = self.gs_base;
        vm.tls_array_ptr = self.tls_array_ptr;
        vm.tls_array_len = self.tls_array_len;
        vm.call_stack = self.call_stack.clone();
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ThreadMessage {
    pub(crate) thread_id: u32,
    pub(crate) hwnd: u32,
    pub(crate) msg: u32,
    pub(crate) wparam: u32,
    pub(crate) lparam: u32,
    pub(crate) time: u32,
    pub(crate) pt_x: i32,
    pub(crate) pt_y: i32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct UserTimer {
    pub(crate) thread_id: u32,
    pub(crate) hwnd: u32,
    pub(crate) id: u32,
    pub(crate) elapse_ms: u32,
    pub(crate) callback: u32,
    pub(crate) next_fire: u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TimerQueueTimer {
    pub(crate) callback: u32,
    pub(crate) param: u32,
    pub(crate) period_ms: u32,
    pub(crate) next_fire: u64,
    #[allow(dead_code)]
    pub(crate) flags: u32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct WinMmTimer {
    pub(crate) callback: u32,
    pub(crate) user: u32,
    pub(crate) period_ms: u32,
    pub(crate) next_fire: u64,
    pub(crate) flags: u32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ThreadpoolTimer {
    pub(crate) callback: u32,
    pub(crate) context: u32,
    pub(crate) active: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ThreadpoolWait {
    pub(crate) callback: u32,
    pub(crate) context: u32,
    pub(crate) active: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct LoadedModule {
    pub(crate) name: String,
    pub(crate) guest_path: String,
    pub(crate) host_path: String,
    pub(crate) base: u32,
    #[allow(dead_code)]
    pub(crate) size: u32,
    pub(crate) pe: PeFile,
}

pub struct Vm {
    pub(super) config: VmConfig,
    pub(super) os_state: OsState,
    pub(crate) base: u32,
    pub(crate) memory: Vec<u8>,
    pub(crate) regs: Registers,
    // Minimal SSE state for XMM register operations.
    pub(super) xmm: [[u8; 16]; 8],
    pub(super) flags: Flags,
    pub(super) host_skip_restore: bool,
    pub(crate) stack_top: u32,
    pub(crate) stack_bottom: u32,
    pub(super) stack_depth: u32,
    pub(super) heap_start: usize,
    pub(super) heap_end: usize,
    pub(super) heap_cursor: usize,
    pub(super) heap_allocs: HashMap<u32, usize>,
    pub(super) heap_free: BTreeMap<usize, usize>,
    pub(super) fs_base: u32,
    pub(super) gs_base: u32,
    pub(super) env: BTreeMap<String, String>,
    pub(super) string_overlays: HashMap<u32, String>,
    pub(super) image_path: Option<String>,
    pub(super) resource_dir: Option<ResourceDirectory>,
    pub(super) resource_sizes: HashMap<u32, u32>,
    pub(super) dispatch_instance: Option<u32>,
    pub(super) last_com_out_params: Vec<ComOutParam>,
    pub(super) last_error: HashMap<u32, u32>,
    pub(super) last_error_cache_tid: u32,
    pub(super) last_error_cache_value: u32,
    pub(super) errno_addr: u32,
    pub(super) doserrno_addr: u32,
    pub(super) main_module: Option<u32>,
    pub(super) modules: Vec<LoadedModule>,
    pub(super) virtual_modules: HashMap<u32, String>,
    pub(super) virtual_module_allowlist: HashSet<String>,
    pub(super) virtual_next_handle: u32,
    pub(super) registry_handles: HashMap<u32, String>,
    pub(super) registry_next_handle: u32,
    pub(super) file_handles: HashMap<u32, FileHandle>,
    pub(super) file_next_handle: u32,
    pub(super) virtual_files: HashMap<String, Vec<u8>>,
    pub(super) file_times: HashMap<String, FileTimes>,
    pub(super) find_handles: HashMap<u32, FindHandle>,
    pub(super) find_next_handle: u32,
    pub(super) event_handles: HashMap<u32, EventHandle>,
    pub(super) event_next_handle: u32,
    pub(super) semaphore_handles: HashMap<u32, SemaphoreHandle>,
    pub(super) semaphore_next_handle: u32,
    pub(super) user_timers: HashMap<(u32, u32), UserTimer>,
    pub(super) user_timer_next_id: u32,
    pub(super) timer_queue_timers: HashMap<u32, TimerQueueTimer>,
    pub(super) winmm_timers: HashMap<u32, WinMmTimer>,
    pub(super) winmm_timer_next_id: u32,
    pub(super) threadpool_timers: HashMap<u32, ThreadpoolTimer>,
    pub(super) threadpool_waits: HashMap<u32, ThreadpoolWait>,
    pub(super) threadpool_next_handle: u32,
    pub(super) init_once: HashMap<u32, u32>,
    pub(super) tls_values: HashMap<u32, HashMap<u32, u32>>,
    pub(super) tls_templates: HashMap<u32, Vec<u8>>,
    pub(super) tls_next_index: u32,
    pub(super) tls_array_ptr: u32,
    pub(super) tls_array_len: u32,
    pub(super) process_id: u32,
    pub(super) thread_id: u32,
    pub(super) unhandled_exception_filter: u32,
    pub(super) message_box_mode: MessageBoxMode,
    pub(super) onexit_tables: BTreeMap<u32, Vec<u32>>,
    pub(super) default_onexit_table: u32,
    pub(super) imports_by_name: HashMap<String, HostFunction>,
    pub(super) imports_by_any: HashMap<String, HostFunction>,
    pub(super) imports_by_ordinal: HashMap<String, HostFunction>,
    pub(super) imports_by_iat: HashMap<u32, HostFunction>,
    pub(super) imports_by_iat_name: HashMap<u32, String>,
    pub(super) dynamic_imports: HashMap<String, u32>,
    pub(super) dynamic_import_next: u32,
    pub(super) atl_string_mgr: Option<AtlStringMgr>,
    pub(super) pending_threads: Vec<PendingThread>,
    pub(super) runnable_threads: VecDeque<u32>,
    pub(super) threads: HashMap<u32, ThreadContext>,
    pub(super) waiting_threads: HashSet<u32>,
    pub(super) scheduler_active: bool,
    pub(super) next_thread_handle: u32,
    pub(super) thread_messages: VecDeque<ThreadMessage>,
    pub(super) stdout: Arc<Mutex<Vec<u8>>>,
    pub(super) executor: X86Executor,
    pub(super) fpu: FpuState,
    pub(crate) call_stack: Vec<CallFrame>,
    // File mapping support
    pub(super) file_mappings: HashMap<u32, FileMapping>,
    pub(super) file_mapping_next_handle: u32,
    pub(super) mapped_views: HashMap<u32, MappedView>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct CallFrame {
    pub(crate) return_eip: u32,
    pub(crate) esp_before: u32,
    pub(crate) call_site: u32,
    pub(crate) target: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct FileHandle {
    pub(crate) path: String,
    pub(crate) cursor: usize,
    pub(crate) readable: bool,
    pub(crate) writable: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FileTimes {
    pub(crate) creation: u64,
    pub(crate) access: u64,
    pub(crate) write: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct FindHandle {
    pub(crate) entries: Vec<FindEntry>,
    pub(crate) cursor: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct FindEntry {
    pub(crate) name: String,
    pub(crate) attributes: u32,
    pub(crate) size: u64,
    pub(crate) write_time: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct EventHandle {
    pub(crate) manual_reset: bool,
    pub(crate) signaled: bool,
    pub(crate) name: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct SemaphoreHandle {
    pub(crate) count: i32,
    pub(crate) max: i32,
    pub(crate) name: Option<String>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct FileMapping {
    pub(crate) file_handle: u32,
    pub(crate) size: usize,
    pub(crate) file_path: Option<String>,
    pub(crate) writable: bool,
    pub(crate) pagefile: bool,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) struct MappedView {
    pub(crate) mapping_handle: u32,
    pub(crate) base_addr: u32,
    pub(crate) size: usize,
    pub(crate) offset: usize,
}

impl Vm {
    pub(crate) fn fpu_push(&mut self, value: f64) -> Result<(), VmError> {
        let new_top = (self.fpu.top.wrapping_sub(1)) & 7;
        let idx = new_top as usize;
        if self.fpu.valid[idx] {
            return Err(VmError::FpuStackOverflow);
        }
        self.fpu.top = new_top;
        self.fpu.stack[idx] = value;
        self.fpu.valid[idx] = true;
        Ok(())
    }

    pub(crate) fn fpu_pop(&mut self) -> Result<f64, VmError> {
        let idx = self.fpu.top_index();
        if !self.fpu.valid[idx] {
            return Err(VmError::FpuStackUnderflow);
        }
        let value = self.fpu.stack[idx];
        self.fpu.valid[idx] = false;
        self.fpu.top = (self.fpu.top + 1) & 7;
        Ok(value)
    }

    pub fn fpu_st(&self, index: usize) -> Result<f64, VmError> {
        if index >= 8 {
            return Err(VmError::UnsupportedInstruction(0));
        }
        let idx = self.fpu.st_index(index);
        if !self.fpu.valid[idx] {
            return Err(VmError::FpuStackUnderflow);
        }
        Ok(self.fpu.stack[idx])
    }

    pub(crate) fn fpu_set_st(&mut self, index: usize, value: f64) -> Result<(), VmError> {
        if index >= 8 {
            return Err(VmError::UnsupportedInstruction(0));
        }
        let idx = self.fpu.st_index(index);
        if !self.fpu.valid[idx] {
            return Err(VmError::FpuStackUnderflow);
        }
        self.fpu.stack[idx] = value;
        Ok(())
    }

    pub(crate) fn fpu_dec_top(&mut self) {
        self.fpu.top = self.fpu.top.wrapping_sub(1) & 7;
    }

    pub(crate) fn fpu_inc_top(&mut self) {
        self.fpu.top = (self.fpu.top + 1) & 7;
    }

    pub(crate) fn fpu_control(&self) -> u16 {
        self.fpu.control_word
    }

    pub(crate) fn fpu_set_control(&mut self, value: u16) {
        self.fpu.control_word = value;
    }

    #[allow(dead_code)]
    pub(crate) fn fpu_status(&self) -> u16 {
        self.fpu.status_word
    }

    #[allow(dead_code)]
    pub(crate) fn fpu_set_status(&mut self, value: u16) {
        self.fpu.status_word = value;
    }

    pub(crate) fn fpu_reset(&mut self) {
        self.fpu = FpuState::default();
    }
}
