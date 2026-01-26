//! WinINet API entry points.

use crate::vm::Vm;

use super::client::send_http_request;
use super::store::{alloc_handle, cookie_header, remove_handle, store, update_cookies};
use super::trace::trace_net;
use super::types::{Connection, InternetHandle, Request, Session};
use super::utils::{
    ensure_cookie_header, ensure_host_header, host_header_value, network_host_override,
    network_redirect_host, parse_host, read_optional_bytes, read_optional_string, sanitize_headers,
};

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_INTERNET_NAME_NOT_RESOLVED: u32 = 12007;
const ERROR_INTERNET_CONNECTION_ABORTED: u32 = 12030;

const HTTP_QUERY_CONTENT_LENGTH: u32 = 5;
const HTTP_QUERY_STATUS_CODE: u32 = 19;
const HTTP_QUERY_RAW_HEADERS_CRLF: u32 = 22;
const HTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const INTERNET_FLAG_SECURE: u32 = 0x0080_0000;


pub(super) fn internet_open_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // InternetOpenA(hAgent, accessType, proxy, bypass, flags).
    let (agent_ptr,) = vm_args!(vm, stack_ptr; u32);
    let agent = read_wide_or_utf16le_str!(vm, agent_ptr);
    let handle = InternetHandle::Session(Session { user_agent: agent });
    alloc_handle(handle)
}

pub(super) fn internet_connect_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // InternetConnectA(hInternet, server, port, user, pass, service, flags, context).
    let (session_handle, server_ptr, port_arg) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let mut port = port_arg as u16;
    if std::env::var("PE_VM_TRACE").is_ok() && server_ptr != 0 {
        let mut raw = String::new();
        let mut ascii = String::new();
        for idx in 0..64u32 {
            let byte = vm.read_u8(server_ptr.wrapping_add(idx)).unwrap_or(0);
            if idx > 0 {
                raw.push(' ');
            }
            raw.push_str(&format!("{byte:02X}"));
            if (0x20..=0x7E).contains(&byte) {
                ascii.push(byte as char);
            } else {
                ascii.push('.');
            }
        }
        trace_net(&format!(
            "InternetConnectA server_ptr=0x{server_ptr:08X} raw={raw} ascii={ascii}"
        ));
    }
    let (mut server, mut secure_hint) = parse_host(&read_wide_or_utf16le_str!(vm, server_ptr));
    if port == 0 {
        if let Some((host, port_str)) = server.rsplit_once(':') {
            if let Ok(parsed) = port_str.parse::<u16>() {
                server = host.to_string();
                port = parsed;
            }
        }
    }
    if port == 443 {
        secure_hint = true;
    }
    if let Some(redirect) = network_redirect_host(vm) {
        let (mut redirect_host, redirect_secure) = parse_host(redirect);
        let mut redirect_port = None;
        if let Some((host, port_str)) = redirect_host.rsplit_once(':') {
            if let Ok(parsed) = port_str.parse::<u16>() {
                redirect_host = host.to_string();
                if parsed > 0 {
                    redirect_port = Some(parsed);
                }
            }
        }
        if !redirect_host.is_empty() {
            server = redirect_host;
            secure_hint = secure_hint || redirect_secure;
            port = redirect_port.unwrap_or(0);
        }
    }
    if server.is_empty() {
        vm.set_last_error(ERROR_INTERNET_NAME_NOT_RESOLVED);
        return 0;
    }
    if !vm.network_allowed(&server) {
        vm.set_last_error(ERROR_ACCESS_DENIED);
        return 0;
    }
    let user_agent = match store()
        .lock()
        .expect("wininet store")
        .handles
        .get(&session_handle)
    {
        Some(InternetHandle::Session(session)) => session.user_agent.clone(),
        _ => String::new(),
    };
    let handle = InternetHandle::Connection(Connection {
        host: server.clone(),
        port,
        user_agent,
        secure_hint,
    });
    trace_net(&format!("InternetConnectA host={server} port={port}"));
    alloc_handle(handle)
}

pub(super) fn http_open_request_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // HttpOpenRequestA(hConnect, verb, object, version, referrer, accept, flags, context).
    let (connection_handle, verb_ptr, object_ptr, _, _, _, flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE").is_ok() && object_ptr != 0 {
        let mut raw = String::new();
        let mut ascii = String::new();
        for idx in 0..64u32 {
            let byte = vm.read_u8(object_ptr.wrapping_add(idx)).unwrap_or(0);
            if idx > 0 {
                raw.push(' ');
            }
            raw.push_str(&format!("{byte:02X}"));
            if (0x20..=0x7E).contains(&byte) {
                ascii.push(byte as char);
            } else {
                ascii.push('.');
            }
        }
        trace_net(&format!(
            "HttpOpenRequestA object_ptr=0x{object_ptr:08X} raw={raw} ascii={ascii}"
        ));
    }
    let verb = read_wide_or_utf16le_str!(vm, verb_ptr);
    let object = read_wide_or_utf16le_str!(vm, object_ptr);
    let secure = (flags & INTERNET_FLAG_SECURE) != 0;
    let method = if verb.is_empty() {
        "GET".to_string()
    } else {
        verb
    };
    let path = if object.is_empty() {
        "/".to_string()
    } else if object.starts_with('/') {
        object
    } else {
        format!("/{object}")
    };
    trace_net(&format!("HttpOpenRequestA method={method} path={path}"));
    let handle = InternetHandle::Request(Request {
        connection: connection_handle,
        method,
        path,
        secure,
        response: None,
        cursor: 0,
    });
    alloc_handle(handle)
}

pub(super) fn http_send_request_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // HttpSendRequestA(hRequest, headers, headersLen, optional, optionalLen).
    let (request_handle, headers_ptr, headers_len, optional_ptr, optional_len) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_NET").is_ok() {
        trace_net(&format!(
            "HttpSendRequestA optional_ptr=0x{optional_ptr:08X} optional_len={optional_len}"
        ));
    }

    let headers = read_optional_string(vm, headers_ptr, headers_len);
    let body = read_optional_bytes(vm, optional_ptr, optional_len);

    let (method, path, host, port, user_agent, secure) = {
        let guard = store().lock().expect("wininet store");
        let Some(InternetHandle::Request(request)) = guard.handles.get(&request_handle) else {
            return 0;
        };
        let Some(InternetHandle::Connection(connection)) = guard.handles.get(&request.connection)
        else {
            return 0;
        };
        let mut secure = request.secure || connection.secure_hint;
        let mut port = connection.port;
        if port == 0 {
            port = if secure { 443 } else { 80 };
        } else if port == 443 {
            secure = true;
        }
        (
            request.method.clone(),
            request.path.clone(),
            connection.host.clone(),
            port,
            connection.user_agent.clone(),
            secure,
        )
    };

    if std::env::var("PE_VM_TRACE_NET").is_ok() {
        let preview = match std::str::from_utf8(&body) {
            Ok(text) if text.is_ascii() => text.to_string(),
            _ => format!("{} bytes (non-ascii)", body.len()),
        };
        trace_net(&format!(
            "HttpSendRequestA host={host} port={port} method={method} path={path} body_len={} body={preview}",
            body.len()
        ));
    }

    let (connect_host, connect_port, connect_secure) =
        resolve_connect_target(vm, &host, port, secure);
    if std::env::var("PE_VM_TRACE_NET").is_ok()
        && (connect_host != host || connect_port != port || connect_secure != secure)
    {
        trace_net(&format!(
            "HttpSendRequestA connect_host={connect_host} connect_port={connect_port} secure={connect_secure}"
        ));
    }

    let host_header = host_header_value(&host, port, secure);
    let headers = sanitize_headers(&headers);
    let headers = ensure_host_header(&headers, &host_header);
    let headers = if let Some(cookie) = cookie_header(&host) {
        ensure_cookie_header(&headers, &cookie)
    } else {
        headers
    };

    if !vm.network_allowed(&host) {
        vm.set_last_error(ERROR_ACCESS_DENIED);
        return 0;
    }

    let response = match send_http_request(
        &connect_host,
        connect_port,
        &method,
        &path,
        &user_agent,
        &headers,
        &body,
        connect_secure,
    ) {
        Ok(response) => response,
        Err(err) => {
            trace_net(&format!("HttpSendRequestA failed: {err}"));
            vm.set_last_error(ERROR_INTERNET_CONNECTION_ABORTED);
            return 0;
        }
    };

    update_cookies(&host, &response.headers);
    let mut guard = store().lock().expect("wininet store");
    if let Some(InternetHandle::Request(request)) = guard.handles.get_mut(&request_handle) {
        request.response = Some(response);
        request.cursor = 0;
        vm.set_last_error(0);
        1
    } else {
        0
    }
}
pub(super) fn http_query_info_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // HttpQueryInfoA(hRequest, infoLevel, buffer, bufferLen, index).
    let (request_handle, info_level, buffer, buffer_len_ptr, _index_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32);

    let response = {
        let guard = store().lock().expect("wininet store");
        match guard.handles.get(&request_handle) {
            Some(InternetHandle::Request(request)) => request.response.clone(),
            _ => None,
        }
    };
    let Some(response) = response else {
        return 0;
    };

    if buffer_len_ptr == 0 {
        return 0;
    }

    let info = info_level & 0xFFFF;
    let wants_number = (info_level & HTTP_QUERY_FLAG_NUMBER) != 0;
    if std::env::var("PE_VM_TRACE").is_ok() || std::env::var("PE_VM_TRACE_NET").is_ok() {
        let provided = vm.read_u32(buffer_len_ptr).unwrap_or(0);
        trace_net(&format!(
            "HttpQueryInfoA handle=0x{request_handle:08X} info=0x{info_level:08X} buf=0x{buffer:08X} len={provided}"
        ));
    }

    let (text, number) = match info {
        HTTP_QUERY_STATUS_CODE => (response.status.to_string(), response.status as u32),
        HTTP_QUERY_CONTENT_LENGTH => {
            let header_len = header_value(&response.raw_headers, "Content-Length")
                .and_then(|value| value.parse::<u32>().ok());
            if let Some(value) = header_len {
                (value.to_string(), value)
            } else {
                (response.body.len().to_string(), response.body.len() as u32)
            }
        }
        HTTP_QUERY_RAW_HEADERS_CRLF => (response.raw_headers.clone(), 0),
        _ => return 0,
    };

    if wants_number {
        let required = 4u32;
        let provided = vm.read_u32(buffer_len_ptr).unwrap_or(0);
        if provided < required {
            let _ = vm.write_u32(buffer_len_ptr, required);
            return 0;
        }
        if buffer == 0 {
            return 0;
        }
        let _ = vm.write_u32(buffer, number);
        let _ = vm.write_u32(buffer_len_ptr, required);
        return 1;
    }

    let mut bytes = text.into_bytes();
    if !bytes.ends_with(b"\r\n") && info == HTTP_QUERY_RAW_HEADERS_CRLF {
        bytes.extend_from_slice(b"\r\n");
    }
    bytes.push(0);
    let required = bytes.len() as u32;
    let provided = vm.read_u32(buffer_len_ptr).unwrap_or(0);
    if provided < required {
        let _ = vm.write_u32(buffer_len_ptr, required);
        return 0;
    }
    if buffer == 0 {
        return 0;
    }
    let _ = vm.write_bytes(buffer, &bytes);
    let _ = vm.write_u32(buffer_len_ptr, required);
    1
}

pub(super) fn internet_read_file(vm: &mut Vm, stack_ptr: u32) -> u32 {
    // InternetReadFile(hRequest, buffer, bytesToRead, bytesRead).
    let (request_handle, buffer, bytes_to_read, bytes_read_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let bytes_to_read = bytes_to_read as usize;
    if buffer == 0 || bytes_read_ptr == 0 {
        return 0;
    }

    let mut guard = store().lock().expect("wininet store");
    let Some(InternetHandle::Request(request)) = guard.handles.get_mut(&request_handle) else {
        return 0;
    };
    let Some(response) = request.response.as_ref() else {
        return 0;
    };

    let remaining = response.body.len().saturating_sub(request.cursor);
    let read_len = remaining.min(bytes_to_read);
    let start = request.cursor;
    let end = start + read_len;
    if read_len > 0 {
        let _ = vm.write_bytes(buffer, &response.body[start..end]);
    }
    request.cursor = end;
    let _ = vm.write_u32(bytes_read_ptr, read_len as u32);
    if std::env::var("PE_VM_TRACE_NET_READ").is_ok() {
        trace_net(&format!(
            "InternetReadFile handle=0x{request_handle:08X} to_read={bytes_to_read} read={read_len} cursor={}/{}",
            request.cursor,
            response.body.len()
        ));
    }
    1
}

pub(super) fn internet_set_option_a(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, option, buffer, buffer_len) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    let buffer_len = buffer_len as usize;
    if std::env::var("PE_VM_TRACE").is_ok() {
        let mut preview = String::new();
        if buffer != 0 && buffer_len > 0 {
            let len = buffer_len.min(64);
            let mut ascii = String::new();
            for idx in 0..len {
                let byte = vm.read_u8(buffer.wrapping_add(idx as u32)).unwrap_or(0);
                if (0x20..=0x7E).contains(&byte) {
                    ascii.push(byte as char);
                } else {
                    ascii.push('.');
                }
            }
            preview = ascii;
        }
        trace_net(&format!(
            "InternetSetOptionA handle=0x{handle:08X} option=0x{option:08X} len={buffer_len} preview={preview:?}"
        ));
    }
    1
}

fn header_value(raw_headers: &str, name: &str) -> Option<String> {
    for line in raw_headers.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case(name) {
            return Some(value.trim().to_string());
        }
    }
    None
}

pub(super) fn internet_close_handle(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle,) = vm_args!(vm, stack_ptr; u32);
    if handle == 0 {
        return 0;
    }
    remove_handle(handle) as u32
}

fn resolve_connect_target(vm: &Vm, host: &str, port: u16, secure: bool) -> (String, u16, bool) {
    let mut connect_host = host.to_string();
    let mut connect_port = port;
    let mut connect_secure = secure;
    if let Some(override_host) = network_host_override(vm, host) {
        let (mut override_host, override_secure) = parse_host(&override_host);
        let mut override_port = None;
        if let Some((host_part, port_str)) = override_host.rsplit_once(':') {
            if let Ok(parsed) = port_str.parse::<u16>() {
                override_host = host_part.to_string();
                if parsed > 0 {
                    override_port = Some(parsed);
                }
            }
        }
        if !override_host.is_empty() {
            connect_host = override_host;
            if let Some(port_override) = override_port {
                connect_port = port_override;
            }
            connect_secure = connect_secure || override_secure || connect_port == 443;
        }
    }
    (connect_host, connect_port, connect_secure)
}
