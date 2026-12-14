//! N46: TCP, the seam of the corlib's `System.Net.Socket`. `std::net` does the
//! work; a handle is a leaked `Arc`, of which each call takes its own count, so
//! that one thread may close what another waits on.

use std::io::{Error, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::Arc;

enum Sock {
    Listens(TcpListener),
    Talks(TcpStream),
}

/// The number of upstream's `SocketError` (its POSIX values, which are
/// Linux's, on every system).
fn code(e: &Error) -> i32 {
    match e.kind() {
        ErrorKind::Interrupted => 4,
        ErrorKind::WouldBlock => 11,
        ErrorKind::PermissionDenied => 13,
        ErrorKind::InvalidInput => 22,
        ErrorKind::AddrInUse => 98,
        ErrorKind::AddrNotAvailable => 99,
        ErrorKind::NetworkDown => 100,
        ErrorKind::NetworkUnreachable => 101,
        ErrorKind::ConnectionAborted => 103,
        ErrorKind::ConnectionReset => 104,
        ErrorKind::NotConnected => 107,
        ErrorKind::BrokenPipe => 108,
        ErrorKind::TimedOut => 110,
        ErrorKind::ConnectionRefused => 111,
        ErrorKind::HostUnreachable => 113,
        _ => match e.raw_os_error() {
            Some(n) if n > 0 => n,
            _ => 22,
        },
    }
}

fn sock(h: i64) -> Option<Arc<Sock>> {
    if h <= 0 {
        return None;
    }
    let p = h as *const Sock;
    unsafe {
        Arc::increment_strong_count(p);
        Some(Arc::from_raw(p))
    }
}

fn kept(made: std::io::Result<Sock>) -> i64 {
    match made {
        Ok(s) => Arc::into_raw(Arc::new(s)) as i64,
        Err(e) => -i64::from(code(&e)),
    }
}

/// The four bytes of an address (of one of IPv6 that is not one of IPv4:
/// zeros) and its port.
unsafe fn say(addr: SocketAddr, ip: *mut u8, port: *mut i32) {
    let four = match addr.ip() {
        IpAddr::V4(a) => a.octets(),
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or([0; 4], |a| a.octets()),
    };
    unsafe {
        if !ip.is_null() {
            core::ptr::copy_nonoverlapping(four.as_ptr(), ip, 4);
        }
        if !port.is_null() {
            *port = i32::from(addr.port());
        }
    }
}

/// Wait for callers at `port` (0: any free one) of the address of `ip_len`
/// bytes, 4 or 16. A handle, or an error's number below zero.
///
/// # Safety
/// `ip` must have `ip_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_socket_listen(ip: *const u8, ip_len: i32, port: i32) -> i64 {
    let Ok(port) = u16::try_from(port) else { return -22 };
    let ip: IpAddr = match ip_len {
        4 => Ipv4Addr::from(unsafe { *(ip as *const [u8; 4]) }).into(),
        16 => Ipv6Addr::from(unsafe { *(ip as *const [u8; 16]) }).into(),
        _ => return -22,
    };
    kept(TcpListener::bind((ip, port)).map(Sock::Listens))
}

/// Call `host`; what it was found at goes to `ip` (four bytes).
///
/// # Safety
/// `host` must have `len` readable bytes, `ip` four that can be written, or be
/// null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_socket_connect(host: *const u8, len: i32, port: i32, ip: *mut u8) -> i64 {
    let Ok(port) = u16::try_from(port) else { return -22 };
    if host.is_null() || len <= 0 {
        return -22;
    }
    let Ok(host) = core::str::from_utf8(unsafe { core::slice::from_raw_parts(host, len as usize) }) else { return -22 };
    let Ok(found) = (host, port).to_socket_addrs() else { return -113 };
    // (Upstream looks for an address of IPv4 only.)
    let (mut all, other): (Vec<_>, Vec<_>) = found.partition(SocketAddr::is_ipv4);
    all.extend(other);
    let Some(first) = all.first() else { return -113 };
    unsafe { say(*first, ip, core::ptr::null_mut()) };
    kept(TcpStream::connect(&all[..]).map(Sock::Talks))
}

/// The next caller.
///
/// # Safety
/// `h` must be a handle of these functions, not freed; `ip` four bytes and
/// `port` one number that can be written, or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_socket_accept(h: i64, ip: *mut u8, port: *mut i32) -> i64 {
    let Some(s) = sock(h) else { return -9 };
    let Sock::Listens(l) = &*s else { return -22 };
    match l.accept() {
        Ok((t, from)) => {
            unsafe { say(from, ip, port) };
            // (A Mac hands the listener's way of waiting on.)
            let _ = t.set_nonblocking(false);
            kept(Ok(Sock::Talks(t)))
        }
        Err(e) => -i64::from(code(&e)),
    }
}

/// Whether its calls wait.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_socket_blocking(h: i64, on: i32) -> i32 {
    match sock(h).as_deref() {
        Some(Sock::Listens(l)) => i32::from(l.set_nonblocking(on == 0).is_ok()),
        Some(Sock::Talks(t)) => i32::from(t.set_nonblocking(on == 0).is_ok()),
        None => 0,
    }
}

/// Up to `cap` bytes (`peek`: which stay there): how many, 0 where the other
/// side has ended, or an error's number below zero.
///
/// # Safety
/// `h` as above; `buf` must have `cap` bytes that can be written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_socket_recv(h: i64, buf: *mut u8, cap: i32, peek: i32) -> i32 {
    let Some(s) = sock(h) else { return -9 };
    let Sock::Talks(t) = &*s else { return -107 };
    if buf.is_null() || cap < 0 {
        return -22;
    }
    let to = unsafe { core::slice::from_raw_parts_mut(buf, cap as usize) };
    let mut from = t;
    match if peek != 0 { t.peek(to) } else { from.read(to) } {
        Ok(n) => n as i32,
        Err(e) => -code(&e),
    }
}

/// Send some of `len` bytes: how many, or an error's number below zero.
///
/// # Safety
/// `h` as above; `buf` must have `len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_socket_send(h: i64, buf: *const u8, len: i32) -> i32 {
    let Some(s) = sock(h) else { return -9 };
    let Sock::Talks(t) = &*s else { return -107 };
    if buf.is_null() || len < 0 {
        return -22;
    }
    let mut to = t;
    match to.write(unsafe { core::slice::from_raw_parts(buf, len as usize) }) {
        Ok(n) => n as i32,
        Err(e) => -code(&e),
    }
}

/// No more to read (0), to send (1) or both (2): 0, or an error's number.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_socket_shutdown(h: i64, how: i32) -> i32 {
    let Some(s) = sock(h) else { return -9 };
    let Sock::Talks(t) = &*s else { return -107 };
    let how = match how {
        0 => Shutdown::Read,
        1 => Shutdown::Write,
        _ => Shutdown::Both,
    };
    t.shutdown(how).map_or_else(|e| -code(&e), |()| 0)
}

/// The port at this side.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_socket_port(h: i64) -> i32 {
    let at = match sock(h).as_deref() {
        Some(Sock::Listens(l)) => l.local_addr(),
        Some(Sock::Talks(t)) => t.local_addr(),
        None => return -9,
    };
    at.map_or_else(|e| -code(&e), |a| i32::from(a.port()))
}

/// End it.
///
/// # Safety
/// `h` must be a handle of these functions and not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_socket_free(h: i64) {
    if h > 0 {
        drop(unsafe { Arc::from_raw(h as *const Sock) });
    }
}
