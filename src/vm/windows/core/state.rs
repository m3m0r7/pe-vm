use crate::vm::state::{ThreadMessage, ThreadpoolTimer, ThreadpoolWait};
use crate::vm::*;

impl Vm {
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
        hwnd: u32,
        min_message: u32,
        max_message: u32,
    ) -> Option<ThreadMessage> {
        if self.thread_messages.is_empty() {
            return None;
        }
        if hwnd == 0 && min_message == 0 && max_message == 0 {
            return self.thread_messages.pop_front();
        }
        let len = self.thread_messages.len();
        for idx in 0..len {
            let message = self.thread_messages[idx];
            if message_matches_filters(message, hwnd, min_message, max_message) {
                return self.thread_messages.remove(idx);
            }
        }
        None
    }
}

fn message_matches_filters(
    message: ThreadMessage,
    hwnd: u32,
    min_message: u32,
    max_message: u32,
) -> bool {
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
