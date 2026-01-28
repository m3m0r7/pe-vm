use crate::vm::state::{
    ThreadMessage, ThreadStatus, ThreadpoolTimer, ThreadpoolWait, TimerQueueTimer, UserTimer,
    WinMmTimer,
};
use crate::vm::*;

const WM_TIMER: u32 = 0x0113;
const WINMM_CALLBACK_EVENT_SET: u32 = 0x0010;
const WINMM_CALLBACK_EVENT_PULSE: u32 = 0x0020;

impl Vm {
    pub fn process_id(&self) -> u32 {
        self.process_id
    }

    pub fn set_process_id(&mut self, pid: u32) {
        self.process_id = pid.max(1);
    }

    pub fn thread_id(&self) -> u32 {
        self.thread_id
    }

    pub fn set_thread_id(&mut self, tid: u32) {
        let tid = tid.max(1);
        self.thread_id = tid;
        if self.last_error_cache_tid != tid {
            self.last_error_cache_tid = tid;
            self.last_error_cache_value = self.last_error.get(&tid).copied().unwrap_or(0);
        }
    }

    pub(crate) fn set_thread_waiting(&mut self, thread_id: u32, waiting: bool) {
        if waiting {
            self.waiting_threads.insert(thread_id);
        } else {
            self.waiting_threads.remove(&thread_id);
        }
    }

    pub(crate) fn is_thread_waiting(&self, thread_id: u32) -> bool {
        self.waiting_threads.contains(&thread_id)
    }

    pub(crate) fn resume_thread_handle(&mut self, handle: u32) -> u32 {
        let Some(ctx) = self.threads.get_mut(&handle) else {
            return 0;
        };
        if ctx.status == ThreadStatus::Suspended {
            // Resume into Ready so thread-attach callbacks run before execution.
            ctx.status = ThreadStatus::Ready;
            self.runnable_threads.push_back(handle);
            return 1;
        }
        0
    }

    pub(crate) fn suspend_thread_handle(&mut self, handle: u32) -> u32 {
        let Some(ctx) = self.threads.get_mut(&handle) else {
            return 0;
        };
        match ctx.status {
            ThreadStatus::Running | ThreadStatus::Ready => {
                ctx.status = ThreadStatus::Suspended;
                1
            }
            _ => 0,
        }
    }

    pub(crate) fn unhandled_exception_filter(&self) -> u32 {
        self.unhandled_exception_filter
    }

    pub(crate) fn set_unhandled_exception_filter(&mut self, value: u32) {
        self.unhandled_exception_filter = value;
    }

    pub fn message_box_mode(&self) -> MessageBoxMode {
        self.message_box_mode
    }

    pub fn set_message_box_mode(&mut self, mode: MessageBoxMode) {
        self.message_box_mode = mode;
    }

    pub fn supported_opcodes(&self) -> (Vec<u8>, Vec<u8>) {
        self.executor.supported_opcodes()
    }

    pub fn execution_limit(&self) -> u64 {
        self.config.execution_limit_value()
    }

    pub fn set_execution_limit(&mut self, limit: u64) {
        self.config = self.config.clone().execution_limit(limit);
    }

    pub(crate) fn onexit_table_mut(&mut self, table_ptr: u32) -> &mut Vec<u32> {
        self.onexit_tables.entry(table_ptr).or_default()
    }

    pub(crate) fn take_onexit_table(&mut self, table_ptr: u32) -> Vec<u32> {
        self.onexit_tables.remove(&table_ptr).unwrap_or_default()
    }

    pub(crate) fn default_onexit_table(&self) -> u32 {
        self.default_onexit_table
    }

    pub(crate) fn set_default_onexit_table(&mut self, value: u32) {
        self.default_onexit_table = value;
    }

    pub(crate) fn queue_thread_message(&mut self, message: ThreadMessage) {
        self.thread_messages.push_back(message);
    }

    pub(crate) fn set_user_timer(
        &mut self,
        hwnd: u32,
        timer_id: u32,
        elapse_ms: u32,
        callback: u32,
    ) -> u32 {
        let mut resolved_id = timer_id;
        if resolved_id == 0 {
            resolved_id = self.user_timer_next_id.max(1);
            while self.user_timers.contains_key(&(hwnd, resolved_id)) {
                resolved_id = resolved_id.wrapping_add(1);
                if resolved_id == 0 {
                    resolved_id = resolved_id.wrapping_add(1);
                }
            }
            self.user_timer_next_id = resolved_id.wrapping_add(1).max(1);
        }
        let interval = elapse_ms.max(10);
        let now = crate::vm::windows::kernel32::tick_count_millis();
        self.user_timers.insert(
            (hwnd, resolved_id),
            UserTimer {
                thread_id: self.thread_id(),
                hwnd,
                id: resolved_id,
                elapse_ms: interval,
                callback,
                next_fire: now.saturating_add(interval as u64),
            },
        );
        resolved_id
    }

    pub(crate) fn kill_user_timer(&mut self, hwnd: u32, timer_id: u32) -> bool {
        self.user_timers.remove(&(hwnd, timer_id)).is_some()
    }

    pub(crate) fn register_timer_queue_timer(
        &mut self,
        handle: u32,
        callback: u32,
        param: u32,
        due_ms: u32,
        period_ms: u32,
        flags: u32,
    ) {
        let now = crate::vm::windows::kernel32::tick_count_millis();
        self.timer_queue_timers.insert(
            handle,
            TimerQueueTimer {
                callback,
                param,
                period_ms,
                next_fire: now.saturating_add(due_ms as u64),
                flags,
            },
        );
    }

    pub(crate) fn change_timer_queue_timer(
        &mut self,
        handle: u32,
        due_ms: u32,
        period_ms: u32,
    ) -> bool {
        let Some(timer) = self.timer_queue_timers.get_mut(&handle) else {
            return false;
        };
        let now = crate::vm::windows::kernel32::tick_count_millis();
        timer.period_ms = period_ms;
        timer.next_fire = now.saturating_add(due_ms as u64);
        true
    }

    pub(crate) fn delete_timer_queue_timer(&mut self, handle: u32) -> bool {
        self.timer_queue_timers.remove(&handle).is_some()
    }

    pub(crate) fn register_winmm_timer(
        &mut self,
        delay_ms: u32,
        period_ms: u32,
        callback: u32,
        user: u32,
        flags: u32,
    ) -> u32 {
        if callback == 0 {
            return 0;
        }
        let mut id = self.winmm_timer_next_id;
        if id == 0 {
            id = 1;
        }
        self.winmm_timer_next_id = id.wrapping_add(1);
        let now = crate::vm::windows::kernel32::tick_count_millis();
        self.winmm_timers.insert(
            id,
            WinMmTimer {
                callback,
                user,
                period_ms,
                next_fire: now.saturating_add(delay_ms as u64),
                flags,
            },
        );
        id
    }

    pub(crate) fn kill_winmm_timer(&mut self, id: u32) -> bool {
        self.winmm_timers.remove(&id).is_some()
    }

    pub(crate) fn pump_timers(&mut self) {
        let now = crate::vm::windows::kernel32::tick_count_millis();
        let mut due_user = Vec::new();
        for (key, timer) in self.user_timers.iter() {
            if now >= timer.next_fire {
                due_user.push((*key, *timer));
            }
        }
        for (key, timer) in due_user {
            if timer.callback != 0 {
                let args = [
                    Value::U32(timer.hwnd),
                    Value::U32(WM_TIMER),
                    Value::U32(timer.id),
                    Value::U32(now as u32),
                ];
                let _ = self.execute_at_with_stack(timer.callback, &args);
            } else {
                self.queue_thread_message(ThreadMessage {
                    thread_id: timer.thread_id,
                    hwnd: timer.hwnd,
                    msg: WM_TIMER,
                    wparam: timer.id,
                    lparam: 0,
                    time: 0,
                    pt_x: 0,
                    pt_y: 0,
                });
            }
            if let Some(entry) = self.user_timers.get_mut(&key) {
                let interval = timer.elapse_ms.max(10) as u64;
                entry.next_fire = now.saturating_add(interval);
            }
        }

        let mut due_queue = Vec::new();
        for (handle, timer) in self.timer_queue_timers.iter() {
            if now >= timer.next_fire {
                due_queue.push((*handle, *timer));
            }
        }
        for (handle, timer) in due_queue {
            if timer.callback != 0 {
                let args = [Value::U32(timer.param), Value::U32(1)];
                let _ = self.execute_at_with_stack(timer.callback, &args);
            }
            if timer.period_ms == 0 {
                self.timer_queue_timers.remove(&handle);
            } else if let Some(entry) = self.timer_queue_timers.get_mut(&handle) {
                let period = timer.period_ms.max(1) as u64;
                entry.next_fire = now.saturating_add(period);
            }
        }

        let mut due_winmm = Vec::new();
        for (id, timer) in self.winmm_timers.iter() {
            if now >= timer.next_fire {
                due_winmm.push((*id, *timer));
            }
        }
        for (id, timer) in due_winmm {
            if std::env::var("PE_VM_TRACE_TIMER").is_ok() {
                eprintln!(
                    "[pe_vm] winmm timer fire id=0x{id:08X} callback=0x{callback:08X} user=0x{user:08X} flags=0x{flags:08X}",
                    callback = timer.callback,
                    user = timer.user,
                    flags = timer.flags
                );
            }
            if timer.flags & (WINMM_CALLBACK_EVENT_SET | WINMM_CALLBACK_EVENT_PULSE) != 0 {
                if let Some(event) = self.event_handles.get_mut(&timer.callback) {
                    event.signaled = true;
                }
            } else if timer.callback != 0 {
                let args = [
                    Value::U32(id),
                    Value::U32(0),
                    Value::U32(timer.user),
                    Value::U32(0),
                    Value::U32(0),
                ];
                let _ = self.execute_at_with_stack(timer.callback, &args);
            }
            if timer.period_ms == 0 {
                self.winmm_timers.remove(&id);
            } else if let Some(entry) = self.winmm_timers.get_mut(&id) {
                let period = timer.period_ms.max(1) as u64;
                entry.next_fire = now.saturating_add(period);
            }
        }
    }

    pub(crate) fn alloc_threadpool_handle(&mut self) -> u32 {
        let handle = self.threadpool_next_handle;
        self.threadpool_next_handle = self.threadpool_next_handle.wrapping_add(1);
        handle
    }

    pub(crate) fn insert_threadpool_timer(&mut self, handle: u32, timer: ThreadpoolTimer) {
        self.threadpool_timers.insert(handle, timer);
    }

    pub(crate) fn threadpool_timer_mut(&mut self, handle: u32) -> Option<&mut ThreadpoolTimer> {
        self.threadpool_timers.get_mut(&handle)
    }

    pub(crate) fn remove_threadpool_timer(&mut self, handle: u32) {
        self.threadpool_timers.remove(&handle);
    }

    pub(crate) fn insert_threadpool_wait(&mut self, handle: u32, wait: ThreadpoolWait) {
        self.threadpool_waits.insert(handle, wait);
    }

    pub(crate) fn threadpool_wait_mut(&mut self, handle: u32) -> Option<&mut ThreadpoolWait> {
        self.threadpool_waits.get_mut(&handle)
    }

    pub(crate) fn remove_threadpool_wait(&mut self, handle: u32) {
        self.threadpool_waits.remove(&handle);
    }

    pub(crate) fn pop_thread_message(
        &mut self,
        thread_id: u32,
        hwnd: u32,
        min_message: u32,
        max_message: u32,
    ) -> Option<ThreadMessage> {
        if self.thread_messages.is_empty() {
            return None;
        }
        if hwnd == 0 && min_message == 0 && max_message == 0 {
            if let Some(idx) = self
                .thread_messages
                .iter()
                .position(|message| message.thread_id == thread_id)
            {
                return self.thread_messages.remove(idx);
            }
            return None;
        }
        let len = self.thread_messages.len();
        for idx in 0..len {
            let message = self.thread_messages[idx];
            if message_matches_filters(message, thread_id, hwnd, min_message, max_message) {
                return self.thread_messages.remove(idx);
            }
        }
        None
    }

    pub(crate) fn has_thread_messages(&self, thread_id: u32) -> bool {
        self.thread_messages
            .iter()
            .any(|message| message.thread_id == thread_id)
    }
}

fn message_matches_filters(
    message: ThreadMessage,
    thread_id: u32,
    hwnd: u32,
    min_message: u32,
    max_message: u32,
) -> bool {
    if message.thread_id != thread_id {
        return false;
    }
    if hwnd != 0 && message.hwnd != hwnd {
        return false;
    }
    if min_message == 0 && max_message == 0 {
        return true;
    }
    let max_message = if max_message == 0 {
        min_message
    } else {
        max_message
    };
    message.msg >= min_message && message.msg <= max_message
}
