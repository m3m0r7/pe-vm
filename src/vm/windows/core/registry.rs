use crate::vm::*;

impl Vm {
    pub(crate) fn set_last_error(&mut self, value: u32) {
        let tid = self.thread_id();
        self.last_error.insert(tid, value);
        self.last_error_cache_tid = tid;
        self.last_error_cache_value = value;
    }

    pub(crate) fn last_error(&mut self) -> u32 {
        let tid = self.thread_id();
        if self.last_error_cache_tid == tid {
            return self.last_error_cache_value;
        }
        let value = self.last_error.get(&tid).copied().unwrap_or(0);
        self.last_error_cache_tid = tid;
        self.last_error_cache_value = value;
        value
    }

    pub(crate) fn registry_open_handle(&mut self, path: String) -> u32 {
        let handle = self.registry_next_handle;
        self.registry_next_handle = self.registry_next_handle.wrapping_add(4);
        self.registry_handles.insert(handle, path);
        handle
    }

    pub(crate) fn registry_handle_path(&self, handle: u32) -> Option<&str> {
        self.registry_handles
            .get(&handle)
            .map(|value| value.as_str())
    }

    pub(crate) fn registry_close_handle(&mut self, handle: u32) {
        self.registry_handles.remove(&handle);
    }
}
