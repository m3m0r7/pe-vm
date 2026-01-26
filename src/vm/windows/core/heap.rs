use crate::vm::*;

impl Vm {
    // Allocate bytes in the VM heap for host-side helpers (COM/BSTR/etc).
    pub fn alloc_bytes(&mut self, bytes: &[u8], align: usize) -> Result<u32, VmError> {
        if self.memory.is_empty() {
            return Err(VmError::NoImage);
        }
        let (offset, alloc_size) = self.heap_alloc_offset(bytes.len(), align)?;
        let end = offset
            .checked_add(alloc_size)
            .ok_or(VmError::OutOfMemory)?;
        if end > self.memory.len() {
            return Err(VmError::OutOfMemory);
        }
        self.memory[offset..end].fill(0);
        self.trace_write(
            "alloc_bytes",
            self.base + offset as u32,
            bytes.len(),
            Some(bytes),
        );
        if std::env::var("PE_VM_TRACE_HEAP").is_ok() && bytes.len() <= 64 {
            let preview = bytes
                .iter()
                .map(|byte| format!("{byte:02X}"))
                .collect::<Vec<_>>()
                .join(" ");
            eprintln!(
                "[pe_vm] alloc_bytes addr=0x{:08X} len={} data={preview}",
                self.base + offset as u32,
                bytes.len()
            );
        }
        let data_end = offset
            .checked_add(bytes.len())
            .ok_or(VmError::OutOfMemory)?;
        if data_end > self.memory.len() {
            return Err(VmError::OutOfMemory);
        }
        self.memory[offset..data_end].copy_from_slice(bytes);
        let addr = self.base + offset as u32;
        self.heap_allocs.insert(addr, alloc_size);
        Ok(addr)
    }

    fn heap_alloc_offset(&mut self, size: usize, align: usize) -> Result<(usize, usize), VmError> {
        if self.memory.is_empty() {
            return Err(VmError::NoImage);
        }
        let align = align.max(1);
        let size = size.max(1);
        let size = align_up(size, align).ok_or(VmError::OutOfMemory)?;
        if let Some(offset) = self.alloc_from_free_list(size, align) {
            return Ok((offset, size));
        }
        let offset = align_up(self.heap_cursor, align).ok_or(VmError::OutOfMemory)?;
        let end = offset.checked_add(size).ok_or(VmError::OutOfMemory)?;
        if end > self.heap_end {
            return Err(VmError::OutOfMemory);
        }
        self.heap_cursor = end;
        Ok((offset, size))
    }

    fn alloc_from_free_list(&mut self, size: usize, align: usize) -> Option<usize> {
        let mut candidate = None;
        for (&start, &block_size) in self.heap_free.iter() {
            let Some(aligned_start) = align_up(start, align) else {
                continue;
            };
            let padding = aligned_start.saturating_sub(start);
            if padding > block_size {
                continue;
            }
            if block_size - padding < size {
                continue;
            }
            candidate = Some((start, block_size, aligned_start));
            break;
        }
        let (start, block_size, aligned_start) = candidate?;
        self.heap_free.remove(&start);
        if aligned_start > start {
            self.heap_free.insert(start, aligned_start - start);
        }
        let alloc_end = aligned_start + size;
        let block_end = start + block_size;
        if alloc_end < block_end {
            self.heap_free.insert(alloc_end, block_end - alloc_end);
        }
        Some(aligned_start)
    }

    fn insert_free_block(&mut self, offset: usize, size: usize) {
        if size == 0 {
            return;
        }
        let mut start = offset;
        let mut len = size;
        if let Some((&prev_start, &prev_size)) = self.heap_free.range(..offset).next_back() {
            if prev_start + prev_size == offset {
                start = prev_start;
                len += prev_size;
                self.heap_free.remove(&prev_start);
            }
        }
        if let Some((&next_start, &next_size)) = self.heap_free.range(start + len..).next() {
            if start + len == next_start {
                len += next_size;
                self.heap_free.remove(&next_start);
            }
        }
        self.heap_free.insert(start, len);
    }

    pub(crate) fn heap_alloc(&mut self, size: usize) -> u32 {
        let (offset, alloc_size) = match self.heap_alloc_offset(size, 8) {
            Ok(result) => result,
            Err(_) => return 0,
        };
        let end = offset + alloc_size;
        if end > self.memory.len() {
            return 0;
        }
        self.memory[offset..end].fill(0);
        let addr = self.base + offset as u32;
        self.heap_allocs.insert(addr, alloc_size);
        addr
    }

    pub(crate) fn heap_realloc(&mut self, ptr: u32, size: usize) -> u32 {
        if ptr == 0 {
            return self.heap_alloc(size);
        }
        let old_size = self.heap_allocs.get(&ptr).copied();
        let new_ptr = self.heap_alloc(size);
        if new_ptr == 0 {
            return 0;
        }
        let new_size = self.heap_allocs.get(&new_ptr).copied().unwrap_or(0);
        if let Some(old_size) = old_size {
            let copy_len = old_size.min(size);
            for offset in 0..copy_len {
                if let Ok(value) = self.read_u8(ptr.wrapping_add(offset as u32)) {
                    let _ = self.write_u8(new_ptr.wrapping_add(offset as u32), value);
                }
            }
            let _ = self.heap_free(ptr);
        }
        if new_size == 0 {
            return 0;
        }
        new_ptr
    }

    pub(crate) fn heap_free(&mut self, ptr: u32) -> bool {
        let Some(size) = self.heap_allocs.remove(&ptr) else {
            return false;
        };
        if ptr < self.base {
            return false;
        }
        let offset = (ptr - self.base) as usize;
        if offset < self.heap_start || offset >= self.heap_end {
            return false;
        }
        self.insert_free_block(offset, size);
        true
    }

    pub(crate) fn heap_size(&self, ptr: u32) -> Option<usize> {
        self.heap_allocs.get(&ptr).copied()
    }
}

fn align_up(value: usize, align: usize) -> Option<usize> {
    if align <= 1 {
        return Some(value);
    }
    let mask = align - 1;
    value.checked_add(mask).map(|value| value & !mask)
}
