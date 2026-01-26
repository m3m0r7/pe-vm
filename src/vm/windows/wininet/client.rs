//! Minimal HTTP client used by WinINet stubs.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use flate2::read::{DeflateDecoder, GzDecoder, ZlibDecoder};
use native_tls::{HandshakeError, TlsConnector};

use super::trace::{log_http_request, log_http_response};
use super::types::Response;

#[allow(clippy::too_many_arguments)]
pub(crate) fn send_http_request(
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    user_agent: &str,
    headers: &str,
    body: &[u8],
    secure: bool,
) -> Result<Response, std::io::Error> {
    if secure {
        let tcp = connect_tcp(host, port)?;
        let connector = tls_connector()?;
        let tls = connector.connect(host, tcp).map_err(tls_handshake_error)?;
        send_request_over_stream(tls, host, port, method, path, user_agent, headers, body)
    } else {
        let tcp = connect_tcp(host, port)?;
        send_request_over_stream(tcp, host, port, method, path, user_agent, headers, body)
    }
}


fn connect_tcp(host: &str, port: u16) -> Result<TcpStream, std::io::Error> {
    let timeout = env_timeout_duration("PE_VM_INET_CONNECT_TIMEOUT_MS", "PE_VM_INET_TIMEOUT_MS");
    let stream = if let Some(timeout) = timeout {
        let mut addrs = (host, port).to_socket_addrs()?;
        let addr = addrs
            .next()
            .ok_or_else(|| std::io::Error::other("resolve failed"))?;
        TcpStream::connect_timeout(&addr, timeout)?
    } else {
        TcpStream::connect((host, port))?
    };
    apply_stream_timeouts(&stream);
    Ok(stream)
}

fn apply_stream_timeouts(stream: &TcpStream) {
    if let Some(timeout) = env_timeout_duration("PE_VM_INET_READ_TIMEOUT_MS", "PE_VM_INET_TIMEOUT_MS") {
        let _ = stream.set_read_timeout(Some(timeout));
    }
    if let Some(timeout) = env_timeout_duration("PE_VM_INET_WRITE_TIMEOUT_MS", "PE_VM_INET_TIMEOUT_MS") {
        let _ = stream.set_write_timeout(Some(timeout));
    }
}

fn env_timeout_duration(primary: &str, fallback: &str) -> Option<Duration> {
    env_timeout_ms(primary)
        .or_else(|| env_timeout_ms(fallback))
        .map(Duration::from_millis)
}

fn env_timeout_ms(name: &str) -> Option<u64> {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
}

#[allow(clippy::too_many_arguments)]
fn send_request_over_stream<S: Read + Write>(
    mut stream: S,
    host: &str,
    port: u16,
    method: &str,
    path: &str,
    user_agent: &str,
    headers: &str,
    body: &[u8],
) -> Result<Response, std::io::Error> {
    let mut request = String::new();
    request.push_str(&format!("{method} {path} HTTP/1.1\r\n"));
    if !has_header(headers, "host") {
        request.push_str(&format!("Host: {host}\r\n"));
    }
    if !has_header(headers, "connection") {
        request.push_str("Connection: close\r\n");
    }
    if !user_agent.is_empty() && !has_header(headers, "user-agent") {
        request.push_str(&format!("User-Agent: {user_agent}\r\n"));
    }
    if !headers.is_empty() {
        request.push_str(headers);
        if !headers.ends_with("\r\n") {
            request.push_str("\r\n");
        }
    }
    if !body.is_empty() && !headers.to_ascii_lowercase().contains("content-length") {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");

    log_http_request(host, port, &request, body);

    stream.write_all(request.as_bytes())?;
    if !body.is_empty() {
        stream.write_all(body)?;
    }

    let mut response_bytes = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => response_bytes.extend_from_slice(&buf[..n]),
            Err(err) if err.kind() == std::io::ErrorKind::ConnectionReset => {
                if response_bytes.is_empty() {
                    return Err(err);
                }
                break;
            }
            Err(err) => return Err(err),
        }
    }
    let response = parse_http_response(&response_bytes);
    log_http_response(response.status, &response.raw_headers, &response.body);
    Ok(response)
}

fn tls_connector() -> Result<TlsConnector, std::io::Error> {
    TlsConnector::new().map_err(tls_error)
}

fn tls_error(err: native_tls::Error) -> std::io::Error {
    std::io::Error::other(err)
}

fn tls_handshake_error(err: HandshakeError<TcpStream>) -> std::io::Error {
    match err {
        HandshakeError::Failure(inner) => tls_error(inner),
        HandshakeError::WouldBlock(_) => {
            std::io::Error::new(std::io::ErrorKind::WouldBlock, "tls handshake would block")
        }
    }
}

fn parse_http_response(bytes: &[u8]) -> Response {
    let (raw_headers, body) = split_headers(bytes);
    let header_text = String::from_utf8_lossy(raw_headers).to_string();
    let mut lines = header_text.lines();
    let status_line = lines.next().unwrap_or("");
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(0);
    let mut headers = Vec::new();
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            headers.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    let mut body_bytes = body.to_vec();
    if headers.iter().any(|(key, value)| {
        key.eq_ignore_ascii_case("transfer-encoding") && value.eq_ignore_ascii_case("chunked")
    }) {
        body_bytes = decode_chunked(&body_bytes);
    }
    body_bytes = decode_content_encoding(&headers, body_bytes);
    Response {
        status,
        body: body_bytes,
        raw_headers: header_text,
        headers,
    }
}

fn split_headers(bytes: &[u8]) -> (&[u8], &[u8]) {
    for idx in 0..bytes.len().saturating_sub(3) {
        if bytes[idx..].starts_with(b"\r\n\r\n") {
            return (&bytes[..idx], &bytes[idx + 4..]);
        }
    }
    (bytes, &[])
}

fn decode_chunked(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cursor = 0usize;
    while cursor < bytes.len() {
        let Some(line_end) = find_crlf(bytes, cursor) else {
            break;
        };
        let line = &bytes[cursor..line_end];
        let size_str = String::from_utf8_lossy(line).trim().to_string();
        let Ok(size) = usize::from_str_radix(size_str.split(';').next().unwrap_or("0"), 16) else {
            break;
        };
        cursor = line_end + 2;
        if size == 0 {
            break;
        }
        if cursor + size > bytes.len() {
            break;
        }
        out.extend_from_slice(&bytes[cursor..cursor + size]);
        cursor += size + 2;
    }
    out
}

fn decode_content_encoding(headers: &[(String, String)], body: Vec<u8>) -> Vec<u8> {
    let encoding = headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("content-encoding"))
        .map(|(_, value)| value.to_ascii_lowercase());
    let Some(encoding) = encoding else {
        return body;
    };
    let encoding = encoding
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    match encoding.as_str() {
        "gzip" => decode_gzip(&body).unwrap_or(body),
        "deflate" => decode_deflate(&body).unwrap_or(body),
        _ => body,
    }
}

fn decode_gzip(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = GzDecoder::new(bytes);
    read_all(&mut decoder)
}

fn decode_deflate(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(bytes);
    if let Some(out) = read_all(&mut decoder) {
        return Some(out);
    }
    let mut decoder = DeflateDecoder::new(bytes);
    read_all(&mut decoder)
}

fn read_all(reader: &mut dyn Read) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    reader.read_to_end(&mut out).ok().map(|_| out)
}

fn find_crlf(bytes: &[u8], start: usize) -> Option<usize> {
    let mut idx = start;
    while idx + 1 < bytes.len() {
        if bytes[idx] == b'\r' && bytes[idx + 1] == b'\n' {
            return Some(idx);
        }
        idx += 1;
    }
    None
}

fn has_header(headers: &str, name: &str) -> bool {
    let needle = format!("{name}:");
    headers
        .lines()
        .any(|line| line.trim_start().to_ascii_lowercase().starts_with(&needle))
}
