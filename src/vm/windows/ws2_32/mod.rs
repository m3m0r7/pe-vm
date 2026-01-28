//! WS2_32 Winsock stubs.

pub const DLL_NAME: &str = "WS2_32.dll";
const WSOCK32_NAME: &str = "WSOCK32.dll";

#[repr(u16)]
#[derive(Clone, Copy)]
enum Ws2Ord {
    Accept = 1,
    Bind = 2,
    CloseSocket = 3,
    Connect = 4,
    Htonl = 8,
    Htons = 9,
    IoctlSocket = 10,
    InetAddr = 11,
    InetNtoa = 12,
    Listen = 13,
    Recv = 16,
    Select = 18,
    Send = 19,
    SetSockOpt = 21,
    Shutdown = 22,
    Socket = 23,
    GetHostByAddr = 51,
    GetHostByName = 52,
    WsaGetLastError = 111,
    WsaSetLastError = 112,
    WsaStartup = 115,
    WsaCleanup = 116,
    WsAFdIsSet = 151,
}

#[repr(u16)]
#[derive(Clone, Copy)]
enum Wsock32Ord {
    Accept = 1,
    Bind = 2,
    CloseSocket = 3,
    Connect = 4,
    Htonl = 8,
    Htons = 9,
    InetAddr = 10,
    InetNtoa = 11,
    IoctlSocket = 12,
    Listen = 13,
    Recv = 16,
    Select = 18,
    Send = 19,
    SetSockOpt = 21,
    Shutdown = 22,
    Socket = 23,
    GetHostByAddr = 51,
    GetHostByName = 52,
    WsaGetLastError = 111,
    WsaSetLastError = 112,
    WsaStartup = 115,
    WsaCleanup = 116,
    WsAFdIsSet = 151,
}

mod constants;
mod events;
mod socket;
mod store;
mod trace;
mod util;

use crate::vm::Vm;
use constants::{AF_INET, SOCKET_ERROR, SOCK_STREAM, WSAEINVAL, WSAENOTSOCK, WSAEWOULDBLOCK, WSAHOST_NOT_FOUND};
use store::{set_last_error, set_socket_async, socket_state, with_socket_mut, SocketState};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs};
use util::{read_sockaddr_in, write_sockaddr_in};

// Registers Winsock exports used by imported ordinals and common entry points.
pub fn register(vm: &mut Vm) {
    register_ws2_32(vm);
    register_wsock32(vm);

    vm.register_import_stdcall(
        DLL_NAME,
        "WSAStartup",
        crate::vm::stdcall_args(2),
        socket::wsa_startup,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSACleanup",
        crate::vm::stdcall_args(0),
        socket::wsa_cleanup,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAGetLastError",
        crate::vm::stdcall_args(0),
        store::wsa_get_last_error,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSASetLastError",
        crate::vm::stdcall_args(1),
        store::wsa_set_last_error,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSACreateEvent",
        crate::vm::stdcall_args(0),
        events::wsa_create_event,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSACloseEvent",
        crate::vm::stdcall_args(1),
        events::wsa_close_event,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAEventSelect",
        crate::vm::stdcall_args(3),
        events::wsa_event_select,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAEnumNetworkEvents",
        crate::vm::stdcall_args(3),
        events::wsa_enum_network_events,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAWaitForMultipleEvents",
        crate::vm::stdcall_args(5),
        events::wsa_wait_for_multiple_events,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ioctlsocket",
        crate::vm::stdcall_args(3),
        socket::ioctlsocket,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "gethostbyaddr",
        crate::vm::stdcall_args(3),
        socket::gethostbyaddr,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "gethostbyname",
        crate::vm::stdcall_args(1),
        socket::gethostbyname,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "accept",
        crate::vm::stdcall_args(3),
        socket::accept,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "bind",
        crate::vm::stdcall_args(3),
        socket::bind,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "closesocket",
        crate::vm::stdcall_args(1),
        socket::closesocket,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "connect",
        crate::vm::stdcall_args(3),
        socket::connect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "listen",
        crate::vm::stdcall_args(2),
        socket::listen,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "recv",
        crate::vm::stdcall_args(4),
        socket::recv,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "send",
        crate::vm::stdcall_args(4),
        socket::send,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "select",
        crate::vm::stdcall_args(5),
        socket::select,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "setsockopt",
        crate::vm::stdcall_args(5),
        socket::setsockopt,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "socket",
        crate::vm::stdcall_args(3),
        socket::socket,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "inet_addr",
        crate::vm::stdcall_args(1),
        socket::inet_addr,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "htonl",
        crate::vm::stdcall_args(1),
        socket::htonl,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "htons",
        crate::vm::stdcall_args(1),
        socket::htons,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ntohl",
        crate::vm::stdcall_args(1),
        socket::ntohl,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "ntohs",
        crate::vm::stdcall_args(1),
        socket::ntohs,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAAccept",
        crate::vm::stdcall_args(5),
        wsa_accept,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAAsyncSelect",
        crate::vm::stdcall_args(4),
        wsa_async_select,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAConnect",
        crate::vm::stdcall_args(7),
        wsa_connect,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAHtonl",
        crate::vm::stdcall_args(3),
        wsa_htonl,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAHtons",
        crate::vm::stdcall_args(3),
        wsa_htons,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSAIoctl",
        crate::vm::stdcall_args(9),
        wsa_ioctl,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSANtohl",
        crate::vm::stdcall_args(3),
        wsa_ntohl,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSANtohs",
        crate::vm::stdcall_args(3),
        wsa_ntohs,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSARecv",
        crate::vm::stdcall_args(7),
        wsa_recv,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSARecvFrom",
        crate::vm::stdcall_args(9),
        wsa_recv_from,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSASend",
        crate::vm::stdcall_args(7),
        wsa_send,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSASendTo",
        crate::vm::stdcall_args(9),
        wsa_send_to,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "WSASocketW",
        crate::vm::stdcall_args(6),
        wsa_socket_w,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "__WSAFDIsSet",
        crate::vm::stdcall_args(2),
        wsa_fd_is_set,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "getsockopt",
        crate::vm::stdcall_args(5),
        get_sock_opt,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "getsockname",
        crate::vm::stdcall_args(3),
        get_sock_name,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "getpeername",
        crate::vm::stdcall_args(3),
        get_peer_name,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "gethostname",
        crate::vm::stdcall_args(2),
        get_host_name,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "getaddrinfo",
        crate::vm::stdcall_args(4),
        get_addr_info,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "freeaddrinfo",
        crate::vm::stdcall_args(1),
        free_addr_info,
    );
    vm.register_import_stdcall(
        DLL_NAME,
        "getnameinfo",
        crate::vm::stdcall_args(7),
        get_name_info,
    );
}

fn register_ws2_32(vm: &mut Vm) {
    let dll = DLL_NAME;
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Accept as u16,
        crate::vm::stdcall_args(3),
        socket::accept,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Bind as u16,
        crate::vm::stdcall_args(3),
        socket::bind,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::CloseSocket as u16,
        crate::vm::stdcall_args(1),
        socket::closesocket,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Connect as u16,
        crate::vm::stdcall_args(3),
        socket::connect,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Htonl as u16,
        crate::vm::stdcall_args(1),
        socket::htonl,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Htons as u16,
        crate::vm::stdcall_args(1),
        socket::htons,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::IoctlSocket as u16,
        crate::vm::stdcall_args(3),
        socket::ioctlsocket,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::InetAddr as u16,
        crate::vm::stdcall_args(1),
        socket::inet_addr,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::InetNtoa as u16,
        crate::vm::stdcall_args(1),
        socket::inet_ntoa,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Listen as u16,
        crate::vm::stdcall_args(2),
        socket::listen,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Recv as u16,
        crate::vm::stdcall_args(4),
        socket::recv,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Select as u16,
        crate::vm::stdcall_args(5),
        socket::select,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Send as u16,
        crate::vm::stdcall_args(4),
        socket::send,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::SetSockOpt as u16,
        crate::vm::stdcall_args(5),
        socket::setsockopt,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Shutdown as u16,
        crate::vm::stdcall_args(2),
        socket::shutdown,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::Socket as u16,
        crate::vm::stdcall_args(3),
        socket::socket,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::GetHostByAddr as u16,
        crate::vm::stdcall_args(3),
        socket::gethostbyaddr,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::GetHostByName as u16,
        crate::vm::stdcall_args(1),
        socket::gethostbyname,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::WsaGetLastError as u16,
        crate::vm::stdcall_args(0),
        store::wsa_get_last_error,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::WsaSetLastError as u16,
        crate::vm::stdcall_args(1),
        store::wsa_set_last_error,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::WsaStartup as u16,
        crate::vm::stdcall_args(2),
        socket::wsa_startup,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::WsaCleanup as u16,
        crate::vm::stdcall_args(0),
        socket::wsa_cleanup,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Ws2Ord::WsAFdIsSet as u16,
        crate::vm::stdcall_args(2),
        events::wsafd_is_set,
    );
}

fn register_wsock32(vm: &mut Vm) {
    let dll = WSOCK32_NAME;
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Accept as u16,
        crate::vm::stdcall_args(3),
        socket::accept,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Bind as u16,
        crate::vm::stdcall_args(3),
        socket::bind,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::CloseSocket as u16,
        crate::vm::stdcall_args(1),
        socket::closesocket,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Connect as u16,
        crate::vm::stdcall_args(3),
        socket::connect,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Htonl as u16,
        crate::vm::stdcall_args(1),
        socket::htonl,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Htons as u16,
        crate::vm::stdcall_args(1),
        socket::htons,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::InetAddr as u16,
        crate::vm::stdcall_args(1),
        socket::inet_addr,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::InetNtoa as u16,
        crate::vm::stdcall_args(1),
        socket::inet_ntoa,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::IoctlSocket as u16,
        crate::vm::stdcall_args(3),
        socket::ioctlsocket,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Listen as u16,
        crate::vm::stdcall_args(2),
        socket::listen,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Recv as u16,
        crate::vm::stdcall_args(4),
        socket::recv,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Select as u16,
        crate::vm::stdcall_args(5),
        socket::select,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Send as u16,
        crate::vm::stdcall_args(4),
        socket::send,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::SetSockOpt as u16,
        crate::vm::stdcall_args(5),
        socket::setsockopt,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Shutdown as u16,
        crate::vm::stdcall_args(2),
        socket::shutdown,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::Socket as u16,
        crate::vm::stdcall_args(3),
        socket::socket,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::GetHostByAddr as u16,
        crate::vm::stdcall_args(3),
        socket::gethostbyaddr,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::GetHostByName as u16,
        crate::vm::stdcall_args(1),
        socket::gethostbyname,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::WsaGetLastError as u16,
        crate::vm::stdcall_args(0),
        store::wsa_get_last_error,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::WsaSetLastError as u16,
        crate::vm::stdcall_args(1),
        store::wsa_set_last_error,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::WsaStartup as u16,
        crate::vm::stdcall_args(2),
        socket::wsa_startup,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::WsaCleanup as u16,
        crate::vm::stdcall_args(0),
        socket::wsa_cleanup,
    );
    vm.register_import_ordinal_stdcall(
        dll,
        Wsock32Ord::WsAFdIsSet as u16,
        crate::vm::stdcall_args(2),
        events::wsafd_is_set,
    );
}

fn wsa_accept(vm: &mut Vm, stack_ptr: u32) -> u32 {
    socket::accept(vm, stack_ptr)
}

fn wsa_async_select(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (socket, hwnd, msg, events) = vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if socket_state(socket).is_none() {
        set_last_error(WSAENOTSOCK);
        return SOCKET_ERROR;
    }
    if !set_socket_async(socket, hwnd, msg, events) {
        set_last_error(WSAENOTSOCK);
        return SOCKET_ERROR;
    }
    if events != 0 {
        let _ = with_socket_mut(socket, |info| match &info.state {
            SocketState::Udp(socket) => socket.set_nonblocking(true).is_ok(),
            SocketState::TcpStream(stream) => stream.set_nonblocking(true).is_ok(),
            SocketState::TcpListener(listener) => listener.set_nonblocking(true).is_ok(),
            SocketState::PendingTcp { .. } => true,
        });
    }
    set_last_error(0);
    0
}

fn wsa_connect(vm: &mut Vm, stack_ptr: u32) -> u32 {
    socket::connect(vm, stack_ptr)
}

fn wsa_htonl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, value, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let converted = value.to_be();
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, converted);
    }
    0
}

fn wsa_htons(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, value, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let converted = (value as u16).to_be() as u32;
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, converted);
    }
    0
}

fn wsa_ntohl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, value, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let converted = value.to_be();
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, converted);
    }
    0
}

fn wsa_ntohs(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, value, out_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    let converted = (value as u16).to_be() as u32;
    if out_ptr != 0 {
        let _ = vm.write_u32(out_ptr, converted);
    }
    0
}

fn wsa_ioctl(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, _code, _in_ptr, _in_len, _out_ptr, _out_len, bytes_ptr, _ovl, _cb) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32);
    if bytes_ptr != 0 {
        let _ = vm.write_u32(bytes_ptr, 0);
    }
    0
}

fn wsa_recv(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buffers_ptr, buffer_count, bytes_ptr, _flags_ptr, _ovl, _cb) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    if buffers_ptr == 0 || buffer_count == 0 {
        set_last_error(WSAEINVAL);
        return SOCKET_ERROR;
    }
    let (buf_ptr, len) = match read_wsabuf(vm, buffers_ptr) {
        Some(value) => value,
        None => {
            set_last_error(WSAEINVAL);
            return SOCKET_ERROR;
        }
    };
    if len == 0 {
        if bytes_ptr != 0 {
            let _ = vm.write_u32(bytes_ptr, 0);
        }
        set_last_error(0);
        return 0;
    }
    let mut buffer = vec![0u8; len as usize];
    let state = socket_state(handle);
    let Some(state) = state else {
        set_last_error(WSAENOTSOCK);
        return SOCKET_ERROR;
    };
    let result = match state {
        SocketState::Udp(socket) => socket.recv(&mut buffer),
        SocketState::TcpStream(stream) => {
            let mut stream_ref = stream.as_ref();
            stream_ref.read(&mut buffer)
        }
        _ => {
            set_last_error(WSAENOTSOCK);
            return SOCKET_ERROR;
        }
    };
    match result {
        Ok(received) => {
            if buf_ptr != 0 {
                for (offset, byte) in buffer[..received].iter().enumerate() {
                    let _ = vm.write_u8(buf_ptr.wrapping_add(offset as u32), *byte);
                }
            }
            if bytes_ptr != 0 {
                let _ = vm.write_u32(bytes_ptr, received as u32);
            }
            set_last_error(0);
            0
        }
        Err(err) => {
            if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) {
                set_last_error(WSAEWOULDBLOCK);
                if bytes_ptr != 0 {
                    let _ = vm.write_u32(bytes_ptr, 0);
                }
                0
            } else {
                set_last_error(WSAEINVAL);
                SOCKET_ERROR
            }
        }
    }
}

fn wsa_recv_from(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _buffers_ptr, _buffer_count, _bytes_ptr, _flags_ptr, _from_ptr, _from_len_ptr, _ovl, _cb) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32);
    wsa_recv(vm, stack_ptr)
}

fn wsa_send(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (handle, buffers_ptr, buffer_count, bytes_ptr, _flags, _ovl, _cb) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    if buffers_ptr == 0 || buffer_count == 0 {
        set_last_error(WSAEINVAL);
        return SOCKET_ERROR;
    }
    let (buf_ptr, len) = match read_wsabuf(vm, buffers_ptr) {
        Some(value) => value,
        None => {
            set_last_error(WSAEINVAL);
            return SOCKET_ERROR;
        }
    };
    if len == 0 {
        if bytes_ptr != 0 {
            let _ = vm.write_u32(bytes_ptr, 0);
        }
        set_last_error(0);
        return 0;
    }
    let mut buffer = vec![0u8; len as usize];
    if buf_ptr != 0 {
        for idx in 0..len as usize {
            buffer[idx] = vm.read_u8(buf_ptr.wrapping_add(idx as u32)).unwrap_or(0);
        }
    }
    let state = socket_state(handle);
    let Some(state) = state else {
        set_last_error(WSAENOTSOCK);
        return SOCKET_ERROR;
    };
    let result = match state {
        SocketState::Udp(socket) => socket.send(&buffer),
        SocketState::TcpStream(stream) => {
            let mut stream_ref = stream.as_ref();
            stream_ref.write(&buffer)
        }
        _ => {
            set_last_error(WSAENOTSOCK);
            return SOCKET_ERROR;
        }
    };
    match result {
        Ok(sent) => {
            if bytes_ptr != 0 {
                let _ = vm.write_u32(bytes_ptr, sent as u32);
            }
            set_last_error(0);
            0
        }
        Err(err) => {
            if matches!(err.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) {
                set_last_error(WSAEWOULDBLOCK);
                if bytes_ptr != 0 {
                    let _ = vm.write_u32(bytes_ptr, 0);
                }
                0
            } else {
                set_last_error(WSAEINVAL);
                SOCKET_ERROR
            }
        }
    }
}

fn wsa_send_to(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_handle, _buffers_ptr, _buffer_count, _bytes_ptr, _flags_ptr, _to_ptr, _to_len, _ovl, _cb) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32, u32, u32);
    wsa_send(vm, stack_ptr)
}

fn wsa_socket_w(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (af, sock_type, protocol, _info, _group, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32);
    let temp_stack = vm.stack_top.wrapping_sub(16);
    let _ = vm.write_u32(temp_stack + 4, af);
    let _ = vm.write_u32(temp_stack + 8, sock_type);
    let _ = vm.write_u32(temp_stack + 12, protocol);
    socket::socket(vm, temp_stack)
}

fn wsa_fd_is_set(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (socket, set_ptr) = vm_args!(vm, stack_ptr; u32, u32);
    if set_ptr == 0 {
        return 0;
    }
    let count = util::read_fd_count(vm, set_ptr);
    for idx in 0..count {
        let entry = vm.read_u32(set_ptr + 4 + idx * 4).unwrap_or(0);
        if entry == socket {
            return 1;
        }
    }
    0
}

fn get_sock_opt(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_socket, _level, _opt, _val_ptr, len_ptr) =
        vm_args!(_vm, _stack_ptr; u32, u32, u32, u32, u32);
    if len_ptr != 0 {
        let _ = _vm.write_u32(len_ptr, 0);
    }
    0
}

fn get_sock_name(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, addr_ptr, len_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if addr_ptr != 0 {
        let _ = vm.memset(addr_ptr, 0, 16);
    }
    if len_ptr != 0 {
        let _ = vm.write_u32(len_ptr, 16);
    }
    0
}

fn get_peer_name(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (_socket, addr_ptr, len_ptr) = vm_args!(vm, stack_ptr; u32, u32, u32);
    if addr_ptr != 0 {
        let _ = vm.memset(addr_ptr, 0, 16);
    }
    if len_ptr != 0 {
        let _ = vm.write_u32(len_ptr, 16);
    }
    0
}

fn get_host_name(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (name_ptr, name_len) = vm_args!(vm, stack_ptr; u32, u32);
    if name_ptr == 0 || name_len == 0 {
        return SOCKET_ERROR;
    }
    let name = b"localhost\0";
    let mut bytes = name.to_vec();
    if bytes.len() > name_len as usize {
        bytes.truncate(name_len.saturating_sub(1) as usize);
        bytes.push(0);
    }
    let _ = vm.write_bytes(name_ptr, &bytes);
    0
}

fn get_addr_info(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (node_ptr, service_ptr, hints_ptr, result_ptr) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32);
    if result_ptr == 0 {
        set_last_error(WSAEINVAL);
        return WSAEINVAL;
    }
    let node = if node_ptr == 0 {
        String::new()
    } else {
        read_wide_or_utf16le_str!(vm, node_ptr)
    };
    let service = if service_ptr == 0 {
        String::new()
    } else {
        read_wide_or_utf16le_str!(vm, service_ptr)
    };
    let host = if node.trim().is_empty() {
        "localhost".to_string()
    } else {
        node
    };
    let port = service.trim().parse::<u16>().unwrap_or(0);

    let Some(ip) = resolve_ipv4(vm, &host) else {
        let _ = vm.write_u32(result_ptr, 0);
        set_last_error(WSAHOST_NOT_FOUND);
        return WSAHOST_NOT_FOUND;
    };

    let sock_ptr = match vm.alloc_bytes(&vec![0u8; 16], 4) {
        Ok(ptr) => ptr,
        Err(_) => {
            set_last_error(WSAEINVAL);
            return WSAEINVAL;
        }
    };
    let _ = write_sockaddr_in(vm, sock_ptr, &ip, port);

    let canon_ptr = if host.is_empty() {
        0
    } else {
        alloc_c_string(vm, &host)
    };

    let ai_ptr = match vm.alloc_bytes(&vec![0u8; 32], 4) {
        Ok(ptr) => ptr,
        Err(_) => {
            set_last_error(WSAEINVAL);
            return WSAEINVAL;
        }
    };
    let family = if hints_ptr != 0 {
        vm.read_u32(hints_ptr + 4).unwrap_or(AF_INET as u32)
    } else {
        AF_INET as u32
    };
    let socktype = if hints_ptr != 0 {
        vm.read_u32(hints_ptr + 8).unwrap_or(SOCK_STREAM)
    } else {
        SOCK_STREAM
    };
    let protocol = if hints_ptr != 0 {
        vm.read_u32(hints_ptr + 12).unwrap_or(0)
    } else {
        0
    };
    let _ = vm.write_u32(ai_ptr + 0, 0); // ai_flags
    let _ = vm.write_u32(ai_ptr + 4, family);
    let _ = vm.write_u32(ai_ptr + 8, socktype);
    let _ = vm.write_u32(ai_ptr + 12, protocol);
    let _ = vm.write_u32(ai_ptr + 16, 16); // ai_addrlen
    let _ = vm.write_u32(ai_ptr + 20, canon_ptr);
    let _ = vm.write_u32(ai_ptr + 24, sock_ptr);
    let _ = vm.write_u32(ai_ptr + 28, 0); // ai_next

    let _ = vm.write_u32(result_ptr, ai_ptr);
    set_last_error(0);
    0
}

fn free_addr_info(_vm: &mut Vm, _stack_ptr: u32) -> u32 {
    let (_ptr,) = vm_args!(_vm, _stack_ptr; u32);
    0
}

fn get_name_info(vm: &mut Vm, stack_ptr: u32) -> u32 {
    let (addr_ptr, _addrlen, host_ptr, host_len, serv_ptr, serv_len, _flags) =
        vm_args!(vm, stack_ptr; u32, u32, u32, u32, u32, u32, u32);
    let Some((host, port_be)) = read_sockaddr_in(vm, addr_ptr) else {
        set_last_error(WSAEINVAL);
        return WSAEINVAL;
    };
    let port = u16::from_be(port_be);
    if host_ptr != 0 && host_len > 0 {
        write_c_string(vm, host_ptr, host_len as usize, &host);
    }
    if serv_ptr != 0 && serv_len > 0 {
        write_c_string(vm, serv_ptr, serv_len as usize, &format!("{port}"));
    }
    set_last_error(0);
    0
}

fn resolve_ipv4(vm: &Vm, host: &str) -> Option<Ipv4Addr> {
    let target = vm
        .config()
        .sandbox_config()
        .and_then(|sandbox| sandbox.network_redirect_host())
        .unwrap_or(host);
    if let Ok(ip) = target.parse::<Ipv4Addr>() {
        return Some(ip);
    }
    if target.eq_ignore_ascii_case("localhost") {
        return Some(Ipv4Addr::new(127, 0, 0, 1));
    }
    let addrs = (target, 0).to_socket_addrs().ok()?;
    for addr in addrs {
        if let SocketAddr::V4(v4) = addr {
            return Some(*v4.ip());
        }
    }
    None
}

fn alloc_c_string(vm: &mut Vm, value: &str) -> u32 {
    let mut bytes = value.as_bytes().to_vec();
    bytes.push(0);
    vm.alloc_bytes(&bytes, 1).unwrap_or(0)
}

fn write_c_string(vm: &mut Vm, ptr: u32, max_len: usize, value: &str) {
    if ptr == 0 || max_len == 0 {
        return;
    }
    let mut bytes = value.as_bytes().to_vec();
    if bytes.len() >= max_len {
        bytes.truncate(max_len.saturating_sub(1));
    }
    bytes.push(0);
    let _ = vm.write_bytes(ptr, &bytes);
}

fn read_wsabuf(vm: &Vm, ptr: u32) -> Option<(u32, u32)> {
    if ptr == 0 {
        return None;
    }
    let len = vm.read_u32(ptr).ok()?;
    let buf = vm.read_u32(ptr + 4).ok()?;
    Some((buf, len))
}
