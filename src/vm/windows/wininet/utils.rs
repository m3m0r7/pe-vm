//! Utility helpers for WinINet stubs.

use crate::vm::Vm;
use std::collections::HashMap;
use std::sync::OnceLock;

pub(super) fn read_optional_string(vm: &Vm, ptr: u32, len: u32) -> String {
    if ptr == 0 {
        return String::new();
    }
    if len == 0xFFFF_FFFF {
        return read_str_arg!(vm, ptr);
    }
    if len == 0 {
        return String::new();
    }
    let mut bytes = Vec::with_capacity(len as usize);
    for offset in 0..len {
        if let Ok(value) = vm.read_u8(ptr.wrapping_add(offset)) {
            if value == 0 {
                break;
            }
            bytes.push(value);
        }
    }
    String::from_utf8_lossy(&bytes).to_string()
}

pub(super) fn read_optional_bytes(vm: &Vm, ptr: u32, len: u32) -> Vec<u8> {
    if ptr == 0 || len == 0 {
        return Vec::new();
    }
    if len == u32::MAX {
        let mut bytes = Vec::new();
        let mut cursor = ptr;
        for _ in 0..0x10000 {
            let value = match vm.read_u8(cursor) {
                Ok(value) => value,
                Err(_) => break,
            };
            if value == 0 {
                break;
            }
            bytes.push(value);
            cursor = cursor.wrapping_add(1);
        }
        return bytes;
    }
    let len = len as usize;
    let mut bytes = Vec::with_capacity(len);
    for offset in 0..len {
        if let Ok(value) = vm.read_u8(ptr.wrapping_add(offset as u32)) {
            bytes.push(value);
        }
    }
    bytes
}

pub(super) fn parse_host(host: &str) -> (String, bool) {
    let trimmed = host.trim();
    let mut secure = false;
    let trimmed = if let Some(rest) = trimmed.strip_prefix("https://") {
        secure = true;
        rest
    } else {
        trimmed
    };
    let trimmed = trimmed.strip_prefix("http://").unwrap_or(trimmed);
    let trimmed = trimmed.trim_end_matches('/');
    (trimmed.to_string(), secure)
}

pub(super) fn network_redirect_host(vm: &Vm) -> Option<&str> {
    if let Some(host) = env_network_redirect_host() {
        return Some(host);
    }
    vm.config()
        .sandbox_config()
        .and_then(|sandbox| sandbox.network_redirect_host())
}

pub(super) fn network_host_override(vm: &Vm, host: &str) -> Option<String> {
    if let Some(override_host) = env_network_host_override(host) {
        return Some(override_host.to_string());
    }
    vm.config()
        .sandbox_config()
        .and_then(|sandbox| sandbox.network_host_override(host))
        .map(|value| value.to_string())
}

fn env_network_redirect_host() -> Option<&'static str> {
    static REDIRECT: OnceLock<Option<String>> = OnceLock::new();
    REDIRECT
        .get_or_init(|| std::env::var("PE_VM_NET_REDIRECT_HOST").ok())
        .as_deref()
}

fn env_network_host_override(host: &str) -> Option<&'static str> {
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    static OVERRIDES: OnceLock<HashMap<String, String>> = OnceLock::new();
    let overrides = OVERRIDES.get_or_init(parse_env_host_overrides);
    overrides.get(&host).map(String::as_str)
}

fn parse_env_host_overrides() -> HashMap<String, String> {
    let mut overrides = HashMap::new();
    let Ok(raw) = std::env::var("PE_VM_NET_HOSTS") else {
        return overrides;
    };
    let normalized = raw.replace(';', ",");
    for entry in normalized.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let Some((host, value)) = entry.split_once('=') else {
            continue;
        };
        let host = host.trim().to_ascii_lowercase();
        let value = value.trim();
        if host.is_empty() || value.is_empty() {
            continue;
        }
        overrides.insert(host, value.to_string());
    }
    overrides
}

pub(super) fn host_header_value(host: &str, port: u16, secure: bool) -> String {
    // Include port only when non-default for the chosen scheme.
    let is_default = (secure && port == 443) || (!secure && port == 80) || port == 0;
    if is_default {
        host.to_string()
    } else {
        format!("{host}:{port}")
    }
}

pub(super) fn ensure_host_header(headers: &str, host: &str) -> String {
    if host.is_empty() {
        return headers.to_string();
    }
    let mut out_lines = Vec::new();
    let mut host_set = false;
    for line in headers.split('\n') {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.to_ascii_lowercase().starts_with("host:") {
            let value = trimmed["host:".len()..].trim();
            if value.is_empty() && !host_set {
                out_lines.push(format!("Host: {host}"));
                host_set = true;
            } else {
                out_lines.push(trimmed.to_string());
                if !value.is_empty() {
                    host_set = true;
                }
            }
            continue;
        }
        if !trimmed.is_empty() {
            out_lines.push(trimmed.to_string());
        }
    }
    if !host_set {
        out_lines.push(format!("Host: {host}"));
    }
    let mut joined = out_lines.join("\r\n");
    if !joined.is_empty() {
        joined.push_str("\r\n");
    }
    joined
}

pub(super) fn ensure_cookie_header(headers: &str, cookie: &str) -> String {
    if cookie.is_empty() {
        return headers.to_string();
    }
    let mut out_lines = Vec::new();
    let mut cookie_set = false;
    for line in headers.split('\n') {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.to_ascii_lowercase().starts_with("cookie:") {
            out_lines.push(trimmed.to_string());
            cookie_set = true;
            continue;
        }
        if !trimmed.is_empty() {
            out_lines.push(trimmed.to_string());
        }
    }
    if !cookie_set {
        out_lines.push(format!("Cookie: {cookie}"));
    }
    let mut joined = out_lines.join("\r\n");
    if !joined.is_empty() {
        joined.push_str("\r\n");
    }
    joined
}

pub(super) fn sanitize_headers(headers: &str) -> String {
    let mut out_lines = Vec::new();
    for line in headers.split('\n') {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        if !trimmed
            .chars()
            .all(|ch| ch == '\t' || (ch as u32) >= 0x20 && (ch as u32) <= 0x7E)
        {
            continue;
        }
        let Some((name, _value)) = trimmed.split_once(':') else {
            continue;
        };
        if !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
        {
            continue;
        }
        out_lines.push(trimmed.to_string());
    }
    let mut joined = out_lines.join("\r\n");
    if !joined.is_empty() {
        joined.push_str("\r\n");
    }
    joined
}
