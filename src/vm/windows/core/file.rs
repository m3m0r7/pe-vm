use std::path::Path;

use crate::vm::state::{FileMapping, FileTimes, MappedView};
use crate::vm::windows::kernel32::time::helpers::{filetime_from_system_time, filetime_now};
use crate::vm::*;

impl Vm {
    pub(crate) fn file_open(
        &mut self,
        guest_path: &str,
        readable: bool,
        writable: bool,
        create: bool,
        truncate: bool,
    ) -> Result<u32, VmError> {
        let host_path = self.map_path(guest_path);
        let path = Path::new(&host_path);
        let exists = self.virtual_files.contains_key(&host_path) || path.exists();
        if !create && !exists {
            return Err(VmError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "file not found",
            )));
        }
        if create && !exists {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(path);
        }
        if truncate {
            let _ = std::fs::OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(path);
        }
        if (create && !exists) || truncate {
            self.file_times.remove(&host_path);
        }
        let mut data = Vec::new();
        if readable {
            if let Some(virtual_data) = self.virtual_files.get(&host_path) {
                data = virtual_data.clone();
            } else if let Ok(bytes) = std::fs::read(path) {
                data = bytes;
            }
        }
        self.virtual_files.insert(host_path.clone(), data);
        let handle = self.file_next_handle;
        self.file_next_handle = self.file_next_handle.wrapping_add(1);
        self.file_handles.insert(
            handle,
            FileHandle {
                path: host_path.clone(),
                cursor: 0,
                readable,
                writable,
            },
        );
        self.ensure_file_times(&host_path);
        Ok(handle)
    }

    pub(crate) fn file_close(&mut self, handle: u32) -> bool {
        let Some(file) = self.file_handles.remove(&handle) else {
            return false;
        };
        if file.writable {
            if let Some(data) = self.virtual_files.get(&file.path) {
                let _ = std::fs::write(&file.path, data);
            }
        }
        true
    }

    pub(crate) fn file_exists(&self, guest_path: &str) -> bool {
        let host_path = self.map_path(guest_path);
        let is_dir_hint = guest_path.ends_with(['\\', '/']);
        if is_dir_hint
            && !Path::new(&host_path).exists()
            && std::fs::create_dir_all(&host_path).is_ok()
        {
            return true;
        }
        if let Some(data) = self.virtual_files.get(&host_path) {
            !data.is_empty() || Path::new(&host_path).exists()
        } else {
            Path::new(&host_path).exists()
        }
    }

    pub(crate) fn file_delete(&mut self, guest_path: &str) -> bool {
        let host_path = self.map_path(guest_path);
        self.virtual_files.remove(&host_path);
        self.file_times.remove(&host_path);
        std::fs::remove_file(host_path).is_ok()
    }

    pub fn set_file_times_for_guest_path(
        &mut self,
        guest_path: &str,
        creation: u64,
        access: u64,
        write: u64,
    ) -> bool {
        if guest_path.trim().is_empty() {
            return false;
        }
        let host_path = self.map_path(guest_path);
        if host_path.is_empty() {
            return false;
        }
        self.file_times.insert(
            host_path,
            FileTimes {
                creation,
                access,
                write,
            },
        );
        true
    }

    pub(crate) fn file_read(&mut self, handle: u32, len: usize) -> Option<Vec<u8>> {
        let file = self.file_handles.get(&handle)?;
        if !file.readable {
            return Some(Vec::new());
        }
        let path = file.path.clone();
        let cursor = file.cursor;
        let (_start, end, chunk) = {
            let data = self.virtual_files.get(&path)?;
            let start = cursor.min(data.len());
            let end = (start + len).min(data.len());
            (start, end, data[start..end].to_vec())
        };
        if let Some(file) = self.file_handles.get_mut(&handle) {
            file.cursor = end;
        }
        self.touch_access_time(&path);
        Some(chunk)
    }

    pub(crate) fn file_write(&mut self, handle: u32, bytes: &[u8]) -> Option<usize> {
        let file = self.file_handles.get(&handle)?;
        if !file.writable {
            return Some(0);
        }
        let path = file.path.clone();
        let data = self.virtual_files.entry(path.clone()).or_default();
        let start = file.cursor;
        let end = start + bytes.len();
        if data.len() < end {
            data.resize(end, 0);
        }
        data[start..end].copy_from_slice(bytes);
        if let Some(file) = self.file_handles.get_mut(&handle) {
            file.cursor = end;
        }
        self.touch_write_time(&path);
        Some(bytes.len())
    }

    pub(crate) fn file_size(&self, handle: u32) -> Option<u32> {
        let file = self.file_handles.get(&handle)?;
        let data = self.virtual_files.get(&file.path)?;
        u32::try_from(data.len()).ok()
    }

    pub(crate) fn file_seek(&mut self, handle: u32, offset: i64, method: u32) -> Option<u64> {
        let file = self.file_handles.get_mut(&handle)?;
        let len = self
            .virtual_files
            .get(&file.path)
            .map(|data| data.len() as i64)
            .unwrap_or(0);
        let base = match method {
            0 => 0,
            1 => file.cursor as i64,
            2 => len,
            _ => return None,
        };
        let mut next = base + offset;
        if next < 0 {
            next = 0;
        }
        file.cursor = next as usize;
        Some(next as u64)
    }

    /// Create a file mapping object
    pub(crate) fn create_file_mapping(&mut self, file_handle: u32, size: usize) -> Option<u32> {
        let mapping_handle = self.file_mapping_next_handle;
        self.file_mapping_next_handle = self.file_mapping_next_handle.wrapping_add(1);

        self.file_mappings
            .insert(mapping_handle, FileMapping { file_handle, size });

        Some(mapping_handle)
    }

    /// Map a view of a file mapping into memory
    pub(crate) fn map_view_of_file(
        &mut self,
        mapping_handle: u32,
        offset: usize,
        bytes_to_map: usize,
    ) -> Option<u32> {
        let mapping = self.file_mappings.get(&mapping_handle)?;
        let file_handle = mapping.file_handle;
        let mapping_size = mapping.size;

        // Get the file data
        let file = self.file_handles.get(&file_handle)?;
        let file_path = file.path.clone();
        let data = self.virtual_files.get(&file_path)?.clone();

        // Calculate actual size to map
        let actual_size = if bytes_to_map == 0 {
            mapping_size.saturating_sub(offset)
        } else {
            bytes_to_map.min(mapping_size.saturating_sub(offset))
        };

        if actual_size == 0 {
            return None;
        }

        // Allocate memory in VM heap for the mapped view
        let base_addr = self.heap_alloc(actual_size);
        if base_addr == 0 {
            return None;
        }

        // Copy file data to the allocated memory
        let start = offset.min(data.len());
        let end = (offset + actual_size).min(data.len());
        if end > start {
            let _ = self.write_bytes(base_addr, &data[start..end]);
        }

        // Track the mapped view
        self.mapped_views.insert(
            base_addr,
            MappedView {
                mapping_handle,
                base_addr,
                size: actual_size,
            },
        );

        Some(base_addr)
    }

    /// Unmap a previously mapped view
    pub(crate) fn unmap_view_of_file(&mut self, base_addr: u32) -> bool {
        if let Some(view) = self.mapped_views.remove(&base_addr) {
            self.heap_free(view.base_addr);
            true
        } else {
            false
        }
    }

    pub(crate) fn compute_file_times(&self, host_path: &str) -> FileTimes {
        let mut creation = filetime_now();
        let mut access = creation;
        let mut write = creation;
        if let Ok(meta) = std::fs::metadata(host_path) {
            if let Ok(created) = meta.created() {
                creation = filetime_from_system_time(created);
            }
            if let Ok(modified) = meta.modified() {
                write = filetime_from_system_time(modified);
            }
            if let Ok(accessed) = meta.accessed() {
                access = filetime_from_system_time(accessed);
            }
        }
        FileTimes {
            creation,
            access,
            write,
        }
    }

    fn ensure_file_times(&mut self, host_path: &str) {
        if self.file_times.contains_key(host_path) {
            return;
        }
        let times = self.compute_file_times(host_path);
        self.file_times.insert(host_path.to_string(), times);
    }

    fn touch_access_time(&mut self, host_path: &str) {
        let now = filetime_now();
        let entry = self
            .file_times
            .entry(host_path.to_string())
            .or_insert(FileTimes {
                creation: now,
                access: now,
                write: now,
            });
        entry.access = now;
    }

    fn touch_write_time(&mut self, host_path: &str) {
        let now = filetime_now();
        let entry = self
            .file_times
            .entry(host_path.to_string())
            .or_insert(FileTimes {
                creation: now,
                access: now,
                write: now,
            });
        entry.access = now;
        entry.write = now;
    }
}
