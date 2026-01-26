//! WinINet handle store.

use std::sync::{Mutex, OnceLock};

use super::types::{InternetHandle, WinInetStore};

const HANDLE_BASE: u32 = 0x7100_0000;

pub(super) fn store() -> &'static Mutex<WinInetStore> {
    static STORE: OnceLock<Mutex<WinInetStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(WinInetStore {
            next_handle: HANDLE_BASE,
            ..WinInetStore::default()
        })
    })
}

pub(super) fn alloc_handle(handle: InternetHandle) -> u32 {
    let mut guard = store().lock().expect("wininet store");
    if guard.next_handle == 0 {
        guard.next_handle = HANDLE_BASE;
    }
    let handle_id = guard.next_handle;
    guard.next_handle = guard.next_handle.wrapping_add(1);
    guard.handles.insert(handle_id, handle);
    handle_id
}

pub(super) fn remove_handle(handle_id: u32) -> bool {
    let mut guard = store().lock().expect("wininet store");
    guard.handles.remove(&handle_id).is_some()
}

pub(super) fn update_cookies(host: &str, headers: &[(String, String)]) {
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() {
        return;
    }
    let mut updates = Vec::new();
    for (key, value) in headers {
        if !key.eq_ignore_ascii_case("set-cookie") {
            continue;
        }
        let pair = value.split(';').next().unwrap_or("").trim();
        let Some((name, val)) = pair.split_once('=') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        updates.push((name.to_string(), val.trim().to_string()));
    }
    if updates.is_empty() {
        return;
    }
    let mut guard = store().lock().expect("wininet store");
    let entry = guard.cookies.entry(host.clone()).or_default();
    for (name, value) in updates {
        entry.insert(name.clone(), value.clone());
        if std::env::var("PE_VM_TRACE_NET").is_ok() || std::env::var("PE_VM_TRACE").is_ok() {
            eprintln!("[pe_vm] WinInet Set-Cookie host={host} {name}={value}");
        }
    }
}

pub(super) fn cookie_header(host: &str) -> Option<String> {
    let host = host.trim().to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    let guard = store().lock().expect("wininet store");
    let cookies = guard.cookies.get(&host)?;
    if cookies.is_empty() {
        return None;
    }
    let mut pairs = Vec::with_capacity(cookies.len());
    for (name, value) in cookies {
        pairs.push(format!("{name}={value}"));
    }
    Some(pairs.join("; "))
}
