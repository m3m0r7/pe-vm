use std::collections::HashSet;

use crate::pe::PeFile;

use crate::vm::*;

impl Vm {
    pub fn allow_virtual_module(&mut self, module: &str) {
        let name = module.to_ascii_lowercase();
        self.virtual_module_allowlist.insert(name);
    }

    pub(crate) fn allow_registered_modules(&mut self) {
        let mut modules = HashSet::new();
        for key in self
            .imports_by_name
            .keys()
            .chain(self.imports_by_ordinal.keys())
        {
            if let Some((module, _)) = key.split_once('!') {
                modules.insert(module.to_ascii_lowercase());
            }
        }
        for module in modules {
            self.allow_virtual_module(&module);
        }
    }

    pub fn register_import_alias(&mut self, alias: &str, target: &str) {
        let alias_lower = alias.to_ascii_lowercase();
        let target_lower = target.to_ascii_lowercase();
        let prefix = format!("{target_lower}!");
        let mut inserts = Vec::new();
        for (key, func) in &self.imports_by_name {
            if let Some(suffix) = key.strip_prefix(&prefix) {
                let alias_key = format!("{alias_lower}!{suffix}");
                if !self.imports_by_name.contains_key(&alias_key) {
                    inserts.push((alias_key, *func));
                }
            }
        }
        for (key, func) in inserts {
            self.imports_by_name.insert(key, func);
        }

        let prefix = format!("{target_lower}!#");
        let mut ordinal_inserts = Vec::new();
        for (key, func) in &self.imports_by_ordinal {
            if let Some(suffix) = key.strip_prefix(&prefix) {
                let alias_key = format!("{alias_lower}!#{suffix}");
                if !self.imports_by_ordinal.contains_key(&alias_key) {
                    ordinal_inserts.push((alias_key, *func));
                }
            }
        }
        for (key, func) in ordinal_inserts {
            self.imports_by_ordinal.insert(key, func);
        }

        self.allow_virtual_module(&alias_lower);
    }

    pub fn register_import(&mut self, module: &str, name: &str, func: HostCall) {
        self.register_import_with_cleanup(module, name, func, 0);
    }

    pub fn register_import_stdcall(
        &mut self,
        module: &str,
        name: &str,
        stack_cleanup: u32,
        func: HostCall,
    ) {
        self.register_import_with_cleanup(module, name, func, stack_cleanup);
    }

    fn register_import_with_cleanup(
        &mut self,
        module: &str,
        name: &str,
        func: HostCall,
        stack_cleanup: u32,
    ) {
        self.imports_by_name.insert(
            import_key(module, name),
            HostFunction {
                func,
                stack_cleanup,
            },
        );
    }

    pub fn register_import_any(&mut self, name: &str, func: HostCall) {
        self.register_import_any_with_cleanup(name, func, 0);
    }

    pub fn register_import_any_stdcall(&mut self, name: &str, stack_cleanup: u32, func: HostCall) {
        self.register_import_any_with_cleanup(name, func, stack_cleanup);
    }

    fn register_import_any_with_cleanup(&mut self, name: &str, func: HostCall, stack_cleanup: u32) {
        self.imports_by_any.insert(
            name.to_ascii_lowercase(),
            HostFunction {
                func,
                stack_cleanup,
            },
        );
    }

    pub fn register_import_ordinal(&mut self, module: &str, ordinal: u16, func: HostCall) {
        self.register_import_ordinal_with_cleanup(module, ordinal, func, 0);
    }

    pub fn register_import_ordinal_stdcall(
        &mut self,
        module: &str,
        ordinal: u16,
        stack_cleanup: u32,
        func: HostCall,
    ) {
        self.register_import_ordinal_with_cleanup(module, ordinal, func, stack_cleanup);
    }

    fn register_import_ordinal_with_cleanup(
        &mut self,
        module: &str,
        ordinal: u16,
        func: HostCall,
        stack_cleanup: u32,
    ) {
        self.imports_by_ordinal.insert(
            import_ordinal_key(module, ordinal),
            HostFunction {
                func,
                stack_cleanup,
            },
        );
    }

    pub fn resolve_imports(&mut self, pe: &PeFile) -> Result<(), VmError> {
        self.resolve_imports_at(pe, self.base, true)
    }

    pub fn resolve_imports_at(
        &mut self,
        pe: &PeFile,
        base: u32,
        clear_existing: bool,
    ) -> Result<(), VmError> {
        if clear_existing {
            self.imports_by_iat.clear();
            self.imports_by_iat_name.clear();
        }
        let mut missing = Vec::new();
        for import in &pe.imports {
            let mut resolved = None;
            let mut resolved_addr = None;
            let label = if let Some(name) = &import.name {
                format!("{}!{}", import.module, name)
            } else if let Some(ordinal) = import.ordinal {
                format!("{}!#{}", import.module, ordinal)
            } else {
                format!("{}!<unknown>", import.module)
            };
            if let Some(name) = &import.name {
                if let Some(data_addr) = self.resolve_import_data(&import.module, name) {
                    let iat_addr = base + import.iat_rva;
                    let _ = self.write_u32(iat_addr, data_addr);
                    self.imports_by_iat_name.insert(iat_addr, label.clone());
                    continue;
                }
            }
            if let Some(name) = &import.name {
                if let Some(func) = self
                    .imports_by_name
                    .get(&import_key(&import.module, name))
                    .copied()
                {
                    resolved = Some(func);
                } else {
                    for alias in import_module_aliases(&import.module) {
                        if let Some(func) = self
                            .imports_by_name
                            .get(&import_key(alias, name))
                            .copied()
                        {
                            resolved = Some(func);
                            break;
                        }
                    }
                    if resolved.is_none() {
                        if let Some(func) =
                            self.imports_by_any.get(&name.to_ascii_lowercase()).copied()
                        {
                            resolved = Some(func);
                        }
                    }
                }
            } else if let Some(ordinal) = import.ordinal {
                if let Some(func) = self
                    .imports_by_ordinal
                    .get(&import_ordinal_key(&import.module, ordinal))
                    .copied()
                {
                    resolved = Some(func);
                } else {
                    for alias in import_module_aliases(&import.module) {
                        if let Some(func) = self
                            .imports_by_ordinal
                            .get(&import_ordinal_key(alias, ordinal))
                            .copied()
                        {
                            resolved = Some(func);
                            break;
                        }
                    }
                }
            }
            if resolved.is_none() {
                if let Some(handle) = self.module_handle_by_name(&import.module) {
                    if let Some(module) = self.module_by_handle(handle) {
                        if let Some(name) = &import.name {
                            if let Some(rva) = module.pe.export_rva(name) {
                                resolved_addr = Some(module.base.wrapping_add(rva));
                            }
                        } else if let Some(ordinal) = import.ordinal {
                            if let Some(symbol) =
                                module.pe.exports.iter().find(|sym| sym.ordinal == ordinal)
                            {
                                resolved_addr = Some(module.base.wrapping_add(symbol.rva));
                            }
                        }
                    }
                }
            }

            if let Some(func) = resolved {
                let addr = base + import.iat_rva;
                self.imports_by_iat.insert(addr, func);
                self.imports_by_iat_name.insert(addr, label.clone());
                // Ensure host-resolved IAT entries are self-referential so indirect calls
                // dispatch to the VM import handler instead of lingering RVAs or hint/name pointers.
                let _ = self.write_u32(addr, addr);
            } else if let Some(addr) = resolved_addr {
                let iat_addr = base + import.iat_rva;
                let _ = self.write_u32(iat_addr, addr);
                self.imports_by_iat_name.insert(iat_addr, label.clone());
            } else {
                missing.push(label.clone());
                if std::env::var("PE_VM_TRACE").is_ok() {
                    if let Some(name) = &import.name {
                        eprintln!("[pe_vm] Unresolved import: {}!{}", import.module, name);
                    } else if let Some(ordinal) = import.ordinal {
                        eprintln!("[pe_vm] Unresolved import: {}!#{}", import.module, ordinal);
                    }
                }
                let addr = base + import.iat_rva;
                self.imports_by_iat_name.insert(addr, label.clone());
                if let Ok(value) = self.read_u32(addr) {
                    if value != 0 {
                        self.imports_by_iat_name.insert(value, label);
                    }
                }
            }
        }
        if missing.is_empty() {
            Ok(())
        } else {
            Err(VmError::MissingImports(missing))
        }
    }

    pub(crate) fn resolve_dynamic_import(&mut self, name: &str) -> Option<u32> {
        let key = name.to_ascii_lowercase();
        if let Some(addr) = self.dynamic_imports.get(&key) {
            return Some(*addr);
        }
        let host = self.imports_by_any.get(&key).copied()?;
        let addr = self.dynamic_import_next;
        self.dynamic_import_next = self.dynamic_import_next.wrapping_add(4);
        self.imports_by_iat.insert(addr, host);
        self.imports_by_iat_name
            .insert(addr, format!("dynamic!{name}"));
        self.dynamic_imports.insert(key, addr);
        Some(addr)
    }

    pub(crate) fn resolve_dynamic_import_module(
        &mut self,
        module: &str,
        name: &str,
    ) -> Option<u32> {
        let key = import_key(module, name);
        if let Some(addr) = self.dynamic_imports.get(&key) {
            return Some(*addr);
        }
        let host = self.imports_by_name.get(&key).copied()?;
        let addr = self.dynamic_import_next;
        self.dynamic_import_next = self.dynamic_import_next.wrapping_add(4);
        self.imports_by_iat.insert(addr, host);
        self.imports_by_iat_name.insert(addr, key.clone());
        self.dynamic_imports.insert(key, addr);
        Some(addr)
    }

    fn resolve_import_data(&mut self, module: &str, name: &str) -> Option<u32> {
        let name_lower = name.to_ascii_lowercase();
        match name_lower.as_str() {
            "_commode" | "_fmode" | "_acmdln" | "_iob" | "_tzname" => {}
            _ => return None,
        }
        let key = format!("data:{}!{}", module.to_ascii_lowercase(), name_lower);
        if let Some(addr) = self.dynamic_imports.get(&key) {
            return Some(*addr);
        }
        let addr = match name_lower.as_str() {
            "_commode" | "_fmode" => self.alloc_bytes(&0u32.to_le_bytes(), 4).ok()?,
            "_acmdln" => {
                let line = self
                    .env_value("PE_VM_COMMAND_LINE")
                    .or_else(|| self.env_value("PE_VM_CMDLINE"))
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "pe_vm.exe".to_string());
                let mut bytes = line.into_bytes();
                bytes.push(0);
                let str_ptr = self.alloc_bytes(&bytes, 1).ok()?;
                self.alloc_bytes(&str_ptr.to_le_bytes(), 4).ok()?
            }
            "_iob" => {
                let base = self.default_temp_dir();
                let stdin_path = format!("{base}\\pe_vm_stdin");
                let stdout_path = format!("{base}\\pe_vm_stdout");
                let stderr_path = format!("{base}\\pe_vm_stderr");
                let stdin_handle = self
                    .file_open(&stdin_path, true, false, true, false)
                    .ok()
                    .unwrap_or(0);
                let stdout_handle = self
                    .file_open(&stdout_path, false, true, true, false)
                    .ok()
                    .unwrap_or(0);
                let stderr_handle = self
                    .file_open(&stderr_path, false, true, true, false)
                    .ok()
                    .unwrap_or(0);
                let struct_size = 32usize;
                let handle_offset = 16usize;
                let unget_offset = 20usize;
                let mut bytes = vec![0u8; struct_size * 3];
                for (idx, handle) in [stdin_handle, stdout_handle, stderr_handle]
                    .into_iter()
                    .enumerate()
                {
                    let base = idx * struct_size;
                    bytes[base + handle_offset..base + handle_offset + 4]
                        .copy_from_slice(&handle.to_le_bytes());
                    bytes[base + unget_offset..base + unget_offset + 4]
                        .copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
                }
                self.alloc_bytes(&bytes, 4).ok()?
            }
            "_tzname" => {
                let std = b"UTC\0";
                let dst = b"UTC\0";
                let std_ptr = self.alloc_bytes(std, 1).ok()?;
                let dst_ptr = self.alloc_bytes(dst, 1).ok()?;
                let mut array = Vec::new();
                array.extend_from_slice(&std_ptr.to_le_bytes());
                array.extend_from_slice(&dst_ptr.to_le_bytes());
                self.alloc_bytes(&array, 4).ok()?
            }
            "__initenv" => {
                let entries: Vec<(String, String)> =
                    self.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let mut ptrs = Vec::new();
                for (key, value) in entries {
                    let mut bytes = format!("{key}={value}").into_bytes();
                    bytes.push(0);
                    let ptr = self.alloc_bytes(&bytes, 1).ok()?;
                    ptrs.push(ptr);
                }
                ptrs.push(0);
                let mut array = Vec::with_capacity(ptrs.len() * 4);
                for ptr in ptrs {
                    array.extend_from_slice(&ptr.to_le_bytes());
                }
                let array_ptr = self.alloc_bytes(&array, 4).ok()?;
                self.alloc_bytes(&array_ptr.to_le_bytes(), 4).ok()?
            }
            "__winitenv" => {
                let entries: Vec<(String, String)> =
                    self.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let mut ptrs = Vec::new();
                for (key, value) in entries {
                    let mut utf16: Vec<u16> = format!("{key}={value}").encode_utf16().collect();
                    utf16.push(0);
                    let mut bytes = Vec::with_capacity(utf16.len() * 2);
                    for unit in utf16 {
                        bytes.extend_from_slice(&unit.to_le_bytes());
                    }
                    let ptr = self.alloc_bytes(&bytes, 2).ok()?;
                    ptrs.push(ptr);
                }
                ptrs.push(0);
                let mut array = Vec::with_capacity(ptrs.len() * 4);
                for ptr in ptrs {
                    array.extend_from_slice(&ptr.to_le_bytes());
                }
                let array_ptr = self.alloc_bytes(&array, 4).ok()?;
                self.alloc_bytes(&array_ptr.to_le_bytes(), 4).ok()?
            }
            _ => return None,
        };
        self.dynamic_imports.insert(key, addr);
        Some(addr)
    }

    pub(crate) fn try_call_import(&mut self, addr: u32, return_eip: u32) -> Result<bool, VmError> {
        if let Some(mut host) = self.imports_by_iat.get(&addr).copied() {
            let trace_imports = std::env::var("PE_VM_TRACE_IMPORTS").is_ok();
            let trace_stack = std::env::var("PE_VM_TRACE_IMPORTS_STACK").is_ok();
            let trace_allowed = trace_imports_range(return_eip);
            if trace_imports && trace_allowed {
                if let Some(name) = self.imports_by_iat_name.get(&addr) {
                    let caller = module_for_addr(self, return_eip)
                        .map(|module| module.name.as_str())
                        .unwrap_or("unknown");
                    eprintln!(
                        "[pe_vm] Import call: {name} tid=0x{tid:08X} addr=0x{addr:08X} next=0x{return_eip:08X} esp=0x{:08X} caller={caller}",
                        self.regs.esp,
                        tid = self.thread_id()
                    );
                }
            }
            if std::env::var("PE_VM_TRACE_STDCALL").is_ok() {
                if let Some(name) = self.imports_by_iat_name.get(&addr) {
                    trace_stdcall_cleanup(self, name, return_eip, host.stack_cleanup);
                }
            }
            if host.stack_cleanup > 0
                && std::env::var("PE_VM_IMPORT_CALLER_CLEANUP").is_ok()
                && decode_stack_cleanup(self, return_eip).is_some()
            {
                host.stack_cleanup = 0;
            }
            let esp_before = self.regs.esp;
            self.call_host(host, return_eip)?;
            if trace_stack && trace_allowed {
                let esp_after = self.regs.esp;
                let delta = esp_after.wrapping_sub(esp_before);
                let mismatch = delta != host.stack_cleanup;
                let ret_mismatch = self.regs.eip != return_eip;
                if mismatch || ret_mismatch {
                    if let Some(name) = self.imports_by_iat_name.get(&addr) {
                        eprintln!(
                            "[pe_vm] Import stack drift: {name} addr=0x{addr:08X} next=0x{return_eip:08X} esp_before=0x{esp_before:08X} esp_after=0x{esp_after:08X} delta=0x{delta:X} cleanup=0x{cleanup:X} ret=0x{ret:08X}",
                            cleanup = host.stack_cleanup,
                            ret = self.regs.eip
                        );
                    }
                }
            }
            if trace_imports && trace_allowed {
                if let Some(name) = self.imports_by_iat_name.get(&addr) {
                    let caller = module_for_addr(self, return_eip)
                        .map(|module| module.name.as_str())
                        .unwrap_or("unknown");
                    eprintln!(
                        "[pe_vm] Import return: {name} tid=0x{tid:08X} eax=0x{:08X} caller={caller}",
                        self.regs.eax,
                        tid = self.thread_id()
                    );
                }
            }
            Ok(true)
        } else {
            if std::env::var("PE_VM_TRACE").is_ok() {
                if let Some(name) = self.imports_by_iat_name.get(&addr) {
                    eprintln!(
                        "[pe_vm] Missing import call: {name} tid=0x{tid:08X} addr=0x{addr:08X}",
                        tid = self.thread_id()
                    );
                }
            }
            if std::env::var("PE_VM_ABORT_ON_MISSING_IMPORT").is_ok()
                && self.imports_by_iat_name.contains_key(&addr)
            {
                return Err(VmError::InvalidConfig("missing import"));
            }
            Ok(false)
        }
    }

    pub(crate) fn try_jump_import(&mut self, addr: u32) -> Result<bool, VmError> {
        if let Some(host) = self.imports_by_iat.get(&addr).copied() {
            let trace_imports = std::env::var("PE_VM_TRACE_IMPORTS").is_ok();
            let trace_allowed = trace_imports_range(self.regs.eip);
            if trace_imports && trace_allowed {
                if let Some(name) = self.imports_by_iat_name.get(&addr) {
                    eprintln!(
                        "[pe_vm] Import jmp: {name} tid=0x{tid:08X} addr=0x{addr:08X}",
                        tid = self.thread_id()
                    );
                }
            }
            self.call_host_tail(host)?;
            if trace_imports && trace_allowed {
                if let Some(name) = self.imports_by_iat_name.get(&addr) {
                    eprintln!(
                        "[pe_vm] Import jmp return: {name} tid=0x{tid:08X} eax=0x{:08X}",
                        self.regs.eax,
                        tid = self.thread_id()
                    );
                }
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

fn import_key(module: &str, name: &str) -> String {
    format!(
        "{}!{}",
        module.to_ascii_lowercase(),
        name.to_ascii_lowercase()
    )
}

fn import_ordinal_key(module: &str, ordinal: u16) -> String {
    format!("{}!#{}", module.to_ascii_lowercase(), ordinal)
}

pub(crate) fn import_module_aliases(module: &str) -> &'static [&'static str] {
    match module.to_ascii_lowercase().as_str() {
        "msvcr120.dll" | "msvcr120" => &["msvcr100.dll"],
        "msvcrt.dll" | "msvcrt" => &["msvcr100.dll", "msvcr40d.dll"],
        _ => &[],
    }
}

fn trace_imports_range(eip: u32) -> bool {
    use std::sync::OnceLock;
    static RANGE: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    let range = RANGE.get_or_init(|| {
        let raw = std::env::var("PE_VM_TRACE_IMPORTS_RANGE").ok()?;
        let mut parts = raw.split('-');
        let start = parse_u32(parts.next()?.trim())?;
        let end = parse_u32(parts.next().unwrap_or("").trim()).unwrap_or(start);
        Some((start.min(end), start.max(end)))
    });
    match *range {
        Some((start, end)) => eip >= start && eip <= end,
        None => true,
    }
}

fn parse_u32(value: &str) -> Option<u32> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    if let Some(hex) = value.strip_prefix("0x").or_else(|| value.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        value.parse::<u32>().ok()
    }
}

fn module_for_addr(vm: &Vm, addr: u32) -> Option<&crate::vm::state::LoadedModule> {
    vm.modules
        .iter()
        .find(|module| addr >= module.base && addr < module.base.saturating_add(module.size))
}

fn trace_stdcall_cleanup(vm: &Vm, name: &str, return_eip: u32, stack_cleanup: u32) {
    let caller_cleanup = decode_stack_cleanup(vm, return_eip);
    let inst = read_inst_bytes(vm, return_eip, 6);
    let mismatch = matches!(caller_cleanup, Some(caller) if caller > 0 && stack_cleanup > 0);
    let arg_guess = guess_arg_bytes(vm, return_eip);
    let cleanup_mismatch = matches!(arg_guess, Some(guess) if stack_cleanup > 0 && guess != stack_cleanup);
    if mismatch {
        eprintln!(
            "[pe_vm] stdcall mismatch: {name} cleanup=0x{stack_cleanup:X} caller=0x{:X} next=0x{return_eip:08X} inst={inst}",
            caller_cleanup.unwrap_or(0)
        );
        return;
    }
    if cleanup_mismatch {
        eprintln!(
            "[pe_vm] stdcall cleanup guess mismatch: {name} cleanup=0x{stack_cleanup:X} guess=0x{:X} next=0x{return_eip:08X} inst={inst}",
            arg_guess.unwrap_or(0)
        );
        return;
    }
    if std::env::var("PE_VM_TRACE_STDCALL_ALL").is_ok() {
        eprintln!(
            "[pe_vm] stdcall trace: {name} cleanup=0x{stack_cleanup:X} caller=0x{:X} next=0x{return_eip:08X} inst={inst}",
            caller_cleanup.unwrap_or(0)
        );
    }
}

fn decode_stack_cleanup(vm: &Vm, eip: u32) -> Option<u32> {
    let b0 = vm.read_u8(eip).ok()?;
    match b0 {
        0x83 => {
            let b1 = vm.read_u8(eip + 1).ok()?;
            if b1 == 0xC4 {
                let imm = vm.read_u8(eip + 2).ok()? as u32;
                Some(imm)
            } else {
                None
            }
        }
        0x81 => {
            let b1 = vm.read_u8(eip + 1).ok()?;
            if b1 == 0xC4 {
                let imm = vm.read_u32(eip + 2).ok()?;
                Some(imm)
            } else {
                None
            }
        }
        0x58..=0x5F => Some(4),
        _ => None,
    }
}

fn guess_arg_bytes(vm: &Vm, return_eip: u32) -> Option<u32> {
    let call_start = find_call_start(vm, return_eip)?;
    let mut cursor = call_start;
    let mut total: u32 = 0;
    for _ in 0..8 {
        if cursor == 0 {
            break;
        }
        let b0 = vm.read_u8(cursor.wrapping_sub(1)).ok()?;
        match b0 {
            0x50..=0x57 => {
                total = total.saturating_add(4);
                cursor = cursor.wrapping_sub(1);
            }
            0x6A => {
                total = total.saturating_add(4);
                cursor = cursor.wrapping_sub(2);
            }
            0x68 => {
                total = total.saturating_add(4);
                cursor = cursor.wrapping_sub(5);
            }
            _ => break,
        }
    }
    if total == 0 {
        None
    } else {
        Some(total)
    }
}

fn find_call_start(vm: &Vm, return_eip: u32) -> Option<u32> {
    if return_eip >= 5 {
        let b0 = vm.read_u8(return_eip.wrapping_sub(5)).ok()?;
        if b0 == 0xE8 {
            return Some(return_eip.wrapping_sub(5));
        }
    }
    if return_eip >= 6 {
        let b0 = vm.read_u8(return_eip.wrapping_sub(6)).ok()?;
        let b1 = vm.read_u8(return_eip.wrapping_sub(5)).ok()?;
        if b0 == 0xFF && (b1 & 0x38) == 0x10 {
            return Some(return_eip.wrapping_sub(6));
        }
    }
    None
}

fn read_inst_bytes(vm: &Vm, addr: u32, len: usize) -> String {
    let mut out = Vec::new();
    for i in 0..len {
        let byte = vm.read_u8(addr.wrapping_add(i as u32)).unwrap_or(0);
        out.push(format!("{byte:02X}"));
    }
    out.join(" ")
}
