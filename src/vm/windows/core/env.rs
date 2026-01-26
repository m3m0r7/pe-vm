use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::vm::*;

impl Vm {
    pub fn stdout_buffer(&self) -> Arc<Mutex<Vec<u8>>> {
        self.stdout.clone()
    }

    pub fn write_stdout(&self, text: &str) {
        if let Ok(mut buffer) = self.stdout.lock() {
            buffer.extend_from_slice(text.as_bytes());
        }
    }

    pub fn set_env(&mut self, env: BTreeMap<String, String>) {
        self.env = env;
    }

    pub(crate) fn env_value(&self, key: &str) -> Option<&str> {
        if let Some(value) = self.env.get(key) {
            return Some(value.as_str());
        }
        if !matches!(self.config.os_value(), Os::Windows) {
            return None;
        }
        let needle = key.to_ascii_lowercase();
        for (name, value) in &self.env {
            if name.to_ascii_lowercase() == needle {
                return Some(value.as_str());
            }
        }
        None
    }

    pub fn set_env_entry(&mut self, key: String, value: Option<String>) {
        match value {
            Some(value) => {
                self.env.insert(key, value);
            }
            None => {
                self.env.remove(&key);
            }
        }
    }
}
