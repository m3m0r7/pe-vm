use crate::pe::TlsDirectory;
use crate::vm::*;
use std::collections::HashMap;

impl Vm {
    pub(crate) fn tls_alloc(&mut self) -> u32 {
        let index = self.tls_next_index;
        self.tls_next_index = self.tls_next_index.wrapping_add(1);
        for values in self.tls_values.values_mut() {
            values.insert(index, 0);
        }
        self.ensure_tls_array(index, 0);
        index
    }

    pub(crate) fn tls_set(&mut self, index: u32, value: u32) -> bool {
        let thread_id = self.thread_id();
        let index_exists = self.tls_index_exists(index);
        let values = self.tls_values.entry(thread_id).or_default();
        if values.contains_key(&index) || index_exists {
            values.insert(index, value);
            self.update_tls_array_slot(index, value);
            return true;
        }
        false
    }

    pub(crate) fn tls_get(&self, index: u32) -> u32 {
        if self.tls_array_ptr != 0 && index < self.tls_array_len {
            let addr = self.tls_array_ptr.wrapping_add(index * 4);
            if let Some(value) = self.read_u32_fast(addr) {
                if value != 0 {
                    return value;
                }
            } else if let Ok(value) = self.read_u32(addr) {
                if value != 0 {
                    return value;
                }
            }
        }
        self.tls_values
            .get(&self.thread_id())
            .and_then(|values| values.get(&index).copied())
            .unwrap_or(0)
    }

    pub(crate) fn tls_free(&mut self, index: u32) -> bool {
        let mut removed = false;
        for values in self.tls_values.values_mut() {
            if values.remove(&index).is_some() {
                removed = true;
            }
        }
        removed
    }

    pub(crate) fn tls_index_exists(&self, index: u32) -> bool {
        self.tls_values
            .values()
            .any(|values| values.contains_key(&index))
    }

    pub(crate) fn ensure_tls_thread(&mut self, thread_id: u32) {
        if self.tls_values.contains_key(&thread_id) {
            return;
        }
        let mut values = HashMap::new();
        if let Some(existing) = self.tls_values.values().next() {
            for index in existing.keys() {
                values.insert(*index, 0);
            }
        }
        self.tls_values.insert(thread_id, values);
        self.last_error.entry(thread_id).or_insert(0);
    }

    pub(crate) fn init_tls_directory(
        &mut self,
        tls: &TlsDirectory,
        module_base: u32,
        image_base: u32,
    ) -> Result<(), VmError> {
        if tls.start_raw_data == 0 || tls.end_raw_data == 0 {
            return Ok(());
        }
        let delta = module_base.wrapping_sub(image_base);
        let start = tls.start_raw_data.wrapping_add(delta);
        let end = tls.end_raw_data.wrapping_add(delta);
        if end <= start {
            return Ok(());
        }
        let raw_len = end.wrapping_sub(start) as usize;
        let zero_len = tls.size_of_zero_fill as usize;
        let total_len = raw_len.saturating_add(zero_len);
        let mut data = vec![0u8; total_len];
        if raw_len > 0 {
            if start >= self.base {
                let offset = (start - self.base) as usize;
                let end_off = offset.saturating_add(raw_len);
                if end_off <= self.memory.len() {
                    data[..raw_len].copy_from_slice(&self.memory[offset..end_off]);
                }
            }
        }
        let tls_data_ptr = self.alloc_bytes(&data, 4)?;
        let tls_index = self.tls_alloc();
        self.tls_templates.insert(tls_index, data);
        if tls.address_of_index != 0 {
            let addr = tls.address_of_index.wrapping_add(delta);
            let _ = self.write_u32(addr, tls_index);
        }
        let _ = self.tls_set(tls_index, tls_data_ptr);
        self.ensure_tls_array(tls_index, tls_data_ptr);
        Ok(())
    }

    pub(crate) fn init_tls_for_thread(&mut self, thread_id: u32) {
        if self.tls_templates.is_empty() {
            return;
        }
        let templates: Vec<(u32, Vec<u8>)> = self
            .tls_templates
            .iter()
            .map(|(index, template)| (*index, template.clone()))
            .collect();
        for (index, template) in templates {
            let existing = self
                .tls_values
                .get(&thread_id)
                .and_then(|values| values.get(&index).copied())
                .unwrap_or(0);
            if existing != 0 {
                continue;
            }
            if let Ok(ptr) = self.alloc_bytes(&template, 4) {
                self.tls_values.entry(thread_id).or_default().insert(index, ptr);
                if self.thread_id == thread_id {
                    self.ensure_tls_array(index, ptr);
                }
            }
        }
    }

    fn ensure_tls_array(&mut self, index: u32, value: u32) {
        if self.fs_base == 0 {
            return;
        }
        let required = index.saturating_add(1);
        if self.tls_array_ptr == 0 || self.tls_array_len < required {
            let new_len = required.max(self.tls_array_len.max(1));
            let mut bytes = vec![0u8; new_len as usize * 4];
            if self.tls_array_ptr != 0 && self.tls_array_len > 0 {
                for i in 0..self.tls_array_len {
                    let addr = self.tls_array_ptr.wrapping_add(i * 4);
                    let value = self.read_u32(addr).unwrap_or(0);
                    let offset = i as usize * 4;
                    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            if let Ok(ptr) = self.alloc_bytes(&bytes, 4) {
                self.tls_array_ptr = ptr;
                self.tls_array_len = new_len;
            } else {
                return;
            }
        }
        let _ = self.write_u32(self.fs_base.wrapping_add(0x2C), self.tls_array_ptr);
        self.update_tls_array_slot(index, value);
    }

    fn update_tls_array_slot(&mut self, index: u32, value: u32) {
        if self.tls_array_ptr == 0 || index >= self.tls_array_len {
            return;
        }
        let addr = self.tls_array_ptr.wrapping_add(index * 4);
        let _ = self.write_u32(addr, value);
    }
}
