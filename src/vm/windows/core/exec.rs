use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use flate2::read::{DeflateDecoder, ZlibDecoder};
use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction};

use crate::architecture::intel::x86::{DecodedPrefixes, SegmentOverride};
use crate::pe::PeFile;

use crate::vm::*;
use crate::vm::state::EventHandle;

const NESTED_STACK_SLICE_SIZE: u32 = 0x20000;
const DEFAULT_THREAD_SLICE_STEPS: u64 = 50_000;
const DEFAULT_THREAD_STACK_SIZE: usize = 0x200000;
const THREAD_TEB_SIZE: usize = 0x1000;
static TRACE_EIP_ONCE_HIT: AtomicBool = AtomicBool::new(false);
static FAST_REPEAT_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_PUTC_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_STRIDE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MASKED_ADD_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_LOOP_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_STRIDE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_SCAN_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_COPY_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_FILL_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_CHAIN_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TABLE_CHAIN_START_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_STORE_BLOCK_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MASK_SHIFT_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_PUTC_BLOCK_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_ZLIB_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MEMMOVE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MEMSET_FUNC_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_STRNLEN_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_STRLEN_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_STRNLEN_LIMIT_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_SCAN_NULL_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_WCSLEN_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_BLOCK_INIT_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_CLASSIFY_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_INDEX_FILL_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_RANGE_OR_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_RANGE_FILL_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_SEH_PROLOG_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_SEH_EPILOG_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_STRNLEN_COUNTED_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_INDEXED_COPY_ECX_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_INDEXED_COPY_ESI_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MEMCPY_LOOP_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MEMSET_LOOP_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_BYTE_TO_WIDE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_TLS_GET_CACHED_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_SPIN_XCHG_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_POW_DOUBLE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_CRLF_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_CHKSTK_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_ATOMIC_ADDREF_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_ATOMIC_RELEASE_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_PTR_CHAIN_LOGGED: AtomicBool = AtomicBool::new(false);
static FAST_MBSCHR_LOGGED: AtomicBool = AtomicBool::new(false);
static STACK_OVERFLOW_LOGGED: AtomicBool = AtomicBool::new(false);

fn should_log_spin_wait(ptr: u32) -> bool {
    static SEEN: OnceLock<Mutex<HashSet<u32>>> = OnceLock::new();
    let mut guard = SEEN
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if guard.contains(&ptr) {
        return false;
    }
    guard.insert(ptr);
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExecuteOutcome {
    Exited,
    Yielded,
}

impl Vm {
    pub fn call_export(&mut self, pe: &PeFile, name: &str) -> Result<(), VmError> {
        let rva = pe
            .export_rva(name)
            .ok_or_else(|| VmError::MissingExport(name.to_string()))?;
        self.execute(self.base + rva)
    }

    pub fn execute_export_with_values(
        &mut self,
        pe: &PeFile,
        name: &str,
        values: &[Value],
        options: ExecuteOptions,
    ) -> Result<u32, VmError> {
        let rva = pe
            .export_rva(name)
            .ok_or_else(|| VmError::MissingExport(name.to_string()))?;
        self.reset_stack();
        if let Some(env) = options.env_ref() {
            self.set_env(env.clone());
        }
        self.apply_values(values)?;
        self.execute(self.base + rva)?;
        // Run any threads spawned during execution (e.g., CreateThread callbacks)
        self.run_pending_threads();
        Ok(self.regs.eax)
    }

    pub fn execute_entry_with_values(
        &mut self,
        entry: u32,
        values: &[Value],
        options: ExecuteOptions,
    ) -> Result<u32, VmError> {
        self.reset_stack();
        if let Some(env) = options.env_ref() {
            self.set_env(env.clone());
        }
        self.apply_values(values)?;
        self.execute(entry)?;
        self.run_pending_threads();
        Ok(self.regs.eax)
    }

    pub fn execute(&mut self, entry: u32) -> Result<(), VmError> {
        match self.execute_internal(Some(entry), None)? {
            ExecuteOutcome::Exited | ExecuteOutcome::Yielded => Ok(()),
        }
    }

    fn execute_slice(&mut self, max_steps: u64) -> Result<ExecuteOutcome, VmError> {
        self.execute_internal(None, Some(max_steps))
    }

    fn execute_internal(
        &mut self,
        entry: Option<u32>,
        max_steps: Option<u64>,
    ) -> Result<ExecuteOutcome, VmError> {
        if self.memory.is_empty() {
            return Err(VmError::NoImage);
        }
        if let Some(entry) = entry {
            self.regs.eip = entry;
            self.push(0)?;
        }

        let limit = self.config.execution_limit_value();
        let pump_every = parse_env_u64("PE_VM_PUMP_TIMERS_EVERY").unwrap_or(10_000);
        let mut steps = 0u64;
        let mut thread_tick = 0u64;
        let mut hot = HotTracker::new();
        let mut fast_hotspot = FastHotspot::new(self);
        while self.regs.eip != 0 {
            let last_eip = self.regs.eip;
            hot.sample(self, steps);
            hot.report_if_due(self, steps);
            if fast_hotspot.try_execute(self, steps) {
                steps = steps.wrapping_add(1);
                trace_stack_overflow(self, last_eip);
                if let Some(max) = max_steps {
                    if steps >= max {
                        hot.report(self, "yield");
                        return Ok(ExecuteOutcome::Yielded);
                    }
                }
                continue;
            }
            if block_cache_try_execute(
                self,
                &mut steps,
                &mut thread_tick,
                &mut hot,
                &mut fast_hotspot,
                limit,
            )? {
                trace_stack_overflow(self, last_eip);
                if let Some(max) = max_steps {
                    if steps >= max {
                        hot.report(self, "yield");
                        return Ok(ExecuteOutcome::Yielded);
                    }
                }
                continue;
            }
            trace_eip_if_needed(self);
            check_execution_limit(self, steps, limit, &mut hot)?;
            let executor = self.executor;
            if let Err(err) = executor.step(self) {
                return Err(handle_step_error(self, err, &mut hot));
            }
            steps += 1;
            trace_stack_overflow(self, last_eip);
            if pump_every > 0 && steps % pump_every == 0 {
                self.pump_timers();
            }
            if let Some(max) = max_steps {
                if steps >= max {
                    hot.report(self, "yield");
                    return Ok(ExecuteOutcome::Yielded);
                }
            }
            if has_scheduled_threads(self) && !self.scheduler_active {
                thread_tick = thread_tick.wrapping_add(1);
                if thread_tick >= 10_000 {
                    thread_tick = 0;
                    let _ = self.run_pending_threads();
                }
            }
        }

        hot.report(self, "exit");
        Ok(ExecuteOutcome::Exited)
    }

    fn init_thread_context(
        &mut self,
        task: &PendingThread,
    ) -> Result<crate::vm::state::ThreadContext, VmError> {
        let stack_size = if task.stack_size == 0 {
            DEFAULT_THREAD_STACK_SIZE
        } else {
            task.stack_size as usize
        };
        let stack_base = self.heap_alloc(stack_size);
        if stack_base == 0 {
            return Err(VmError::OutOfMemory);
        }
        let stack_top = stack_base.wrapping_add(stack_size as u32);
        let stack_bottom = stack_base;
        let fs_base = alloc_thread_teb(self, stack_top, stack_bottom, task.thread_id);
        let mut regs = Registers::default();
        regs.eip = task.entry;
        let mut esp = stack_top;
        esp = esp.wrapping_sub(4);
        self.write_u32(esp, task.param)?;
        esp = esp.wrapping_sub(4);
        self.write_u32(esp, 0)?;
        regs.esp = esp;
        Ok(crate::vm::state::ThreadContext {
            regs,
            flags: Flags::default(),
            xmm: [[0u8; 16]; 8],
            fpu: crate::vm::state::FpuState::default(),
            stack_top,
            stack_bottom,
            stack_depth: 0,
            fs_base,
            gs_base: 0,
            tls_array_ptr: 0,
            tls_array_len: 0,
            call_stack: Vec::new(),
            status: crate::vm::state::ThreadStatus::Ready,
            exit_code: None,
        })
    }

    pub(crate) fn queue_thread(
        &mut self,
        entry: u32,
        param: u32,
        stack_size: u32,
        suspended: bool,
    ) -> u32 {
        let handle = self.next_thread_handle;
        self.next_thread_handle = self.next_thread_handle.wrapping_add(1);
        self.event_handles.insert(
            handle,
            EventHandle {
                manual_reset: true,
                signaled: false,
                name: None,
            },
        );
        let task = PendingThread {
            handle,
            thread_id: handle,
            entry,
            param,
            stack_size,
            suspended,
        };
        if suspended {
            self.ensure_tls_thread(task.thread_id);
            if let Ok(mut ctx) = self.init_thread_context(&task) {
                ctx.status = crate::vm::state::ThreadStatus::Suspended;
                self.threads.insert(task.thread_id, ctx);
            } else {
                self.pending_threads.push(task);
            }
        } else {
            self.pending_threads.push(task);
        }
        handle
    }

    pub fn run_pending_threads(&mut self) -> usize {
        self.run_pending_threads_internal(false)
    }

    pub(crate) fn run_pending_threads_allow_nested(&mut self) -> usize {
        self.run_pending_threads_internal(true)
    }

    fn run_pending_threads_internal(&mut self, allow_nested: bool) -> usize {
        if self.scheduler_active && !allow_nested {
            return 0;
        }
        self.pump_timers();
        if self.pending_threads.is_empty() && self.runnable_threads.is_empty() && !allow_nested {
            return 0;
        }
        let tasks = std::mem::take(&mut self.pending_threads);
        let prev_thread_id = self.thread_id();
        let current_ctx = crate::vm::state::ThreadContext::from_vm(self);
        self.threads.insert(prev_thread_id, current_ctx);
        if allow_nested {
            let mut extra_threads = Vec::new();
            for (thread_id, ctx) in self.threads.iter() {
                if *thread_id == prev_thread_id {
                    continue;
                }
                if self.is_thread_waiting(*thread_id) {
                    continue;
                }
                if matches!(
                    ctx.status,
                    crate::vm::state::ThreadStatus::Running | crate::vm::state::ThreadStatus::Ready
                ) {
                    let already = self
                        .runnable_threads
                        .iter()
                        .any(|id| *id == *thread_id);
                    if !already {
                        extra_threads.push(*thread_id);
                    }
                }
            }
            for thread_id in extra_threads {
                self.runnable_threads.push_back(thread_id);
            }
        }
        let count = tasks.len() + self.runnable_threads.len();
        if count == 0 {
            return 0;
        }
        let trace_threads = std::env::var("PE_VM_TRACE_THREADS").is_ok();
        if trace_threads {
            eprintln!("[pe_vm] run_pending_threads count={count}");
        }

        for task in tasks {
            if trace_threads {
                eprintln!(
                    "[pe_vm] thread create handle=0x{:08X} entry=0x{:08X} param=0x{:08X}",
                    task.handle, task.entry, task.param
                );
            }
            if let Ok(mut ctx) = self.init_thread_context(&task) {
                if task.suspended {
                    ctx.status = crate::vm::state::ThreadStatus::Suspended;
                }
                self.threads.insert(task.thread_id, ctx);
                if !task.suspended {
                    self.runnable_threads.push_back(task.thread_id);
                }
            } else if let Some(event) = self.event_handles.get_mut(&task.handle) {
                event.signaled = true;
            }
        }

        let mut nested_budget = if allow_nested {
            self.runnable_threads.len()
        } else {
            usize::MAX
        };

        let prev_scheduler = self.scheduler_active;
        self.scheduler_active = true;
        while let Some(thread_id) = self.runnable_threads.pop_front() {
            let Some(mut ctx) = self.threads.get(&thread_id).cloned() else {
                continue;
            };
            if matches!(
                ctx.status,
                crate::vm::state::ThreadStatus::Exited | crate::vm::state::ThreadStatus::Suspended
            ) {
                continue;
            }
            if ctx.status == crate::vm::state::ThreadStatus::Ready {
                self.set_thread_id(thread_id);
                ctx.apply_to_vm(self);
                self.ensure_tls_thread(thread_id);
                self.init_tls_for_thread(thread_id);
                let _ = self.run_thread_attach();
                ctx = crate::vm::state::ThreadContext::from_vm(self);
                ctx.status = crate::vm::state::ThreadStatus::Running;
                self.threads.insert(thread_id, ctx.clone());
            }
            if trace_threads {
                eprintln!(
                    "[pe_vm] thread slice handle=0x{:08X} eip=0x{:08X}",
                    thread_id, ctx.regs.eip
                );
            }
            self.set_thread_id(thread_id);
            ctx.apply_to_vm(self);
            self.ensure_tls_thread(thread_id);
            self.init_tls_for_thread(thread_id);
            let outcome = self.execute_slice(thread_slice_steps());
            let mut updated = crate::vm::state::ThreadContext::from_vm(self);
            match outcome {
                Ok(ExecuteOutcome::Exited) => {
                    updated.status = crate::vm::state::ThreadStatus::Exited;
                    updated.exit_code = Some(self.regs.eax);
                    if trace_threads {
                        eprintln!(
                            "[pe_vm] thread exit handle=0x{:08X} eax=0x{:08X}",
                            thread_id, self.regs.eax
                        );
                    }
                    if let Some(event) = self.event_handles.get_mut(&thread_id) {
                        event.signaled = true;
                    }
                }
                Ok(ExecuteOutcome::Yielded) => {
                    updated.status = crate::vm::state::ThreadStatus::Running;
                    self.runnable_threads.push_back(thread_id);
                }
                Err(err) => {
                    updated.status = crate::vm::state::ThreadStatus::Exited;
                    updated.exit_code = Some(self.regs.eax);
                    if trace_threads {
                        eprintln!(
                            "[pe_vm] thread error handle=0x{:08X} err={err}",
                            thread_id
                        );
                    }
                    if let Some(event) = self.event_handles.get_mut(&thread_id) {
                        event.signaled = true;
                    }
                }
            }
            self.threads.insert(thread_id, updated);
            if allow_nested {
                if nested_budget > 0 {
                    nested_budget -= 1;
                }
                if nested_budget == 0 {
                    break;
                }
            }
        }
        self.scheduler_active = prev_scheduler;
        self.set_thread_id(prev_thread_id);
        if let Some(ctx) = self.threads.get(&prev_thread_id).cloned() {
            ctx.apply_to_vm(self);
        }
        count
    }

    pub(crate) fn execute_at_with_stack(
        &mut self,
        entry: u32,
        values: &[Value],
    ) -> Result<u32, VmError> {
        let saved_regs = self.regs.clone();
        let saved_flags = self.flags;
        let saved_xmm = self.xmm;
        let saved_stack_top = self.stack_top;
        let saved_stack_depth = self.stack_depth;
        let saved_call_stack = std::mem::take(&mut self.call_stack);

        let result = (|| {
            if self.stack_top == 0 {
                return Err(VmError::NoImage);
            }
            let depth = saved_stack_depth
                .checked_add(1)
                .ok_or(VmError::OutOfMemory)?;
            let slice_offset = NESTED_STACK_SLICE_SIZE
                .checked_mul(depth)
                .ok_or(VmError::OutOfMemory)?;
            let stack_top = saved_stack_top
                .checked_sub(slice_offset)
                .ok_or(VmError::OutOfMemory)?;
            let stack_bottom = stack_top
                .checked_sub(NESTED_STACK_SLICE_SIZE)
                .ok_or(VmError::OutOfMemory)?;
            let stack_base = self.stack_bottom;
            if stack_bottom < stack_base {
                return Err(VmError::OutOfMemory);
            }
            self.stack_depth = depth;
            self.regs = Registers {
                esp: stack_top,
                ..Registers::default()
            };
            self.xmm = [[0u8; 16]; 8];
            self.flags = Flags::default();

            self.apply_values(values)?;
            if std::env::var("PE_VM_TRACE_STACK").is_ok() {
                let mut line = format!("[pe_vm] stack prep esp=0x{:08X}", self.regs.esp);
                for idx in 0..6 {
                    let addr = self.regs.esp.wrapping_add((idx * 4) as u32);
                    let value = self.read_u32(addr).unwrap_or(0);
                    line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
                }
                eprintln!("{line}");
            }
            if std::env::var("PE_VM_TRACE_EXEC_SLICE").is_ok() {
                let max_steps =
                    parse_env_u64("PE_VM_TRACE_EXEC_SLICE_STEPS").unwrap_or(100_000).max(1);
                self.regs.eip = entry;
                self.push(0)?;
                loop {
                    match self.execute_slice(max_steps)? {
                        ExecuteOutcome::Exited => break,
                        ExecuteOutcome::Yielded => {
                            eprintln!(
                                "[pe_vm] exec slice yield eip={} eax=0x{:08X}",
                                format_eip(self, self.regs.eip),
                                self.regs.eax
                            );
                        }
                    }
                }
            } else {
                self.execute(entry)?;
            }
            Ok(self.regs.eax)
        })();

        self.regs = saved_regs;
        self.flags = saved_flags;
        self.xmm = saved_xmm;
        self.stack_top = saved_stack_top;
        self.stack_depth = saved_stack_depth;
        self.call_stack = saved_call_stack;

        result
    }

    pub(crate) fn execute_at_with_stack_with_ecx(
        &mut self,
        entry: u32,
        ecx: u32,
        values: &[Value],
    ) -> Result<u32, VmError> {
        let saved_regs = self.regs.clone();
        let saved_flags = self.flags;
        let saved_xmm = self.xmm;
        let saved_stack_top = self.stack_top;
        let saved_stack_depth = self.stack_depth;

        let result = (|| {
            if self.stack_top == 0 {
                return Err(VmError::NoImage);
            }
            let depth = saved_stack_depth
                .checked_add(1)
                .ok_or(VmError::OutOfMemory)?;
            let slice_offset = NESTED_STACK_SLICE_SIZE
                .checked_mul(depth)
                .ok_or(VmError::OutOfMemory)?;
            let stack_top = saved_stack_top
                .checked_sub(slice_offset)
                .ok_or(VmError::OutOfMemory)?;
            let stack_bottom = stack_top
                .checked_sub(NESTED_STACK_SLICE_SIZE)
                .ok_or(VmError::OutOfMemory)?;
            let stack_base = self.stack_bottom;
            if stack_bottom < stack_base {
                return Err(VmError::OutOfMemory);
            }
            self.stack_depth = depth;
            self.regs = Registers {
                ecx,
                esp: stack_top,
                ..Registers::default()
            };
            self.xmm = [[0u8; 16]; 8];
            self.flags = Flags::default();

            self.apply_values(values)?;
            if std::env::var("PE_VM_TRACE_STACK").is_ok() {
                let mut line = format!("[pe_vm] stack prep esp=0x{:08X}", self.regs.esp);
                for idx in 0..6 {
                    let addr = self.regs.esp.wrapping_add((idx * 4) as u32);
                    let value = self.read_u32(addr).unwrap_or(0);
                    line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
                }
                eprintln!("{line}");
            }
            self.execute(entry)?;
            Ok(self.regs.eax)
        })();

        self.regs = saved_regs;
        self.flags = saved_flags;
        self.xmm = saved_xmm;
        self.stack_top = saved_stack_top;
        self.stack_depth = saved_stack_depth;

        result
    }

    pub(crate) fn call_host(&mut self, host: HostFunction, return_eip: u32) -> Result<(), VmError> {
        self.push(return_eip)?;
        let stack_ptr = self.regs.esp;
        let saved = (self.regs.ebx, self.regs.esi, self.regs.edi, self.regs.ebp);
        let ret = (host.func)(self, stack_ptr);
        self.regs.eax = ret;
        if self.host_skip_restore {
            self.host_skip_restore = false;
        } else {
            self.regs.ebx = saved.0;
            self.regs.esi = saved.1;
            self.regs.edi = saved.2;
            self.regs.ebp = saved.3;
        }
        let ret_addr = self.pop()?;
        self.regs.esp = self.regs.esp.wrapping_add(host.stack_cleanup);
        self.regs.eip = ret_addr;
        Ok(())
    }

    pub(crate) fn call_host_tail(&mut self, host: HostFunction) -> Result<(), VmError> {
        let cursor = self.regs.eip;
        let stack_ptr = self.regs.esp;
        let saved = (self.regs.ebx, self.regs.esi, self.regs.edi, self.regs.ebp);
        let ret = (host.func)(self, stack_ptr);
        self.regs.eax = ret;
        if self.host_skip_restore {
            self.host_skip_restore = false;
        } else {
            self.regs.ebx = saved.0;
            self.regs.esi = saved.1;
            self.regs.edi = saved.2;
            self.regs.ebp = saved.3;
        }
        let ret_addr = self.pop()?;
        self.regs.esp = self.regs.esp.wrapping_add(host.stack_cleanup);
        self.unwind_call_stack(cursor, ret_addr, host.stack_cleanup);
        self.regs.eip = ret_addr;
        Ok(())
    }

    pub(crate) fn unwind_call_stack(&mut self, cursor: u32, ret: u32, imm: u32) {
        use std::sync::OnceLock;
        static TRACE_ALL: OnceLock<bool> = OnceLock::new();
        if self.call_stack.is_empty() {
            return;
        }
        let trace_calls = std::env::var("PE_VM_TRACE_CALL_STACK").is_ok();
        let trace_overflow = std::env::var("PE_VM_TRACE_STACK_OVERFLOW").is_ok();
        let trace_all =
            *TRACE_ALL.get_or_init(|| std::env::var("PE_VM_TRACE_CALL_STACK_ALL").is_ok());
        let Some(pos) = self
            .call_stack
            .iter()
            .rposition(|frame| frame.return_eip == ret)
        else {
            if trace_calls && trace_all {
                eprintln!(
                    "[pe_vm] call_stack ret=0x{ret:08X} unmatched esp_after=0x{:08X} imm=0x{imm:04X} ret_site=0x{cursor:08X}",
                    self.reg32(REG_ESP)
                );
            }
            if trace_overflow {
                self.call_stack.clear();
            }
            return;
        };
        if trace_calls && trace_all && pos + 1 != self.call_stack.len() {
            eprintln!(
                "[pe_vm] call_stack unwind ret=0x{ret:08X} skipped_frames={}",
                self.call_stack.len() - (pos + 1)
            );
        }
        let frame = self.call_stack[pos];
        self.call_stack.truncate(pos);
        let expected_ret = frame.return_eip;
        let expected_esp = frame.esp_before.wrapping_add(imm);
        let esp_after = self.reg32(REG_ESP);
        let ret_mismatch = ret != expected_ret;
        let esp_mismatch = esp_after != expected_esp;
        if trace_calls && (trace_all || ret_mismatch || esp_mismatch) {
            eprintln!(
                "[pe_vm] call_stack ret=0x{ret:08X} expected=0x{expected_ret:08X} esp_after=0x{esp_after:08X} esp_expected=0x{expected_esp:08X} imm=0x{imm:04X} ret_site=0x{cursor:08X} call_site=0x{call_site:08X} target=0x{target:08X}",
                call_site = frame.call_site,
                target = frame.target
            );
        }
    }

    fn fast_putc(&mut self) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_PUTC").is_ok();
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => return false,
        };
        let byte = match self.read_u8(esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => return false,
        };
        let state_ptr = match self.read_u32(esp.wrapping_add(8)) {
            Ok(value) => value,
            Err(_) => return false,
        };
        let out_ptr = match self.read_u32(esp.wrapping_add(12)) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if state_ptr == 0 || out_ptr == 0 {
            return false;
        }
        let flags = match self.read_u8(state_ptr.wrapping_add(0x0c)) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if flags & 0x40 != 0 {
            let field8 = match self.read_u32(state_ptr.wrapping_add(8)) {
                Ok(value) => value,
                Err(_) => return false,
            };
            if field8 == 0 {
                let out_val = match self.read_u32(out_ptr) {
                    Ok(value) => value,
                    Err(_) => return false,
                };
                if out_val == 0xFFFF_FFFF {
                    return false;
                }
                let _ = self.write_u32(out_ptr, out_val.wrapping_add(1));
                self.regs.eax = byte as u32;
                self.regs.eip = ret_addr;
                self.regs.esp = esp.wrapping_add(4);
                if trace && !FAST_PUTC_LOGGED.swap(true, Ordering::SeqCst) {
                    eprintln!("[pe_vm] fast_putc addr=0x{:08X} skip_write", self.regs.eip);
                }
                return true;
            }
        }
        let remaining = match self.read_u32(state_ptr.wrapping_add(4)) {
            Ok(value) => value as i32,
            Err(_) => return false,
        };
        if remaining <= 0 {
            return false;
        }
        let buf_ptr = match self.read_u32(state_ptr) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if buf_ptr == 0 {
            return false;
        }
        if self.write_u8(buf_ptr, byte).is_err() {
            return false;
        }
        let _ = self.write_u32(state_ptr, buf_ptr.wrapping_add(1));
        let _ = self.write_u32(state_ptr.wrapping_add(4), (remaining - 1) as u32);
        let out_val = match self.read_u32(out_ptr) {
            Ok(value) => value,
            Err(_) => return false,
        };
        if out_val == 0xFFFF_FFFF {
            return false;
        }
        let _ = self.write_u32(out_ptr, out_val.wrapping_add(1));
        self.regs.eax = byte as u32;
        self.regs.eip = ret_addr;
        self.regs.esp = esp.wrapping_add(4);
        if trace && !FAST_PUTC_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!("[pe_vm] fast_putc addr=0x{:08X}", self.regs.eip);
        }
        true
    }

    fn fast_repeat_byte(&mut self) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_REPEAT").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_REPEAT_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_repeat_byte skip: {reason}");
            }
        };
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        let byte = match self.read_u8(esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("byte");
                return false;
            }
        };
        let count = match self.read_u32(esp.wrapping_add(8)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count");
                return false;
            }
        };
        let count_i32 = count as i32;
        if count_i32 <= 0 {
            self.regs.eip = ret_addr;
            self.regs.esp = esp.wrapping_add(4);
            return true;
        }
        let state_ptr = match self.read_u32(esp.wrapping_add(12)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("state_ptr");
                return false;
            }
        };
        let out_ptr = match self.read_u32(esp.wrapping_add(16)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("out_ptr");
                return false;
            }
        };
        if state_ptr == 0 || out_ptr == 0 {
            log_skip("null_state_or_out");
            return false;
        }
        let flags = match self.read_u8(state_ptr.wrapping_add(0x0c)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("flags");
                return false;
            }
        };
        let mut skip_write = false;
        if flags & 0x40 != 0 {
            let field8 = match self.read_u32(state_ptr.wrapping_add(8)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("field8");
                    return false;
                }
            };
            if field8 == 0 {
                skip_write = true;
            }
        }
        let buf_ptr = match self.read_u32(state_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("buf_ptr");
                return false;
            }
        };
        if buf_ptr == 0 && !skip_write {
            log_skip("buf_ptr_zero");
            return false;
        }
        let count_usize = match usize::try_from(count_i32) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count_usize");
                return false;
            }
        };
        let out_val = match self.read_u32(out_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("out_val");
                return false;
            }
        };
        if out_val == 0xFFFF_FFFF {
            log_skip("out_val_neg1");
            return false;
        }
        if skip_write {
            let _ = self.write_u32(out_ptr, out_val.wrapping_add(count_i32 as u32));
            if std::env::var("PE_VM_TRACE_FAST_REPEAT").is_ok() {
                eprintln!(
                    "[pe_vm] fast_repeat_byte addr=0x{:08X} count={} byte=0x{byte:02X} skip_write",
                    self.regs.eip,
                    count_i32
                );
            }
            self.regs.eax = byte as u32;
            self.regs.eip = ret_addr;
            self.regs.esp = esp.wrapping_add(4);
            return true;
        }
        let remaining = match self.read_u32(state_ptr.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("remaining");
                return false;
            }
        };
        let remaining_i32 = remaining as i32;
        if remaining_i32 < 0 || remaining_i32 < count_i32 {
            log_skip("remaining_lt_count");
            return false;
        }
        if self.memset(buf_ptr, byte, count_usize).is_err() {
            log_skip("memset");
            return false;
        }
        let new_buf = buf_ptr.wrapping_add(count_i32 as u32);
        let new_remaining = (remaining_i32 - count_i32) as u32;
        if self.write_u32(state_ptr, new_buf).is_err() {
            log_skip("write_buf");
            return false;
        }
        if self
            .write_u32(state_ptr.wrapping_add(4), new_remaining)
            .is_err()
        {
            log_skip("write_remaining");
            return false;
        }
        let _ = self.write_u32(out_ptr, out_val.wrapping_add(count_i32 as u32));
        if std::env::var("PE_VM_TRACE_FAST_REPEAT").is_ok() {
            eprintln!(
                "[pe_vm] fast_repeat_byte addr=0x{:08X} count={} byte=0x{byte:02X}",
                self.regs.eip,
                count_i32
            );
        }
        self.regs.eax = byte as u32;
        self.regs.eip = ret_addr;
        self.regs.esp = esp.wrapping_add(4);
        true
    }

    fn fast_table_setup(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_SETUP").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TABLE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_setup skip: {reason}");
            }
        };
        let ebp = self.regs.ebp;
        let esi_init = match self.read_u32(ebp.wrapping_sub(0x18)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("esi_init");
                return false;
            }
        };
        let ebx = self.regs.ebx;
        let rhs = match self.read_u32(ebp.wrapping_sub(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("rhs");
                return false;
            }
        };
        let al = (ebx as u8).wrapping_sub(rhs as u8);
        if self.write_u8(ebp.wrapping_add(0x11), al).is_err() {
            log_skip("write_al");
            return false;
        }
        let word_ptr = match self.read_u32(ebp.wrapping_add(0x1C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("word_ptr");
                return false;
            }
        };
        let word_value = match self.read_u16(word_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("word_value");
                return false;
            }
        };
        let ecx_cmp = word_value as u32;
        let mut eax = 0u32;
        if ecx_cmp < esi_init {
            if self.write_u8(ebp.wrapping_add(0x10), 0).is_err() {
                log_skip("write_zero");
                return false;
            }
        } else if ecx_cmp == esi_init {
            if self.write_u8(ebp.wrapping_add(0x10), 0x60).is_err() {
                log_skip("write_60");
                return false;
            }
        } else {
            let table1 = match self.read_u32(ebp.wrapping_sub(0x1C)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table1");
                    return false;
                }
            };
            let idx = ecx_cmp.wrapping_mul(2);
            let table_byte = match self.read_u8(table1.wrapping_add(idx)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table_byte");
                    return false;
                }
            };
            if self
                .write_u8(ebp.wrapping_add(0x10), table_byte)
                .is_err()
            {
                log_skip("write_table_byte");
                return false;
            }
            let table2 = match self.read_u32(ebp.wrapping_sub(0x20)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table2");
                    return false;
                }
            };
            let table_word = match self.read_u16(table2.wrapping_add(idx)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table_word");
                    return false;
                }
            };
            eax = (table2 & 0xFFFF_0000) | table_word as u32;
        }

        let ax = (eax & 0xFFFF) as u16;
        if self.write_u16(ebp.wrapping_add(0x12), ax).is_err() {
            log_skip("write_ax");
            return false;
        }

        let ecx_before = ebx;
        let ecx_sub = ecx_before.wrapping_sub(rhs);
        let sub_zf = ecx_sub == 0;
        let sub_sf = (ecx_sub & 0x8000_0000) != 0;
        let sub_of = ((ecx_before ^ rhs) & (ecx_before ^ ecx_sub) & 0x8000_0000) != 0;
        let sub_cf = ecx_before < rhs;
        let sub_pf = (ecx_sub as u8).count_ones().is_multiple_of(2);

        let count = ecx_sub & 0x1F;
        let mut esi = 1u32;
        let (zf, sf, of, cf, pf) = if count == 0 {
            (sub_zf, sub_sf, sub_of, sub_cf, sub_pf)
        } else {
            esi = 1u32.wrapping_shl(count);
            let result = esi;
            let cf = ((1u32 >> (32 - count)) & 1) != 0;
            let of = if count == 1 {
                ((result ^ 1) & 0x8000_0000) != 0
            } else {
                sub_of
            };
            let pf = (result as u8).count_ones().is_multiple_of(2);
            (result == 0, (result & 0x8000_0000) != 0, of, cf, pf)
        };
        self.set_flags(zf, sf, of, cf, pf);
        self.regs.esi = esi;

        if self
            .write_u32(ebp.wrapping_sub(0x38), self.regs.edx)
            .is_err()
        {
            log_skip("write_edx");
            return false;
        }
        let eax_stride = esi.wrapping_mul(4);
        if self
            .write_u32(ebp.wrapping_sub(0x30), eax_stride)
            .is_err()
        {
            log_skip("write_stride");
            return false;
        }

        self.regs.eax = eax_stride;
        self.regs.ecx = rhs;
        let eip_offset = 0x57;
        self.regs.eip = target.wrapping_add(eip_offset);
        if trace && !FAST_TABLE_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_table_setup addr=0x{:08X} ecx=0x{:08X} esi=0x{:08X}",
                target, self.regs.ecx, self.regs.esi
            );
        }
        true
    }

    fn fast_table_stride(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_STRIDE").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TABLE_STRIDE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_stride skip: {reason}");
            }
        };
        let ebp = self.regs.ebp;
        let shift_src = match self.read_u32(ebp.wrapping_sub(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("shift_src");
                return false;
            }
        };
        let shift = shift_src & 0x1F;
        let count = match self.read_u32(ebp.wrapping_sub(0x0C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count");
                return false;
            }
        };
        let base = match self.read_u32(ebp.wrapping_sub(0x08)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("base");
                return false;
            }
        };
        let index = count.wrapping_shr(shift).wrapping_add(self.regs.edx);
        let ecx = base.wrapping_add(index.wrapping_mul(4));
        let value = match self.read_u32(ebp.wrapping_add(0x10)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("value");
                return false;
            }
        };
        let saved_eax = self.regs.eax;
        let saved_ecx = self.regs.ecx;
        let saved_eip = self.regs.eip;
        let saved_flags = self.flags;
        self.regs.eax = value;
        self.regs.ecx = ecx;
        let loop_entry = target.wrapping_add(0x10);
        if self.fast_strided_store(loop_entry) {
            if trace && !FAST_TABLE_STRIDE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!(
                    "[pe_vm] fast_table_stride addr=0x{:08X} index=0x{:08X}",
                    target, index
                );
            }
            return true;
        }
        self.regs.eax = saved_eax;
        self.regs.ecx = saved_ecx;
        self.regs.eip = saved_eip;
        self.flags = saved_flags;
        false
    }

    fn fast_table_chain(&mut self, loop_entry: u32, mut eip: u32) -> bool {
        let limit = parse_env_usize("PE_VM_FAST_TABLE_CHAIN_LIMIT")
            .unwrap_or(1_000_000)
            .max(1);
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_CHAIN").is_ok();
        if self.fast_zlib_uncompress(eip) {
            return true;
        }
        if trace && !FAST_TABLE_CHAIN_START_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_table_chain start loop=0x{:08X} eip=0x{:08X} limit={limit}",
                loop_entry, eip
            );
        }
        let mut steps = 0usize;
        let setup_a18 = loop_entry.wrapping_sub(0x9E);
        let setup_a20 = loop_entry.wrapping_sub(0x96);
        let stride = loop_entry.wrapping_sub(0x3F);
        let lea_ecx = loop_entry.wrapping_sub(0x26);
        let mask_shift = loop_entry.wrapping_sub(0x23);
        let masked_add = loop_entry.wrapping_sub(0x0F);
        loop {
            if steps >= limit {
                if trace && !FAST_TABLE_CHAIN_LOGGED.swap(true, Ordering::SeqCst) {
                    eprintln!(
                        "[pe_vm] fast_table_chain limit loop=0x{:08X} eip=0x{:08X} steps={steps}",
                        loop_entry, eip
                    );
                }
                return steps > 0;
            }
            let ok = if eip == loop_entry {
                self.fast_table_loop(loop_entry)
            } else if eip == setup_a18 || eip == setup_a20 {
                self.fast_table_setup(eip)
            } else if eip == stride {
                self.fast_table_stride(eip)
            } else if eip == lea_ecx {
                self.regs.ecx = self.regs.ebx.wrapping_sub(1);
                self.regs.eip = mask_shift;
                true
            } else if eip == mask_shift {
                self.fast_mask_shift(mask_shift)
            } else if eip == masked_add {
                self.fast_masked_add(masked_add)
            } else {
                return steps > 0;
            };
            if !ok {
                return steps > 0;
            }
            steps += 1;
            eip = self.regs.eip;
        }
    }

    fn fast_table_scan(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_SCAN").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TABLE_SCAN_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_scan skip: {reason}");
            }
        };
        let mut eax = self.regs.eax;
        let mut ebx = self.regs.ebx;
        let mut edx = self.regs.edx;
        let mut esi = self.regs.esi;
        let edi = self.regs.edi;
        let mut exit_from_test = false;
        loop {
            let value = match self.read_u16(esi) {
                Ok(value) => value as u32,
                Err(_) => {
                    log_skip("read");
                    return false;
                }
            };
            eax = eax.wrapping_sub(value);
            if (eax as i32) <= 0 {
                exit_from_test = true;
                break;
            }
            edx = edx.wrapping_add(1);
            ebx = ebx.wrapping_add(1);
            esi = esi.wrapping_add(2);
            eax = eax.wrapping_add(eax);
            if edx >= edi {
                break;
            }
        }
        if exit_from_test {
            let zf = eax == 0;
            let sf = (eax & 0x8000_0000) != 0;
            let pf = (eax as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, false, false, pf);
        } else {
            let cmp_result = edx.wrapping_sub(edi);
            let zf = cmp_result == 0;
            let sf = (cmp_result & 0x8000_0000) != 0;
            let of = ((edx ^ edi) & (edx ^ cmp_result) & 0x8000_0000) != 0;
            let cf = edx < edi;
            let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, of, cf, pf);
        }
        self.regs.eax = eax;
        self.regs.ebx = ebx;
        self.regs.edx = edx;
        self.regs.esi = esi;
        self.regs.eip = target.wrapping_add(FAST_TABLE_SCAN_BYTES.len() as u32);
        if trace && !FAST_TABLE_SCAN_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_table_scan addr=0x{:08X} eax=0x{:08X} edx=0x{:08X}",
                target, eax, edx
            );
        }
        true
    }

    fn fast_table_copy_loop(&mut self, target: u32) -> bool {
        const LIMIT: u32 = 0x1DE6;
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_COPY").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TABLE_COPY_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_copy_loop skip: {reason}");
            }
        };
        if !matches_pattern_at(self, target, &FAST_TABLE_COPY_BYTES, &FAST_TABLE_COPY_MASK) {
            log_skip("pattern");
            return false;
        }
        let ebp = self.regs.ebp;
        let idx = match self.read_u32(ebp.wrapping_sub(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("idx");
                return false;
            }
        };
        let start = idx.wrapping_add(1);
        let exit_eip = target.wrapping_add(FAST_TABLE_COPY_BYTES.len() as u32);
        if start >= LIMIT {
            if self.write_u32(ebp.wrapping_sub(4), start).is_err() {
                log_skip("write_idx");
                return false;
            }
            self.regs.ecx = start;
            let cmp_result = start.wrapping_sub(LIMIT);
            let zf = cmp_result == 0;
            let sf = (cmp_result & 0x8000_0000) != 0;
            let of = ((start ^ LIMIT) & (start ^ cmp_result) & 0x8000_0000) != 0;
            let cf = start < LIMIT;
            let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, of, cf, pf);
            self.regs.eip = exit_eip;
            if trace && !FAST_TABLE_COPY_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!(
                    "[pe_vm] fast_table_copy_loop addr=0x{:08X} start={} limit={} (empty)",
                    target, start, LIMIT
                );
            }
            return true;
        }
        let dest_base = match self.read_u32(ebp.wrapping_add(0x0C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("dest_base");
                return false;
            }
        };
        let src_base = match self.read_u32(target.wrapping_add(29)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("src_base");
                return false;
            }
        };
        let remaining = LIMIT.wrapping_sub(start);
        let Some(src_start) = src_base.checked_add(start) else {
            log_skip("src_overflow");
            return false;
        };
        let Some(dest_start) = dest_base.checked_add(start) else {
            log_skip("dest_overflow");
            return false;
        };
        if src_start < self.base || dest_start < self.base {
            log_skip("addr_base");
            return false;
        }
        let len = remaining as usize;
        let src_offset = (src_start - self.base) as usize;
        let dest_offset = (dest_start - self.base) as usize;
        let src_end = src_offset.saturating_add(len);
        let dest_end = dest_offset.saturating_add(len);
        if src_end > self.memory.len() || dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        self.memory
            .copy_within(src_offset..src_offset + len, dest_offset);
        if self.write_u32(ebp.wrapping_sub(4), LIMIT).is_err() {
            log_skip("write_idx");
            return false;
        }
        let last_idx = LIMIT.wrapping_sub(1);
        let Some(last_dest) = dest_base.checked_add(last_idx) else {
            log_skip("dest_last_overflow");
            return false;
        };
        self.regs.eax = last_idx;
        self.regs.edx = last_dest;
        self.regs.ecx = LIMIT;
        self.set_flags(true, false, false, false, true);
        self.regs.eip = exit_eip;
        if trace && !FAST_TABLE_COPY_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_table_copy_loop addr=0x{:08X} src=0x{:08X} dest=0x{:08X} start={} end={}",
                target, src_base, dest_base, start, LIMIT
            );
        }
        true
    }

    fn fast_table_fill_ff(&mut self, target: u32) -> bool {
        const TABLE_LIMIT: u32 = 0x1DE6;
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_FILL").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TABLE_FILL_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_fill_ff skip: {reason}");
            }
        };
        if !matches_pattern_at(self, target, &FAST_TABLE_FILL_FF_BYTES, &FAST_TABLE_FILL_FF_MASK) {
            log_skip("pattern");
            return false;
        }
        let ebp = self.regs.ebp;
        let idx = match self.read_u32(ebp.wrapping_sub(8)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("idx");
                return false;
            }
        };
        let start = idx.wrapping_add(1);
        let limit_addr = match self.read_u32(target.wrapping_add(14)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit_addr");
                return false;
            }
        };
        let limit_addr2 = match self.read_u32(target.wrapping_add(83)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit_addr2");
                return false;
            }
        };
        if limit_addr2 != limit_addr {
            log_skip("limit_addr_mismatch");
            return false;
        }
        let limit = match self.read_u32(limit_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit");
                return false;
            }
        };
        let rel = match self.read_u32(target.wrapping_add(20)) {
            Ok(value) => value as i32,
            Err(_) => {
                log_skip("jge_rel");
                return false;
            }
        };
        let exit_eip = target.wrapping_add(24).wrapping_add(rel as u32);
        if start >= limit {
            if self.write_u32(ebp.wrapping_sub(8), start).is_err() {
                log_skip("write_idx");
                return false;
            }
            self.regs.eax = start;
            self.regs.ecx = start;
            let cmp_result = start.wrapping_sub(limit);
            let zf = cmp_result == 0;
            let sf = (cmp_result & 0x8000_0000) != 0;
            let of = ((start ^ limit) & (start ^ cmp_result) & 0x8000_0000) != 0;
            let cf = start < limit;
            let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, of, cf, pf);
            self.regs.eip = exit_eip;
            if trace && !FAST_TABLE_FILL_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!(
                    "[pe_vm] fast_table_fill_ff addr=0x{:08X} start={} limit={} (empty)",
                    target, start, limit
                );
            }
            return true;
        }
        let out = match self.read_u32(ebp.wrapping_sub(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("out");
                return false;
            }
        };
        let base = match self.read_u32(target.wrapping_add(29)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("base");
                return false;
            }
        };
        let base2 = match self.read_u32(target.wrapping_add(48)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("base2");
                return false;
            }
        };
        let base3 = match self.read_u32(target.wrapping_add(67)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("base3");
                return false;
            }
        };
        if base != base2 || base != base3 {
            log_skip("base_mismatch");
            return false;
        }
        let remaining = limit.wrapping_sub(start);
        let fill_len = match remaining.checked_mul(3) {
            Some(value) => value,
            None => {
                log_skip("fill_overflow");
                return false;
            }
        };
        let out_final = match out.checked_add(fill_len) {
            Some(value) => value,
            None => {
                log_skip("out_overflow");
                return false;
            }
        };
        let out_after = match out_final.checked_add(2) {
            Some(value) => value,
            None => {
                log_skip("out_after_overflow");
                return false;
            }
        };
        if out_after > TABLE_LIMIT {
            log_skip("out_limit");
            return false;
        }
        if base < self.base {
            log_skip("base_addr");
            return false;
        }
        let base_offset = (base - self.base) as usize;
        let out_offset = out as usize;
        let fill_len_usize = fill_len as usize;
        let start_offset = match base_offset.checked_add(out_offset) {
            Some(value) => value,
            None => {
                log_skip("start_offset");
                return false;
            }
        };
        let end_offset = match start_offset.checked_add(fill_len_usize) {
            Some(value) => value,
            None => {
                log_skip("end_offset");
                return false;
            }
        };
        let zero_offset = match base_offset.checked_add(out_final as usize) {
            Some(value) => value,
            None => {
                log_skip("zero_offset");
                return false;
            }
        };
        if end_offset > self.memory.len() || zero_offset.saturating_add(2) > self.memory.len() {
            log_skip("range");
            return false;
        }
        if fill_len_usize > 0 {
            self.memory[start_offset..start_offset + fill_len_usize].fill(0xFF);
        }
        self.memory[zero_offset] = 0;
        self.memory[zero_offset + 1] = 0;
        if self
            .write_u32(ebp.wrapping_sub(4), out_after)
            .is_err()
        {
            log_skip("write_out");
            return false;
        }
        if self.write_u32(ebp.wrapping_sub(8), limit).is_err() {
            log_skip("write_idx");
            return false;
        }
        if self
            .write_u32(ebp.wrapping_sub(0xa4), out_final)
            .is_err()
        {
            log_skip("write_mark0");
            return false;
        }
        if self
            .write_u32(ebp.wrapping_sub(0xac), out_final.wrapping_add(1))
            .is_err()
        {
            log_skip("write_mark1");
            return false;
        }
        self.regs.eax = limit;
        self.regs.ecx = limit;
        self.regs.edx = limit.wrapping_sub(1);
        self.set_flags(true, false, false, false, true);
        self.regs.eip = exit_eip;
        if trace && !FAST_TABLE_FILL_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_table_fill_ff addr=0x{:08X} base=0x{:08X} start={} limit={} out={} bytes={}",
                target, base, start, limit, out, fill_len
            );
        }
        true
    }

    fn fast_table_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_TABLE_LOOP").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TABLE_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_loop skip: {reason}");
            }
        };
        let ebp = self.regs.ebp;
        let edi = self.regs.edi;
        let mut ebx = self.regs.ebx;
        let mut edx = self.regs.edx;
        let mut esi = self.regs.esi;
        let mut eax = match self.read_u32(ebp.wrapping_add(0x1C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("eax_ptr");
                return false;
            }
        };
        eax = eax.wrapping_add(2);
        if self.write_u32(ebp.wrapping_sub(0x0C), edx).is_err() {
            log_skip("save_edx");
            return false;
        }
        let word_addr = ebp
            .wrapping_sub(0x58)
            .wrapping_add(ebx.wrapping_mul(2));
        let word = match self.read_u16(word_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("word");
                return false;
            }
        };
        let word = word.wrapping_add(0xFFFF);
        if self.write_u16(word_addr, word).is_err() {
            log_skip("word_write");
            return false;
        }
        if self.write_u32(ebp.wrapping_add(0x1C), eax).is_err() {
            log_skip("eax_write");
            return false;
        }
        let mut ecx = if word != 0 {
            0x0000_FFFF
        } else {
            let cmp_result = ebx.wrapping_sub(edi);
            let zf = cmp_result == 0;
            let sf = (cmp_result & 0x8000_0000) != 0;
            let of = ((ebx ^ edi) & (ebx ^ cmp_result) & 0x8000_0000) != 0;
            let cf = ebx < edi;
            let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, of, cf, pf);
            if zf {
                self.regs.eax = eax;
                self.regs.ebx = ebx;
                self.regs.ecx = 0x0000_FFFF;
                self.regs.edx = edx;
                self.regs.esi = esi;
                self.regs.eip = target.wrapping_add(0xF2);
                if trace && !FAST_TABLE_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                    eprintln!("[pe_vm] fast_table_loop addr=0x{:08X} branch=cmp_edi", target);
                }
                return true;
            }
            let word_value = match self.read_u16(eax) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("word_value");
                    return false;
                }
            };
            eax = word_value as u32;
            let base_table = match self.read_u32(ebp.wrapping_add(0x0C)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("base_table");
                    return false;
                }
            };
            let ebx_word = match self.read_u16(base_table.wrapping_add(eax.wrapping_mul(2))) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table_value");
                    return false;
                }
            };
            ebx = ebx_word as u32;
            if self.write_u32(ebp.wrapping_sub(0x10), ebx).is_err() {
                log_skip("store_ebx");
                return false;
            }
            base_table
        };

        eax = match self.read_u32(ebp.wrapping_sub(0x14)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit");
                return false;
            }
        };
        let cmp_result = ebx.wrapping_sub(eax);
        let zf = cmp_result == 0;
        let sf = (cmp_result & 0x8000_0000) != 0;
        let of = ((ebx ^ eax) & (ebx ^ cmp_result) & 0x8000_0000) != 0;
        let cf = ebx < eax;
        let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
        self.set_flags(zf, sf, of, cf, pf);
        if ebx <= eax {
            self.regs.eax = eax;
            self.regs.ebx = ebx;
            self.regs.ecx = ecx;
            self.regs.edx = edx;
            self.regs.esi = esi;
            self.regs.eip = target.wrapping_sub(0x9E);
            if trace && !FAST_TABLE_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_loop addr=0x{:08X} branch=jbe", target);
            }
            return true;
        }

        esi = match self.read_u32(ebp.wrapping_sub(0x34)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("esi_mask");
                return false;
            }
        };
        esi &= edx;
        edx = match self.read_u32(ebp.wrapping_sub(0x24)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("edx_restore");
                return false;
            }
        };
        if self.write_u32(ebp.wrapping_sub(0x30), esi).is_err() {
            log_skip("store_mask");
            return false;
        }
        let cmp_mask = match self.read_u32(ebp.wrapping_sub(0x2C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("mask_limit");
                return false;
            }
        };
        if esi == cmp_mask {
            self.regs.eax = eax;
            self.regs.ebx = ebx;
            self.regs.ecx = ecx;
            self.regs.edx = edx;
            self.regs.esi = esi;
            self.regs.eip = target.wrapping_sub(0x96);
            if trace && !FAST_TABLE_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_loop addr=0x{:08X} branch=mask_eq", target);
            }
            return true;
        }

        let mut edx_next = match self.read_u32(ebp.wrapping_sub(0x04)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("edx_next");
                return false;
            }
        };
        if edx_next == 0 {
            edx_next = eax;
        }
        ecx = match self.read_u32(ebp.wrapping_sub(0x08)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ecx_base");
                return false;
            }
        };
        let eax_base = match self.read_u32(ebp.wrapping_sub(0x38)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("eax_base");
                return false;
            }
        };
        ebx = ebx.wrapping_sub(edx_next);
        if self.write_u32(ebp.wrapping_sub(0x04), edx_next).is_err() {
            log_skip("store_edx_next");
            return false;
        }
        edx = edx_next.wrapping_add(ebx);
        ecx = ecx.wrapping_add(eax_base.wrapping_mul(4));
        if self.write_u32(ebp.wrapping_sub(0x08), ecx).is_err() {
            log_skip("store_ecx");
            return false;
        }
        let shift = ebx & 0x1F;
        let mut eax_shift = 1u32.wrapping_shl(shift);

        if edx < edi {
            let mut esi_ptr = ebp
                .wrapping_sub(0x58)
                .wrapping_add(edx.wrapping_mul(2));
            loop {
                let word = match self.read_u16(esi_ptr) {
                    Ok(value) => value as u32,
                    Err(_) => {
                        log_skip("loop_word");
                        return false;
                    }
                };
                eax_shift = eax_shift.wrapping_sub(word);
                if (eax_shift as i32) <= 0 {
                    break;
                }
                edx = edx.wrapping_add(1);
                ebx = ebx.wrapping_add(1);
                esi_ptr = esi_ptr.wrapping_add(2);
                eax_shift = eax_shift.wrapping_add(eax_shift);
                if edx >= edi {
                    break;
                }
            }
        }

        esi = match self.read_u32(ebp.wrapping_sub(0x30)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("reload_esi");
                return false;
            }
        };
        let mut eax_acc = match self.read_u32(ebp.wrapping_sub(0x28)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("acc");
                return false;
            }
        };
        let shift2 = ebx & 0x1F;
        edx = 1u32.wrapping_shl(shift2);
        eax_acc = eax_acc.wrapping_add(edx);
        if self.write_u32(ebp.wrapping_sub(0x24), edx).is_err() {
            log_skip("store_edx");
            return false;
        }
        if self.write_u32(ebp.wrapping_sub(0x28), eax_acc).is_err() {
            log_skip("store_acc");
            return false;
        }
        let mode = match self.read_u32(ebp.wrapping_add(0x08)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("mode");
                return false;
            }
        };
        if (mode == 1 && eax_acc > 0x354) || (mode == 2 && eax_acc > 0x250) {
            self.regs.eax = eax_acc;
            self.regs.ebx = ebx;
            self.regs.ecx = mode;
            self.regs.edx = edx;
            self.regs.esi = esi;
            self.regs.eip = target.wrapping_sub(0xAA);
            if trace && !FAST_TABLE_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_table_loop addr=0x{:08X} branch=limit", target);
            }
            return true;
        }

        if self.write_u32(ebp.wrapping_sub(0x2C), esi).is_err() {
            log_skip("store_esi");
            return false;
        }
        let table_ptr_ptr = match self.read_u32(ebp.wrapping_add(0x14)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("table_ptr_ptr");
                return false;
            }
        };
        let table_ptr = match self.read_u32(table_ptr_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("table_ptr");
                return false;
            }
        };
        let offset = esi.wrapping_mul(4);
        if self
            .write_u8(table_ptr.wrapping_add(offset), (ebx & 0xFF) as u8)
            .is_err()
        {
            log_skip("store_bl");
            return false;
        }
        let cl_val = match self.read_u32(ebp.wrapping_sub(0x14)) {
            Ok(value) => value as u8,
            Err(_) => {
                log_skip("cl_val");
                return false;
            }
        };
        let saved_ebx = match self.read_u32(ebp.wrapping_sub(0x10)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("saved_ebx");
                return false;
            }
        };
        if self
            .write_u8(table_ptr.wrapping_add(offset).wrapping_add(1), cl_val)
            .is_err()
        {
            log_skip("store_cl");
            return false;
        }
        let base_ptr = match self.read_u32(table_ptr_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("base_ptr");
                return false;
            }
        };
        let eax_val = match self.read_u32(ebp.wrapping_sub(0x08)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("eax_val");
                return false;
            }
        };
        let diff = eax_val.wrapping_sub(base_ptr) as i32;
        let shifted = diff >> 2;
        if self
            .write_u16(
                base_ptr.wrapping_add(offset).wrapping_add(2),
                shifted as u16,
            )
            .is_err()
        {
            log_skip("store_ax");
            return false;
        }

        self.regs.eax = shifted as u32;
        self.regs.ebx = saved_ebx;
        self.regs.ecx = base_ptr;
        self.regs.edx = edx;
        self.regs.esi = esi;
        self.regs.eip = target.wrapping_sub(0x96);
        if trace && !FAST_TABLE_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_table_loop addr=0x{:08X} ebx=0x{:08X} edx=0x{:08X}",
                target, self.regs.ebx, self.regs.edx
            );
        }
        true
    }

    fn fast_store_block(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_STORE_BLOCK").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_STORE_BLOCK_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_store_block skip: {reason}");
            }
        };
        let ebp = self.regs.ebp;
        let mut edx = self.regs.edx;
        let esi = self.regs.esi;
        if esi == 0 || edx == 0 {
            log_skip("step_or_edx_zero");
            return false;
        }
        if !edx.is_multiple_of(esi) {
            log_skip("edx_not_divisible");
            return false;
        }
        let mut eax = match self.read_u32(ebp.wrapping_sub(0x0C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count");
                return false;
            }
        };
        let shift = self.regs.ecx & 0x1F;
        eax = eax.wrapping_shr(shift);
        let ecx_base = match self.read_u32(ebp.wrapping_sub(0x08)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("base");
                return false;
            }
        };
        let index = eax.wrapping_add(edx);
        let mut ecx = ecx_base.wrapping_add(index.wrapping_mul(4));
        let store_value = match self.read_u32(ebp.wrapping_add(0x10)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("store_value");
                return false;
            }
        };
        let stride = match self.read_u32(ebp.wrapping_sub(0x30)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("stride");
                return false;
            }
        };
        if stride == 0 {
            log_skip("stride_zero");
            return false;
        }
        let iterations = edx / esi;
        for _ in 0..iterations {
            ecx = ecx.wrapping_sub(stride);
            if self.write_u32(ecx, store_value).is_err() {
                log_skip("write");
                return false;
            }
            edx = edx.wrapping_sub(esi);
        }
        self.regs.eax = store_value;
        self.regs.ecx = ecx;
        self.regs.edx = edx;
        self.regs.eip = target.wrapping_add(0x19);
        if trace && !FAST_STORE_BLOCK_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_store_block addr=0x{:08X} iters={iterations} stride={stride}",
                target
            );
        }
        true
    }

    fn fast_mask_shift(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MASK_SHIFT").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_MASK_SHIFT_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_mask_shift skip: {reason}");
            }
        };
        let ebp = self.regs.ebp;
        let ebx = self.regs.ebx;
        let ecx = match self.read_u32(ebp.wrapping_sub(0x0C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("mask");
                return false;
            }
        };
        let shift = ebx.wrapping_sub(1) & 0x1F;
        let mut edx = 1u32.wrapping_shl(shift);
        while edx != 0 && (ecx & edx) != 0 {
            edx >>= 1;
        }
        self.regs.ecx = ecx;
        self.regs.edx = edx;
        self.regs.eip = target.wrapping_add(FAST_MASK_SHIFT_BYTES.len() as u32);
        if trace && !FAST_MASK_SHIFT_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_mask_shift addr=0x{:08X} shift={shift} edx=0x{edx:08X}",
                target
            );
        }
        true
    }

    fn fast_strided_store(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_STRIDE").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_STRIDE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_strided_store skip: {reason}");
            }
        };
        let mut ecx = self.regs.ecx;
        let mut edx = self.regs.edx;
        let eax = self.regs.eax;
        let step = self.regs.esi;
        if step == 0 || edx == 0 {
            log_skip("step_or_edx_zero");
            return false;
        }
        if !edx.is_multiple_of(step) {
            log_skip("edx_not_divisible");
            return false;
        }
        let stride_ptr = self.regs.ebp.wrapping_sub(0x30);
        let stride = match self.read_u32(stride_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("stride");
                return false;
            }
        };
        if stride == 0 {
            log_skip("stride_zero");
            return false;
        }
        let iterations = edx / step;
        for _ in 0..iterations {
            ecx = ecx.wrapping_sub(stride);
            if self.write_u32(ecx, eax).is_err() {
                log_skip("write");
                return false;
            }
            edx = edx.wrapping_sub(step);
        }
        self.regs.ecx = ecx;
        self.regs.edx = edx;
        self.flags.zf = true;
        self.flags.sf = false;
        self.flags.of = false;
        self.flags.cf = false;
        self.flags.pf = true;
        self.regs.eip = target.wrapping_add(9);
        if trace && !FAST_STRIDE_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_strided_store addr=0x{:08X} step={step} stride={stride} iters={iterations}",
                target
            );
        }
        true
    }

    fn fast_putc_block(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_PUTC_BLOCK").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_PUTC_BLOCK_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_putc_block skip: {reason}");
            }
        };
        let count = self.regs.ebx;
        if count == 0 {
            log_skip("count_zero");
            return false;
        }
        let ebp = self.regs.ebp;
        let out_ptr = self.regs.eax;
        let state_ptr = self.regs.edi;
        if out_ptr == 0 || state_ptr == 0 {
            log_skip("ptr_zero");
            return false;
        }
        let input_ptr = match self.read_u32(ebp.wrapping_add(0x08)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("input_ptr");
                return false;
            }
        };
        if input_ptr == 0 {
            log_skip("input_zero");
            return false;
        }
        let flags = match self.read_u8(state_ptr.wrapping_add(0x0C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("flags");
                return false;
            }
        };
        let skip_write = if flags & 0x40 != 0 {
            match self.read_u32(state_ptr.wrapping_add(8)) {
                Ok(value) => value == 0,
                Err(_) => {
                    log_skip("field8");
                    return false;
                }
            }
        } else {
            false
        };
        let out_val = match self.read_u32(out_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("out_val");
                return false;
            }
        };
        if out_val == 0xFFFF_FFFF {
            log_skip("out_val_max");
            return false;
        }
        let count_u32 = count;
        if out_val > 0xFFFF_FFFFu32.wrapping_sub(count_u32) {
            log_skip("out_overflow");
            return false;
        }

        if skip_write {
            if self
                .write_u32(out_ptr, out_val.wrapping_add(count_u32))
                .is_err()
            {
                log_skip("write_out");
                return false;
            }
            let new_input = match input_ptr.checked_add(count_u32) {
                Some(value) => value,
                None => {
                    log_skip("input_overflow");
                    return false;
                }
            };
            if self.write_u32(ebp.wrapping_add(0x08), new_input).is_err() {
                log_skip("write_input");
                return false;
            }
            self.regs.ebx = 0;
            self.regs.eax = out_ptr;
            self.regs.eip = target.wrapping_add(0x35);
            if trace && !FAST_PUTC_BLOCK_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!(
                    "[pe_vm] fast_putc_block addr=0x{:08X} count={count_u32} skip_write",
                    target
                );
            }
            return true;
        }

        let remaining = match self.read_u32(state_ptr.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("remaining");
                return false;
            }
        };
        if remaining < count_u32 {
            log_skip("remaining_lt_count");
            return false;
        }
        let buf_ptr = match self.read_u32(state_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("buf_ptr");
                return false;
            }
        };
        if buf_ptr == 0 {
            log_skip("buf_zero");
            return false;
        }
        if input_ptr < self.base || buf_ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let in_offset = (input_ptr - self.base) as usize;
        let out_offset = (buf_ptr - self.base) as usize;
        let len = count_u32 as usize;
        if in_offset.saturating_add(len) > self.memory.len()
            || out_offset.saturating_add(len) > self.memory.len()
        {
            log_skip("range");
            return false;
        }
        // copy_within handles overlapping ranges without extra allocation.
        self.memory
            .copy_within(in_offset..in_offset + len, out_offset);

        let new_buf = buf_ptr.wrapping_add(count_u32);
        let new_remaining = remaining.wrapping_sub(count_u32);
        if self.write_u32(state_ptr, new_buf).is_err() {
            log_skip("write_buf");
            return false;
        }
        if self
            .write_u32(state_ptr.wrapping_add(4), new_remaining)
            .is_err()
        {
            log_skip("write_remaining");
            return false;
        }
        if self
            .write_u32(out_ptr, out_val.wrapping_add(count_u32))
            .is_err()
        {
            log_skip("write_out");
            return false;
        }
        let new_input = match input_ptr.checked_add(count_u32) {
            Some(value) => value,
            None => {
                log_skip("input_overflow");
                return false;
            }
        };
        if self.write_u32(ebp.wrapping_add(0x08), new_input).is_err() {
            log_skip("write_input");
            return false;
        }
        self.regs.ebx = 0;
        self.regs.eax = out_ptr;
        self.regs.eip = target.wrapping_add(0x35);
        if trace && !FAST_PUTC_BLOCK_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_putc_block addr=0x{:08X} count={count_u32}",
                target
            );
        }
        true
    }

    fn fast_memmove(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MEMMOVE").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_MEMMOVE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_memmove skip: {reason}");
            }
        };
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        let dest = match self.read_u32(esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("dest");
                return false;
            }
        };
        let src = match self.read_u32(esp.wrapping_add(8)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("src");
                return false;
            }
        };
        let len = match self.read_u32(esp.wrapping_add(12)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("len");
                return false;
            }
        } as usize;
        if len == 0 {
            self.regs.eax = dest;
            self.regs.eip = ret_addr;
            self.regs.esp = esp.wrapping_add(4);
            return true;
        }
        if dest == 0 || src == 0 {
            log_skip("ptr_zero");
            return false;
        }
        if dest < self.base || src < self.base {
            log_skip("addr_base");
            return false;
        }
        let dest_offset = (dest - self.base) as usize;
        let src_offset = (src - self.base) as usize;
        let dest_end = dest_offset.saturating_add(len);
        let src_end = src_offset.saturating_add(len);
        if dest_end > self.memory.len() || src_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        self.memory
            .copy_within(src_offset..src_offset + len, dest_offset);

        self.regs.eax = dest;
        self.regs.eip = ret_addr;
        self.regs.esp = esp.wrapping_add(4);
        if trace && !FAST_MEMMOVE_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_memmove addr=0x{:08X} dest=0x{:08X} src=0x{:08X} len={}",
                target, dest, src, len
            );
        }
        true
    }

    fn fast_memset_func(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MEMSET_FUNC").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_MEMSET_FUNC_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_memset_func skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_MEMSET_FUNC_BYTES,
            &FAST_MEMSET_FUNC_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        let dest = match self.read_u32(esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("dest");
                return false;
            }
        };
        let value = match self.read_u8(esp.wrapping_add(8)) {
            Ok(byte) => byte,
            Err(_) => {
                log_skip("value");
                return false;
            }
        };
        let len = match self.read_u32(esp.wrapping_add(12)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("len");
                return false;
            }
        };
        if len == 0 {
            self.regs.eax = dest;
            self.regs.eip = ret_addr;
            self.regs.esp = esp.wrapping_add(4);
            return true;
        }
        if dest == 0 || dest < self.base {
            log_skip("addr_base");
            return false;
        }
        let len_usize = match usize::try_from(len) {
            Ok(value) => value,
            Err(_) => {
                log_skip("len_range");
                return false;
            }
        };
        let dest_offset = (dest - self.base) as usize;
        let dest_end = dest_offset.saturating_add(len_usize);
        if dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        self.memory[dest_offset..dest_offset + len_usize].fill(value);
        self.regs.eax = dest;
        self.regs.eip = ret_addr;
        self.regs.esp = esp.wrapping_add(4);
        if trace && !FAST_MEMSET_FUNC_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_memset_func addr=0x{:08X} dest=0x{:08X} len={} value=0x{value:02X}",
                target, dest, len
            );
        }
        true
    }

    fn fast_chkstk(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_CHKSTK").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_CHKSTK_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_chkstk skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_CHKSTK", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(self, target, &FAST_CHKSTK_BYTES, &FAST_CHKSTK_MASK) {
            log_skip("pattern");
            return false;
        }
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        let ret_bytes = if trace {
            let bytes = read_hotspot_bytes(self, ret_addr, 16);
            if bytes.is_empty() {
                String::new()
            } else {
                let mut line = String::new();
                for (idx, byte) in bytes.iter().enumerate() {
                    if idx > 0 {
                        line.push(' ');
                    }
                    line.push_str(&format!("{byte:02X}"));
                }
                line
            }
        } else {
            String::new()
        };
        let adjust_stack = if ret_addr >= self.base {
            let offset = (ret_addr - self.base) as usize;
            if offset + 3 <= self.memory.len() {
                let b0 = self.memory[offset];
                let b1 = self.memory[offset + 1];
                let b2 = self.memory[offset + 2];
                let is_stack_adjust = matches!(
                    (b0, b1),
                    (0x81, 0xEC) | (0x83, 0xEC) | (0x81, 0xC4) | (0x83, 0xC4)
                        | (0x2B, 0xE0)
                        | (0x29, 0xC4)
                ) || (b0 == 0x8D
                    && matches!((b1, b2), (0xA4, 0x24) | (0x64, 0x24) | (0xA5, _) | (0x65, _)));
                !is_stack_adjust
            } else {
                log_skip("ret_bytes");
                return false;
            }
        } else {
            log_skip("ret_bytes");
            return false;
        };
        let size = self.regs.eax;
        if !adjust_stack {
            self.regs.eip = ret_addr;
            self.regs.esp = esp.wrapping_add(4);
            if trace && !FAST_CHKSTK_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!(
                    "[pe_vm] fast_chkstk addr=0x{:08X} size=0x{:08X} esp=0x{:08X} probe_only=1 ret=0x{:08X} bytes={}",
                    target, size, esp, ret_addr, ret_bytes
                );
            }
            return true;
        }
        let (mut new_esp, underflow) = esp.overflowing_sub(size);
        if underflow {
            new_esp = 0;
        }
        if self.write_u32(new_esp, ret_addr).is_err() {
            log_skip("write_ret");
            return false;
        }
        self.regs.esp = new_esp.wrapping_add(4);
        self.regs.eip = ret_addr;
        if trace && !FAST_CHKSTK_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_chkstk addr=0x{:08X} size=0x{:08X} esp=0x{:08X} new_esp=0x{:08X} probe_only=0 ret=0x{:08X} bytes={}",
                target, size, esp, new_esp, ret_addr, ret_bytes
            );
        }
        true
    }

    fn fast_atomic_addref(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_ATOMIC_ADDREF").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_ATOMIC_ADDREF_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_atomic_addref skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_ATOMIC_ADDREF", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(
            self,
            target,
            &FAST_ATOMIC_ADDREF_BYTES,
            &FAST_ATOMIC_ADDREF_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        let ecx = self.regs.ecx;
        if ecx < self.base {
            log_skip("addr_base");
            return false;
        }
        let count_addr = match ecx.checked_add(0x14) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        let count = match self.read_u32(count_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count");
                return false;
            }
        };
        let new_count = count.wrapping_add(1);
        if self.write_u32(count_addr, new_count).is_err() {
            log_skip("write");
            return false;
        }
        self.regs.edx = count;
        self.regs.eax = ecx.wrapping_add(0x08);
        self.regs.eip = ret_addr;
        self.regs.esp = esp.wrapping_add(4);
        if trace && !FAST_ATOMIC_ADDREF_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_atomic_addref addr=0x{:08X} this=0x{:08X} count=0x{:08X} new=0x{:08X}",
                target, ecx, count, new_count
            );
        }
        true
    }

    fn fast_atomic_release(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_ATOMIC_RELEASE").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_ATOMIC_RELEASE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_atomic_release skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_ATOMIC_RELEASE", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(
            self,
            target,
            &FAST_ATOMIC_RELEASE_BYTES,
            &FAST_ATOMIC_RELEASE_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        let edx = self.regs.edx;
        if edx < self.base {
            log_skip("addr_base");
            return false;
        }
        if self.regs.ecx != 0xFFFF_FFFF {
            log_skip("delta");
            return false;
        }
        let disp = match self.read_u8(target.wrapping_add(2)) {
            Ok(value) => value as i8 as i32,
            Err(_) => {
                log_skip("disp");
                return false;
            }
        };
        let count_addr = edx.wrapping_add(disp as u32);
        let count = match self.read_u32(count_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count");
                return false;
            }
        };
        let new_count = count.wrapping_sub(1);
        if (new_count as i32) <= 0 {
            log_skip("release_zero");
            return false;
        }
        if self.write_u32(count_addr, new_count).is_err() {
            log_skip("write");
            return false;
        }
        self.regs.eax = count_addr;
        self.regs.ecx = new_count;
        self.regs.eip = ret_addr;
        self.regs.esp = esp.wrapping_add(4);
        if trace && !FAST_ATOMIC_RELEASE_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_atomic_release addr=0x{:08X} this=0x{:08X} count=0x{:08X} new=0x{:08X}",
                target, edx, count, new_count
            );
        }
        true
    }

    fn fast_ptr_chain_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_PTR_CHAIN").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_PTR_CHAIN_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_ptr_chain_loop skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_PTR_CHAIN", true) {
            log_skip("disabled");
            return false;
        }
        let (pattern_len, use_ecx, set_esi) = if matches_pattern_at(
            self,
            target,
            &FAST_PTR_CHAIN_ESI_EDX_BYTES,
            &FAST_PTR_CHAIN_ESI_EDX_MASK,
        ) {
            (FAST_PTR_CHAIN_ESI_EDX_BYTES.len(), false, true)
        } else if matches_pattern_at(
            self,
            target,
            &FAST_PTR_CHAIN_ECX_BYTES,
            &FAST_PTR_CHAIN_ECX_MASK,
        ) {
            (FAST_PTR_CHAIN_ECX_BYTES.len(), true, false)
        } else if matches_pattern_at(
            self,
            target,
            &FAST_PTR_CHAIN_EDX_BYTES,
            &FAST_PTR_CHAIN_EDX_MASK,
        ) {
            (FAST_PTR_CHAIN_EDX_BYTES.len(), false, false)
        } else {
            log_skip("pattern");
            return false;
        };
        if !jnz_back_to_entry(self, target, pattern_len) {
            log_skip("loop");
            return false;
        }
        let count = if use_ecx { self.regs.ecx } else { self.regs.edx };
        if count == 0 {
            log_skip("count_zero");
            return false;
        }
        let max_iters = parse_env_usize("PE_VM_FAST_PTR_CHAIN_MAX").unwrap_or(1_000_000);
        if (count as usize) > max_iters {
            log_skip("count_limit");
            return false;
        }
        let mut ptr = self.regs.eax;
        let mut prev = ptr;
        for _ in 0..count {
            if set_esi {
                prev = ptr;
            }
            match self.read_u32(ptr.wrapping_add(0x38)) {
                Ok(next) => ptr = next,
                Err(_) => {
                    log_skip("read");
                    return false;
                }
            }
        }
        self.regs.eax = ptr;
        if set_esi {
            self.regs.esi = prev;
        }
        if use_ecx {
            self.regs.ecx = 0;
        } else {
            self.regs.edx = 0;
        }
        let cf = self.flags.cf;
        self.set_flags(true, false, false, cf, true);
        self.regs.eip = target.wrapping_add(pattern_len as u32);
        if trace && !FAST_PTR_CHAIN_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_ptr_chain_loop addr=0x{:08X} count={} ptr=0x{:08X} esi=0x{:08X}",
                target, count, ptr, self.regs.esi
            );
        }
        true
    }

    fn fast_mb_strchr(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MBSCHR").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_MBSCHR_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_mb_strchr skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_MBSCHR", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(self, target, &FAST_MBSCHR_BYTES, &FAST_MBSCHR_MASK) {
            log_skip("pattern");
            return false;
        }
        let target_val = match self.read_u32(self.regs.ebp.wrapping_add(0x0C)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("target");
                return false;
            }
        };
        let mut edx = self.regs.edx;
        let mut ecx = self.regs.ecx;
        let mut esi = self.regs.esi;
        let edi = self.regs.edi;
        let max_iters = parse_env_usize("PE_VM_FAST_MBSCHR_MAX").unwrap_or(1_000_000);
        let mut iters = 0usize;
        loop {
            if iters >= max_iters {
                log_skip("count_limit");
                return false;
            }
            iters += 1;
            let eax_byte = ecx & 0xFF;
            let table_addr = edi.wrapping_add(eax_byte).wrapping_add(0x19);
            let table_val = match self.read_u8(table_addr) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table");
                    return false;
                }
            };
            if (table_val & 0x04) != 0 {
                edx = edx.wrapping_add(1);
                let al = match self.read_u8(edx) {
                    Ok(value) => value,
                    Err(_) => {
                        log_skip("trail");
                        return false;
                    }
                };
                if al == 0 {
                    break;
                }
                let mut combined = (ecx & 0xFFFF) << 8;
                combined |= al as u32;
                ecx = combined;
                if target_val == al as u32 {
                    esi = edx.wrapping_sub(1);
                    break;
                }
            } else {
                let eax = ecx & 0xFFFF;
                if target_val == eax {
                    esi = edx;
                    break;
                }
            }
            edx = edx.wrapping_add(1);
            let next = match self.read_u8(edx) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("read");
                    return false;
                }
            };
            ecx = next as u32;
            if next != 0 {
                continue;
            }
            let eax = ecx & 0xFFFF;
            if target_val == eax {
                esi = edx;
            }
            break;
        }
        self.regs.edx = edx;
        self.regs.ecx = ecx;
        self.regs.esi = esi;
        self.regs.eip = target.wrapping_add(FAST_MBSCHR_BYTES.len() as u32);
        if trace && !FAST_MBSCHR_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_mb_strchr addr=0x{:08X} iters={} ptr=0x{:08X}",
                target, iters, esi
            );
        }
        true
    }

    fn fast_strnlen_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_STRNLEN").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_STRNLEN_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_strnlen_loop skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_STRNLEN_LOOP_BYTES,
            &FAST_STRNLEN_LOOP_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let ecx = self.regs.ecx;
        if ecx == 0 {
            log_skip("count_zero");
            return false;
        }
        let ptr = self.regs.eax;
        let base_ptr = self.regs.esi;
        if ptr < self.base || base_ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let offset = (ptr - self.base) as usize;
        if offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        let count = ecx as usize;
        let available = self.memory.len() - offset;
        let scan_len = count.min(available);
        let slice = &self.memory[offset..offset + scan_len];
        let mut found = false;
        let mut len = scan_len;
        if let Some(pos) = slice.iter().position(|&byte| byte == 0) {
            found = true;
            len = pos;
        } else if count > available {
            let oob_addr = ptr.wrapping_add(available as u32);
            match self.read_u8(oob_addr) {
                Ok(0) => {
                    found = true;
                    len = available;
                }
                _ => {
                    log_skip("range");
                    return false;
                }
            }
        }
        let eax_end = match ptr.checked_add(len as u32) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        let ecx_after = if found {
            ecx.wrapping_sub(len as u32 + 1)
        } else {
            0
        };
        self.regs.eax = eax_end;
        self.regs.ecx = ecx_after;
        self.regs.eip = target.wrapping_add(FAST_STRNLEN_LOOP_SUB_OFFSET);
        if trace && !FAST_STRNLEN_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_strnlen_loop addr=0x{:08X} ptr=0x{:08X} count={} len={} found={}",
                target,
                ptr,
                ecx,
                len,
                found
            );
        }
        true
    }

    fn fast_strnlen_limit(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_STRNLEN_LIMIT").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_STRNLEN_LIMIT_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_strnlen_limit skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_STRNLEN_LIMIT_BYTES,
            &FAST_STRNLEN_LIMIT_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        if !jcc_back_to_entry(self, target, FAST_STRNLEN_LIMIT_BYTES.len(), 0x72) {
            log_skip("loop");
            return false;
        }
        let limit_addr = self.regs.ebp.wrapping_add(0x0C);
        let limit = match self.read_u32(limit_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit_read");
                return false;
            }
        };
        let ptr = self.regs.ecx;
        let count = self.regs.eax;
        if ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let offset = (ptr - self.base) as usize;
        if offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        let available = self.memory.len() - offset;
        let max_iters = if count == u32::MAX {
            if limit == 0 {
                1u32
            } else {
                limit
            }
        } else if count < limit {
            limit - count
        } else {
            1u32
        };
        let scan_len = available.min(max_iters as usize);
        let slice = &self.memory[offset..offset + scan_len];
        let iterations = if let Some(pos) = slice.iter().position(|&byte| byte == 0) {
            pos as u32
        } else if max_iters as usize > available {
            let oob_addr = ptr.wrapping_add(available as u32);
            match self.read_u8(oob_addr) {
                Ok(0) => available as u32,
                _ => {
                    log_skip("range");
                    return false;
                }
            }
        } else {
            scan_len as u32
        };
        self.regs.eax = count.wrapping_add(iterations);
        self.regs.ecx = ptr.wrapping_add(iterations);
        self.regs.eip = target.wrapping_add(FAST_STRNLEN_LIMIT_BYTES.len() as u32);
        if trace && !FAST_STRNLEN_LIMIT_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_strnlen_limit addr=0x{:08X} ptr=0x{:08X} count={} limit={} iter={}",
                target, ptr, count, limit, iterations
            );
        }
        true
    }

    fn fast_strlen_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_STRLEN").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_STRLEN_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_strlen_loop skip: {reason}");
            }
        };
        let use_edx = matches_pattern_at(
            self,
            target,
            &FAST_STRLEN_LOOP_BYTES,
            &FAST_STRLEN_LOOP_MASK,
        );
        let use_ecx = if use_edx {
            false
        } else {
            matches_pattern_at(
                self,
                target,
                &FAST_STRLEN_LOOP_ECX_BYTES,
                &FAST_STRLEN_LOOP_ECX_MASK,
            )
        };
        let use_ecx_esi = if use_edx || use_ecx {
            false
        } else {
            matches_pattern_at(
                self,
                target,
                &FAST_STRLEN_LOOP_ECX_ESI_BYTES,
                &FAST_STRLEN_LOOP_ECX_ESI_MASK,
            )
        };
        let use_eax = if use_edx || use_ecx || use_ecx_esi {
            false
        } else {
            matches_pattern_at(
                self,
                target,
                &FAST_STRLEN_LOOP_EAX_BYTES,
                &FAST_STRLEN_LOOP_EAX_MASK,
            )
        };
        if !use_edx && !use_ecx && !use_ecx_esi && !use_eax {
            log_skip("pattern");
            return false;
        }
        let (start, base_ptr) = if use_edx {
            (self.regs.edx, self.regs.ecx)
        } else if use_ecx {
            (self.regs.ecx, self.regs.edi)
        } else if use_ecx_esi {
            (self.regs.ecx, self.regs.esi)
        } else {
            (self.regs.eax, self.regs.edi)
        };
        if base_ptr != start.wrapping_add(1) {
            log_skip("base_mismatch");
            return false;
        }
        if start < self.base {
            log_skip("addr_base");
            return false;
        }
        let offset = (start - self.base) as usize;
        if offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        let available = self.memory.len() - offset;
        let slice = &self.memory[offset..];
        let mut len = available;
        if let Some(pos) = slice.iter().position(|&byte| byte == 0) {
            len = pos;
        } else {
            let oob_addr = start.wrapping_add(available as u32);
            match self.read_u8(oob_addr) {
                Ok(0) => {}
                _ => {
                    log_skip("range");
                    return false;
                }
            }
        }
        if use_edx {
            self.regs.edx = len as u32;
            self.regs.eax = 0;
        } else if use_ecx || use_ecx_esi {
            self.regs.ecx = len as u32;
            self.regs.eax = 0;
        } else {
            self.regs.eax = len as u32;
        }
        let pattern_len = if use_edx {
            FAST_STRLEN_LOOP_BYTES.len() as u32
        } else if use_ecx {
            FAST_STRLEN_LOOP_ECX_BYTES.len() as u32
        } else if use_ecx_esi {
            FAST_STRLEN_LOOP_ECX_ESI_BYTES.len() as u32
        } else {
            FAST_STRLEN_LOOP_EAX_BYTES.len() as u32
        };
        self.regs.eip = target.wrapping_add(pattern_len);
        if trace && !FAST_STRLEN_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_strlen_loop addr=0x{:08X} ptr=0x{:08X} len={}",
                target, start, len
            );
        }
        true
    }

    fn fast_scan_null_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_SCAN_NULL").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_SCAN_NULL_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_scan_null_loop skip: {reason}");
            }
        };
        #[derive(Clone, Copy)]
        enum ScanReg {
            Ecx,
            Edi,
        }
        let (reg, preinc, pattern_len) = if matches_pattern_at(
            self,
            target,
            &FAST_SCAN_NULL_LOOP_ECX_BYTES,
            &FAST_SCAN_NULL_LOOP_ECX_MASK,
        ) {
            (ScanReg::Ecx, false, FAST_SCAN_NULL_LOOP_ECX_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_SCAN_NULL_PREINC_ECX_BYTES,
            &FAST_SCAN_NULL_PREINC_ECX_MASK,
        ) {
            (ScanReg::Ecx, true, FAST_SCAN_NULL_PREINC_ECX_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_SCAN_NULL_PREINC_ECX_LEA_BYTES,
            &FAST_SCAN_NULL_PREINC_ECX_LEA_MASK,
        ) {
            (
                ScanReg::Ecx,
                true,
                FAST_SCAN_NULL_PREINC_ECX_LEA_BYTES.len(),
            )
        } else if matches_pattern_at(
            self,
            target,
            &FAST_SCAN_NULL_PREINC_EDI_BYTES,
            &FAST_SCAN_NULL_PREINC_EDI_MASK,
        ) {
            (ScanReg::Edi, true, FAST_SCAN_NULL_PREINC_EDI_BYTES.len())
        } else {
            log_skip("pattern");
            return false;
        };
        if !jnz_back_to_entry(self, target, pattern_len) {
            log_skip("loop");
            return false;
        }
        let start = match reg {
            ScanReg::Ecx => self.regs.ecx,
            ScanReg::Edi => self.regs.edi,
        };
        let scan_start = match start.checked_add(if preinc { 1 } else { 0 }) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        if scan_start < self.base {
            log_skip("addr_base");
            return false;
        }
        let offset = (scan_start - self.base) as usize;
        if offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        let available = self.memory.len() - offset;
        let slice = &self.memory[offset..];
        let mut len = available;
        if let Some(pos) = slice.iter().position(|&byte| byte == 0) {
            len = pos;
        } else {
            let oob_addr = scan_start.wrapping_add(available as u32);
            match self.read_u8(oob_addr) {
                Ok(0) => {}
                _ => {
                    log_skip("range");
                    return false;
                }
            }
        }
        let advance = if preinc { len as u32 } else { len as u32 + 1 };
        let end = match scan_start.checked_add(advance) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        match reg {
            ScanReg::Ecx => self.regs.ecx = end,
            ScanReg::Edi => self.regs.edi = end,
        }
        self.set_reg8(REG_AL, 0);
        self.set_flags(true, false, false, false, true);
        self.regs.eip = target.wrapping_add(pattern_len as u32);
        if trace && !FAST_SCAN_NULL_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_scan_null_loop addr=0x{:08X} ptr=0x{:08X} len={} preinc={}",
                target, scan_start, len, preinc
            );
        }
        true
    }

    fn fast_wcslen_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_WCSLEN").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_WCSLEN_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_wcslen_loop skip: {reason}");
            }
        };
        #[derive(Clone, Copy, Debug)]
        enum WcsPtr {
            Eax,
            Ecx,
            Ebx,
        }
        #[derive(Clone, Copy)]
        enum EcxMode {
            PreserveHigh,
            ZeroAll,
            Unused,
        }
        #[derive(Clone, Copy)]
        enum EaxMode {
            PreserveHigh,
            ZeroAll,
            Unused,
        }
        let (ptr_reg, ecx_mode, eax_mode, pattern_len) = if matches_pattern_at(
            self,
            target,
            &FAST_WCSLEN_LOOP_BYTES,
            &FAST_WCSLEN_LOOP_MASK,
        ) {
            (
                WcsPtr::Eax,
                EcxMode::PreserveHigh,
                EaxMode::Unused,
                FAST_WCSLEN_LOOP_BYTES.len(),
            )
        } else if matches_pattern_at(
            self,
            target,
            &FAST_WCSLEN_LOOP_EAX_MZX_BYTES,
            &FAST_WCSLEN_LOOP_EAX_MZX_MASK,
        ) {
            (
                WcsPtr::Eax,
                EcxMode::ZeroAll,
                EaxMode::Unused,
                FAST_WCSLEN_LOOP_EAX_MZX_BYTES.len(),
            )
        } else if matches_pattern_at(
            self,
            target,
            &FAST_WCSLEN_LOOP_ECX_BYTES,
            &FAST_WCSLEN_LOOP_ECX_MASK,
        ) {
            (
                WcsPtr::Ecx,
                EcxMode::Unused,
                EaxMode::ZeroAll,
                FAST_WCSLEN_LOOP_ECX_BYTES.len(),
            )
        } else if matches_pattern_at(
            self,
            target,
            &FAST_WCSLEN_LOOP_ECX_AX_BYTES,
            &FAST_WCSLEN_LOOP_ECX_AX_MASK,
        ) {
            (
                WcsPtr::Ecx,
                EcxMode::Unused,
                EaxMode::PreserveHigh,
                FAST_WCSLEN_LOOP_ECX_AX_BYTES.len(),
            )
        } else if matches_pattern_at(
            self,
            target,
            &FAST_WCSLEN_LOOP_EBX_AX_BYTES,
            &FAST_WCSLEN_LOOP_EBX_AX_MASK,
        ) {
            (
                WcsPtr::Ebx,
                EcxMode::Unused,
                EaxMode::PreserveHigh,
                FAST_WCSLEN_LOOP_EBX_AX_BYTES.len(),
            )
        } else {
            log_skip("pattern");
            return false;
        };
        if !jnz_back_to_entry(self, target, pattern_len) {
            log_skip("loop");
            return false;
        }
        let ptr = match ptr_reg {
            WcsPtr::Eax => self.regs.eax,
            WcsPtr::Ecx => self.regs.ecx,
            WcsPtr::Ebx => self.regs.ebx,
        };
        if ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let offset = (ptr - self.base) as usize;
        if offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        let available_bytes = self.memory.len() - offset;
        let available_words = available_bytes / 2;
        let scan_bytes = available_words * 2;
        let slice = &self.memory[offset..offset + scan_bytes];
        let mut len_words = available_words;
        if let Some(pos) = slice
            .chunks_exact(2)
            .position(|chunk| chunk[0] == 0 && chunk[1] == 0)
        {
            len_words = pos;
        } else {
            let oob_addr = ptr.wrapping_add((available_words * 2) as u32);
            match self.read_u16(oob_addr) {
                Ok(0) => {}
                _ => {
                    log_skip("range");
                    return false;
                }
            }
        }
        let advance_words = match len_words.checked_add(1) {
            Some(value) => value,
            None => {
                log_skip("count_overflow");
                return false;
            }
        };
        let advance_bytes = match advance_words.checked_mul(2) {
            Some(value) => value,
            None => {
                log_skip("count_overflow");
                return false;
            }
        };
        let advance = match u32::try_from(advance_bytes) {
            Ok(value) => value,
            Err(_) => {
                log_skip("count_overflow");
                return false;
            }
        };
        let end = match ptr.checked_add(advance) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        match ptr_reg {
            WcsPtr::Eax => {
                self.regs.eax = end;
                match ecx_mode {
                    EcxMode::PreserveHigh => {
                        self.regs.ecx &= 0xFFFF0000;
                    }
                    EcxMode::ZeroAll => {
                        self.regs.ecx = 0;
                    }
                    EcxMode::Unused => {}
                }
            }
            WcsPtr::Ecx => {
                self.regs.ecx = end;
                match eax_mode {
                    EaxMode::ZeroAll => {
                        self.regs.eax = 0;
                    }
                    EaxMode::PreserveHigh => {
                        self.regs.eax &= 0xFFFF0000;
                    }
                    EaxMode::Unused => {}
                }
            }
            WcsPtr::Ebx => {
                self.regs.ebx = end;
                match eax_mode {
                    EaxMode::ZeroAll => {
                        self.regs.eax = 0;
                    }
                    EaxMode::PreserveHigh => {
                        self.regs.eax &= 0xFFFF0000;
                    }
                    EaxMode::Unused => {}
                }
            }
        }
        self.set_flags(true, false, false, false, true);
        self.regs.eip = target.wrapping_add(pattern_len as u32);
        if trace && !FAST_WCSLEN_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_wcslen_loop addr=0x{:08X} ptr=0x{:08X} len_words={} ptr_reg={:?}",
                target, ptr, len_words, ptr_reg
            );
        }
        true
    }

    fn fast_block_init_40(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_BLOCK_INIT").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_BLOCK_INIT_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_block_init_40 skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_BLOCK_INIT_40_BYTES,
            &FAST_BLOCK_INIT_40_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        if !jmp_back_to_entry(self, target, FAST_BLOCK_INIT_40_BYTES.len()) {
            log_skip("loop");
            return false;
        }
        let table_addr =
            match self.read_u32(target.wrapping_add(FAST_BLOCK_INIT_40_TABLE_ADDR_OFFSET)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("table_addr");
                    return false;
                }
            };
        let table_base = match self.read_u32(table_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("table_base");
                return false;
            }
        };
        if table_base != self.regs.eax {
            log_skip("base_mismatch");
            return false;
        }
        let limit = table_base.wrapping_add(0x800);
        let start = self.regs.ecx;
        if start >= limit {
            self.regs.eax = limit;
            self.regs.eip = target.wrapping_add(FAST_BLOCK_INIT_40_BYTES.len() as u32);
            return true;
        }
        if start < self.base {
            log_skip("addr_base");
            return false;
        }
        let remaining = (limit - start) as u64;
        let step = 0x40u64;
        let iterations = remaining.div_ceil(step);
        if iterations == 0 {
            log_skip("iter_zero");
            return false;
        }
        let start_offset = (start - self.base) as u64;
        let memory_len = self.memory.len() as u64;
        if start_offset > memory_len {
            log_skip("range");
            return false;
        }
        let total_len = (iterations - 1) * step + 0x3C;
        let end_offset = match start_offset.checked_add(total_len) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        if end_offset > memory_len {
            log_skip("range");
            return false;
        }
        let stack_slot = self.regs.ebp.wrapping_sub(0x24);
        if stack_slot < self.base {
            log_skip("stack_base");
            return false;
        }
        let stack_offset = (stack_slot - self.base) as u64;
        let stack_end = match stack_offset.checked_add(4) {
            Some(value) => value,
            None => {
                log_skip("stack_range");
                return false;
            }
        };
        if stack_end > memory_len {
            log_skip("stack_range");
            return false;
        }
        let iterations_usize = match usize::try_from(iterations) {
            Ok(value) => value,
            Err(_) => {
                log_skip("iter_range");
                return false;
            }
        };
        let iterations_u32 = match u32::try_from(iterations_usize) {
            Ok(value) => value,
            Err(_) => {
                log_skip("iter_range");
                return false;
            }
        };
        let advance = match iterations_u32.checked_mul(0x40) {
            Some(value) => value,
            None => {
                log_skip("iter_overflow");
                return false;
            }
        };
        let final_ecx = match start.checked_add(advance) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        let start_offset = start_offset as usize;
        let stack_offset = stack_offset as usize;
        let ebx_bytes = self.regs.ebx.to_le_bytes();
        let bl = (self.regs.ebx & 0xFF) as u8;
        let word_a00 = 0x0A00u16.to_le_bytes();
        let word_a0a = 0x0A0Au16.to_le_bytes();
        let fill_ff = [0xFFu8; 4];
        for index in 0..iterations_usize {
            let base = start_offset + index * 0x40;
            self.memory[base..base + 4].copy_from_slice(&fill_ff);
            self.memory[base + 4..base + 6].copy_from_slice(&word_a00);
            self.memory[base + 8..base + 12].copy_from_slice(&ebx_bytes);
            self.memory[base + 0x24] = 0;
            self.memory[base + 0x25..base + 0x27].copy_from_slice(&word_a0a);
            self.memory[base + 0x34] = bl;
            self.memory[base + 0x38..base + 0x3C].copy_from_slice(&ebx_bytes);
        }
        self.memory[stack_offset..stack_offset + 4].copy_from_slice(&final_ecx.to_le_bytes());
        self.regs.ecx = final_ecx;
        self.regs.eax = limit;
        self.regs.eip = target.wrapping_add(FAST_BLOCK_INIT_40_BYTES.len() as u32);
        if trace && !FAST_BLOCK_INIT_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_block_init_40 addr=0x{:08X} start=0x{:08X} limit=0x{:08X} iter={}",
                target, start, limit, iterations
            );
        }
        true
    }

    fn fast_classify_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_CLASSIFY").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_CLASSIFY_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_classify_loop skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_CLASSIFY_LOOP_BYTES,
            &FAST_CLASSIFY_LOOP_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        if !jcc_back_to_entry(self, target, FAST_CLASSIFY_LOOP_BYTES.len(), 0x72) {
            log_skip("loop");
            return false;
        }
        let start = self.regs.ecx;
        let limit = self.regs.edi;
        let count_u32 = if start < limit { limit - start } else { 1 };
        let max_index_u64 = match (start as u64).checked_add(count_u32 as u64) {
            Some(value) => value.saturating_sub(1),
            None => {
                log_skip("iter_overflow");
                return false;
            }
        };
        let elem_len = match max_index_u64.checked_add(1) {
            Some(value) => value,
            None => {
                log_skip("iter_overflow");
                return false;
            }
        };
        let count_usize = match usize::try_from(count_u32) {
            Ok(value) => value,
            Err(_) => {
                log_skip("iter_range");
                return false;
            }
        };
        let start_usize = match usize::try_from(start) {
            Ok(value) => value,
            Err(_) => {
                log_skip("iter_range");
                return false;
            }
        };
        let word_base = match self.regs.ebp.checked_sub(0x504) {
            Some(value) => value,
            None => {
                log_skip("addr_underflow");
                return false;
            }
        };
        let src1_base = match self.regs.ebp.checked_sub(0x204) {
            Some(value) => value,
            None => {
                log_skip("addr_underflow");
                return false;
            }
        };
        let src2_base = match self.regs.ebp.checked_sub(0x304) {
            Some(value) => value,
            None => {
                log_skip("addr_underflow");
                return false;
            }
        };
        let flag_base = match self.regs.esi.checked_add(0x19) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        let dest_base = match self.regs.esi.checked_add(0x119) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        if word_base < self.base
            || src1_base < self.base
            || src2_base < self.base
            || flag_base < self.base
            || dest_base < self.base
        {
            log_skip("addr_base");
            return false;
        }
        let mem_len = self.memory.len() as u64;
        let word_base_off = (word_base - self.base) as u64;
        let src1_base_off = (src1_base - self.base) as u64;
        let src2_base_off = (src2_base - self.base) as u64;
        let flag_base_off = (flag_base - self.base) as u64;
        let dest_base_off = (dest_base - self.base) as u64;
        let word_len = match elem_len.checked_mul(2) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        let word_end = match word_base_off.checked_add(word_len) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        let src1_end = match src1_base_off.checked_add(elem_len) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        let src2_end = match src2_base_off.checked_add(elem_len) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        let flag_end = match flag_base_off.checked_add(elem_len) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        let dest_end = match dest_base_off.checked_add(elem_len) {
            Some(value) => value,
            None => {
                log_skip("range");
                return false;
            }
        };
        if word_end > mem_len
            || src1_end > mem_len
            || src2_end > mem_len
            || flag_end > mem_len
            || dest_end > mem_len
        {
            log_skip("range");
            return false;
        }
        let word_base_off = word_base_off as usize;
        let src1_base_off = src1_base_off as usize;
        let src2_base_off = src2_base_off as usize;
        let flag_base_off = flag_base_off as usize;
        let dest_base_off = dest_base_off as usize;
        let bl = (self.regs.ebx & 0xFF) as u8;
        for idx in 0..count_usize {
            let index = start_usize + idx;
            let word_off = word_base_off + index * 2;
            let flag = self.memory[word_off];
            let flag_off = flag_base_off + index;
            let dest_off = dest_base_off + index;
            if (flag & 0x01) != 0 {
                self.memory[flag_off] |= 0x10;
                let src_off = src1_base_off + index;
                self.memory[dest_off] = self.memory[src_off];
            } else if (flag & 0x02) != 0 {
                self.memory[flag_off] |= 0x20;
                let src_off = src2_base_off + index;
                self.memory[dest_off] = self.memory[src_off];
            } else {
                self.memory[dest_off] = bl;
            }
        }
        let final_ecx = match start.checked_add(count_u32) {
            Some(value) => value,
            None => {
                log_skip("addr_overflow");
                return false;
            }
        };
        self.regs.ecx = final_ecx;
        self.regs.eip = target.wrapping_add(FAST_CLASSIFY_LOOP_BYTES.len() as u32);
        if trace && !FAST_CLASSIFY_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_classify_loop addr=0x{:08X} start={} limit={} iter={}",
                target, start, limit, count_u32
            );
        }
        true
    }

    fn fast_index_fill(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_INDEX_FILL").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_INDEX_FILL_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_index_fill skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_INDEX_FILL_BYTES,
            &FAST_INDEX_FILL_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let start = self.regs.eax;
        let limit = self.regs.edi;
        if start >= limit {
            self.regs.eip = target.wrapping_add(FAST_INDEX_FILL_BYTES.len() as u32);
            return true;
        }
        let base_ptr = self.regs.ebp.wrapping_sub(0x104);
        if base_ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let base_offset = (base_ptr - self.base) as usize;
        let end_offset = base_offset.saturating_add(limit as usize);
        if end_offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        for index in start..limit {
            let value = (index & 0xFF) as u8;
            let offset = base_offset + index as usize;
            self.memory[offset] = value;
        }
        self.regs.eax = limit;
        self.regs.eip = target.wrapping_add(FAST_INDEX_FILL_BYTES.len() as u32);
        if trace && !FAST_INDEX_FILL_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_index_fill addr=0x{:08X} base=0x{:08X} start={} limit={}",
                target, base_ptr, start, limit
            );
        }
        true
    }

    fn fast_range_or(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_RANGE_OR").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_RANGE_OR_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_range_or skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_RANGE_OR_BYTES,
            &FAST_RANGE_OR_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let start = self.regs.edx;
        if start >= 0x100 {
            self.regs.eip = target.wrapping_add(FAST_RANGE_OR_BYTES.len() as u32);
            return true;
        }
        let end = self.regs.eax;
        if end < start {
            self.regs.eip = target.wrapping_add(FAST_RANGE_OR_BYTES.len() as u32);
            return true;
        }
        let table_addr = match self.read_u32(target.wrapping_add(10)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("table_addr");
                return false;
            }
        };
        let flag = match self.read_u8(table_addr.wrapping_add(self.regs.edi)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("flag");
                return false;
            }
        };
        let base_ptr = self.regs.esi.wrapping_add(0x19);
        if base_ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let base_offset = (base_ptr - self.base) as usize;
        let end_limit = end.min(0xFF);
        let end_offset = base_offset.saturating_add(end_limit as usize);
        if end_offset >= self.memory.len() {
            log_skip("range");
            return false;
        }
        for index in start..=end_limit {
            let offset = base_offset + index as usize;
            self.memory[offset] |= flag;
        }
        self.regs.edx = end_limit.saturating_add(1);
        self.regs.eip = target.wrapping_add(FAST_RANGE_OR_BYTES.len() as u32);
        if trace && !FAST_RANGE_OR_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_range_or addr=0x{:08X} start={} end={} flag=0x{flag:02X}",
                target, start, end_limit
            );
        }
        true
    }

    fn fast_range_fill(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_RANGE_FILL").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_RANGE_FILL_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_range_fill skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_RANGE_FILL", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(
            self,
            target,
            &FAST_RANGE_FILL_BYTES,
            &FAST_RANGE_FILL_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let disp = match self.read_u32(target.wrapping_add(FAST_RANGE_FILL_DISP_OFFSET)) {
            Ok(value) => value as i32,
            Err(_) => {
                log_skip("disp");
                return false;
            }
        };
        let fill_value = match self.read_u8(target.wrapping_add(FAST_RANGE_FILL_IMM_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("imm");
                return false;
            }
        };
        let base = self.regs.ebp.wrapping_add(disp as u32);
        if base < self.base {
            log_skip("addr_base");
            return false;
        }
        let limit = self.regs.edi;
        let mut ecx = self.regs.ecx;
        let mut eax = self.regs.eax;
        let mut edx;
        let max_iters = parse_env_usize("PE_VM_FAST_RANGE_FILL_MAX").unwrap_or(1_000_000);
        let mut iters = 0usize;
        let mut ranges: Vec<(u32, usize)> = Vec::new();
        loop {
            if iters >= max_iters {
                log_skip("count_limit");
                return false;
            }
            let end = match self.read_u8(ecx.wrapping_add(1)) {
                Ok(value) => value as u32,
                Err(_) => {
                    log_skip("end");
                    return false;
                }
            };
            edx = end;
            let start = eax & 0xFF;
            eax = start;
            let mut after_fill = eax;
            if eax < limit {
                let count = if end >= start {
                    end - start + 1
                } else {
                    1
                };
                let start_addr = match base.checked_add(start) {
                    Some(value) => value,
                    None => {
                        log_skip("addr_overflow");
                        return false;
                    }
                };
                let count_usize = match usize::try_from(count) {
                    Ok(value) => value,
                    Err(_) => {
                        log_skip("count_overflow");
                        return false;
                    }
                };
                let end_addr = match start_addr.checked_add(count.saturating_sub(1)) {
                    Some(value) => value,
                    None => {
                        log_skip("addr_overflow");
                        return false;
                    }
                };
                if !self.contains_addr(start_addr) || !self.contains_addr(end_addr) {
                    log_skip("range");
                    return false;
                }
                ranges.push((start_addr, count_usize));
                after_fill = start.wrapping_add(count);
            }
            ecx = ecx.wrapping_add(2);
            let next = match self.read_u8(ecx) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("next");
                    return false;
                }
            };
            eax = (after_fill & 0xFFFF_FF00) | next as u32;
            if next == 0 {
                break;
            }
            iters += 1;
        }
        for (addr, len) in ranges {
            if self.memset(addr, fill_value, len).is_err() {
                log_skip("write");
                return false;
            }
        }
        self.regs.ecx = ecx;
        self.regs.eax = eax;
        self.regs.edx = edx;
        let al = (eax & 0xFF) as u8;
        let zf = al == 0;
        let sf = (al & 0x80) != 0;
        let pf = al.count_ones().is_multiple_of(2);
        self.set_flags(zf, sf, false, false, pf);
        self.regs.eip = target.wrapping_add(FAST_RANGE_FILL_BYTES.len() as u32);
        if trace && !FAST_RANGE_FILL_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_range_fill addr=0x{:08X} base=0x{:08X} fill=0x{fill_value:02X} iters={}",
                target, base, iters
            );
        }
        true
    }

    fn fast_seh_prolog(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_SEH_PROLOG").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_SEH_PROLOG_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_seh_prolog skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_SEH_PROLOG", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(
            self,
            target,
            &FAST_SEH_PROLOG_BYTES,
            &FAST_SEH_PROLOG_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let handler = match self.read_u32(target.wrapping_add(FAST_SEH_PROLOG_HANDLER_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("handler");
                return false;
            }
        };
        let fs_push_disp = match self.read_u32(target.wrapping_add(FAST_SEH_PROLOG_FS_PUSH_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("fs_push");
                return false;
            }
        };
        let cookie_addr = match self.read_u32(target.wrapping_add(FAST_SEH_PROLOG_COOKIE_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("cookie");
                return false;
            }
        };
        let fs_store_disp =
            match self.read_u32(target.wrapping_add(FAST_SEH_PROLOG_FS_STORE_OFFSET)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("fs_store");
                    return false;
                }
            };
        let mut esp = self.regs.esp;
        let ebp = self.regs.ebp;
        let ebx = self.regs.ebx;
        let esi = self.regs.esi;
        let edi = self.regs.edi;
        esp = esp.wrapping_sub(4);
        if self.write_u32(esp, handler).is_err() {
            log_skip("push_handler");
            return false;
        }
        let fs_push_addr = self.fs_base.wrapping_add(fs_push_disp);
        let fs_prev = match self.read_u32(fs_push_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("fs_prev");
                return false;
            }
        };
        esp = esp.wrapping_sub(4);
        if self.write_u32(esp, fs_prev).is_err() {
            log_skip("push_fs");
            return false;
        }
        let size = match self.read_u32(esp.wrapping_add(0x10)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("size");
                return false;
            }
        };
        if self.write_u32(esp.wrapping_add(0x10), ebp).is_err() {
            log_skip("save_ebp");
            return false;
        }
        let new_ebp = esp.wrapping_add(0x10);
        esp = esp.wrapping_sub(size);
        for value in [ebx, esi, edi] {
            esp = esp.wrapping_sub(4);
            if self.write_u32(esp, value).is_err() {
                log_skip("push_reg");
                return false;
            }
        }
        let cookie = match self.read_u32(cookie_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("cookie_val");
                return false;
            }
        };
        let mem_addr = new_ebp.wrapping_sub(4);
        let mem_val = match self.read_u32(mem_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("mem_val");
                return false;
            }
        };
        let xor_mem = mem_val ^ cookie;
        if self.write_u32(mem_addr, xor_mem).is_err() {
            log_skip("xor_mem");
            return false;
        }
        let xor_result = cookie ^ new_ebp;
        let zf = xor_result == 0;
        let sf = (xor_result & 0x8000_0000) != 0;
        let pf = (xor_result as u8).count_ones().is_multiple_of(2);
        esp = esp.wrapping_sub(4);
        if self.write_u32(esp, xor_result).is_err() {
            log_skip("push_cookie");
            return false;
        }
        let esp_save_addr = new_ebp.wrapping_sub(0x18);
        if self.write_u32(esp_save_addr, esp).is_err() {
            log_skip("save_esp");
            return false;
        }
        let prev_addr = new_ebp.wrapping_sub(0x08);
        let prev_val = match self.read_u32(prev_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("prev_val");
                return false;
            }
        };
        esp = esp.wrapping_sub(4);
        if self.write_u32(esp, prev_val).is_err() {
            log_skip("push_prev");
            return false;
        }
        let saved_val = match self.read_u32(mem_addr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("load_saved");
                return false;
            }
        };
        if self.write_u32(mem_addr, 0xFFFF_FFFE).is_err() {
            log_skip("write_sentinel");
            return false;
        }
        if self.write_u32(prev_addr, saved_val).is_err() {
            log_skip("store_saved");
            return false;
        }
        let eax = new_ebp.wrapping_sub(0x10);
        let fs_store_addr = self.fs_base.wrapping_add(fs_store_disp);
        if self.write_u32(fs_store_addr, eax).is_err() {
            log_skip("fs_store");
            return false;
        }
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        self.regs.eax = eax;
        self.regs.ebp = new_ebp;
        self.regs.esp = esp;
        self.regs.eip = ret_addr;
        self.set_flags(zf, sf, false, false, pf);
        if trace && !FAST_SEH_PROLOG_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_seh_prolog addr=0x{:08X} handler=0x{:08X} size=0x{:08X} ebp=0x{:08X}",
                target, handler, size, new_ebp
            );
        }
        true
    }

    fn fast_seh_epilog(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_SEH_EPILOG").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_SEH_EPILOG_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_seh_epilog skip: {reason}");
            }
        };
        if !env_flag_default("PE_VM_FAST_SEH_EPILOG", true) {
            log_skip("disabled");
            return false;
        }
        if !matches_pattern_at(
            self,
            target,
            &FAST_SEH_EPILOG_BYTES,
            &FAST_SEH_EPILOG_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let fs_store_disp = match self.read_u32(target.wrapping_add(FAST_SEH_EPILOG_FS_STORE_OFFSET))
        {
            Ok(value) => value,
            Err(_) => {
                log_skip("fs_store");
                return false;
            }
        };
        let mut esp = self.regs.esp;
        let mut ebp = self.regs.ebp;
        let ecx_restore = match self.read_u32(ebp.wrapping_sub(0x10)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ecx_restore");
                return false;
            }
        };
        let fs_store_addr = self.fs_base.wrapping_add(fs_store_disp);
        if self.write_u32(fs_store_addr, ecx_restore).is_err() {
            log_skip("fs_write");
            return false;
        }
        let ecx = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("pop_ecx");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        let _edi = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("pop_edi1");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        let edi2 = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("pop_edi2");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        let esi = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("pop_esi");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        let ebx = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("pop_ebx");
                return false;
            }
        };
        esp = ebp;
        ebp = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("pop_ebp");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        esp = esp.wrapping_sub(4);
        if self.write_u32(esp, ecx).is_err() {
            log_skip("push_ecx");
            return false;
        }
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret_addr");
                return false;
            }
        };
        esp = esp.wrapping_add(4);
        self.regs.ecx = ecx;
        self.regs.edi = edi2;
        self.regs.esi = esi;
        self.regs.ebx = ebx;
        self.regs.ebp = ebp;
        self.regs.esp = esp;
        self.regs.eip = ret_addr;
        if trace && !FAST_SEH_EPILOG_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_seh_epilog addr=0x{:08X} fs=0x{:08X} ret=0x{:08X}",
                target, fs_store_addr, ret_addr
            );
        }
        true
    }

    fn fast_strnlen_counted(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_STRNLEN_COUNTED").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_STRNLEN_COUNTED_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_strnlen_counted skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_STRNLEN_COUNTED_BYTES,
            &FAST_STRNLEN_COUNTED_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let count = self.regs.ecx;
        if count == 0 {
            log_skip("count_zero");
            return false;
        }
        let ptr = self.regs.eax;
        if ptr < self.base {
            log_skip("addr_base");
            return false;
        }
        let offset = (ptr - self.base) as usize;
        if offset > self.memory.len() {
            log_skip("range");
            return false;
        }
        let available = self.memory.len() - offset;
        let scan_len = (count as usize).min(available);
        let slice = &self.memory[offset..offset + scan_len];
        let mut found = false;
        let mut len = scan_len;
        if let Some(pos) = slice.iter().position(|&byte| byte == 0) {
            found = true;
            len = pos;
        } else if (count as usize) > available {
            let oob_addr = ptr.wrapping_add(available as u32);
            match self.read_u8(oob_addr) {
                Ok(0) => {
                    found = true;
                    len = available;
                }
                _ => {
                    log_skip("range");
                    return false;
                }
            }
        }
        let remaining = if found {
            count.wrapping_sub(len as u32 + 1)
        } else {
            0xFFFF_FFFF
        };
        self.regs.ecx = remaining;
        self.regs.eip = target.wrapping_add(FAST_STRNLEN_COUNTED_BYTES.len() as u32);
        if trace && !FAST_STRNLEN_COUNTED_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_strnlen_counted addr=0x{:08X} ptr=0x{:08X} count={} len={} found={}",
                target,
                ptr,
                count,
                len,
                found
            );
        }
        true
    }

    fn fast_indexed_copy_ecx(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_INDEXED_COPY").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_INDEXED_COPY_ECX_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_indexed_copy_ecx skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_INDEXED_COPY_ECX_BYTES,
            &FAST_INDEXED_COPY_ECX_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let limit = match self.read_u32(target.wrapping_add(2)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit");
                return false;
            }
        };
        let index = self.regs.ecx;
        if index >= limit {
            self.regs.eip = target.wrapping_add(FAST_INDEXED_COPY_ECX_BYTES.len() as u32);
            return true;
        }
        let src_disp = match self.read_u8(target.wrapping_add(11)) {
            Ok(value) => value as i8 as i32 as u32,
            Err(_) => {
                log_skip("src_disp");
                return false;
            }
        };
        let dest_base = match self.read_u32(target.wrapping_add(14)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("dest_base");
                return false;
            }
        };
        let src_base = self.regs.ebx.wrapping_add(src_disp);
        let Some(src_start_addr) = src_base.checked_add(index) else {
            log_skip("src_overflow");
            return false;
        };
        let Some(dest_start_addr) = dest_base.checked_add(index) else {
            log_skip("dest_overflow");
            return false;
        };
        if src_start_addr < self.base || dest_start_addr < self.base {
            log_skip("addr_base");
            return false;
        }
        let copy_len = (limit - index) as usize;
        let src_offset = (src_start_addr - self.base) as usize;
        let dest_offset = (dest_start_addr - self.base) as usize;
        let src_end = src_offset.saturating_add(copy_len);
        let dest_end = dest_offset.saturating_add(copy_len);
        if src_end > self.memory.len() || dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        self.memory
            .copy_within(src_offset..src_offset + copy_len, dest_offset);
        self.regs.ecx = limit;
        self.regs.eip = target.wrapping_add(FAST_INDEXED_COPY_ECX_BYTES.len() as u32);
        if trace && !FAST_INDEXED_COPY_ECX_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_indexed_copy_ecx addr=0x{:08X} src=0x{:08X} dest=0x{:08X} start={} end={}",
                target,
                src_base,
                dest_base,
                index,
                limit
            );
        }
        true
    }

    fn fast_indexed_copy_esi(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_INDEXED_COPY").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_INDEXED_COPY_ESI_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_indexed_copy_esi skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_INDEXED_COPY_ESI_BYTES,
            &FAST_INDEXED_COPY_ESI_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let limit = match self.read_u32(target.wrapping_add(2)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("limit");
                return false;
            }
        };
        let index = self.regs.esi;
        if index >= limit {
            self.regs.eip = target.wrapping_add(FAST_INDEXED_COPY_ESI_BYTES.len() as u32);
            return true;
        }
        let src_disp = match self.read_u32(target.wrapping_add(11)) {
            Ok(value) => value as i32 as u32,
            Err(_) => {
                log_skip("src_disp");
                return false;
            }
        };
        let dest_base = match self.read_u32(target.wrapping_add(17)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("dest_base");
                return false;
            }
        };
        let src_base = self.regs.ebx.wrapping_add(src_disp);
        let Some(src_start_addr) = src_base.checked_add(index) else {
            log_skip("src_overflow");
            return false;
        };
        let Some(dest_start_addr) = dest_base.checked_add(index) else {
            log_skip("dest_overflow");
            return false;
        };
        if src_start_addr < self.base || dest_start_addr < self.base {
            log_skip("addr_base");
            return false;
        }
        let copy_len = (limit - index) as usize;
        let src_offset = (src_start_addr - self.base) as usize;
        let dest_offset = (dest_start_addr - self.base) as usize;
        let src_end = src_offset.saturating_add(copy_len);
        let dest_end = dest_offset.saturating_add(copy_len);
        if src_end > self.memory.len() || dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        self.memory
            .copy_within(src_offset..src_offset + copy_len, dest_offset);
        self.regs.esi = limit;
        self.regs.eip = target.wrapping_add(FAST_INDEXED_COPY_ESI_BYTES.len() as u32);
        if trace && !FAST_INDEXED_COPY_ESI_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_indexed_copy_esi addr=0x{:08X} src=0x{:08X} dest=0x{:08X} start={} end={}",
                target,
                src_base,
                dest_base,
                index,
                limit
            );
        }
        true
    }

    fn fast_byte_to_wide_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_BYTE_TO_WIDE").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_BYTE_TO_WIDE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_byte_to_wide_loop skip: {reason}");
            }
        };
        let (src_base, dest_base, count, dest_disp, pattern_len) = if matches_pattern_at(
            self,
            target,
            &FAST_BYTE_TO_WIDE_LOOP_BYTES,
            &FAST_BYTE_TO_WIDE_LOOP_MASK,
        ) {
            (self.regs.esi, self.regs.edi, self.regs.ebx, 0u32, FAST_BYTE_TO_WIDE_LOOP_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES,
            &FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_MASK,
        ) {
            (
                self.regs.edi,
                self.regs.eax,
                self.regs.esi,
                FAST_BYTE_TO_WIDE_LOOP_EAX_DISP,
                FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES.len(),
            )
        } else {
            log_skip("pattern");
            return false;
        };
        if !jnz_back_to_entry(self, target, pattern_len) {
            log_skip("loop");
            return false;
        }
        let index = self.regs.edx;
        let limit = count;
        if index >= limit {
            log_skip("index");
            return false;
        }
        let copy_len = (limit - index) as usize;
        let src = match src_base.checked_add(index) {
            Some(value) => value,
            None => {
                log_skip("src_overflow");
                return false;
            }
        };
        let dest_delta = match index.checked_mul(2) {
            Some(value) => value,
            None => {
                log_skip("dest_overflow");
                return false;
            }
        };
        let dest_base = match dest_base.checked_add(dest_disp) {
            Some(value) => value,
            None => {
                log_skip("dest_overflow");
                return false;
            }
        };
        let dest = match dest_base.checked_add(dest_delta) {
            Some(value) => value,
            None => {
                log_skip("dest_overflow");
                return false;
            }
        };
        if src < self.base || dest < self.base {
            log_skip("addr_base");
            return false;
        }
        let src_offset = (src - self.base) as usize;
        let dest_offset = (dest - self.base) as usize;
        let dest_len = match copy_len.checked_mul(2) {
            Some(value) => value,
            None => {
                log_skip("count_overflow");
                return false;
            }
        };
        let src_end = src_offset.saturating_add(copy_len);
        let dest_end = dest_offset.saturating_add(dest_len);
        if src_end > self.memory.len() || dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        let mut last = 0u8;
        let src_range = src_offset..src_offset + copy_len;
        let dest_range = dest_offset..dest_offset + dest_len;
        let overlap = src_range.start < dest_range.end && dest_range.start < src_range.end;
        if !overlap && copy_len >= 4 {
            let base = self.memory.as_ptr();
            let base_mut = self.memory.as_mut_ptr();
            let mut out = 0usize;
            let mut i = 0usize;
            unsafe {
                while i + 4 <= copy_len {
                    let src_ptr = base.add(src_offset + i);
                    let x = u32::from_le_bytes([
                        *src_ptr,
                        *src_ptr.add(1),
                        *src_ptr.add(2),
                        *src_ptr.add(3),
                    ]);
                    let mut y = x as u64;
                    y = (y | (y << 16)) & 0x0000_FFFF_0000_FFFF;
                    y = (y | (y << 8)) & 0x00FF_00FF_00FF_00FF;
                    let dst_ptr = base_mut.add(dest_offset + out);
                    std::ptr::copy_nonoverlapping(
                        y.to_le_bytes().as_ptr(),
                        dst_ptr,
                        8,
                    );
                    i += 4;
                    out += 8;
                }
                while i < copy_len {
                    let byte = *base.add(src_offset + i);
                    let dst_ptr = base_mut.add(dest_offset + out);
                    *dst_ptr = byte;
                    *dst_ptr.add(1) = 0;
                    out += 2;
                    i += 1;
                    last = byte;
                }
                if copy_len > 0 && i == copy_len {
                    last = *base.add(src_offset + copy_len - 1);
                }
            }
        } else {
            for i in 0..copy_len {
                let byte = self.memory[src_offset + i];
                let dst = dest_offset + i.saturating_mul(2);
                self.memory[dst] = byte;
                self.memory[dst + 1] = 0;
                last = byte;
            }
        }
        self.regs.edx = limit;
        self.regs.ecx = last as u32;
        self.regs.eip = target.wrapping_add(pattern_len as u32);
        self.set_flags(true, false, false, false, true);
        if trace && !FAST_BYTE_TO_WIDE_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_byte_to_wide_loop addr=0x{:08X} src=0x{:08X} dest=0x{:08X} start={} end={}",
                target,
                src,
                dest,
                index,
                limit
            );
        }
        true
    }

    fn fast_tls_get_cached(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_TLS_GET").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_TLS_GET_CACHED_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_tls_get_cached skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_TLS_GET_CACHED_BYTES,
            &FAST_TLS_GET_CACHED_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let flag_ptr = match self.read_u32(target.wrapping_add(FAST_TLS_GET_CACHED_FLAG_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("flag_ptr");
                return false;
            }
        };
        let index_ptr = match self.read_u32(target.wrapping_add(FAST_TLS_GET_CACHED_INDEX_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("index_ptr");
                return false;
            }
        };
        let init_flag = match self.read_u32(flag_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("flag");
                return false;
            }
        };
        if init_flag != 1 {
            log_skip("init");
            return false;
        }
        let index = match self.read_u32(index_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("index");
                return false;
            }
        };
        let value = self.tls_get(index);
        if value == 0 {
            log_skip("value");
            return false;
        }
        let ret_addr = match self.read_u32(self.regs.esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret");
                return false;
            }
        };
        self.regs.eax = value;
        let zf = value == 0;
        let sf = (value & 0x8000_0000) != 0;
        let pf = (value as u8).count_ones().is_multiple_of(2);
        self.set_flags(zf, sf, false, false, pf);
        self.regs.esp = self.regs.esp.wrapping_add(4);
        self.unwind_call_stack(target, ret_addr, 0);
        self.regs.eip = ret_addr;
        if trace && !FAST_TLS_GET_CACHED_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_tls_get_cached addr=0x{:08X} index=0x{:08X} value=0x{:08X}",
                target, index, value
            );
        }
        true
    }

    fn fast_tls_storage_set(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_TLS_STORAGE").is_ok();
        let log_skip = |reason: &str| {
            if trace {
                eprintln!("[pe_vm] fast_tls_storage_set skip: {reason}");
            }
        };
        if !matches_pattern_at(
            self,
            target,
            &FAST_TLS_STORAGE_SET_BYTES,
            &FAST_TLS_STORAGE_SET_MASK,
        ) {
            log_skip("pattern");
            return false;
        }
        let index = match self.read_u32(self.regs.esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("arg_index");
                return false;
            }
        };
        let value = match self.read_u32(self.regs.esp.wrapping_add(8)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("arg_value");
                return false;
            }
        };
        let saved_error = self.last_error();
        let call_site = target.wrapping_add(FAST_TLS_STORAGE_SET_TLS_CALL_OFFSET);
        let rel = match self.read_u32(call_site.wrapping_add(1)) {
            Ok(value) => value as i32,
            Err(_) => {
                log_skip("tls_call_rel");
                return false;
            }
        };
        let tls_fn = call_site
            .wrapping_add(5)
            .wrapping_add(rel as u32);
        if !matches_pattern_at(
            self,
            tls_fn,
            &FAST_TLS_GET_CACHED_BYTES,
            &FAST_TLS_GET_CACHED_MASK,
        ) {
            log_skip("tls_pattern");
            return false;
        }
        let flag_ptr = match self.read_u32(tls_fn.wrapping_add(FAST_TLS_GET_CACHED_FLAG_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("tls_flag_ptr");
                return false;
            }
        };
        let index_ptr = match self.read_u32(tls_fn.wrapping_add(FAST_TLS_GET_CACHED_INDEX_OFFSET))
        {
            Ok(value) => value,
            Err(_) => {
                log_skip("tls_index_ptr");
                return false;
            }
        };
        let init_flag = match self.read_u32(flag_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("tls_flag");
                return false;
            }
        };
        if init_flag != 1 {
            log_skip("tls_init");
            return false;
        }
        let tls_index = match self.read_u32(index_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("tls_index");
                return false;
            }
        };
        let thread_data = self.tls_get(tls_index);
        if thread_data == 0 {
            log_skip("tls_value");
            return false;
        }
        let capacity = self
            .read_u32_fast(thread_data.wrapping_add(0x28))
            .or_else(|| self.read_u32(thread_data.wrapping_add(0x28)).ok())
            .unwrap_or(0);
        if index >= capacity {
            log_skip("capacity");
            return false;
        }
        let lock_ptr = thread_data.wrapping_add(0x38);
        let lock_val = self
            .read_u32_fast(lock_ptr)
            .or_else(|| self.read_u32(lock_ptr).ok())
            .unwrap_or(0);
        if lock_val == 0 {
            log_skip("lock_busy");
            return false;
        }
        if !self.write_u32_fast(lock_ptr, 0) && self.write_u32(lock_ptr, 0).is_err() {
            log_skip("lock_store");
            return false;
        }
        let release_lock = |vm: &mut Vm| {
            if !vm.write_u32_fast(lock_ptr, 0xFFFF_FFFF) {
                let _ = vm.write_u32(lock_ptr, 0xFFFF_FFFF);
            }
        };
        let capacity = self
            .read_u32_fast(thread_data.wrapping_add(0x28))
            .or_else(|| self.read_u32(thread_data.wrapping_add(0x28)).ok())
            .unwrap_or(0);
        if index >= capacity {
            release_lock(self);
            log_skip("capacity_locked");
            return false;
        }
        let data_ptr = match self
            .read_u32_fast(thread_data.wrapping_add(0x2C))
            .or_else(|| self.read_u32(thread_data.wrapping_add(0x2C)).ok())
        {
            Some(value) => value,
            None => {
                release_lock(self);
                log_skip("data_ptr");
                return false;
            }
        };
        let flags_ptr = match self
            .read_u32_fast(thread_data.wrapping_add(0x30))
            .or_else(|| self.read_u32(thread_data.wrapping_add(0x30)).ok())
        {
            Some(value) => value,
            None => {
                release_lock(self);
                log_skip("flags_ptr");
                return false;
            }
        };
        let slot = match index.checked_mul(4) {
            Some(offset) => data_ptr.wrapping_add(offset),
            None => {
                release_lock(self);
                log_skip("slot_overflow");
                return false;
            }
        };
        if self.write_u32(slot, value).is_err() {
            release_lock(self);
            log_skip("write_value");
            return false;
        }
        if self
            .write_u8(flags_ptr.wrapping_add(index), 1)
            .is_err()
        {
            release_lock(self);
            log_skip("write_flag");
            return false;
        }
        release_lock(self);
        self.set_last_error(saved_error);
        let ret_addr = match self.read_u32(self.regs.esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret");
                return false;
            }
        };
        self.regs.eax = 0;
        self.set_flags(true, false, false, false, true);
        self.regs.esp = self.regs.esp.wrapping_add(4);
        self.unwind_call_stack(target, ret_addr, 0);
        self.regs.eip = ret_addr;
        if trace {
            eprintln!(
                "[pe_vm] fast_tls_storage_set addr=0x{:08X} index={} value=0x{:08X}",
                target, index, value
            );
        }
        true
    }

    fn fast_spin_xchg(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_SPIN_XCHG").is_ok();
        let trace_wait = std::env::var("PE_VM_TRACE_FAST_SPIN_WAIT").is_ok();
        let wait_log_after = parse_env_usize("PE_VM_FAST_SPIN_WAIT_LOG").unwrap_or(1_000_000);
        let log_skip = |reason: &str| {
            if trace && !FAST_SPIN_XCHG_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_spin_xchg skip: {reason}");
            }
        };
        if !matches_pattern_at(self, target, &FAST_SPIN_XCHG_BYTES, &FAST_SPIN_XCHG_MASK) {
            log_skip("pattern");
            return false;
        }
        let ptr = match self.read_u32(self.regs.esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("arg");
                return false;
            }
        };
        let mut old = match self.read_u32_fast(ptr) {
            Some(value) => value,
            None => match self.read_u32(ptr) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("load");
                    return false;
                }
            },
        };
        if old == 0 {
            let max_spins = parse_env_usize("PE_VM_FAST_SPIN_XCHG_MAX").unwrap_or(1024).max(1);
            let mut yield_every =
                parse_env_usize("PE_VM_FAST_SPIN_XCHG_YIELD_EVERY").unwrap_or(64).max(1);
            if self.scheduler_active {
                yield_every = yield_every.min(8);
            }
            let mut spins = 0usize;
            loop {
                let value = match self.read_u32_fast(ptr) {
                    Some(value) => value,
                    None => match self.read_u32(ptr) {
                        Ok(value) => value,
                        Err(_) => {
                            log_skip("load");
                            return false;
                        }
                    },
                };
                if value != 0 {
                    old = value;
                    break;
                }
                spins = spins.saturating_add(1);
                if trace_wait && spins >= wait_log_after && should_log_spin_wait(ptr) {
                    let ret_addr = self.read_u32(self.regs.esp).unwrap_or(0);
                    eprintln!(
                        "[pe_vm] fast_spin_xchg wait ptr=0x{ptr:08X} tid=0x{tid:08X} eip=0x{eip:08X} ret=0x{ret_addr:08X}",
                        tid = self.thread_id(),
                        eip = target
                    );
                }
                if spins % yield_every == 0 {
                    self.pump_timers();
                    if has_scheduled_threads(self) {
                        if self.scheduler_active {
                            let _ = self.run_pending_threads_allow_nested();
                        } else {
                            let _ = self.run_pending_threads();
                        }
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                }
                if spins >= max_spins {
                    self.pump_timers();
                    if has_scheduled_threads(self) {
                        if self.scheduler_active {
                            let _ = self.run_pending_threads_allow_nested();
                        } else {
                            let _ = self.run_pending_threads();
                        }
                        self.pump_timers();
                        spins = 0;
                        continue;
                    }
                    log_skip("busy");
                    return false;
                }
            }
        }
        if !self.write_u32_fast(ptr, 0) && self.write_u32(ptr, 0).is_err() {
            log_skip("store");
            return false;
        }
        let ret_addr = match self.read_u32(self.regs.esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret");
                return false;
            }
        };
        self.regs.ecx = 0;
        self.regs.edx = old;
        self.regs.eax = 0;
        self.set_flags(true, false, false, false, true);
        self.regs.esp = self.regs.esp.wrapping_add(4);
        self.unwind_call_stack(target, ret_addr, 0);
        self.regs.eip = ret_addr;
        if trace && !FAST_SPIN_XCHG_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_spin_xchg addr=0x{:08X} ptr=0x{:08X} old=0x{:08X}",
                target, ptr, old
            );
        }
        true
    }

    fn fast_pow_double(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_POW").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_POW_DOUBLE_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_pow_double skip: {reason}");
            }
        };
        if !matches_pattern_at(self, target, &FAST_POW_DOUBLE_BYTES, &FAST_POW_DOUBLE_MASK) {
            log_skip("pattern");
            return false;
        }
        let esp = self.regs.esp;
        let ret_addr = match self.read_u32(esp) {
            Ok(value) => value,
            Err(_) => {
                log_skip("ret");
                return false;
            }
        };
        let arg0_bits = match self.read_u64(esp.wrapping_add(4)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("arg0");
                return false;
            }
        };
        let arg1_bits = match self.read_u64(esp.wrapping_add(12)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("arg1");
                return false;
            }
        };
        let arg0 = f64::from_bits(arg0_bits);
        let arg1 = f64::from_bits(arg1_bits);
        let result = arg0.powf(arg1);
        if self.fpu_push(result).is_err() {
            log_skip("fpu");
            return false;
        }
        self.regs.esp = esp.wrapping_add(4);
        self.unwind_call_stack(target, ret_addr, 0);
        self.regs.eip = ret_addr;
        if trace && !FAST_POW_DOUBLE_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_pow_double addr=0x{:08X} arg0={} arg1={} result={}",
                target, arg0, arg1, result
            );
        }
        true
    }

    fn fast_memcpy_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MEMCPY_LOOP").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_MEMCPY_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_memcpy_loop skip: {reason}");
            }
        };
        let (elem_size, pattern_len) = if matches_pattern_at(
            self,
            target,
            &FAST_MEMCPY_LOOP_BYTES,
            &FAST_MEMCPY_LOOP_MASK,
        ) {
            (1u32, FAST_MEMCPY_LOOP_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_MEMCPY_WORD_LOOP_BYTES,
            &FAST_MEMCPY_WORD_LOOP_MASK,
        ) {
            (2u32, FAST_MEMCPY_WORD_LOOP_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_MEMCPY_DWORD_LOOP_BYTES,
            &FAST_MEMCPY_DWORD_LOOP_MASK,
        ) {
            (4u32, FAST_MEMCPY_DWORD_LOOP_BYTES.len())
        } else {
            log_skip("pattern");
            return false;
        };
        if self.df() {
            log_skip("df");
            return false;
        }
        if !jnz_back_to_entry(self, target, pattern_len) {
            log_skip("loop");
            return false;
        }
        let count = self.regs.ecx;
        if count == 0 {
            log_skip("count_zero");
            return false;
        }
        let byte_count = match count.checked_mul(elem_size) {
            Some(value) => value,
            None => {
                log_skip("count_overflow");
                return false;
            }
        };
        let src = self.regs.esi;
        let dest = self.regs.edi;
        if src < self.base || dest < self.base {
            log_skip("addr_base");
            return false;
        }
        let len = byte_count as usize;
        let src_offset = (src - self.base) as usize;
        let dest_offset = (dest - self.base) as usize;
        let src_end = src_offset.saturating_add(len);
        let dest_end = dest_offset.saturating_add(len);
        if src_end > self.memory.len() || dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        self.memory
            .copy_within(src_offset..src_offset + len, dest_offset);
        if elem_size == 1 {
            let last_byte = self.memory[src_offset + len - 1];
            self.set_reg8(REG_AL, last_byte);
        } else if elem_size == 2 {
            let start = src_offset + len - 2;
            let last = u16::from_le_bytes([self.memory[start], self.memory[start + 1]]);
            self.set_reg16(REG_EAX, last);
        } else {
            let start = src_offset + len - 4;
            let last = u32::from_le_bytes([
                self.memory[start],
                self.memory[start + 1],
                self.memory[start + 2],
                self.memory[start + 3],
            ]);
            self.regs.eax = last;
        }
        self.regs.esi = src.wrapping_add(byte_count);
        self.regs.edi = dest.wrapping_add(byte_count);
        self.regs.ecx = 0;
        self.regs.eip = target.wrapping_add(pattern_len as u32);
        let cf = self.flags.cf;
        self.set_flags(true, false, false, cf, true);
        if trace && !FAST_MEMCPY_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_memcpy_loop addr=0x{:08X} src=0x{:08X} dest=0x{:08X} count={} size={}",
                target, src, dest, count, elem_size
            );
        }
        true
    }

    fn fast_memset_loop(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MEMSET_LOOP").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_MEMSET_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_memset_loop skip: {reason}");
            }
        };
        let (elem_size, pattern_len) = if matches_pattern_at(
            self,
            target,
            &FAST_MEMSET_LOOP_BYTES,
            &FAST_MEMSET_LOOP_MASK,
        ) {
            (1u32, FAST_MEMSET_LOOP_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_MEMSET_WORD_LOOP_BYTES,
            &FAST_MEMSET_WORD_LOOP_MASK,
        ) {
            (2u32, FAST_MEMSET_WORD_LOOP_BYTES.len())
        } else if matches_pattern_at(
            self,
            target,
            &FAST_MEMSET_DWORD_LOOP_BYTES,
            &FAST_MEMSET_DWORD_LOOP_MASK,
        ) {
            (4u32, FAST_MEMSET_DWORD_LOOP_BYTES.len())
        } else {
            log_skip("pattern");
            return false;
        };
        if self.df() {
            log_skip("df");
            return false;
        }
        if !jnz_back_to_entry(self, target, pattern_len) {
            log_skip("loop");
            return false;
        }
        let count = self.regs.ecx;
        if count == 0 {
            log_skip("count_zero");
            return false;
        }
        let byte_count = match count.checked_mul(elem_size) {
            Some(value) => value,
            None => {
                log_skip("count_overflow");
                return false;
            }
        };
        let dest = self.regs.edi;
        if dest < self.base {
            log_skip("addr_base");
            return false;
        }
        let len = byte_count as usize;
        let dest_offset = (dest - self.base) as usize;
        let dest_end = dest_offset.saturating_add(len);
        if dest_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        if elem_size == 1 {
            let value = self.reg8(REG_AL);
            if self.memset(dest, value, len).is_err() {
                log_skip("memset");
                return false;
            }
        } else if elem_size == 2 {
            let value = self.reg16(REG_EAX).to_le_bytes();
            let dst_slice = &mut self.memory[dest_offset..dest_offset + len];
            if value[0] == value[1] {
                dst_slice.fill(value[0]);
            } else {
                for chunk in dst_slice.chunks_exact_mut(value.len()) {
                    chunk.copy_from_slice(&value);
                }
            }
        } else {
            let value = self.regs.eax.to_le_bytes();
            let dst_slice = &mut self.memory[dest_offset..dest_offset + len];
            if value.iter().all(|byte| *byte == value[0]) {
                dst_slice.fill(value[0]);
            } else {
                for chunk in dst_slice.chunks_exact_mut(value.len()) {
                    chunk.copy_from_slice(&value);
                }
            }
        }
        self.regs.edi = dest.wrapping_add(byte_count);
        self.regs.ecx = 0;
        self.regs.eip = target.wrapping_add(pattern_len as u32);
        let cf = self.flags.cf;
        self.set_flags(true, false, false, cf, true);
        if trace && !FAST_MEMSET_LOOP_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_memset_loop addr=0x{:08X} dest=0x{:08X} count={} size={}",
                target, dest, count, elem_size
            );
        }
        true
    }

    fn fast_masked_add(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_MASKED_ADD").is_ok();
        let edx = self.regs.edx;
        if edx == 0 {
            self.regs.edx = 0;
            self.set_flags(true, false, false, false, true);
        } else {
            let eax = edx.wrapping_sub(1) & self.regs.ecx;
            let new_edx = edx.wrapping_add(eax);
            self.regs.eax = eax;
            self.regs.edx = new_edx;
            let zf = new_edx == 0;
            let sf = (new_edx & 0x8000_0000) != 0;
            let of = ((edx ^ new_edx) & (eax ^ new_edx) & 0x8000_0000) != 0;
            let cf = (edx as u64 + eax as u64) > 0xFFFF_FFFF;
            let pf = (new_edx as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, of, cf, pf);
        }
        self.regs.eip = target.wrapping_add(FAST_MASKED_ADD_BYTES.len() as u32);
        if trace && !FAST_MASKED_ADD_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_masked_add addr=0x{:08X} edx=0x{:08X} ecx=0x{:08X}",
                target,
                edx,
                self.regs.ecx
            );
        }
        true
    }

    fn fast_crlf_normalize(&mut self, target: u32) -> bool {
        const SRC_BASE_OFFSET: u32 = 0x1AD0;
        const SRC_PTR_OFFSET: u32 = 0x1AC8;
        const OUT_COUNT_OFFSET: u32 = 0x1AC4;
        const NEWLINE_COUNT_OFFSET: u32 = 0x1ABC;
        const LAST_BYTE_OFFSET: u32 = 0x1AE1;
        const OUT_LIMIT: u32 = 0x13FF;
        const OUT_LIMIT_HARD: u32 = 0x1400;
        let trace = std::env::var("PE_VM_TRACE_FAST_CRLF").is_ok()
            || std::env::var("PE_VM_TRACE_FAST_CRLF_LOOP").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_CRLF_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_crlf_normalize skip: {reason}");
            }
        };
        if !matches_pattern_at(self, target, &FAST_CRLF_LOOP_BYTES, &FAST_CRLF_LOOP_MASK) {
            log_skip("pattern");
            return false;
        }
        let ebp = self.regs.ebp;
        if ebp < self.base {
            log_skip("ebp");
            return false;
        }
        let src_base = match self.read_u32(ebp.wrapping_sub(SRC_BASE_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("src_base");
                return false;
            }
        };
        let len = self.regs.ebx;
        let mut src = self.regs.edx;
        if src < src_base {
            log_skip("src_base_range");
            return false;
        }
        let mut consumed = src.wrapping_sub(src_base);
        if consumed >= len {
            let cmp_result = consumed.wrapping_sub(len);
            let zf = cmp_result == 0;
            let sf = (cmp_result & 0x8000_0000) != 0;
            let of = ((consumed ^ len) & (consumed ^ cmp_result) & 0x8000_0000) != 0;
            let cf = consumed < len;
            let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
            self.set_flags(zf, sf, of, cf, pf);
            self.regs.eax = consumed;
            self.regs.eip = target.wrapping_add(FAST_CRLF_LOOP_BYTES.len() as u32);
            if trace && !FAST_CRLF_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!(
                    "[pe_vm] fast_crlf_normalize addr=0x{:08X} consumed={} len={} out=0 (empty)",
                    target, consumed, len
                );
            }
            return true;
        }
        let mut out_count = match self.read_u32(ebp.wrapping_sub(OUT_COUNT_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("out_count");
                return false;
            }
        };
        let mut newline_count = match self.read_u32(ebp.wrapping_sub(NEWLINE_COUNT_OFFSET)) {
            Ok(value) => value,
            Err(_) => {
                log_skip("newline_count");
                return false;
            }
        };
        let mut dest = self.regs.edi;
        if src_base < self.base || src < self.base || dest < self.base {
            log_skip("addr_base");
            return false;
        }
        let src_base_offset = (src_base - self.base) as usize;
        let src_offset = (src - self.base) as usize;
        let dest_offset = (dest - self.base) as usize;
        let src_end = src_base_offset.saturating_add(len as usize);
        if src_end > self.memory.len() {
            log_skip("src_range");
            return false;
        }
        let remaining = len.saturating_sub(consumed);
        let max_out = OUT_LIMIT_HARD.saturating_sub(out_count);
        let worst_out = (remaining as u64).saturating_mul(2).min(max_out as u64) as usize;
        let dest_end = dest_offset.saturating_add(worst_out);
        if dest_end > self.memory.len() {
            log_skip("dest_range");
            return false;
        }
        let mut src_idx = src_offset;
        let mut dest_idx = dest_offset;
        let mut last_byte = 0u8;
        loop {
            if consumed >= len {
                break;
            }
            let byte = self.memory[src_idx];
            last_byte = byte;
            src_idx = src_idx.saturating_add(1);
            consumed = consumed.wrapping_add(1);
            if byte == 0x0A {
                self.memory[dest_idx] = 0x0D;
                dest_idx = dest_idx.saturating_add(1);
                out_count = out_count.wrapping_add(1);
                newline_count = newline_count.wrapping_add(1);
            }
            self.memory[dest_idx] = byte;
            dest_idx = dest_idx.saturating_add(1);
            out_count = out_count.wrapping_add(1);
            if consumed >= len || out_count >= OUT_LIMIT {
                break;
            }
        }
        src = self.base.wrapping_add(src_idx as u32);
        dest = self.base.wrapping_add(dest_idx as u32);
        let _ = self.write_u32(ebp.wrapping_sub(SRC_PTR_OFFSET), src);
        let _ = self.write_u32(ebp.wrapping_sub(OUT_COUNT_OFFSET), out_count);
        let _ = self.write_u32(ebp.wrapping_sub(NEWLINE_COUNT_OFFSET), newline_count);
        let _ = self.write_u8(ebp.wrapping_sub(LAST_BYTE_OFFSET), last_byte);
        self.regs.edx = src;
        self.regs.edi = dest;
        self.regs.ecx = out_count;
        self.regs.eax = consumed;
        let cmp_result = out_count.wrapping_sub(OUT_LIMIT);
        let zf = cmp_result == 0;
        let sf = (cmp_result & 0x8000_0000) != 0;
        let of = ((out_count ^ OUT_LIMIT) & (out_count ^ cmp_result) & 0x8000_0000) != 0;
        let cf = out_count < OUT_LIMIT;
        let pf = (cmp_result as u8).count_ones().is_multiple_of(2);
        self.set_flags(zf, sf, of, cf, pf);
        self.regs.eip = target.wrapping_add(FAST_CRLF_LOOP_BYTES.len() as u32);
        if trace && !FAST_CRLF_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_crlf_normalize addr=0x{:08X} src=0x{:08X} dest=0x{:08X} consumed={} out={} newlines={}",
                target, src, dest, consumed, out_count, newline_count
            );
        }
        true
    }

    fn find_zlib_frame(
        &self,
        mut ebp: u32,
        allow_deflate: bool,
    ) -> Option<(u32, u32, u32, u32, u32, u32)> {
        for _ in 0..8 {
            if ebp < self.base {
                break;
            }
            let ret_addr = self.read_u32(ebp.wrapping_add(4)).ok()?;
            let dest = self.read_u32(ebp.wrapping_add(8)).ok()?;
            let dest_len_ptr = self.read_u32(ebp.wrapping_add(0x0C)).ok()?;
            let src = self.read_u32(ebp.wrapping_add(0x10)).ok()?;
            let src_len = self.read_u32(ebp.wrapping_add(0x14)).ok()?;
            if dest != 0
                && dest_len_ptr != 0
                && src != 0
                && src_len != 0
                && dest >= self.base
                && dest_len_ptr >= self.base
                && src >= self.base
            {
                let dest_len = self.read_u32(dest_len_ptr).ok()? as usize;
                let src_len_usize = src_len as usize;
                let dest_offset = (dest - self.base) as usize;
                let src_offset = (src - self.base) as usize;
                let dest_end = dest_offset.saturating_add(dest_len);
                let src_end = src_offset.saturating_add(src_len_usize);
                if dest_end <= self.memory.len() && src_end <= self.memory.len() {
                    let header_len = 2.min(src_len_usize);
                    if header_len > 0 {
                        let header = &self.memory[src_offset..src_offset + header_len];
                        if allow_deflate || Self::looks_like_zlib_header(header) {
                            return Some((ebp, ret_addr, dest, dest_len_ptr, src, src_len));
                        }
                    }
                }
            }
            let next = self.read_u32(ebp).ok()?;
            if next <= ebp {
                break;
            }
            ebp = next;
        }
        None
    }

    fn looks_like_zlib_header(header: &[u8]) -> bool {
        if header.len() < 2 {
            return false;
        }
        if header[0] != 0x78 {
            return false;
        }
        let value = u16::from_be_bytes([header[0], header[1]]);
        value.is_multiple_of(31)
    }

    fn fast_zlib_uncompress(&mut self, target: u32) -> bool {
        let trace = std::env::var("PE_VM_TRACE_FAST_ZLIB").is_ok();
        let log_skip = |reason: &str| {
            if trace && !FAST_ZLIB_LOGGED.swap(true, Ordering::SeqCst) {
                eprintln!("[pe_vm] fast_zlib_uncompress skip: {reason}");
            }
        };

        let at_entry = matches_pattern_at(
            self,
            target,
            &FAST_ZLIB_UNCOMPRESS_BYTES,
            &FAST_ZLIB_UNCOMPRESS_MASK,
        );
        let (ret_addr, dest, dest_len_ptr, src, src_len, frame_ebp) = if at_entry {
            let esp = self.regs.esp;
            let ret_addr = match self.read_u32(esp) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("ret_addr");
                    return false;
                }
            };
            let dest = match self.read_u32(esp.wrapping_add(4)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("dest");
                    return false;
                }
            };
            let dest_len_ptr = match self.read_u32(esp.wrapping_add(8)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("dest_len_ptr");
                    return false;
                }
            };
            let src = match self.read_u32(esp.wrapping_add(0x0C)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("src");
                    return false;
                }
            };
            let src_len = match self.read_u32(esp.wrapping_add(0x10)) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("src_len");
                    return false;
                }
            };
            (ret_addr, dest, dest_len_ptr, src, src_len, None)
        } else {
            let allow_deflate = env_flag_default("PE_VM_FAST_ZLIB_ALLOW_DEFLATE", false);
            let (frame_ebp, ret_addr, dest, dest_len_ptr, src, src_len) =
                match self.find_zlib_frame(self.regs.ebp, allow_deflate) {
                    Some(frame) => frame,
                    None => {
                        log_skip("frame");
                        return false;
                    }
                };
            (ret_addr, dest, dest_len_ptr, src, src_len, Some(frame_ebp))
        };

        if dest == 0 || dest_len_ptr == 0 || src == 0 {
            log_skip("ptr_zero");
            return false;
        }
        if dest < self.base || src < self.base {
            log_skip("addr_base");
            return false;
        }
        let dest_len_u32 = match self.read_u32(dest_len_ptr) {
            Ok(value) => value,
            Err(_) => {
                log_skip("dest_len");
                return false;
            }
        };
        let dest_len = dest_len_u32 as usize;
        let src_len = src_len as usize;
        let max_output = fast_zlib_max_output(self);
        if dest_len > max_output {
            log_skip("output_limit");
            return false;
        }
        let dest_offset = (dest - self.base) as usize;
        let src_offset = (src - self.base) as usize;
        let dest_end = dest_offset.saturating_add(dest_len);
        let src_end = src_offset.saturating_add(src_len);
        if dest_end > self.memory.len() || src_end > self.memory.len() {
            log_skip("range");
            return false;
        }
        let src_bytes = &self.memory[src_offset..src_end];
        let limit = (dest_len as u64).saturating_add(1);

        let mut output = Vec::new();
        let mut used_deflate = false;
        let zlib_result = {
            let decoder = ZlibDecoder::new(src_bytes);
            decoder.take(limit).read_to_end(&mut output)
        };
        if zlib_result.is_err() {
            output.clear();
            used_deflate = true;
            let decoder = DeflateDecoder::new(src_bytes);
            if decoder.take(limit).read_to_end(&mut output).is_err() {
                log_skip("decode");
                return false;
            }
        }

        let mut ret_code = 0i32;
        let mut write_output = true;
        if output.len() > dest_len {
            ret_code = -5;
            write_output = false;
        }
        let output_len_u32 = match u32::try_from(output.len()) {
            Ok(value) => value,
            Err(_) => {
                log_skip("output_len");
                return false;
            }
        };
        if write_output && self.write_bytes(dest, &output).is_err() {
            log_skip("write");
            return false;
        }
        if self.write_u32(dest_len_ptr, output_len_u32).is_err() {
            log_skip("write_len");
            return false;
        }

        self.regs.eax = ret_code as u32;
        self.regs.eip = ret_addr;
        if let Some(frame_ebp) = frame_ebp {
            let saved_ebp = match self.read_u32(frame_ebp) {
                Ok(value) => value,
                Err(_) => {
                    log_skip("saved_ebp");
                    return false;
                }
            };
            self.regs.ebx = dest;
            if let Ok(saved_edi) = self.read_u32(frame_ebp.wrapping_sub(0x3C)) {
                self.regs.edi = saved_edi;
            }
            if let Ok(saved_esi) = self.read_u32(frame_ebp.wrapping_sub(0x40)) {
                self.regs.esi = saved_esi;
            }
            let new_esp = frame_ebp.wrapping_add(0x18);
            self.regs.ebp = saved_ebp;
            self.regs.esp = new_esp;
        } else {
            self.regs.esp = self.regs.esp.wrapping_add(0x14);
        }
        if trace && !FAST_ZLIB_LOGGED.swap(true, Ordering::SeqCst) {
            eprintln!(
                "[pe_vm] fast_zlib_uncompress addr=0x{:08X} src_len={} out_len={} ret={} deflate={}",
                target,
                src_len,
                output.len(),
                ret_code,
                used_deflate
            );
        }
        true
    }

    fn reset_stack(&mut self) {
        if self.stack_top != 0 {
            self.regs.esp = self.stack_top;
        }
        self.call_stack.clear();
    }

    fn apply_values(&mut self, values: &[Value]) -> Result<(), VmError> {
        let mut args = Vec::new();
        for value in values {
            match value {
                Value::Env(env) => self.set_env(env.clone()),
                _ => args.push(value),
            }
        }

        for value in args.into_iter().rev() {
            self.push_value(value)?;
        }
        Ok(())
    }

    fn push_value(&mut self, value: &Value) -> Result<(), VmError> {
        match value {
            Value::U32(v) => self.push(*v),
            Value::U64(v) => {
                let low = *v as u32;
                let high = (*v >> 32) as u32;
                self.push(high)?;
                self.push(low)
            }
            Value::String(text) => {
                let mut bytes = text.as_bytes().to_vec();
                bytes.push(0);
                let addr = self.alloc_bytes(&bytes, 1)?;
                self.push(addr)
            }
            Value::Env(_) => Ok(()),
        }
    }
}

struct HotTracker {
    enabled: bool,
    sample_every: u64,
    report_every: u64,
    top_n: usize,
    next_sample: u64,
    next_report: u64,
    total_samples: u64,
    counts: HashMap<u32, u64>,
    match_patterns: bool,
    dump_bytes: bool,
    bytes_len: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FastPathKind {
    Putc,
    RepeatByte,
    PutcBlock,
    TableSetup,
    TableLoop,
    TableStride,
    TableScan,
    TableCopy,
    TableFillFF,
    StoreBlock,
    MaskShift,
    StridedStore,
    MaskedAdd,
    ZlibUncompress,
    Memmove,
    MemsetFunc,
    Chkstk,
    AtomicAddRef,
    AtomicRelease,
    PtrChainLoop,
    MbStrchr,
    MemcpyLoop,
    MemsetLoop,
    CrlfNormalize,
    StrnlenLoop,
    StrlenLoop,
    StrnlenLimit,
    ScanNullLoop,
    WcslenLoop,
    BlockInit40,
    ClassifyLoop,
    IndexFill,
    RangeOr,
    RangeFill,
    SehProlog,
    SehEpilog,
    StrnlenCounted,
    IndexedCopyEcx,
    IndexedCopyEsi,
    ByteToWideLoop,
    TlsStorageSet,
    TlsGetCached,
    SpinXchg,
    PowDouble,
}

#[derive(Clone, Copy)]
struct FastPathMatch {
    kind: FastPathKind,
}

struct FastPatternHit {
    entry: u32,
    kind: FastPathKind,
    name: String,
}

enum ZlibMatch {
    Hit(FastPatternHit),
    Skip,
    Miss,
}

struct FastPattern {
    kind: FastPathKind,
    name: String,
    bytes: Vec<u8>,
    mask: Vec<u8>,
}

impl FastPattern {
    fn new(kind: FastPathKind, name: &str, bytes: &[u8], mask: &[u8]) -> Self {
        Self {
            kind,
            name: name.to_string(),
            bytes: bytes.to_vec(),
            mask: mask.to_vec(),
        }
    }

    fn matches(&self, data: &[u8]) -> bool {
        if data.len() < self.bytes.len() || self.bytes.len() != self.mask.len() {
            return false;
        }
        for (idx, &byte) in self.bytes.iter().enumerate() {
            let mask = self.mask[idx];
            if mask != 0 && (data[idx] & mask) != (byte & mask) {
                return false;
            }
        }
        true
    }
}

const FAST_TABLE_SETUP_A18_BYTES: [u8; 22] = [
    0x8B, 0x55, 0xDC, 0xEB, 0x03, 0x8D, 0x49, 0x00, 0x8B, 0x75, 0xE8, 0x8A, 0xC3, 0x2A,
    0x45, 0xFC, 0x88, 0x45, 0x11, 0x8B, 0x45, 0x1C,
];
const FAST_TABLE_SETUP_A18_MASK: [u8; 22] = [0xFF; 22];

const FAST_TABLE_SETUP_A20_BYTES: [u8; 17] = [
    0x8B, 0x75, 0xE8, 0x8A, 0xC3, 0x2A, 0x45, 0xFC, 0x88, 0x45, 0x11, 0x8B, 0x45, 0x1C,
    0x0F, 0xB7, 0x00,
];
const FAST_TABLE_SETUP_A20_MASK: [u8; 17] = [0xFF; 17];

const FAST_TABLE_LOOP_AB6_BYTES: [u8; 24] = [
    0x8B, 0x45, 0x1C, 0xB9, 0xFF, 0xFF, 0x00, 0x00, 0x83, 0xC0, 0x02, 0x89, 0x55, 0xF4,
    0x66, 0x01, 0x4C, 0x5D, 0xA8, 0x89, 0x45, 0x1C, 0x75, 0x15,
];
const FAST_TABLE_LOOP_AB6_MASK: [u8; 24] = [0xFF; 24];

const FAST_TABLE_STRIDE_BYTES: [u8; 16] = [
    0x8B, 0x45, 0xF4, 0xD3, 0xE8, 0x8B, 0x4D, 0xF8, 0x03, 0xC2, 0x8D, 0x0C, 0x81, 0x8B,
    0x45, 0x10,
];
const FAST_TABLE_STRIDE_MASK: [u8; 16] = [0xFF; 16];

const FAST_TABLE_SCAN_BYTES: [u8; 20] = [
    0x0F, 0xB7, 0x0E, 0x2B, 0xC1, 0x85, 0xC0, 0x7E, 0x00, 0x42, 0x43, 0x83, 0xC6, 0x02,
    0x03, 0xC0, 0x3B, 0xD7, 0x72, 0x00,
];
const FAST_TABLE_SCAN_MASK: [u8; 20] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_TABLE_COPY_BYTES: [u8; 37] = [
    0x8B, 0x4D, 0xFC, 0x83, 0xC1, 0x01, 0x89, 0x4D, 0xFC, 0x81, 0x7D, 0xFC, 0xE6, 0x1D,
    0x00, 0x00, 0x7D, 0x13, 0x8B, 0x55, 0x0C, 0x03, 0x55, 0xFC, 0x8B, 0x45, 0xFC, 0x8A,
    0x88, 0x00, 0x46, 0x27, 0x10, 0x88, 0x0A, 0xEB, 0xDB,
];
const FAST_TABLE_COPY_MASK: [u8; 37] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_TABLE_FILL_FF_BYTES: [u8; 95] = [
    0x8B, 0x45, 0xF8, 0x83, 0xC0, 0x01, 0x89, 0x45, 0xF8, 0x8B, 0x4D, 0xF8, 0x3B, 0x0D,
    0xE8, 0x63, 0x27, 0x10, 0x0F, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x8B, 0x55, 0xFC, 0xC6,
    0x82, 0x00, 0x46, 0x27, 0x10, 0xFF, 0x8B, 0x45, 0xFC, 0x83, 0xC0, 0x01, 0x89, 0x45,
    0xFC, 0x8B, 0x4D, 0xFC, 0xC6, 0x81, 0x00, 0x46, 0x27, 0x10, 0xFF, 0x8B, 0x55, 0xFC,
    0x83, 0xC2, 0x01, 0x89, 0x55, 0xFC, 0x8B, 0x45, 0xFC, 0xC6, 0x80, 0x00, 0x46, 0x27,
    0x10, 0xFF, 0x8B, 0x4D, 0xFC, 0x83, 0xC1, 0x01, 0x89, 0x4D, 0xFC, 0x8B, 0x15, 0xE8,
    0x63, 0x27, 0x10, 0x83, 0xEA, 0x01, 0x39, 0x55, 0xF8, 0x75, 0x64,
];
const FAST_TABLE_FILL_FF_MASK: [u8; 95] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_MASKED_ADD_BYTES: [u8; 15] = [
    0x85, 0xD2, 0x74, 0x00, 0x8D, 0x42, 0xFF, 0x23, 0xC1, 0x03, 0xD0, 0xEB, 0x00, 0x33,
    0xD2,
];
const FAST_MASKED_ADD_MASK: [u8; 15] = [
    0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF,
    0xFF,
];

const FAST_MASK_SHIFT_BYTES: [u8; 20] = [
    0xBA, 0x01, 0x00, 0x00, 0x00, 0xD3, 0xE2, 0x8B, 0x4D, 0xF4, 0x85, 0xD1, 0x74, 0x00,
    0xD1, 0xEA, 0x85, 0xD1, 0x75, 0x00,
];
const FAST_MASK_SHIFT_MASK: [u8; 20] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_STRIDED_STORE_BYTES: [u8; 9] = [0x2B, 0x4D, 0xD0, 0x89, 0x01, 0x2B, 0xD6, 0x75, 0x00];
const FAST_STRIDED_STORE_MASK: [u8; 9] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

const FAST_STRNLEN_LOOP_BYTES: [u8; 13] = [
    0x49, 0x80, 0x38, 0x00, 0x74, 0x05, 0x40, 0x85, 0xC9, 0x75, 0xF5, 0x2B, 0xC6,
];
const FAST_STRNLEN_LOOP_MASK: [u8; 13] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
];
const FAST_STRNLEN_LOOP_SUB_OFFSET: u32 = (FAST_STRNLEN_LOOP_BYTES.len() - 2) as u32;

const FAST_STRNLEN_LIMIT_BYTES: [u8; 12] = [
    0x80, 0x39, 0x00, 0x74, 0x00, 0x40, 0x41, 0x3B, 0x45, 0x0C, 0x72, 0x00,
];
const FAST_STRNLEN_LIMIT_MASK: [u8; 12] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_STRLEN_LOOP_BYTES: [u8; 9] = [0x8A, 0x02, 0x42, 0x84, 0xC0, 0x75, 0x00, 0x2B, 0xD1];
const FAST_STRLEN_LOOP_MASK: [u8; 9] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF];
const FAST_STRLEN_LOOP_ECX_BYTES: [u8; 9] = [0x8A, 0x01, 0x41, 0x84, 0xC0, 0x75, 0x00, 0x2B, 0xCF];
const FAST_STRLEN_LOOP_ECX_MASK: [u8; 9] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF];
const FAST_STRLEN_LOOP_ECX_ESI_BYTES: [u8; 9] = [0x8A, 0x01, 0x41, 0x84, 0xC0, 0x75, 0x00, 0x2B, 0xCE];
const FAST_STRLEN_LOOP_ECX_ESI_MASK: [u8; 9] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF];
const FAST_STRLEN_LOOP_EAX_BYTES: [u8; 9] = [
    0x8A, 0x08, 0x40, 0x84, 0xC9, 0x75, 0x00, 0x2B, 0xC7,
];
const FAST_STRLEN_LOOP_EAX_MASK: [u8; 9] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF];

const FAST_SCAN_NULL_LOOP_ECX_BYTES: [u8; 7] = [0x8A, 0x01, 0x41, 0x84, 0xC0, 0x75, 0x00];
const FAST_SCAN_NULL_LOOP_ECX_MASK: [u8; 7] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
const FAST_SCAN_NULL_PREINC_ECX_BYTES: [u8; 8] = [
    0x8A, 0x41, 0x01, 0x41, 0x84, 0xC0, 0x75, 0x00,
];
const FAST_SCAN_NULL_PREINC_ECX_MASK: [u8; 8] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_SCAN_NULL_PREINC_ECX_LEA_BYTES: [u8; 10] = [
    0x8A, 0x41, 0x01, 0x8D, 0x49, 0x01, 0x84, 0xC0, 0x75, 0x00,
];
const FAST_SCAN_NULL_PREINC_ECX_LEA_MASK: [u8; 10] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_SCAN_NULL_PREINC_EDI_BYTES: [u8; 8] = [
    0x8A, 0x47, 0x01, 0x47, 0x84, 0xC0, 0x75, 0x00,
];
const FAST_SCAN_NULL_PREINC_EDI_MASK: [u8; 8] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_WCSLEN_LOOP_BYTES: [u8; 11] = [
    0x66, 0x8B, 0x08, 0x83, 0xC0, 0x02, 0x66, 0x85, 0xC9, 0x75, 0x00,
];
const FAST_WCSLEN_LOOP_MASK: [u8; 11] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_WCSLEN_LOOP_EAX_MZX_BYTES: [u8; 11] = [
    0x0F, 0xB7, 0x08, 0x83, 0xC0, 0x02, 0x66, 0x85, 0xC9, 0x75, 0x00,
];
const FAST_WCSLEN_LOOP_EAX_MZX_MASK: [u8; 11] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_WCSLEN_LOOP_ECX_BYTES: [u8; 11] = [
    0x0F, 0xB7, 0x01, 0x83, 0xC1, 0x02, 0x66, 0x85, 0xC0, 0x75, 0x00,
];
const FAST_WCSLEN_LOOP_ECX_MASK: [u8; 11] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_WCSLEN_LOOP_ECX_AX_BYTES: [u8; 11] = [
    0x66, 0x8B, 0x01, 0x83, 0xC1, 0x02, 0x66, 0x85, 0xC0, 0x75, 0x00,
];
const FAST_WCSLEN_LOOP_ECX_AX_MASK: [u8; 11] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_WCSLEN_LOOP_EBX_AX_BYTES: [u8; 11] = [
    0x66, 0x8B, 0x03, 0x83, 0xC3, 0x02, 0x66, 0x85, 0xC0, 0x75, 0x00,
];
const FAST_WCSLEN_LOOP_EBX_AX_MASK: [u8; 11] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_BLOCK_INIT_40_BYTES: [u8; 58] = [
    0x05, 0x00, 0x08, 0x00, 0x00, 0x3B, 0xC8, 0x73, 0x00, 0x66, 0xC7, 0x41, 0x04, 0x00,
    0x0A, 0x83, 0x09, 0xFF, 0x89, 0x59, 0x08, 0x80, 0x61, 0x24, 0x80, 0x8A, 0x41, 0x24,
    0x24, 0x7F, 0x88, 0x41, 0x24, 0x66, 0xC7, 0x41, 0x25, 0x0A, 0x0A, 0x89, 0x59, 0x38,
    0x88, 0x59, 0x34, 0x83, 0xC1, 0x40, 0x89, 0x4D, 0xDC, 0xA1, 0x00, 0x00, 0x00, 0x00,
    0xEB, 0x00,
];
const FAST_BLOCK_INIT_40_MASK: [u8; 58] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00,
    0xFF, 0x00,
];
const FAST_BLOCK_INIT_40_TABLE_ADDR_OFFSET: u32 = 52;

const FAST_CLASSIFY_LOOP_BYTES: [u8; 63] = [
    0x0F, 0xB7, 0x84, 0x4D, 0xFC, 0xFA, 0xFF, 0xFF, 0xA8, 0x01, 0x74, 0x00, 0x80, 0x4C,
    0x0E, 0x19, 0x10, 0x8A, 0x84, 0x0D, 0xFC, 0xFD, 0xFF, 0xFF, 0xEB, 0x00, 0xA8, 0x02,
    0x74, 0x00, 0x80, 0x4C, 0x0E, 0x19, 0x20, 0x8A, 0x84, 0x0D, 0xFC, 0xFC, 0xFF, 0xFF,
    0x88, 0x84, 0x0E, 0x19, 0x01, 0x00, 0x00, 0xEB, 0x00, 0x88, 0x9C, 0x0E, 0x19, 0x01,
    0x00, 0x00, 0x41, 0x3B, 0xCF, 0x72, 0x00,
];
const FAST_CLASSIFY_LOOP_MASK: [u8; 63] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_INDEX_FILL_BYTES: [u8; 12] = [
    0x88, 0x84, 0x05, 0xFC, 0xFE, 0xFF, 0xFF, 0x40, 0x3B, 0xC7, 0x72, 0x00,
];
const FAST_INDEX_FILL_MASK: [u8; 12] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_RANGE_OR_BYTES: [u8; 27] = [
    0x81, 0xFA, 0x00, 0x01, 0x00, 0x00, 0x73, 0x13, 0x8A, 0x87, 0xC0, 0x14, 0x27, 0x10,
    0x08, 0x44, 0x16, 0x19, 0x42, 0x0F, 0xB6, 0x41, 0x01, 0x3B, 0xD0, 0x76, 0xE5,
];
const FAST_RANGE_OR_MASK: [u8; 27] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

const FAST_RANGE_FILL_BYTES: [u8; 35] = [
    0x0F, 0xB6, 0x51, 0x01, 0x0F, 0xB6, 0xC0, 0xEB, 0x00, 0x3B, 0xC7, 0x73, 0x00, 0xC6,
    0x84, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x3B, 0xC2, 0x76, 0x00, 0x83, 0xC1,
    0x02, 0x8A, 0x01, 0x84, 0xC0, 0x75, 0x00,
];
const FAST_RANGE_FILL_MASK: [u8; 35] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0xFF,
    0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];
const FAST_RANGE_FILL_DISP_OFFSET: u32 = 16;
const FAST_RANGE_FILL_IMM_OFFSET: u32 = 20;

const FAST_SEH_PROLOG_BYTES: [u8; 69] = [
    0x68, 0x00, 0x00, 0x00, 0x00, 0x64, 0xFF, 0x35, 0x00, 0x00, 0x00, 0x00, 0x8B, 0x44,
    0x24, 0x10, 0x89, 0x6C, 0x24, 0x10, 0x8D, 0x6C, 0x24, 0x10, 0x2B, 0xE0, 0x53, 0x56,
    0x57, 0xA1, 0x00, 0x00, 0x00, 0x00, 0x31, 0x45, 0xFC, 0x33, 0xC5, 0x50, 0x89, 0x65,
    0xE8, 0xFF, 0x75, 0xF8, 0x8B, 0x45, 0xFC, 0xC7, 0x45, 0xFC, 0xFE, 0xFF, 0xFF, 0xFF,
    0x89, 0x45, 0xF8, 0x8D, 0x45, 0xF0, 0x64, 0xA3, 0x00, 0x00, 0x00, 0x00, 0xC3,
];
const FAST_SEH_PROLOG_MASK: [u8; 69] = [
    0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF,
];
const FAST_SEH_PROLOG_HANDLER_OFFSET: u32 = 1;
const FAST_SEH_PROLOG_FS_PUSH_OFFSET: u32 = 8;
const FAST_SEH_PROLOG_COOKIE_OFFSET: u32 = 30;
const FAST_SEH_PROLOG_FS_STORE_OFFSET: u32 = 64;

const FAST_SEH_EPILOG_BYTES: [u8; 20] = [
    0x8B, 0x4D, 0xF0, 0x64, 0x89, 0x0D, 0x00, 0x00, 0x00, 0x00, 0x59, 0x5F, 0x5F, 0x5E,
    0x5B, 0x8B, 0xE5, 0x5D, 0x51, 0xC3,
];
const FAST_SEH_EPILOG_MASK: [u8; 20] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];
const FAST_SEH_EPILOG_FS_STORE_OFFSET: u32 = 6;

const FAST_STRNLEN_COUNTED_BYTES: [u8; 14] = [
    0x49, 0x80, 0x38, 0x00, 0x74, 0x08, 0x40, 0x85, 0xC9, 0x75, 0xF5, 0x83, 0xC9, 0xFF,
];
const FAST_STRNLEN_COUNTED_MASK: [u8; 14] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF,
];

const FAST_INDEXED_COPY_ECX_BYTES: [u8; 21] = [
    0x81, 0xF9, 0x01, 0x01, 0x00, 0x00, 0x7D, 0x0D, 0x8A, 0x44, 0x19, 0x18, 0x88, 0x81,
    0x98, 0x10, 0x27, 0x10, 0x41, 0xEB, 0xE8,
];
const FAST_INDEXED_COPY_ECX_MASK: [u8; 21] = [
    0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00,
];

const FAST_INDEXED_COPY_ESI_BYTES: [u8; 24] = [
    0x81, 0xFE, 0x00, 0x01, 0x00, 0x00, 0x7D, 0x10, 0x8A, 0x84, 0x1E, 0x19, 0x01, 0x00,
    0x00, 0x88, 0x86, 0xA0, 0x11, 0x27, 0x10, 0x46, 0xEB, 0xE5,
];
const FAST_INDEXED_COPY_ESI_MASK: [u8; 24] = [
    0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x00, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00,
];

const FAST_BYTE_TO_WIDE_LOOP_BYTES: [u8; 15] = [
    0x0F, 0xB6, 0x0C, 0x16, 0x66, 0x89, 0x0C, 0x57, 0x83, 0xC2, 0x01, 0x39, 0xD3, 0x75,
    0x00,
];
const FAST_BYTE_TO_WIDE_LOOP_MASK: [u8; 15] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0x00,
];
const FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES: [u8; 16] = [
    0x0F, 0xB6, 0x0C, 0x17, 0x66, 0x89, 0x4C, 0x50, 0x14, 0x83, 0xC2, 0x01, 0x39, 0xD6,
    0x75, 0x00,
];
const FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_MASK: [u8; 16] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0x00,
];
const FAST_BYTE_TO_WIDE_LOOP_EAX_DISP: u32 = 0x14;

const FAST_TLS_GET_CACHED_BYTES: [u8; 50] = [
    0x55, 0x57, 0x56, 0x53, 0x83, 0xEC, 0x2C, 0x83, 0x3D, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x74, 0x00, 0xE8, 0x00, 0x00, 0x00, 0x00, 0xA1, 0x00, 0x00, 0x00, 0x00, 0x89, 0x04,
    0x24, 0xFF, 0x15, 0x00, 0x00, 0x00, 0x00, 0x83, 0xEC, 0x04, 0x85, 0xC0, 0x74, 0x00,
    0x83, 0xC4, 0x2C, 0x5B, 0x5E, 0x5F, 0x5D, 0xC3,
];
const FAST_TLS_GET_CACHED_MASK: [u8; 50] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF,
    0xFF, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];
const FAST_TLS_GET_CACHED_FLAG_OFFSET: u32 = 9;
const FAST_TLS_GET_CACHED_INDEX_OFFSET: u32 = 22;

const FAST_TLS_STORAGE_SET_BYTES: [u8; 44] = [
    0x55, 0x57, 0x56, 0x53, 0x83, 0xEC, 0x2C, 0x8B, 0x5C, 0x24, 0x40, 0xFF, 0x15, 0x00,
    0x00, 0x00, 0x00, 0x89, 0x44, 0x24, 0x14, 0xE8, 0x00, 0x00, 0x00, 0x00, 0x8D, 0x70,
    0x38, 0x89, 0xC5, 0x89, 0x34, 0x24, 0xE8, 0x00, 0x00, 0x00, 0x00, 0x39, 0x5D,
    0x28, 0x76, 0x00,
];
const FAST_TLS_STORAGE_SET_MASK: [u8; 44] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0x00,
];
const FAST_TLS_STORAGE_SET_TLS_CALL_OFFSET: u32 = 21;

const FAST_SPIN_XCHG_BYTES: [u8; 27] = [
    0x8B, 0x44, 0x24, 0x04, 0x31, 0xC9, 0x89, 0xCA, 0x87, 0x10, 0x85, 0xD2, 0x74, 0x00,
    0x31, 0xC0, 0xC3, 0xF3, 0x90, 0x8B, 0x10, 0x85, 0xD2, 0x74, 0x00, 0xEB, 0x00,
];
const FAST_SPIN_XCHG_MASK: [u8; 27] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0x00,
];

const FAST_POW_DOUBLE_BYTES: [u8; 21] = [
    0x53, 0x83, 0xEC, 0x58, 0xDD, 0x44, 0x24, 0x60, 0xDD, 0x44, 0x24, 0x68, 0xD9, 0xC1,
    0xD9, 0xE5, 0x9B, 0xDF, 0xE0, 0xDD, 0xD8,
];
const FAST_POW_DOUBLE_MASK: [u8; 21] = [0xFF; 21];

const FAST_MEMCPY_LOOP_BYTES: [u8; 9] = [0x8A, 0x06, 0x88, 0x07, 0x46, 0x47, 0x49, 0x75, 0x00];
const FAST_MEMCPY_LOOP_MASK: [u8; 9] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_MEMCPY_WORD_LOOP_BYTES: [u8; 15] = [
    0x66, 0x8B, 0x06, 0x66, 0x89, 0x07, 0x83, 0xC6, 0x02, 0x83, 0xC7, 0x02, 0x49, 0x75,
    0x00,
];
const FAST_MEMCPY_WORD_LOOP_MASK: [u8; 15] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0x00,
];

const FAST_MEMCPY_DWORD_LOOP_BYTES: [u8; 13] = [
    0x8B, 0x06, 0x89, 0x07, 0x83, 0xC6, 0x04, 0x83, 0xC7, 0x04, 0x49, 0x75, 0x00,
];
const FAST_MEMCPY_DWORD_LOOP_MASK: [u8; 13] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_MEMSET_LOOP_BYTES: [u8; 6] = [0x88, 0x07, 0x47, 0x49, 0x75, 0x00];
const FAST_MEMSET_LOOP_MASK: [u8; 6] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

const FAST_MEMSET_WORD_LOOP_BYTES: [u8; 9] = [0x66, 0x89, 0x07, 0x83, 0xC7, 0x02, 0x49, 0x75, 0x00];
const FAST_MEMSET_WORD_LOOP_MASK: [u8; 9] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_MEMSET_DWORD_LOOP_BYTES: [u8; 8] = [0x89, 0x07, 0x83, 0xC7, 0x04, 0x49, 0x75, 0x00];
const FAST_MEMSET_DWORD_LOOP_MASK: [u8; 8] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

const FAST_CRLF_LOOP_BYTES: [u8; 72] = [
    0x3B, 0xC3, 0x73, 0x44, 0x8A, 0x0A, 0x42, 0x40, 0x88, 0x8D, 0x1F, 0xE5, 0xFF,
    0xFF, 0x80, 0xF9, 0x0A, 0x89, 0x95, 0x38, 0xE5, 0xFF, 0xFF, 0x8B, 0x8D, 0x3C,
    0xE5, 0xFF, 0xFF, 0x75, 0x0B, 0xFF, 0x85, 0x44, 0xE5, 0xFF, 0xFF, 0xC6, 0x07,
    0x0D, 0x47, 0x41, 0x8A, 0x95, 0x1F, 0xE5, 0xFF, 0xFF, 0x88, 0x17, 0x47, 0x8B,
    0x95, 0x38, 0xE5, 0xFF, 0xFF, 0x41, 0x89, 0x8D, 0x3C, 0xE5, 0xFF, 0xFF, 0x81,
    0xF9, 0xFF, 0x13, 0x00, 0x00, 0x72, 0xB8,
];
const FAST_CRLF_LOOP_MASK: [u8; 72] = [
    0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_MEMSET_FUNC_BYTES: [u8; 40] = [
    0x8B, 0x54, 0x24, 0x0C, 0x8B, 0x4C, 0x24, 0x04, 0x85, 0xD2, 0x74, 0x00, 0x0F, 0xB6,
    0x44, 0x24, 0x08, 0x0F, 0xBA, 0x25, 0x00, 0x00, 0x00, 0x00, 0x01, 0x73, 0x00, 0x8B,
    0x4C, 0x24, 0x0C, 0x57, 0x8B, 0x7C, 0x24, 0x08, 0xF3, 0xAA, 0xEB, 0x00,
];
const FAST_MEMSET_FUNC_MASK: [u8; 40] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_MEMMOVE_BYTES: [u8; 48] = [
    0x57, 0x56, 0x8B, 0x74, 0x24, 0x10, 0x8B, 0x4C, 0x24, 0x14, 0x8B, 0x7C, 0x24, 0x0C,
    0x8B, 0xC1, 0x8B, 0xD1, 0x03, 0xC6, 0x3B, 0xFE, 0x76, 0x08, 0x3B, 0xF8, 0x0F,
    0x82, 0x68, 0x03, 0x00, 0x00, 0x0F, 0xBA, 0x25, 0xC8, 0x67, 0x27, 0x10, 0x01,
    0x73, 0x07, 0xF3, 0xA4, 0xE9, 0x17, 0x03, 0x00,
];
const FAST_MEMMOVE_MASK: [u8; 48] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

const FAST_CHKSTK_BYTES: [u8; 43] = [
    0x51, 0x8D, 0x4C, 0x24, 0x04, 0x2B, 0xC8, 0x1B, 0xC0, 0xF7, 0xD0, 0x23, 0xC8,
    0x8B, 0xC4, 0x25, 0x00, 0xF0, 0xFF, 0xFF, 0x3B, 0xC8, 0x72, 0x0A, 0x8B, 0xC1,
    0x59, 0x94, 0x8B, 0x00, 0x89, 0x04, 0x24, 0xC3, 0x2D, 0x00, 0x10, 0x00, 0x00,
    0x85, 0x00, 0xEB, 0xE9,
];
const FAST_CHKSTK_MASK: [u8; 43] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00,
];

const FAST_ATOMIC_ADDREF_BYTES: [u8; 16] = [
    0x8D, 0x41, 0x14, 0xBA, 0x01, 0x00, 0x00, 0x00, 0xF0, 0x0F, 0xC1, 0x10, 0x8D, 0x41,
    0x08, 0xC3,
];
const FAST_ATOMIC_ADDREF_MASK: [u8; 16] = [0xFF; 16];

const FAST_ATOMIC_RELEASE_BYTES: [u8; 21] = [
    0x8D, 0x42, 0x0C, 0xF0, 0x0F, 0xC1, 0x08, 0x49, 0x85, 0xC9, 0x7F, 0x08, 0x8B, 0x0A,
    0x52, 0x8B, 0x01, 0xFF, 0x50, 0x04, 0xC3,
];
const FAST_ATOMIC_RELEASE_MASK: [u8; 21] = [
    0xFF, 0xFF, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

const FAST_PTR_CHAIN_ECX_BYTES: [u8; 6] = [0x8B, 0x40, 0x38, 0x49, 0x75, 0x00];
const FAST_PTR_CHAIN_ECX_MASK: [u8; 6] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
const FAST_PTR_CHAIN_EDX_BYTES: [u8; 6] = [0x8B, 0x40, 0x38, 0x4A, 0x75, 0x00];
const FAST_PTR_CHAIN_EDX_MASK: [u8; 6] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
const FAST_PTR_CHAIN_ESI_EDX_BYTES: [u8; 8] = [0x8B, 0xF0, 0x8B, 0x40, 0x38, 0x4A, 0x75, 0x00];
const FAST_PTR_CHAIN_ESI_EDX_MASK: [u8; 8] = [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

const FAST_MBSCHR_BYTES: [u8; 65] = [
    0x0F, 0xB6, 0xC1, 0xF6, 0x44, 0x38, 0x19, 0x04, 0x74, 0x1C, 0x42, 0x8A, 0x02,
    0x84, 0xC0, 0x74, 0x30, 0x0F, 0xB7, 0xC9, 0xC1, 0xE1, 0x08, 0x0F, 0xB6, 0xC0,
    0x0B, 0xC8, 0x39, 0x4D, 0x0C, 0x75, 0x0D, 0x8D, 0x72, 0xFF, 0xEB, 0x1B, 0x0F,
    0xB7, 0xC1, 0x39, 0x45, 0x0C, 0x74, 0x09, 0x42, 0x0F, 0xB6, 0x0A, 0x66, 0x85,
    0xC9, 0x75, 0xC9, 0x0F, 0xB7, 0xC1, 0x39, 0x45, 0x0C, 0x75, 0x02, 0x8B, 0xF2,
];
const FAST_MBSCHR_MASK: [u8; 65] = [0xFF; 65];

// Observed zlib uncompress prolog signature (example).
const FAST_ZLIB_UNCOMPRESS_BYTES: [u8; 156] = [
    0x55, 0x8B, 0xEC, 0x83, 0xEC, 0x38, 0x8B, 0x45, 0x10, 0x57, 0x8B, 0x7D,
    0x0C, 0x89, 0x45, 0xC8, 0x8B, 0x45, 0x14, 0x89, 0x45, 0xCC, 0x8B, 0x45,
    0x08, 0x89, 0x45, 0xD4, 0x8B, 0x07, 0x6A, 0x38, 0x89, 0x45, 0xD8, 0x8D,
    0x45, 0xC8, 0x68, 0x90, 0x5D, 0x25, 0x10, 0x50, 0xC7, 0x45, 0xE8, 0x00,
    0x00, 0x00, 0x00, 0xC7, 0x45, 0xEC, 0x00, 0x00, 0x00, 0x00, 0xE8, 0x71,
    0x35, 0x00, 0x00, 0x85, 0xC0, 0x75, 0x52, 0x56, 0x6A, 0x04, 0x8D, 0x45,
    0xC8, 0x50, 0xE8, 0x61, 0x1D, 0x00, 0x00, 0x8B, 0xF0, 0x83, 0xFE, 0x01,
    0x74, 0x30, 0x8D, 0x45, 0xC8, 0x50, 0xE8, 0x41, 0x34, 0x00, 0x00, 0x83,
    0xFE, 0x02, 0x74, 0x15, 0x83, 0xFE, 0xFB, 0x75, 0x06, 0x83, 0x7D, 0xCC,
    0x00, 0x74, 0x0A, 0x8B, 0xC6, 0x5E, 0x5F, 0x8B, 0xE5, 0x5D, 0xC2, 0x10,
    0x00, 0x5E, 0xB8, 0xFD, 0xFF, 0xFF, 0xFF, 0x5F, 0x8B, 0xE5, 0x5D, 0xC2,
    0x10, 0x00, 0x8B, 0x45, 0xDC, 0x89, 0x07, 0x8D, 0x45, 0xC8, 0x50, 0xE8,
    0x0C, 0x34, 0x00, 0x00, 0x5E, 0x5F, 0x8B, 0xE5, 0x5D, 0xC2, 0x10, 0x00,
];
const FAST_ZLIB_UNCOMPRESS_MASK: [u8; 156] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
    0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

const FAST_PUTC_BYTES: [u8; 40] = [
    0x55, 0x8B, 0xEC, 0x8B, 0x55, 0x0C, 0xF6, 0x42, 0x0C, 0x40, 0x74, 0x06, 0x83, 0x7A,
    0x08, 0x00, 0x74, 0x2F, 0xFF, 0x4A, 0x04, 0x78, 0x0E, 0x8B, 0x02, 0x8A, 0x4D, 0x08,
    0x88, 0x08, 0xFF, 0x02, 0x0F, 0xB6, 0xC1, 0xEB, 0x0F, 0x8B, 0x45, 0x08,
];
const FAST_PUTC_MASK: [u8; 40] = [0xFF; 40];

const FAST_REPEAT_BYTE_BYTES: [u8; 23] = [
    0x55, 0x8B, 0xEC, 0x56, 0x8B, 0x75, 0x0C, 0x85, 0xF6, 0x7E, 0x1E, 0x57, 0x8B, 0x7D,
    0x14, 0x57, 0xFF, 0x75, 0x10, 0x4E, 0xFF, 0x75, 0x08,
];
const FAST_REPEAT_BYTE_MASK: [u8; 23] = [0xFF; 23];

const FAST_PUTC_BLOCK_BYTES: [u8; 24] = [
    0x50, 0x8B, 0x45, 0x08, 0x4B, 0x57, 0x0F, 0xB6, 0x00, 0x50, 0xE8, 0xD1, 0x0B, 0x00,
    0x00, 0x8B, 0x45, 0x14, 0x83, 0xC4, 0x0C, 0xFF, 0x45, 0x08,
];
const FAST_PUTC_BLOCK_MASK: [u8; 24] = [
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00,
    0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
];

fn fast_patterns() -> &'static [FastPattern] {
    static PATTERNS: OnceLock<Vec<FastPattern>> = OnceLock::new();
    PATTERNS
        .get_or_init(|| {
            let mut patterns = vec![
                FastPattern::new(FastPathKind::Putc, "putc", &FAST_PUTC_BYTES, &FAST_PUTC_MASK),
                FastPattern::new(
                    FastPathKind::RepeatByte,
                    "repeat_byte",
                    &FAST_REPEAT_BYTE_BYTES,
                    &FAST_REPEAT_BYTE_MASK,
                ),
                FastPattern::new(
                    FastPathKind::PutcBlock,
                    "putc_block",
                    &FAST_PUTC_BLOCK_BYTES,
                    &FAST_PUTC_BLOCK_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableSetup,
                    "table_setup_a18",
                    &FAST_TABLE_SETUP_A18_BYTES,
                    &FAST_TABLE_SETUP_A18_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableSetup,
                    "table_setup_a20",
                    &FAST_TABLE_SETUP_A20_BYTES,
                    &FAST_TABLE_SETUP_A20_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableLoop,
                    "table_loop_ab6",
                    &FAST_TABLE_LOOP_AB6_BYTES,
                    &FAST_TABLE_LOOP_AB6_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableStride,
                    "table_stride_a77",
                    &FAST_TABLE_STRIDE_BYTES,
                    &FAST_TABLE_STRIDE_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableScan,
                    "table_scan_b30",
                    &FAST_TABLE_SCAN_BYTES,
                    &FAST_TABLE_SCAN_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableCopy,
                    "table_copy_loop",
                    &FAST_TABLE_COPY_BYTES,
                    &FAST_TABLE_COPY_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TableFillFF,
                    "table_fill_ff",
                    &FAST_TABLE_FILL_FF_BYTES,
                    &FAST_TABLE_FILL_FF_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MaskedAdd,
                    "masked_add",
                    &FAST_MASKED_ADD_BYTES,
                    &FAST_MASKED_ADD_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MaskShift,
                    "mask_shift",
                    &FAST_MASK_SHIFT_BYTES,
                    &FAST_MASK_SHIFT_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StridedStore,
                    "strided_store_a87",
                    &FAST_STRIDED_STORE_BYTES,
                    &FAST_STRIDED_STORE_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrnlenLoop,
                    "strnlen_loop",
                    &FAST_STRNLEN_LOOP_BYTES,
                    &FAST_STRNLEN_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrnlenLimit,
                    "strnlen_limit",
                    &FAST_STRNLEN_LIMIT_BYTES,
                    &FAST_STRNLEN_LIMIT_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrlenLoop,
                    "strlen_loop",
                    &FAST_STRLEN_LOOP_BYTES,
                    &FAST_STRLEN_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrlenLoop,
                    "strlen_loop_ecx",
                    &FAST_STRLEN_LOOP_ECX_BYTES,
                    &FAST_STRLEN_LOOP_ECX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrlenLoop,
                    "strlen_loop_ecx_esi",
                    &FAST_STRLEN_LOOP_ECX_ESI_BYTES,
                    &FAST_STRLEN_LOOP_ECX_ESI_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrlenLoop,
                    "strlen_loop_eax",
                    &FAST_STRLEN_LOOP_EAX_BYTES,
                    &FAST_STRLEN_LOOP_EAX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ScanNullLoop,
                    "scan_null_loop_ecx",
                    &FAST_SCAN_NULL_LOOP_ECX_BYTES,
                    &FAST_SCAN_NULL_LOOP_ECX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ScanNullLoop,
                    "scan_null_preinc_ecx",
                    &FAST_SCAN_NULL_PREINC_ECX_BYTES,
                    &FAST_SCAN_NULL_PREINC_ECX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ScanNullLoop,
                    "scan_null_preinc_ecx_lea",
                    &FAST_SCAN_NULL_PREINC_ECX_LEA_BYTES,
                    &FAST_SCAN_NULL_PREINC_ECX_LEA_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ScanNullLoop,
                    "scan_null_preinc_edi",
                    &FAST_SCAN_NULL_PREINC_EDI_BYTES,
                    &FAST_SCAN_NULL_PREINC_EDI_MASK,
                ),
                FastPattern::new(
                    FastPathKind::WcslenLoop,
                    "wcslen_loop",
                    &FAST_WCSLEN_LOOP_BYTES,
                    &FAST_WCSLEN_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::WcslenLoop,
                    "wcslen_loop_eax_mzx",
                    &FAST_WCSLEN_LOOP_EAX_MZX_BYTES,
                    &FAST_WCSLEN_LOOP_EAX_MZX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::WcslenLoop,
                    "wcslen_loop_ecx",
                    &FAST_WCSLEN_LOOP_ECX_BYTES,
                    &FAST_WCSLEN_LOOP_ECX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::WcslenLoop,
                    "wcslen_loop_ecx_ax",
                    &FAST_WCSLEN_LOOP_ECX_AX_BYTES,
                    &FAST_WCSLEN_LOOP_ECX_AX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::WcslenLoop,
                    "wcslen_loop_ebx_ax",
                    &FAST_WCSLEN_LOOP_EBX_AX_BYTES,
                    &FAST_WCSLEN_LOOP_EBX_AX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::BlockInit40,
                    "block_init_40",
                    &FAST_BLOCK_INIT_40_BYTES,
                    &FAST_BLOCK_INIT_40_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ClassifyLoop,
                    "classify_loop",
                    &FAST_CLASSIFY_LOOP_BYTES,
                    &FAST_CLASSIFY_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::IndexFill,
                    "index_fill",
                    &FAST_INDEX_FILL_BYTES,
                    &FAST_INDEX_FILL_MASK,
                ),
                FastPattern::new(
                    FastPathKind::RangeOr,
                    "range_or",
                    &FAST_RANGE_OR_BYTES,
                    &FAST_RANGE_OR_MASK,
                ),
                FastPattern::new(
                    FastPathKind::RangeFill,
                    "range_fill",
                    &FAST_RANGE_FILL_BYTES,
                    &FAST_RANGE_FILL_MASK,
                ),
                FastPattern::new(
                    FastPathKind::SehProlog,
                    "seh_prolog",
                    &FAST_SEH_PROLOG_BYTES,
                    &FAST_SEH_PROLOG_MASK,
                ),
                FastPattern::new(
                    FastPathKind::SehEpilog,
                    "seh_epilog",
                    &FAST_SEH_EPILOG_BYTES,
                    &FAST_SEH_EPILOG_MASK,
                ),
                FastPattern::new(
                    FastPathKind::StrnlenCounted,
                    "strnlen_counted",
                    &FAST_STRNLEN_COUNTED_BYTES,
                    &FAST_STRNLEN_COUNTED_MASK,
                ),
                FastPattern::new(
                    FastPathKind::IndexedCopyEcx,
                    "indexed_copy_ecx",
                    &FAST_INDEXED_COPY_ECX_BYTES,
                    &FAST_INDEXED_COPY_ECX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::IndexedCopyEsi,
                    "indexed_copy_esi",
                    &FAST_INDEXED_COPY_ESI_BYTES,
                    &FAST_INDEXED_COPY_ESI_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ByteToWideLoop,
                    "byte_to_wide_loop",
                    &FAST_BYTE_TO_WIDE_LOOP_BYTES,
                    &FAST_BYTE_TO_WIDE_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ByteToWideLoop,
                    "byte_to_wide_loop_eax_disp",
                    &FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES,
                    &FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TlsStorageSet,
                    "tls_storage_set",
                    &FAST_TLS_STORAGE_SET_BYTES,
                    &FAST_TLS_STORAGE_SET_MASK,
                ),
                FastPattern::new(
                    FastPathKind::TlsGetCached,
                    "tls_get_cached",
                    &FAST_TLS_GET_CACHED_BYTES,
                    &FAST_TLS_GET_CACHED_MASK,
                ),
                FastPattern::new(
                    FastPathKind::SpinXchg,
                    "spin_xchg",
                    &FAST_SPIN_XCHG_BYTES,
                    &FAST_SPIN_XCHG_MASK,
                ),
                FastPattern::new(
                    FastPathKind::PowDouble,
                    "pow_double",
                    &FAST_POW_DOUBLE_BYTES,
                    &FAST_POW_DOUBLE_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemcpyLoop,
                    "memcpy_loop",
                    &FAST_MEMCPY_LOOP_BYTES,
                    &FAST_MEMCPY_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemcpyLoop,
                    "memcpy_loop_word",
                    &FAST_MEMCPY_WORD_LOOP_BYTES,
                    &FAST_MEMCPY_WORD_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemcpyLoop,
                    "memcpy_loop_dword",
                    &FAST_MEMCPY_DWORD_LOOP_BYTES,
                    &FAST_MEMCPY_DWORD_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemsetLoop,
                    "memset_loop",
                    &FAST_MEMSET_LOOP_BYTES,
                    &FAST_MEMSET_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemsetLoop,
                    "memset_loop_word",
                    &FAST_MEMSET_WORD_LOOP_BYTES,
                    &FAST_MEMSET_WORD_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemsetLoop,
                    "memset_loop_dword",
                    &FAST_MEMSET_DWORD_LOOP_BYTES,
                    &FAST_MEMSET_DWORD_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::CrlfNormalize,
                    "crlf_loop",
                    &FAST_CRLF_LOOP_BYTES,
                    &FAST_CRLF_LOOP_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MemsetFunc,
                    "memset_func",
                    &FAST_MEMSET_FUNC_BYTES,
                    &FAST_MEMSET_FUNC_MASK,
                ),
                FastPattern::new(
                    FastPathKind::Chkstk,
                    "chkstk",
                    &FAST_CHKSTK_BYTES,
                    &FAST_CHKSTK_MASK,
                ),
                FastPattern::new(
                    FastPathKind::AtomicAddRef,
                    "atomic_addref",
                    &FAST_ATOMIC_ADDREF_BYTES,
                    &FAST_ATOMIC_ADDREF_MASK,
                ),
                FastPattern::new(
                    FastPathKind::AtomicRelease,
                    "atomic_release",
                    &FAST_ATOMIC_RELEASE_BYTES,
                    &FAST_ATOMIC_RELEASE_MASK,
                ),
                FastPattern::new(
                    FastPathKind::PtrChainLoop,
                    "ptr_chain_ecx",
                    &FAST_PTR_CHAIN_ECX_BYTES,
                    &FAST_PTR_CHAIN_ECX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::PtrChainLoop,
                    "ptr_chain_edx",
                    &FAST_PTR_CHAIN_EDX_BYTES,
                    &FAST_PTR_CHAIN_EDX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::PtrChainLoop,
                    "ptr_chain_esi_edx",
                    &FAST_PTR_CHAIN_ESI_EDX_BYTES,
                    &FAST_PTR_CHAIN_ESI_EDX_MASK,
                ),
                FastPattern::new(
                    FastPathKind::MbStrchr,
                    "mb_strchr",
                    &FAST_MBSCHR_BYTES,
                    &FAST_MBSCHR_MASK,
                ),
                FastPattern::new(
                    FastPathKind::Memmove,
                    "memmove",
                    &FAST_MEMMOVE_BYTES,
                    &FAST_MEMMOVE_MASK,
                ),
                FastPattern::new(
                    FastPathKind::ZlibUncompress,
                    "zlib_uncompress",
                    &FAST_ZLIB_UNCOMPRESS_BYTES,
                    &FAST_ZLIB_UNCOMPRESS_MASK,
                ),
            ];
            patterns.extend(parse_fast_hotspot_patterns());
            patterns
        })
        .as_slice()
}

fn parse_fast_hotspot_patterns() -> Vec<FastPattern> {
    let Ok(raw) = std::env::var("PE_VM_FAST_HOTSPOT_SIGS") else {
        return Vec::new();
    };
    let mut patterns = Vec::new();
    for entry in raw.split([';', '\n']) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let mut parts = entry.splitn(3, ':');
        let kind_raw = match parts.next() {
            Some(value) if !value.trim().is_empty() => value.trim(),
            _ => continue,
        };
        let kind = match parse_fast_path_kind(kind_raw) {
            Some(value) => value,
            None => continue,
        };
        let (name, hex) = match (parts.next(), parts.next()) {
            (Some(value), None) => ("custom", value),
            (Some(name), Some(value)) => (name, value),
            _ => continue,
        };
        let (bytes, mask) = match parse_fast_pattern_bytes(hex) {
            Some(value) => value,
            None => continue,
        };
        let pattern_name = if name.trim().is_empty() {
            format!("custom_{kind_raw}")
        } else {
            name.trim().to_string()
        };
        patterns.push(FastPattern {
            kind,
            name: pattern_name,
            bytes,
            mask,
        });
    }
    patterns
}

fn parse_fast_path_kind(raw: &str) -> Option<FastPathKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "putc" => Some(FastPathKind::Putc),
        "repeat_byte" | "repeat" => Some(FastPathKind::RepeatByte),
        "putc_block" | "putcblock" => Some(FastPathKind::PutcBlock),
        "table_setup" | "tablesetup" => Some(FastPathKind::TableSetup),
        "table_loop" | "tableloop" => Some(FastPathKind::TableLoop),
        "table_stride" | "tablestride" => Some(FastPathKind::TableStride),
        "table_scan" | "tablescan" => Some(FastPathKind::TableScan),
        "table_copy" | "tablecopy" | "table_copy_loop" => Some(FastPathKind::TableCopy),
        "table_fill_ff" | "tablefillff" | "table_fill" => Some(FastPathKind::TableFillFF),
        "store_block" | "storeblock" => Some(FastPathKind::StoreBlock),
        "mask_shift" | "maskshift" => Some(FastPathKind::MaskShift),
        "strided_store" | "stridedstore" | "stride_store" | "stridestore" => {
            Some(FastPathKind::StridedStore)
        }
        "masked_add" | "maskedadd" => Some(FastPathKind::MaskedAdd),
        "zlib_uncompress" | "zlib" | "uncompress" => Some(FastPathKind::ZlibUncompress),
        "memcpy_loop" | "memcpyloop" | "byte_copy" | "bytecopy" => Some(FastPathKind::MemcpyLoop),
        "memset_loop" | "memsetloop" | "byte_fill" | "bytefill" => Some(FastPathKind::MemsetLoop),
        "crlf" | "crlf_loop" | "crlf_normalize" | "lf_to_crlf" => Some(FastPathKind::CrlfNormalize),
        "memset" | "memset_func" | "memsetfunc" => Some(FastPathKind::MemsetFunc),
        "chkstk" | "__chkstk" | "alloca_probe" | "alloca" => Some(FastPathKind::Chkstk),
        "atomic_addref" | "xadd_addref" | "xadd_ref" | "addref_xadd" => {
            Some(FastPathKind::AtomicAddRef)
        }
        "atomic_release" | "xadd_release" | "xadd_unref" | "release_xadd" => {
            Some(FastPathKind::AtomicRelease)
        }
        "ptr_chain" | "ptr_chain_loop" | "ptrchain" | "ptrchainloop" => {
            Some(FastPathKind::PtrChainLoop)
        }
        "mb_strchr" | "mbschr" | "mb_str" => Some(FastPathKind::MbStrchr),
        "memmove" | "memcpy" => Some(FastPathKind::Memmove),
        "strnlen" | "strnlen_loop" => Some(FastPathKind::StrnlenLoop),
        "strnlen_limit" | "strnlenlimit" => Some(FastPathKind::StrnlenLimit),
        "strlen" | "strlen_loop" => Some(FastPathKind::StrlenLoop),
        "scan_null" | "scan_null_loop" | "scanloop" => Some(FastPathKind::ScanNullLoop),
        "wcslen" | "wcslen_loop" => Some(FastPathKind::WcslenLoop),
        "block_init" | "block_init_40" | "blockinit" | "blockinit40" => {
            Some(FastPathKind::BlockInit40)
        }
        "classify_loop" | "classify" | "classifyloop" => Some(FastPathKind::ClassifyLoop),
        "index_fill" | "indexfill" => Some(FastPathKind::IndexFill),
        "range_or" | "rangeor" => Some(FastPathKind::RangeOr),
        "range_fill" | "rangefill" => Some(FastPathKind::RangeFill),
        "seh_prolog" | "sehprolog" => Some(FastPathKind::SehProlog),
        "seh_epilog" | "sehepilog" => Some(FastPathKind::SehEpilog),
        "strnlen_counted" | "strnlencounted" => Some(FastPathKind::StrnlenCounted),
        "indexed_copy_ecx" | "indexedcopyecx" => Some(FastPathKind::IndexedCopyEcx),
        "indexed_copy_esi" | "indexedcopyesi" => Some(FastPathKind::IndexedCopyEsi),
        "byte_to_wide" | "byte_to_wide_loop" | "widen_loop" | "wide_copy" => {
            Some(FastPathKind::ByteToWideLoop)
        }
        "tls_get" | "tls_get_cached" | "get_tls_cached" | "getptd" => Some(FastPathKind::TlsGetCached),
        "spin_xchg" | "spin" | "spin_lock" | "spinlock" => Some(FastPathKind::SpinXchg),
        "pow" | "pow_double" | "pow_f64" => Some(FastPathKind::PowDouble),
        _ => None,
    }
}

fn parse_fast_pattern_bytes(raw: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut digits = Vec::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '0' && matches!(chars.peek(), Some('x') | Some('X')) {
            chars.next();
            continue;
        }
        if ch.is_ascii_hexdigit() || ch == '?' {
            digits.push(ch);
        }
    }
    if digits.len() < 2 || digits.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(digits.len() / 2);
    let mut mask = Vec::with_capacity(digits.len() / 2);
    let mut idx = 0;
    while idx < digits.len() {
        let hi = digits[idx];
        let lo = digits[idx + 1];
        idx += 2;
        let mut byte = 0u8;
        let mut mask_byte = 0u8;
        if hi != '?' {
            let hi_val = hi.to_digit(16)?;
            byte |= (hi_val as u8) << 4;
            mask_byte |= 0xF0;
        }
        if lo != '?' {
            let lo_val = lo.to_digit(16)?;
            byte |= lo_val as u8;
            mask_byte |= 0x0F;
        }
        bytes.push(byte);
        mask.push(mask_byte);
    }
    Some((bytes, mask))
}

const FAST_PATTERN_SCAN_BACK: usize = 32;

struct FastHotspot {
    enabled: bool,
    sample_every: u64,
    threshold: u64,
    next_sample: u64,
    trace: bool,
    trace_bytes: bool,
    bytes_len: usize,
    max_entries: usize,
    counts: HashMap<u32, u64>,
    active: HashMap<u32, FastPathMatch>,
    rejected: HashSet<u32>,
}

impl FastHotspot {
    fn prescan_cache() -> &'static Mutex<HashMap<usize, HashMap<u32, FastPathMatch>>> {
        static PRESCAN_CACHE: OnceLock<Mutex<HashMap<usize, HashMap<u32, FastPathMatch>>>> =
            OnceLock::new();
        PRESCAN_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    fn load_prescan_cache(vm: &Vm) -> Option<HashMap<u32, FastPathMatch>> {
        let key = vm as *const Vm as usize;
        let cache = Self::prescan_cache();
        let guard = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.get(&key).cloned()
    }

    fn store_prescan_cache(vm: &Vm, active: &HashMap<u32, FastPathMatch>) {
        let key = vm as *const Vm as usize;
        let cache = Self::prescan_cache();
        let mut guard = cache.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.len() > 128 {
            guard.clear();
        }
        guard.entry(key).or_insert_with(|| active.clone());
    }

    fn new(vm: &Vm) -> Self {
        if !env_flag_default("PE_VM_FAST_HOTSPOT", true) {
            return Self {
                enabled: false,
                sample_every: 0,
                threshold: 0,
                next_sample: 0,
                trace: false,
                trace_bytes: false,
                bytes_len: 0,
                max_entries: 0,
                counts: HashMap::new(),
                active: HashMap::new(),
                rejected: HashSet::new(),
            };
        }
        let sample_every = parse_env_u64("PE_VM_FAST_HOTSPOT_EVERY").unwrap_or(1_000);
        let threshold = parse_env_u64("PE_VM_FAST_HOTSPOT_THRESHOLD").unwrap_or(200);
        let trace = std::env::var("PE_VM_TRACE_FAST_HOTSPOT").is_ok();
        let trace_bytes = std::env::var("PE_VM_TRACE_FAST_HOTSPOT_BYTES").is_ok();
        let bytes_len = parse_env_usize("PE_VM_FAST_HOTSPOT_BYTES_LEN")
            .unwrap_or(32)
            .min(256);
        let max_entries = parse_env_usize("PE_VM_FAST_HOTSPOT_MAX")
            .unwrap_or(8_192)
            .max(128);
        let prescan_enabled = fast_hotspot_prescan_enabled();
        let cached_active = if prescan_enabled {
            Self::load_prescan_cache(vm)
        } else {
            None
        };
        let mut hotspot = Self {
            enabled: true,
            sample_every: sample_every.max(1),
            threshold: threshold.max(1),
            next_sample: 0,
            trace,
            trace_bytes,
            bytes_len,
            max_entries,
            counts: HashMap::new(),
            active: cached_active.clone().unwrap_or_default(),
            rejected: HashSet::new(),
        };
        if prescan_enabled && cached_active.is_none() {
            hotspot.prescan(vm);
            Self::store_prescan_cache(vm, &hotspot.active);
        }
        hotspot
    }

    fn prescan(&mut self, vm: &Vm) {
        const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
        if vm.memory.is_empty() || vm.modules.is_empty() {
            return;
        }
        let patterns = fast_patterns();
        if patterns.is_empty() {
            return;
        }
        let trace = std::env::var("PE_VM_TRACE_FAST_HOTSPOT_SCAN").is_ok();
        let max_bytes = fast_hotspot_prescan_max_bytes();
        if max_bytes == 0 {
            return;
        }
        let mut exec_sections = Vec::new();
        let mut total_exec = 0usize;
        for module in &vm.modules {
            let module_offset = match module.base.checked_sub(vm.base) {
                Some(value) => value as usize,
                None => continue,
            };
            let module_end = module_offset
                .saturating_add(module.size as usize)
                .min(vm.memory.len());
            if module_end <= module_offset {
                continue;
            }
            for section in &module.pe.sections {
                if (section.characteristics & IMAGE_SCN_MEM_EXECUTE) == 0 {
                    continue;
                }
                let section_offset = module_offset.saturating_add(section.virtual_address as usize);
                if section_offset >= module_end {
                    continue;
                }
                let section_size = section.virtual_size.max(section.raw_size) as usize;
                let section_end = section_offset
                    .saturating_add(section_size)
                    .min(module_end)
                    .min(vm.memory.len());
                if section_end <= section_offset {
                    continue;
                }
                let section_len = section_end - section_offset;
                total_exec = total_exec.saturating_add(section_len);
                exec_sections.push((section_offset, section_end));
            }
        }
        if total_exec > max_bytes {
            if trace {
                eprintln!(
                    "[pe_vm] fast_hotspot prescan skipped total_exec={} max_bytes={}",
                    total_exec, max_bytes
                );
            }
            return;
        }
        let mut matches = 0usize;
        for (section_offset, section_end) in exec_sections {
            let section_len = section_end - section_offset;
            for pattern in patterns {
                let len = pattern.bytes.len();
                if len == 0 || len > section_len {
                    continue;
                }
                let end = section_offset + section_len - len;
                let mut pos = section_offset;
                while pos <= end {
                    let data = &vm.memory[pos..pos + len];
                    if pattern.matches(data) {
                        let eip = vm.base.wrapping_add(pos as u32);
                        if self
                            .active
                            .insert(eip, FastPathMatch { kind: pattern.kind })
                            .is_none()
                        {
                            matches += 1;
                            if trace {
                                eprintln!(
                                    "[pe_vm] fast_hotspot prescan hit eip=0x{eip:08X} name={}",
                                    pattern.name
                                );
                            }
                        }
                    }
                    pos = pos.saturating_add(1);
                }
            }
        }
        if trace {
            eprintln!(
                "[pe_vm] fast_hotspot prescan matches={} patterns={} modules={}",
                matches,
                patterns.len(),
                vm.modules.len()
            );
        }
    }

    fn observe(&mut self, vm: &Vm, steps: u64) {
        if !self.enabled {
            return;
        }
        if steps < self.next_sample {
            return;
        }
        self.next_sample = steps.wrapping_add(self.sample_every);
        self.prune_if_needed();
        let eip = vm.regs.eip;
        if self.active.contains_key(&eip) || self.rejected.contains(&eip) {
            return;
        }
        let count = self.counts.entry(eip).or_insert(0);
        *count = count.saturating_add(1);
        if *count < self.threshold {
            return;
        }
        self.counts.remove(&eip);
        let mut enable_hit = |hit: FastPatternHit| {
            let entry = hit.entry;
            let is_new = self
                .active
                .insert(
                    entry,
                    FastPathMatch {
                        kind: hit.kind,
                    },
                )
                .is_none();
            if entry != eip && hit.kind == FastPathKind::ZlibUncompress {
                self.active.entry(eip).or_insert(FastPathMatch { kind: hit.kind });
            }
            if self.trace && is_new {
                if entry == eip {
                    eprintln!(
                        "[pe_vm] fast_hotspot enable eip=0x{:08X} name={} samples={}",
                        eip, hit.name, self.threshold
                    );
                } else {
                    eprintln!(
                        "[pe_vm] fast_hotspot enable eip=0x{:08X} entry=0x{:08X} name={} samples={}",
                        eip, entry, hit.name, self.threshold
                    );
                }
            }
            if entry != eip && hit.kind != FastPathKind::ZlibUncompress {
                self.rejected.insert(eip);
            }
        };

        if let Some(hit) = match_fast_pattern(vm, eip) {
            enable_hit(hit);
        } else {
            match match_zlib_frame(vm, eip) {
                ZlibMatch::Hit(hit) => enable_hit(hit),
                ZlibMatch::Skip => {}
                ZlibMatch::Miss => {
                    if self.trace_bytes {
                        let bytes = read_hotspot_bytes(vm, eip, self.bytes_len);
                        if !bytes.is_empty() {
                            let mut line = format!("[pe_vm] fast_hotspot reject eip=0x{eip:08X}");
                            if eip >= vm.base {
                                line.push_str(&format!(" offset=0x{:X}", eip - vm.base));
                            }
                            line.push_str(" bytes=");
                            for (idx, byte) in bytes.iter().enumerate() {
                                if idx > 0 {
                                    line.push(' ');
                                }
                                line.push_str(&format!("{byte:02X}"));
                            }
                            eprintln!("{line}");
                        }
                    }
                    self.rejected.insert(eip);
                }
            }
        }
        self.prune_if_needed();
    }

    fn try_execute(&mut self, vm: &mut Vm, steps: u64) -> bool {
        if !self.enabled {
            return false;
        }
        self.observe(vm, steps);
        let eip = vm.regs.eip;
        if !self.active.contains_key(&eip) && looks_like_tls_get_cached(vm, eip) {
            if vm.fast_tls_get_cached(eip) {
                self.active
                    .entry(eip)
                    .or_insert(FastPathMatch { kind: FastPathKind::TlsGetCached });
                return true;
            }
        }
        if !self.active.contains_key(&eip) && looks_like_spin_xchg(vm, eip) {
            if vm.fast_spin_xchg(eip) {
                self.active
                    .entry(eip)
                    .or_insert(FastPathMatch { kind: FastPathKind::SpinXchg });
                return true;
            }
        }
        let Some(entry) = self.active.get(&eip).copied() else {
            return false;
        };
        if fast_table_chain_enabled() {
            if let Some(loop_entry) = resolve_table_loop_entry(vm, eip, entry.kind) {
                if vm.fast_table_chain(loop_entry, eip) {
                    return true;
                }
            }
        }
        match entry.kind {
            FastPathKind::TableSetup => vm.fast_table_setup(eip),
            FastPathKind::TableLoop => vm.fast_table_loop(eip),
            FastPathKind::TableStride => vm.fast_table_stride(eip),
            FastPathKind::TableScan => vm.fast_table_scan(eip),
            FastPathKind::TableCopy => vm.fast_table_copy_loop(eip),
            FastPathKind::TableFillFF => vm.fast_table_fill_ff(eip),
            FastPathKind::Putc => vm.fast_putc(),
            FastPathKind::RepeatByte => vm.fast_repeat_byte(),
            FastPathKind::PutcBlock => vm.fast_putc_block(eip),
            FastPathKind::StoreBlock => vm.fast_store_block(eip),
            FastPathKind::MaskShift => vm.fast_mask_shift(eip),
            FastPathKind::StridedStore => vm.fast_strided_store(eip),
            FastPathKind::MaskedAdd => vm.fast_masked_add(eip),
            FastPathKind::ZlibUncompress => vm.fast_zlib_uncompress(eip),
            FastPathKind::Memmove => vm.fast_memmove(eip),
            FastPathKind::MemsetFunc => vm.fast_memset_func(eip),
            FastPathKind::Chkstk => vm.fast_chkstk(eip),
            FastPathKind::AtomicAddRef => vm.fast_atomic_addref(eip),
            FastPathKind::AtomicRelease => vm.fast_atomic_release(eip),
            FastPathKind::PtrChainLoop => vm.fast_ptr_chain_loop(eip),
            FastPathKind::MbStrchr => vm.fast_mb_strchr(eip),
            FastPathKind::MemcpyLoop => vm.fast_memcpy_loop(eip),
            FastPathKind::MemsetLoop => vm.fast_memset_loop(eip),
            FastPathKind::CrlfNormalize => vm.fast_crlf_normalize(eip),
            FastPathKind::StrnlenLoop => vm.fast_strnlen_loop(eip),
            FastPathKind::StrnlenLimit => vm.fast_strnlen_limit(eip),
            FastPathKind::StrlenLoop => vm.fast_strlen_loop(eip),
            FastPathKind::ScanNullLoop => vm.fast_scan_null_loop(eip),
            FastPathKind::WcslenLoop => vm.fast_wcslen_loop(eip),
            FastPathKind::BlockInit40 => vm.fast_block_init_40(eip),
            FastPathKind::ClassifyLoop => vm.fast_classify_loop(eip),
            FastPathKind::IndexFill => vm.fast_index_fill(eip),
            FastPathKind::RangeOr => vm.fast_range_or(eip),
            FastPathKind::RangeFill => vm.fast_range_fill(eip),
            FastPathKind::SehProlog => vm.fast_seh_prolog(eip),
            FastPathKind::SehEpilog => vm.fast_seh_epilog(eip),
            FastPathKind::StrnlenCounted => vm.fast_strnlen_counted(eip),
            FastPathKind::IndexedCopyEcx => vm.fast_indexed_copy_ecx(eip),
            FastPathKind::IndexedCopyEsi => vm.fast_indexed_copy_esi(eip),
            FastPathKind::ByteToWideLoop => vm.fast_byte_to_wide_loop(eip),
            FastPathKind::TlsStorageSet => vm.fast_tls_storage_set(eip),
            FastPathKind::TlsGetCached => vm.fast_tls_get_cached(eip),
            FastPathKind::SpinXchg => vm.fast_spin_xchg(eip),
            FastPathKind::PowDouble => vm.fast_pow_double(eip),
        }
    }

    fn prune_if_needed(&mut self) {
        if self.max_entries == 0 {
            return;
        }
        if self.counts.len() > self.max_entries {
            let cutoff = (self.threshold / 2).max(1);
            self.counts.retain(|_, count| *count >= cutoff);
            if self.counts.len() > self.max_entries {
                self.counts.clear();
            }
        }
        if self.rejected.len() > self.max_entries {
            self.rejected.clear();
        }
    }
}

fn looks_like_tls_get_cached(vm: &Vm, eip: u32) -> bool {
    let Ok(prefix) = vm.read_u32(eip) else {
        return false;
    };
    if prefix != 0x5356_5755 {
        return false;
    }
    let Ok(prolog) = vm.read_u16(eip.wrapping_add(4)) else {
        return false;
    };
    if prolog != 0xEC83 {
        return false;
    }
    let Ok(stack_bytes) = vm.read_u8(eip.wrapping_add(6)) else {
        return false;
    };
    stack_bytes == 0x2C
}

fn looks_like_spin_xchg(vm: &Vm, eip: u32) -> bool {
    let Ok(prefix) = vm.read_u32(eip) else {
        return false;
    };
    // mov eax, [esp+4]
    if prefix != 0x0424_448B {
        return false;
    }
    let Ok(next) = vm.read_u16(eip.wrapping_add(4)) else {
        return false;
    };
    // xor ecx, ecx
    next == 0xC931
}

impl HotTracker {
    fn new() -> Self {
        let enabled = std::env::var("PE_VM_PROFILE_EIP").is_ok();
        if !enabled {
            return Self {
                enabled: false,
                sample_every: 0,
                report_every: 0,
                top_n: 0,
                next_sample: 0,
                next_report: 0,
                total_samples: 0,
                counts: HashMap::new(),
                match_patterns: false,
                dump_bytes: false,
                bytes_len: 0,
            };
        }
        let sample_every = parse_env_u64("PE_VM_PROFILE_EIP_EVERY").unwrap_or(10_000);
        let report_every = parse_env_u64("PE_VM_PROFILE_EIP_REPORT").unwrap_or(5_000_000);
        let top_n = parse_env_usize("PE_VM_PROFILE_EIP_TOP").unwrap_or(10);
        let match_patterns = env_flag_default("PE_VM_PROFILE_EIP_MATCH", true);
        let dump_bytes = std::env::var("PE_VM_PROFILE_EIP_BYTES").is_ok();
        let bytes_len = parse_env_usize("PE_VM_PROFILE_EIP_BYTES_LEN")
            .unwrap_or(32)
            .min(256);
        Self {
            enabled: true,
            sample_every: sample_every.max(1),
            report_every,
            top_n: top_n.max(1),
            next_sample: 0,
            next_report: report_every,
            total_samples: 0,
            counts: HashMap::new(),
            match_patterns,
            dump_bytes,
            bytes_len,
        }
    }

    fn sample(&mut self, vm: &Vm, steps: u64) {
        if !self.enabled || self.sample_every == 0 {
            return;
        }
        if steps < self.next_sample {
            return;
        }
        self.next_sample = steps.wrapping_add(self.sample_every);
        let count = self.counts.entry(vm.regs.eip).or_insert(0);
        *count = count.saturating_add(1);
        self.total_samples = self.total_samples.saturating_add(1);
    }

    fn report_if_due(&mut self, vm: &Vm, steps: u64) {
        if !self.enabled || self.report_every == 0 {
            return;
        }
        if steps < self.next_report {
            return;
        }
        self.next_report = steps.wrapping_add(self.report_every);
        self.report(vm, "interval");
    }

    fn report(&mut self, vm: &Vm, reason: &str) {
        if !self.enabled || self.counts.is_empty() || self.total_samples == 0 {
            return;
        }
        let mut entries: Vec<(u32, u64)> = self
            .counts
            .iter()
            .map(|(eip, count)| (*eip, *count))
            .collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        eprintln!(
            "[pe_vm] hotpath {reason} samples={} unique={}",
            self.total_samples,
            entries.len()
        );
        for (idx, (eip, count)) in entries.iter().take(self.top_n).enumerate() {
            let percent = (*count as f64) * 100.0 / (self.total_samples as f64);
            let mut line = format!(
                "[pe_vm] hotpath #{:02} {} count={} {:.2}%",
                idx + 1,
                format_eip(vm, *eip),
                count,
                percent
            );
            if self.match_patterns {
                if let Some(hit) = match_fast_pattern(vm, *eip) {
                    line.push_str(&format!(" fast={}", hit.name));
                }
            }
            if self.dump_bytes {
                let bytes = read_hotspot_bytes(vm, *eip, self.bytes_len);
                if !bytes.is_empty() {
                    line.push_str(" bytes=");
                    for (byte_idx, byte) in bytes.iter().enumerate() {
                        if byte_idx > 0 {
                            line.push(' ');
                        }
                        line.push_str(&format!("{byte:02X}"));
                    }
                }
            }
            eprintln!("{line}");
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum BlockBackend {
    Decoded,
    Step,
}

#[derive(Clone, Copy)]
struct BlockOp {
    eip: u32,
    cursor: u32,
    opcode: u8,
    len: u8,
    prefixes: DecodedPrefixes,
}

struct Block {
    entry: u32,
    end: u32,
    ops: Vec<BlockOp>,
    direct_target: Option<u32>,
    fallthrough: u32,
    conditional: bool,
    is_call: bool,
}

struct BlockCache {
    enabled: bool,
    backend: BlockBackend,
    max_blocks: usize,
    max_insns: usize,
    max_bytes: usize,
    chain_limit: usize,
    trace: bool,
    prefetch: bool,
    prefetch_data: bool,
    prescan: bool,
    prescan_max_bytes: usize,
    blocks: HashMap<u32, Arc<Block>>,
    order: VecDeque<u32>,
    exec_ranges: Vec<(u32, u32)>,
    module_count: usize,
    memory_len: usize,
    prescan_done: bool,
}

fn block_cache_registry() -> &'static Mutex<HashMap<usize, BlockCache>> {
    static BLOCK_CACHE: OnceLock<Mutex<HashMap<usize, BlockCache>>> = OnceLock::new();
    BLOCK_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn block_cache_key(vm: &Vm) -> usize {
    vm as *const Vm as usize
}

impl BlockCache {
    fn new(vm: &Vm) -> Self {
        let enabled = env_flag_default("PE_VM_BLOCK_CACHE", true);
        let backend = match std::env::var("PE_VM_BLOCK_BACKEND")
            .ok()
            .unwrap_or_else(|| "decoded".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "step" | "legacy" => BlockBackend::Step,
            _ => BlockBackend::Decoded,
        };
        let max_blocks = parse_env_usize("PE_VM_BLOCK_CACHE_MAX")
            .unwrap_or(16_384)
            .max(128);
        let max_insns = parse_env_usize("PE_VM_BLOCK_MAX_INSNS")
            .unwrap_or(512)
            .max(4);
        let max_bytes = parse_env_usize("PE_VM_BLOCK_MAX_BYTES")
            .unwrap_or(2048)
            .max(16);
        let chain_limit = parse_env_usize("PE_VM_BLOCK_CHAIN_LIMIT")
            .unwrap_or(200_000)
            .max(1);
        let trace = std::env::var("PE_VM_TRACE_BLOCK").is_ok();
        let prefetch = env_flag_default("PE_VM_BLOCK_PREFETCH", true);
        let prefetch_data = std::env::var("PE_VM_BLOCK_PREFETCH_DATA").is_ok();
        let prescan = env_flag_default("PE_VM_BLOCK_PRESCAN", true);
        let prescan_max_bytes =
            parse_env_usize("PE_VM_BLOCK_PRESCAN_MAX_BYTES").unwrap_or(64 * 1024 * 1024);
        let mut cache = Self {
            enabled,
            backend,
            max_blocks,
            max_insns,
            max_bytes,
            chain_limit,
            trace,
            prefetch,
            prefetch_data,
            prescan,
            prescan_max_bytes,
            blocks: HashMap::new(),
            order: VecDeque::new(),
            exec_ranges: Vec::new(),
            module_count: 0,
            memory_len: 0,
            prescan_done: false,
        };
        cache.refresh_exec_ranges(vm);
        cache
    }

    fn refresh_exec_ranges(&mut self, vm: &Vm) {
        const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;
        if self.module_count == vm.modules.len() && self.memory_len == vm.memory.len() {
            return;
        }
        self.module_count = vm.modules.len();
        self.memory_len = vm.memory.len();
        self.exec_ranges.clear();
        for module in &vm.modules {
            let module_base = module.base;
            let module_size = if module.size == 0 {
                vm.memory.len().saturating_sub((module_base - vm.base) as usize) as u32
            } else {
                module.size
            };
            let module_end = module_base.wrapping_add(module_size);
            for section in &module.pe.sections {
                if (section.characteristics & IMAGE_SCN_MEM_EXECUTE) == 0 {
                    continue;
                }
                let start = module_base.wrapping_add(section.virtual_address);
                let size = section.virtual_size.max(section.raw_size);
                let end = start.wrapping_add(size);
                if start < module_end && start < end {
                    self.exec_ranges.push((start, end.min(module_end)));
                }
            }
        }
        self.prescan_done = false;
    }

    fn is_exec_range(&mut self, vm: &Vm, addr: u32, len: usize) -> bool {
        if !self.enabled || len == 0 {
            return false;
        }
        self.refresh_exec_ranges(vm);
        let end = addr.wrapping_add(len as u32);
        self.exec_ranges.iter().any(|(start, stop)| {
            let range_end = *stop;
            addr < range_end && end > *start
        })
    }

    fn invalidate_range(&mut self, addr: u32, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        let end = addr.wrapping_add(len as u32);
        let mut removed = 0usize;
        let mut keys = Vec::new();
        for (entry, block) in &self.blocks {
            if block.entry < end && block.end > addr {
                keys.push(*entry);
            }
        }
        for entry in keys {
            if self.blocks.remove(&entry).is_some() {
                removed += 1;
            }
        }
        if removed > 0 {
            self.order.retain(|entry| self.blocks.contains_key(entry));
        }
        removed
    }

    fn get_block(&mut self, vm: &Vm, entry: u32) -> Option<Arc<Block>> {
        if let Some(block) = self.blocks.get(&entry) {
            return Some(block.clone());
        }
        if !self.is_exec_range(vm, entry, 1) {
            return None;
        }
        let block = build_block(vm, entry, self.max_insns, self.max_bytes)?;
        let arc = Arc::new(block);
        self.insert_block(arc.clone());
        if self.prefetch {
            self.prefetch_targets(vm, &arc);
        }
        Some(arc)
    }

    fn insert_block(&mut self, block: Arc<Block>) {
        let entry = block.entry;
        if self.blocks.contains_key(&entry) {
            return;
        }
        self.blocks.insert(entry, block);
        self.order.push_back(entry);
        if self.blocks.len() > self.max_blocks {
            if let Some(evict) = self.order.pop_front() {
                self.blocks.remove(&evict);
            }
        }
    }

    fn prefetch_targets(&mut self, vm: &Vm, block: &Block) {
        let mut targets = Vec::new();
        if let Some(target) = block.direct_target {
            targets.push(target);
        }
        if block.conditional || block.is_call {
            targets.push(block.fallthrough);
        }
        for target in targets {
            if target == block.entry {
                continue;
            }
            if self.blocks.contains_key(&target) {
                continue;
            }
            if let Some(prefetch) = build_block(vm, target, self.max_insns, self.max_bytes) {
                self.insert_block(Arc::new(prefetch));
            }
            if self.prefetch_data {
                prefetch_bytes(vm, target, 64);
            }
        }
    }

    fn prescan(&mut self, vm: &Vm) {
        if !self.enabled || !self.prescan || self.prescan_done {
            return;
        }
        self.refresh_exec_ranges(vm);
        let total_exec: usize = self
            .exec_ranges
            .iter()
            .map(|(start, end)| end.wrapping_sub(*start) as usize)
            .sum();
        if total_exec > self.prescan_max_bytes {
            if self.trace {
                eprintln!(
                    "[pe_vm] block prescan skipped total_exec={} max_bytes={}",
                    total_exec, self.prescan_max_bytes
                );
            }
            self.prescan_done = true;
            return;
        }
        let mut targets = HashSet::new();
        for (start, end) in &self.exec_ranges {
            if *end <= *start {
                continue;
            }
            if *start < vm.base {
                continue;
            }
            let offset = (*start - vm.base) as usize;
            let end_offset = (*end - vm.base) as usize;
            if offset >= vm.memory.len() {
                continue;
            }
            let slice_end = end_offset.min(vm.memory.len());
            if slice_end <= offset {
                continue;
            }
            let bytes = &vm.memory[offset..slice_end];
            let mut decoder = Decoder::with_ip(32, bytes, *start as u64, DecoderOptions::NONE);
            while decoder.can_decode() {
                let inst = decoder.decode();
                if inst.len() == 0 {
                    break;
                }
                if let Some(target) = direct_branch_target(&inst) {
                    targets.insert(target);
                }
            }
        }
        let target_count = targets.len();
        let mut added = 0usize;
        for target in targets {
            if self.blocks.contains_key(&target) {
                continue;
            }
            if let Some(block) = build_block(vm, target, self.max_insns, self.max_bytes) {
                self.insert_block(Arc::new(block));
                added += 1;
            }
        }
        if self.trace {
            eprintln!(
                "[pe_vm] block prescan targets={} cached={} ranges={}",
                target_count,
                added,
                self.exec_ranges.len()
            );
        }
        self.prescan_done = true;
    }
}

fn build_block(vm: &Vm, entry: u32, max_insns: usize, max_bytes: usize) -> Option<Block> {
    if !vm.contains_addr(entry) {
        return None;
    }
    let offset = (entry - vm.base) as usize;
    if offset >= vm.memory.len() {
        return None;
    }
    let max_bytes = max_bytes.min(vm.memory.len().saturating_sub(offset));
    if max_bytes == 0 {
        return None;
    }
    let bytes = &vm.memory[offset..offset + max_bytes];
    let mut decoder = Decoder::with_ip(32, bytes, entry as u64, DecoderOptions::NONE);
    let mut ops = Vec::new();
    let mut total_len = 0usize;
    let mut direct_target = None;
    let mut conditional = false;
    let mut is_call = false;
    while decoder.can_decode() {
        if ops.len() >= max_insns || total_len >= max_bytes {
            break;
        }
        let inst = decoder.decode();
        let len = inst.len();
        if len == 0 {
            break;
        }
        let eip = inst.ip() as u32;
        let (cursor, prefixes) = decode_prefix_bits(vm, eip).ok()?;
        let opcode = vm.read_u8(cursor).ok()?;
        ops.push(BlockOp {
            eip,
            cursor,
            opcode,
            len: len as u8,
            prefixes,
        });
        total_len = total_len.saturating_add(len);
        match inst.flow_control() {
            FlowControl::Next => {}
            FlowControl::Call => {
                direct_target = direct_branch_target(&inst);
                is_call = true;
                break;
            }
            FlowControl::UnconditionalBranch => {
                direct_target = direct_branch_target(&inst);
                break;
            }
            FlowControl::ConditionalBranch => {
                direct_target = direct_branch_target(&inst);
                conditional = true;
                break;
            }
            FlowControl::IndirectBranch | FlowControl::IndirectCall => {
                break;
            }
            FlowControl::Return => {
                break;
            }
            FlowControl::Interrupt => {
                break;
            }
            FlowControl::XbeginXabortXend => {
                break;
            }
            FlowControl::Exception => {
                break;
            }
        }
    }
    if ops.is_empty() {
        return None;
    }
    let end = entry.wrapping_add(total_len as u32);
    let fallthrough = end;
    Some(Block {
        entry,
        end,
        ops,
        direct_target,
        fallthrough,
        conditional,
        is_call,
    })
}

fn decode_prefix_bits(vm: &Vm, addr: u32) -> Result<(u32, DecodedPrefixes), VmError> {
    let mut cursor = addr;
    let mut prefixes = DecodedPrefixes {
        segment: SegmentOverride::None,
        operand_size_16: false,
        rep: false,
        repne: false,
    };
    loop {
        let byte = vm.read_u8(cursor)?;
        match byte {
            0xF0 | 0xF2 | 0xF3 => {
                if byte == 0xF2 {
                    prefixes.repne = true;
                    prefixes.rep = false;
                } else if byte == 0xF3 {
                    prefixes.rep = true;
                    prefixes.repne = false;
                }
                cursor = cursor.wrapping_add(1);
            }
            0x64 => {
                prefixes.segment = SegmentOverride::Fs;
                cursor = cursor.wrapping_add(1);
            }
            0x65 => {
                prefixes.segment = SegmentOverride::Gs;
                cursor = cursor.wrapping_add(1);
            }
            0x66 => {
                prefixes.operand_size_16 = true;
                cursor = cursor.wrapping_add(1);
            }
            _ => break,
        }
    }
    Ok((cursor, prefixes))
}

fn direct_branch_target(inst: &Instruction) -> Option<u32> {
    if inst.is_jmp_short_or_near() || inst.is_call_near() || inst.is_jcc_short_or_near() {
        Some(inst.near_branch_target() as u32)
    } else {
        None
    }
}

fn has_scheduled_threads(vm: &Vm) -> bool {
    !vm.pending_threads.is_empty() || !vm.runnable_threads.is_empty()
}

fn thread_slice_steps() -> u64 {
    parse_env_u64("PE_VM_THREAD_SLICE_STEPS").unwrap_or(DEFAULT_THREAD_SLICE_STEPS)
}

fn alloc_thread_teb(vm: &mut Vm, stack_top: u32, stack_bottom: u32, thread_id: u32) -> u32 {
    if vm.fs_base == 0 {
        return 0;
    }
    let teb = vm.heap_alloc(THREAD_TEB_SIZE);
    if teb == 0 {
        return 0;
    }
    let mut offset = 0usize;
    while offset < THREAD_TEB_SIZE {
        let src = vm.fs_base.wrapping_add(offset as u32);
        let dst = teb.wrapping_add(offset as u32);
        if let Ok(value) = vm.read_u8(src) {
            let _ = vm.write_u8(dst, value);
        }
        offset = offset.saturating_add(1);
    }
    let _ = vm.write_u32(teb.wrapping_add(0x04), stack_top);
    let _ = vm.write_u32(teb.wrapping_add(0x08), stack_bottom);
    let _ = vm.write_u32(teb.wrapping_add(0x18), teb);
    let _ = vm.write_u32(teb.wrapping_add(0x20), vm.process_id());
    let _ = vm.write_u32(teb.wrapping_add(0x24), thread_id);
    // Clear TLS array pointer so new thread doesn't share the parent's TLS slots.
    let _ = vm.write_u32(teb.wrapping_add(0x2C), 0);
    teb
}

fn prefetch_bytes(vm: &Vm, addr: u32, len: usize) {
    if len == 0 || !vm.contains_addr(addr) {
        return;
    }
    let offset = (addr - vm.base) as usize;
    if offset >= vm.memory.len() {
        return;
    }
    let end = offset.saturating_add(len).min(vm.memory.len());
    #[cfg(not(target_arch = "x86_64"))]
    let _ = end;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use core::arch::x86_64::{_mm_prefetch, _MM_HINT_T0};
        let mut pos = offset;
        while pos < end {
            let ptr = vm.memory.as_ptr().wrapping_add(pos) as *const i8;
            _mm_prefetch(ptr, _MM_HINT_T0);
            pos = pos.saturating_add(64);
        }
    }
}

fn block_cache_try_execute(
    vm: &mut Vm,
    steps: &mut u64,
    thread_tick: &mut u64,
    hot: &mut HotTracker,
    fast_hotspot: &mut FastHotspot,
    limit: u64,
) -> Result<bool, VmError> {
    let entry = vm.regs.eip;
    let key = block_cache_key(vm);
    let mut cache_guard = block_cache_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let cache = cache_guard.entry(key).or_insert_with(|| BlockCache::new(vm));
    if !cache.enabled {
        return Ok(false);
    }
    cache.prescan(vm);
    let backend = cache.backend;
    let chain_limit = cache.chain_limit;
    let block = cache.get_block(vm, entry);
    drop(cache_guard);
    let Some(block) = block else {
        return Ok(false);
    };
    let mut executed_any = false;
    let mut chain_steps = 0usize;
    let mut next_eip = entry;
    let mut skip_first_sample = true;
    loop {
        let block = if next_eip == block.entry && skip_first_sample {
            Some(block.clone())
        } else {
            let mut guard = block_cache_registry()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cache = match guard.get_mut(&key) {
                Some(cache) => cache,
                None => return Ok(executed_any),
            };
            let fetched = cache.get_block(vm, next_eip);
            drop(guard);
            fetched
        };
        let Some(block) = block else {
            break;
        };
        let executed = execute_block(
            vm,
            &block,
            steps,
            thread_tick,
            hot,
            fast_hotspot,
            limit,
            skip_first_sample,
            backend,
        )?;
        if executed == 0 {
            let mut guard = block_cache_registry()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(cache) = guard.get_mut(&key) {
                cache.blocks.remove(&block.entry);
            }
            break;
        }
        executed_any = true;
        chain_steps = chain_steps.saturating_add(executed);
        if chain_steps >= chain_limit {
            break;
        }
        if vm.regs.eip == 0 {
            break;
        }
        next_eip = vm.regs.eip;
        skip_first_sample = false;
    }
    Ok(executed_any)
}

fn execute_block(
    vm: &mut Vm,
    block: &Block,
    steps: &mut u64,
    thread_tick: &mut u64,
    hot: &mut HotTracker,
    fast_hotspot: &mut FastHotspot,
    limit: u64,
    skip_first_sample: bool,
    backend: BlockBackend,
) -> Result<usize, VmError> {
    let mut executed = 0usize;
    for (idx, op) in block.ops.iter().enumerate() {
        if vm.regs.eip != op.eip {
            break;
        }
        if !(skip_first_sample && idx == 0) {
            hot.sample(vm, *steps);
            hot.report_if_due(vm, *steps);
            fast_hotspot.observe(vm, *steps);
        }
        trace_eip_if_needed(vm);
        check_execution_limit(vm, *steps, limit, hot)?;
        let executor = vm.executor;
        let result = match backend {
            BlockBackend::Step => executor.step(vm),
            BlockBackend::Decoded => executor.execute_decoded(vm, op.cursor, op.opcode, op.prefixes),
        };
        if let Err(err) = result {
            return Err(handle_step_error(vm, err, hot));
        }
        *steps = steps.wrapping_add(1);
        executed += 1;
        if has_scheduled_threads(vm) && !vm.scheduler_active {
            *thread_tick = thread_tick.wrapping_add(1);
            if *thread_tick >= 10_000 {
                *thread_tick = 0;
                let _ = vm.run_pending_threads();
            }
        }
        if idx + 1 < block.ops.len() {
            let expected = op.eip.wrapping_add(op.len as u32);
            if vm.regs.eip != expected {
                break;
            }
        }
    }
    Ok(executed)
}

pub(crate) fn block_cache_invalidate_range(vm: &Vm, addr: u32, len: usize) {
    let key = block_cache_key(vm);
    let mut guard = block_cache_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(cache) = guard.get_mut(&key) else {
        return;
    };
    if !cache.is_exec_range(vm, addr, len) {
        return;
    }
    let removed = cache.invalidate_range(addr, len);
    if removed > 0 && cache.trace {
        eprintln!(
            "[pe_vm] block invalidate addr=0x{addr:08X} len={len} removed={removed}"
        );
    }
}

pub(crate) fn block_cache_on_module_load(vm: &Vm) {
    let key = block_cache_key(vm);
    let mut guard = block_cache_registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(cache) = guard.get_mut(&key) {
        cache.refresh_exec_ranges(vm);
    }
}

fn trace_eip_if_needed(vm: &Vm) {
    let Some(trace_eips) = trace_eip_targets() else {
        return;
    };
    if !trace_eips.contains(&vm.regs.eip) {
        return;
    }
    let already_hit = TRACE_EIP_ONCE_HIT.swap(true, Ordering::SeqCst);
    if !trace_eip_once_enabled() || !already_hit {
        eprintln!(
            "[pe_vm] trace_eip hit eip=0x{:08X} tid=0x{:08X} eax=0x{:08X} ecx=0x{:08X} edx=0x{:08X} ebx=0x{:08X} esp=0x{:08X} ebp=0x{:08X} esi=0x{:08X} edi=0x{:08X} cf={} pf={} zf={} sf={} of={} df={}",
            vm.regs.eip,
            vm.thread_id(),
            vm.regs.eax,
            vm.regs.ecx,
            vm.regs.edx,
            vm.regs.ebx,
            vm.regs.esp,
            vm.regs.ebp,
            vm.regs.esi,
            vm.regs.edi,
            vm.flags.cf,
            vm.flags.pf,
            vm.flags.zf,
            vm.flags.sf,
            vm.flags.of,
            vm.flags.df
        );
        if std::env::var("PE_VM_TRACE_EIP_STACK").is_ok() {
            let mut ebp_line = format!("[pe_vm] trace_eip ebp@0x{:08X}", vm.regs.ebp);
            for idx in 0..8 {
                let addr = vm.regs.ebp.wrapping_add((idx * 4) as u32);
                let value = vm.read_u32(addr).unwrap_or(0);
                ebp_line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
            }
            eprintln!("{ebp_line}");
            let mut esp_line = format!("[pe_vm] trace_eip esp@0x{:08X}", vm.regs.esp);
            for idx in 0..8 {
                let addr = vm.regs.esp.wrapping_add((idx * 4) as u32);
                let value = vm.read_u32(addr).unwrap_or(0);
                esp_line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
            }
            eprintln!("{esp_line}");
        }
        if std::env::var("PE_VM_TRACE_EIP_ZSTREAM").is_ok() {
            let stream_ptr = vm.read_u32(vm.regs.esp.wrapping_add(4)).unwrap_or(0);
            if stream_ptr != 0 {
                let mut line = format!("[pe_vm] trace_eip z_stream@0x{stream_ptr:08X}");
                for idx in 0..14 {
                    let addr = stream_ptr.wrapping_add((idx * 4) as u32);
                    let value = vm.read_u32(addr).unwrap_or(0);
                    line.push_str(&format!(" +0x{:02X}=0x{value:08X}", idx * 4));
                }
                eprintln!("{line}");
            }
        }
        if std::env::var("PE_VM_TRACE_EIP_BYTES").is_ok() {
            let len = parse_env_usize("PE_VM_TRACE_EIP_BYTES_LEN")
                .unwrap_or(16)
                .min(256);
            let mut line = String::from("[pe_vm] trace_eip inst=");
            for idx in 0..len {
                if idx > 0 {
                    line.push(' ');
                }
                let addr = vm.regs.eip.wrapping_add(idx as u32);
                let byte = if addr >= vm.base {
                    let offset = (addr - vm.base) as usize;
                    vm.memory.get(offset).copied().unwrap_or(0)
                } else {
                    0
                };
                line.push_str(&format!("{byte:02X}"));
            }
            eprintln!("{line}");
        }
    }
}

fn trace_stack_overflow(vm: &Vm, last_eip: u32) {
    if std::env::var("PE_VM_TRACE_STACK_OVERFLOW").is_err() {
        return;
    }
    let trace_all = std::env::var("PE_VM_TRACE_STACK_OVERFLOW_ALL").is_ok();
    if !trace_all && STACK_OVERFLOW_LOGGED.load(Ordering::SeqCst) {
        return;
    }
    let Some(frame) = vm.call_stack.last() else {
        return;
    };
    let limit = frame.esp_before.wrapping_sub(4);
    let esp = vm.regs.esp;
    if esp <= limit {
        return;
    }
    if !trace_all && STACK_OVERFLOW_LOGGED.swap(true, Ordering::SeqCst) {
        return;
    }
    let stack0 = vm.read_u32(esp).unwrap_or(0);
    let stack4 = vm.read_u32(esp.wrapping_add(4)).unwrap_or(0);
    let stack8 = vm.read_u32(esp.wrapping_add(8)).unwrap_or(0);
    let stackc = vm.read_u32(esp.wrapping_add(12)).unwrap_or(0);
    eprintln!(
        "[pe_vm] stack_overflow esp=0x{esp:08X} limit=0x{limit:08X} last_eip=0x{last_eip:08X} eip=0x{:08X} call_site=0x{:08X} target=0x{:08X} ret=0x{:08X} [esp]=0x{stack0:08X} [esp+4]=0x{stack4:08X} [esp+8]=0x{stack8:08X} [esp+0xC]=0x{stackc:08X}",
        vm.regs.eip,
        frame.call_site,
        frame.target,
        frame.return_eip
    );
}

fn check_execution_limit(
    vm: &Vm,
    steps: u64,
    limit: u64,
    hot: &mut HotTracker,
) -> Result<(), VmError> {
    if limit != 0 && steps > limit {
        if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_LIMIT").is_ok() {
            let eip = vm.regs.eip;
            let start = eip.wrapping_sub(8);
            let mut bytes = [0u8; 40];
            for (idx, slot) in bytes.iter_mut().enumerate() {
                *slot = vm.read_u8(start.wrapping_add(idx as u32)).unwrap_or(0);
            }
            let hex = bytes
                .iter()
                .map(|value| format!("{value:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            eprintln!(
                "[pe_vm] execution limit at eip=0x{eip:08X} eax=0x{:08X} ecx=0x{:08X} edx=0x{:08X} edi=0x{:08X} bytes@0x{start:08X}={hex}",
                vm.regs.eax,
                vm.regs.ecx,
                vm.regs.edx,
                vm.regs.edi
            );
        }
        hot.report(vm, "limit");
        return Err(VmError::ExecutionLimit);
    }
    Ok(())
}

fn handle_step_error(vm: &Vm, err: VmError, hot: &mut HotTracker) -> VmError {
    if std::env::var("PE_VM_TRACE_UNSUPPORTED").is_ok() {
        let eip = vm.regs.eip;
        let start = eip.wrapping_sub(8);
        let mut bytes = [0u8; 32];
        for (idx, slot) in bytes.iter_mut().enumerate() {
            *slot = vm.read_u8(start.wrapping_add(idx as u32)).unwrap_or(0);
        }
        let hex = bytes
            .iter()
            .map(|value| format!("{value:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        eprintln!(
            "[pe_vm] step error at eip=0x{eip:08X} err={err:?} bytes@0x{start:08X}={hex}"
        );
        if matches!(err, VmError::MemoryOutOfRange) {
            eprintln!(
                "[pe_vm] step regs eax=0x{:08X} ecx=0x{:08X} edx=0x{:08X} ebx=0x{:08X} esp=0x{:08X} ebp=0x{:08X} esi=0x{:08X} edi=0x{:08X}",
                vm.regs.eax,
                vm.regs.ecx,
                vm.regs.edx,
                vm.regs.ebx,
                vm.regs.esp,
                vm.regs.ebp,
                vm.regs.esi,
                vm.regs.edi
            );
        }
    }
    hot.report(vm, "error");
    err
}

fn env_flag_default(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(value) => {
            let value = value.trim().to_ascii_lowercase();
            if value.is_empty() {
                default
            } else {
                !(value == "0" || value == "false" || value == "off")
            }
        }
        Err(_) => default,
    }
}

fn fast_table_chain_enabled() -> bool {
    env_flag_default("PE_VM_FAST_TABLE_CHAIN", true)
}

fn fast_hotspot_prescan_enabled() -> bool {
    env_flag_default("PE_VM_FAST_HOTSPOT_PRESCAN", true)
}

fn fast_hotspot_prescan_max_bytes() -> usize {
    parse_env_usize("PE_VM_FAST_HOTSPOT_PRESCAN_MAX_BYTES").unwrap_or(8 * 1024 * 1024)
}

fn matches_pattern_at(vm: &Vm, eip: u32, bytes: &[u8], mask: &[u8]) -> bool {
    if eip < vm.base {
        return false;
    }
    let offset = (eip - vm.base) as usize;
    if offset.saturating_add(bytes.len()) > vm.memory.len() || bytes.len() != mask.len() {
        return false;
    }
    for (idx, &byte) in bytes.iter().enumerate() {
        let mask_byte = mask[idx];
        let data = vm.memory[offset + idx];
        if mask_byte != 0 && (data & mask_byte) != (byte & mask_byte) {
            return false;
        }
    }
    true
}

fn jnz_back_to_entry(vm: &Vm, eip: u32, len: usize) -> bool {
    if eip < vm.base || len < 2 {
        return false;
    }
    let offset = (eip - vm.base) as usize;
    if offset.saturating_add(len) > vm.memory.len() {
        return false;
    }
    let rel = vm.memory[offset + len - 1] as i8 as i32;
    if rel >= 0 {
        return false;
    }
    let next = eip.wrapping_add(len as u32) as i64;
    let back = next + rel as i64;
    back as u32 == eip
}

fn jmp_back_to_entry(vm: &Vm, eip: u32, len: usize) -> bool {
    if eip < vm.base || len < 2 {
        return false;
    }
    let offset = (eip - vm.base) as usize;
    if offset.saturating_add(len) > vm.memory.len() {
        return false;
    }
    if vm.memory[offset + len - 2] != 0xEB {
        return false;
    }
    let rel = vm.memory[offset + len - 1] as i8 as i32;
    if rel >= 0 {
        return false;
    }
    let next = eip.wrapping_add(len as u32) as i64;
    let back = next + rel as i64;
    back as u32 == eip
}

fn jcc_back_to_entry(vm: &Vm, eip: u32, len: usize, opcode: u8) -> bool {
    if eip < vm.base || len < 2 {
        return false;
    }
    let offset = (eip - vm.base) as usize;
    if offset.saturating_add(len) > vm.memory.len() {
        return false;
    }
    if vm.memory[offset + len - 2] != opcode {
        return false;
    }
    let rel = vm.memory[offset + len - 1] as i8 as i32;
    if rel >= 0 {
        return false;
    }
    let next = eip.wrapping_add(len as u32) as i64;
    let back = next + rel as i64;
    back as u32 == eip
}

fn resolve_table_loop_entry(vm: &Vm, eip: u32, kind: FastPathKind) -> Option<u32> {
    match kind {
        FastPathKind::TableLoop => Some(eip),
        FastPathKind::TableStride => Some(eip.wrapping_add(0x3F)),
        FastPathKind::MaskShift => Some(eip.wrapping_add(0x23)),
        FastPathKind::MaskedAdd => Some(eip.wrapping_add(0x0F)),
        FastPathKind::TableSetup => {
            if matches_pattern_at(vm, eip, &FAST_TABLE_SETUP_A18_BYTES, &FAST_TABLE_SETUP_A18_MASK)
            {
                Some(eip.wrapping_add(0x9E))
            } else if matches_pattern_at(
                vm,
                eip,
                &FAST_TABLE_SETUP_A20_BYTES,
                &FAST_TABLE_SETUP_A20_MASK,
            ) {
                Some(eip.wrapping_add(0x96))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn match_fast_pattern(vm: &Vm, eip: u32) -> Option<FastPatternHit> {
    if eip < vm.base {
        return None;
    }
    let patterns = fast_patterns();
    let offset = (eip - vm.base) as usize;
    let max_len = patterns
        .iter()
        .map(|pattern| pattern.bytes.len())
        .max()
        .unwrap_or(0);
    let max_back = FAST_PATTERN_SCAN_BACK
        .max(max_len.saturating_sub(1))
        .min(offset);
    for pattern in patterns {
        let len = pattern.bytes.len();
        for back in 0..=max_back {
            let start = offset - back;
            let end = start.saturating_add(len);
            if end > vm.memory.len() {
                continue;
            }
            let data = &vm.memory[start..end];
            if pattern.matches(data) {
                return Some(FastPatternHit {
                    entry: vm.base.wrapping_add(start as u32),
                    kind: pattern.kind,
                    name: pattern.name.clone(),
                });
            }
        }
    }
    None
}

fn match_zlib_frame(vm: &Vm, eip: u32) -> ZlibMatch {
    if !vm.contains_addr(eip) {
        return ZlibMatch::Miss;
    }
    let allow_deflate = env_flag_default("PE_VM_FAST_ZLIB_ALLOW_DEFLATE", false);
    let (_, ret_addr, _dest, dest_len_ptr, _src, src_len) =
        match vm.find_zlib_frame(vm.regs.ebp, allow_deflate) {
            Some(frame) => frame,
            None => return ZlibMatch::Miss,
        };
    if !vm.contains_addr(ret_addr) {
        return ZlibMatch::Miss;
    }
    let dest_len = match vm.read_u32(dest_len_ptr) {
        Ok(value) => value as usize,
        Err(_) => return ZlibMatch::Skip,
    };
    if dest_len == 0 || src_len == 0 {
        return ZlibMatch::Skip;
    }
    if dest_len > fast_zlib_max_output(vm) {
        return ZlibMatch::Skip;
    }
    ZlibMatch::Hit(FastPatternHit {
        entry: eip,
        kind: FastPathKind::ZlibUncompress,
        name: "zlib_frame".to_string(),
    })
}

fn fast_zlib_max_output(vm: &Vm) -> usize {
    let default = vm.memory.len().min(64 * 1024 * 1024);
    parse_env_usize("PE_VM_FAST_ZLIB_MAX_OUTPUT").unwrap_or(default)
}

fn read_hotspot_bytes(vm: &Vm, eip: u32, len: usize) -> Vec<u8> {
    if eip < vm.base {
        return Vec::new();
    }
    let offset = (eip - vm.base) as usize;
    let end = offset.saturating_add(len);
    if end > vm.memory.len() {
        return Vec::new();
    }
    vm.memory[offset..end].to_vec()
}

fn format_eip(vm: &Vm, eip: u32) -> String {
    for module in &vm.modules {
        let base = module.base;
        let size = module.size;
        if eip >= base && (size == 0 || eip < base.wrapping_add(size)) {
            let rva = eip.wrapping_sub(base);
            if module.name.is_empty() {
                return format!("0x{eip:08X} +0x{rva:08X}");
            }
            return format!("0x{eip:08X} {}+0x{rva:08X}", module.name);
        }
    }
    format!("0x{eip:08X}")
}

fn parse_env_u64(name: &str) -> Option<u64> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
}

fn parse_env_usize(name: &str) -> Option<usize> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<usize>().ok())
}

fn trace_eip_targets() -> Option<Vec<u32>> {
    static TRACE_EIP: OnceLock<Option<Vec<u32>>> = OnceLock::new();
    TRACE_EIP
        .get_or_init(|| {
            let raw = std::env::var("PE_VM_TRACE_EIP").ok()?;
            let mut list = Vec::new();
            for token in raw.split(|ch: char| ch == ',' || ch.is_whitespace()) {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }
                if let Some(value) = parse_trace_eip(token) {
                    list.push(value);
                }
            }
            if list.is_empty() {
                None
            } else {
                Some(list)
            }
        })
        .clone()
}

fn trace_eip_once_enabled() -> bool {
    static TRACE_EIP_ONCE: OnceLock<bool> = OnceLock::new();
    *TRACE_EIP_ONCE.get_or_init(|| std::env::var("PE_VM_TRACE_EIP_ONCE").is_ok())
}

fn parse_trace_eip(value: &str) -> Option<u32> {
    let trimmed = value.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u32::from_str_radix(hex, 16).ok();
    }
    if let Ok(parsed) = trimmed.parse::<u32>() {
        return Some(parsed);
    }
    u32::from_str_radix(trimmed, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::{
        DataDirectory, DosHeader, FileHeader, OptionalHeader32, PeDirectories, PeFile,
        SectionHeader,
    };
    use crate::vm::state::LoadedModule;
    use crate::vm::{Architecture, CallFrame, Vm, VmConfig};
    use std::sync::Arc;

    const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;

    fn dummy_pe(base: u32, size: u32) -> PeFile {
        let dos_header = DosHeader {
            e_magic: 0,
            e_cblp: 0,
            e_cp: 0,
            e_crlc: 0,
            e_cparhdr: 0,
            e_minalloc: 0,
            e_maxalloc: 0,
            e_ss: 0,
            e_sp: 0,
            e_csum: 0,
            e_ip: 0,
            e_cs: 0,
            e_lfarlc: 0,
            e_ovno: 0,
            e_res: [0; 4],
            e_oemid: 0,
            e_oeminfo: 0,
            e_res2: [0; 10],
            e_lfanew: 0,
        };
        let file_header = FileHeader {
            machine: 0x014C,
            number_of_sections: 1,
            time_date_stamp: 0,
            pointer_to_symbol_table: 0,
            number_of_symbols: 0,
            size_of_optional_header: 0,
            characteristics: 0,
        };
        let optional_header = OptionalHeader32 {
            magic: 0x10B,
            major_linker_version: 0,
            minor_linker_version: 0,
            size_of_code: 0,
            size_of_initialized_data: 0,
            size_of_uninitialized_data: 0,
            address_of_entry_point: 0,
            base_of_code: 0,
            base_of_data: 0,
            image_base: base,
            section_alignment: 0x1000,
            file_alignment: 0x200,
            major_operating_system_version: 0,
            minor_operating_system_version: 0,
            major_image_version: 0,
            minor_image_version: 0,
            major_subsystem_version: 0,
            minor_subsystem_version: 0,
            win32_version_value: 0,
            size_of_image: size,
            size_of_headers: 0,
            checksum: 0,
            subsystem: 0,
            dll_characteristics: 0,
            size_of_stack_reserve: 0,
            size_of_stack_commit: 0,
            size_of_heap_reserve: 0,
            size_of_heap_commit: 0,
            loader_flags: 0,
            number_of_rva_and_sizes: 0,
        };
        let section = SectionHeader {
            name: ".text".to_string(),
            virtual_size: size,
            virtual_address: 0,
            raw_size: size,
            raw_ptr: 0,
            pointer_to_relocations: 0,
            pointer_to_linenumbers: 0,
            number_of_relocations: 0,
            number_of_linenumbers: 0,
            characteristics: IMAGE_SCN_MEM_EXECUTE,
        };
        PeFile {
            dos_header,
            file_header,
            optional_header,
            sections: vec![section],
            data_directories: vec![DataDirectory { rva: 0, size: 0 }],
            directories: PeDirectories::default(),
            imports: Vec::new(),
            exports: Vec::new(),
        }
    }

    #[test]
    fn unwind_call_stack_pops_frame() {
        let mut vm = Vm::new(VmConfig::new().architecture(Architecture::X86)).expect("vm");
        vm.call_stack.push(CallFrame {
            return_eip: 0x2000,
            esp_before: 0x1000,
            call_site: 0x1500,
            target: 0x3000,
        });
        vm.regs.esp = 0x1010;
        vm.unwind_call_stack(0x1800, 0x2000, 0x10);
        assert!(vm.call_stack.is_empty());
    }

    fn build_test_vm(code: &[u8]) -> Vm {
        let mut vm = Vm::new(VmConfig::new().architecture(Architecture::X86)).expect("vm");
        let base = 0x1000u32;
        let mem_len = 0x2000usize;
        vm.base = base;
        vm.memory = vec![0u8; mem_len];
        vm.memory[..code.len()].copy_from_slice(code);
        vm.regs = Registers::default();
        vm.regs.esp = base + mem_len as u32 - 4;
        vm.stack_top = vm.regs.esp;
        vm.modules.clear();
        vm.modules.push(LoadedModule {
            name: "test.exe".to_string(),
            guest_path: String::new(),
            host_path: String::new(),
            base,
            size: mem_len as u32,
            pe: dummy_pe(base, mem_len as u32),
        });
        vm.main_module = Some(base);
        vm
    }

    #[test]
    fn fast_byte_to_wide_loop_copies_bytes() {
        let mut code = FAST_BYTE_TO_WIDE_LOOP_BYTES;
        code[FAST_BYTE_TO_WIDE_LOOP_BYTES.len() - 1] = 0xF1;
        let mut vm = build_test_vm(&code);
        let src = vm.base + 0x100;
        let dest = vm.base + 0x200;
        let bytes = [0x41u8, 0x42, 0x43];
        let src_offset = (src - vm.base) as usize;
        vm.memory[src_offset..src_offset + bytes.len()].copy_from_slice(&bytes);
        vm.regs.esi = src;
        vm.regs.edi = dest;
        vm.regs.edx = 0;
        vm.regs.ebx = bytes.len() as u32;
        vm.regs.ecx = 0xDEADBEEF;
        let hit = vm.fast_byte_to_wide_loop(vm.base);
        assert!(hit);
        let dest_offset = (dest - vm.base) as usize;
        assert_eq!(
            &vm.memory[dest_offset..dest_offset + 6],
            &[0x41, 0x00, 0x42, 0x00, 0x43, 0x00]
        );
        assert_eq!(vm.regs.edx, bytes.len() as u32);
        assert_eq!(vm.regs.ecx, 0x43);
        assert_eq!(
            vm.regs.eip,
            vm.base + FAST_BYTE_TO_WIDE_LOOP_BYTES.len() as u32
        );
    }

    #[test]
    fn fast_byte_to_wide_loop_copies_bytes_with_disp() {
        let mut code = FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES;
        code[FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES.len() - 1] = 0xF0;
        let mut vm = build_test_vm(&code);
        let src = vm.base + 0x100;
        let dest = vm.base + 0x200;
        let bytes = [0x61u8, 0x62, 0x63];
        let src_offset = (src - vm.base) as usize;
        vm.memory[src_offset..src_offset + bytes.len()].copy_from_slice(&bytes);
        vm.regs.edi = src;
        vm.regs.eax = dest;
        vm.regs.edx = 0;
        vm.regs.esi = bytes.len() as u32;
        vm.regs.ecx = 0xDEADBEEF;
        let hit = vm.fast_byte_to_wide_loop(vm.base);
        assert!(hit);
        let dest_offset = (dest + FAST_BYTE_TO_WIDE_LOOP_EAX_DISP - vm.base) as usize;
        assert_eq!(
            &vm.memory[dest_offset..dest_offset + 6],
            &[0x61, 0x00, 0x62, 0x00, 0x63, 0x00]
        );
        assert_eq!(vm.regs.edx, bytes.len() as u32);
        assert_eq!(vm.regs.ecx, 0x63);
        assert_eq!(
            vm.regs.eip,
            vm.base + FAST_BYTE_TO_WIDE_LOOP_EAX_DISP_BYTES.len() as u32
        );
    }

    #[test]
    fn fast_tls_get_cached_returns_value() {
        let base = 0x1000u32;
        let flag_addr = base + 0x180;
        let index_addr = base + 0x184;
        let mut code = FAST_TLS_GET_CACHED_BYTES;
        code[FAST_TLS_GET_CACHED_FLAG_OFFSET as usize..FAST_TLS_GET_CACHED_FLAG_OFFSET as usize + 4]
            .copy_from_slice(&flag_addr.to_le_bytes());
        code[FAST_TLS_GET_CACHED_INDEX_OFFSET as usize..FAST_TLS_GET_CACHED_INDEX_OFFSET as usize + 4]
            .copy_from_slice(&index_addr.to_le_bytes());
        let mut vm = build_test_vm(&code);
        vm.regs.eip = vm.base;
        vm.write_u32(flag_addr, 1).expect("flag");
        let index = vm.tls_alloc();
        vm.tls_set(index, 0xDEADBEEF);
        vm.write_u32(index_addr, index).expect("index");
        let ret_addr = base + 0x150;
        let start_esp = vm.regs.esp;
        vm.write_u32(start_esp, ret_addr).expect("ret");

        let hit = vm.fast_tls_get_cached(vm.base);
        assert!(hit);
        assert_eq!(vm.regs.eip, ret_addr);
        assert_eq!(vm.regs.esp, start_esp.wrapping_add(4));
        assert_eq!(vm.regs.eax, 0xDEADBEEF);
        assert!(!vm.zf());
        assert!(!vm.cf());
    }

    #[test]
    fn fast_spin_xchg_acquires_when_free() {
        let mut vm = build_test_vm(&FAST_SPIN_XCHG_BYTES);
        vm.regs.eip = vm.base;
        let lock_ptr = vm.base + 0x180;
        vm.write_u32(lock_ptr, 0x1).expect("lock");
        let ret_addr = vm.base + 0x140;
        vm.regs.esp = vm.regs.esp.wrapping_sub(8);
        let start_esp = vm.regs.esp;
        vm.write_u32(start_esp, ret_addr).expect("ret");
        vm.write_u32(start_esp.wrapping_add(4), lock_ptr)
            .expect("arg");

        let hit = vm.fast_spin_xchg(vm.base);
        assert!(hit);
        assert_eq!(vm.read_u32(lock_ptr).expect("lock"), 0);
        assert_eq!(vm.regs.edx, 0x1);
        assert_eq!(vm.regs.eax, 0);
        assert_eq!(vm.regs.eip, ret_addr);
        assert_eq!(vm.regs.esp, start_esp.wrapping_add(4));
        assert!(vm.zf());
        assert!(!vm.cf());
    }

    #[test]
    fn fast_pow_double_returns_result() {
        let mut vm = build_test_vm(&FAST_POW_DOUBLE_BYTES);
        vm.regs.eip = vm.base;
        vm.regs.esp = vm.regs.esp.wrapping_sub(0x20);
        let start_esp = vm.regs.esp;
        let ret_addr = vm.base + 0x120;
        let arg0 = 0.5f64;
        let arg1 = 1.4f64;
        vm.write_u32(start_esp, ret_addr).expect("ret");
        vm.write_u64(start_esp.wrapping_add(4), arg0.to_bits())
            .expect("arg0");
        vm.write_u64(start_esp.wrapping_add(12), arg1.to_bits())
            .expect("arg1");

        let hit = vm.fast_pow_double(vm.base);
        assert!(hit);
        assert_eq!(vm.regs.eip, ret_addr);
        assert_eq!(vm.regs.esp, start_esp.wrapping_add(4));
        let result = vm.fpu_st(0).expect("st0");
        let expected = arg0.powf(arg1);
        assert!((result - expected).abs() < 1e-10);
    }

    fn ensure_cache_for(vm: &Vm) {
        let key = block_cache_key(vm);
        let mut guard = block_cache_registry()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let cache = guard.entry(key).or_insert_with(|| BlockCache::new(vm));
        cache.enabled = true;
        cache.prefetch = false;
        cache.prescan = false;
        cache.blocks.clear();
        cache.order.clear();
    }

    fn clear_cache_for(vm: &Vm) {
        let key = block_cache_key(vm);
        let mut guard = block_cache_registry()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&key);
    }

    #[test]
    fn block_cache_executes_basic_block() {
        // mov eax,1; add eax,2; ret
        let code = [0xB8, 0x01, 0x00, 0x00, 0x00, 0x05, 0x02, 0x00, 0x00, 0x00, 0xC3];
        let mut vm = build_test_vm(&code);
        vm.regs.eip = vm.base;
        ensure_cache_for(&vm);
        let mut steps = 0u64;
        let mut thread_tick = 0u64;
        let mut hot = HotTracker::new();
        let mut fast = FastHotspot::new(&vm);
        let executed = block_cache_try_execute(
            &mut vm,
            &mut steps,
            &mut thread_tick,
            &mut hot,
            &mut fast,
            0,
        )
        .expect("block execute");
        assert!(executed);
        assert_eq!(vm.regs.eax, 3);
        assert_eq!(vm.regs.eip, 0);
        clear_cache_for(&vm);
    }

    #[test]
    fn block_cache_invalidates_on_write() {
        // mov eax,1; ret
        let code = [0xB8, 0x01, 0x00, 0x00, 0x00, 0xC3];
        let mut vm = build_test_vm(&code);
        let entry = vm.base;
        ensure_cache_for(&vm);
        let key = block_cache_key(&vm);
        {
            let mut guard = block_cache_registry()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cache = guard.get_mut(&key).expect("cache");
            let block = build_block(&vm, entry, cache.max_insns, cache.max_bytes).expect("block");
            cache.insert_block(Arc::new(block));
            assert!(cache.blocks.contains_key(&entry));
        }
        // mov eax,5; ret
        let code2 = [0xB8, 0x05, 0x00, 0x00, 0x00, 0xC3];
        vm.write_bytes(entry, &code2).expect("write");
        {
            let guard = block_cache_registry()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cache = guard.get(&key).expect("cache");
            assert!(!cache.blocks.contains_key(&entry));
        }
        vm.execute(entry).expect("execute");
        assert_eq!(vm.regs.eax, 5);
        clear_cache_for(&vm);
    }

    #[test]
    fn block_cache_prefetches_direct_target() {
        // jmp +5 -> target at base+7, then mov eax,42; ret
        let mut code = vec![0xEB, 0x05, 0x90, 0x90, 0x90, 0x90, 0x90];
        code.extend_from_slice(&[0xB8, 0x2A, 0x00, 0x00, 0x00, 0xC3]);
        let vm = build_test_vm(&code);
        let entry = vm.base;
        let target = entry + 7;
        let mut cache = BlockCache::new(&vm);
        cache.enabled = true;
        cache.prefetch = true;
        cache.prescan = false;
        let block = cache.get_block(&vm, entry);
        assert!(block.is_some());
        assert!(cache.blocks.contains_key(&entry));
        assert!(cache.blocks.contains_key(&target));
    }
}
