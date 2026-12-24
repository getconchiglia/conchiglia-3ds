//! Opens connections on the console.
//!
//! `TcpStream::connect_timeout` does not work here: it waits with the numbers other
//! systems use for `poll`, which mean something else on this one.

use std::io;
use std::net::{SocketAddr, TcpStream};
use std::os::fd::FromRawFd;
use std::thread::sleep;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(5);
/// How long a connection may seem ready and not there yet.
const SETTLED: Duration = Duration::from_millis(300);

// From the headers of libctru.
const AF_INET: u16 = 2;
const SOCK_STREAM: i32 = 1;
const SOL_SOCKET: i32 = 0xFFFF;
const SO_ERROR: i32 = 0x1009;
const FIONBIO: i32 = 1;
const POLLHUP: i32 = 0x04;
const POLLERR: i32 = 0x08;
const POLLOUT: i32 = 0x10;
const EINPROGRESS: i32 = 119;
const EALREADY: i32 = 120;
const EISCONN: i32 = 127;

#[repr(C)]
struct Address {
    family: u16,
    port: u16,
    ip: [u8; 4],
    zero: [u8; 8],
}

#[repr(C)]
struct Poll {
    fd: i32,
    events: i32,
    revents: i32,
}

unsafe extern "C" {
    fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
    fn ioctl(fd: i32, request: i32, ...) -> i32;
    fn connect(fd: i32, address: *const Address, len: u32) -> i32;
    fn poll(fds: *mut Poll, count: u32, timeout: i32) -> i32;
    fn getsockopt(fd: i32, level: i32, name: i32, value: *mut i32, len: *mut u32) -> i32;
}

/// Connects, or gives up after a few seconds. `Soc` has to be open.
pub fn open(address: SocketAddr) -> io::Result<TcpStream> {
    let SocketAddr::V4(address) = address else {
        return Err(io::ErrorKind::Unsupported.into());
    };
    let address = Address {
        family: AF_INET,
        port: address.port().to_be(),
        ip: address.ip().octets(),
        zero: [0; 8],
    };
    // SAFETY: plain calls. The pointers are to values that outlive them, and the
    // stream owns the socket from the start, so that it is always closed.
    unsafe {
        let fd = check(socket(AF_INET.into(), SOCK_STREAM, 0))?;
        let stream = TcpStream::from_raw_fd(fd);
        let mut on = 1;
        check(ioctl(fd, FIONBIO, &raw mut on))?;
        if !try_connect(fd, &address)? {
            wait(fd, &address)?;
        }
        Ok(stream)
    }
}

/// Returns false if the connection is not there yet. Then calling it again tells how it is
/// going.
fn try_connect(fd: i32, address: &Address) -> io::Result<bool> {
    // SAFETY: the length is that of the address.
    match check(unsafe { connect(fd, address, size_of::<Address>() as u32) }) {
        Ok(_) => Ok(true),
        Err(error) => match error.raw_os_error() {
            Some(EISCONN) => Ok(true),
            Some(EINPROGRESS | EALREADY) => Ok(false),
            _ if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
            _ => Err(error),
        },
    }
}

/// Until the connection is there.
fn wait(fd: i32, address: &Address) -> io::Result<()> {
    // The console gives its own numbers here, always negative.
    const REFUSED: i32 = -14;
    const NO_HOST: i32 = -23;
    const IN_PROGRESS: i32 = -26;
    const NO_NETWORK: i32 = -40;
    const TIMED_OUT: i32 = -76;
    let start = Instant::now();
    loop {
        let mut state = Poll {
            fd,
            events: POLLOUT,
            revents: 0,
        };
        // SAFETY: there is one of them.
        let ready = check(unsafe { poll(&mut state, 1, 100) })?;
        if ready > 0 && state.revents & (POLLOUT | POLLERR | POLLHUP) != 0 {
            let (mut error, mut len) = (0, size_of::<i32>() as u32);
            // SAFETY: the length is that of the value.
            check(unsafe { getsockopt(fd, SOL_SOCKET, SO_ERROR, &mut error, &mut len) })?;
            let writable = state.revents & (POLLOUT | POLLERR | POLLHUP) == POLLOUT;
            match error {
                0 if state.revents & POLLOUT != 0 => return Ok(()),
                // It may still say so when the connection is there. Connecting again tells, and
                // if it does not either, sending will.
                IN_PROGRESS => match try_connect(fd, address) {
                    Ok(true) => return Ok(()),
                    _ if writable && start.elapsed() > SETTLED => return Ok(()),
                    Err(error) if !writable => return Err(error),
                    _ => sleep(Duration::from_millis(20)),
                },
                0 | REFUSED => return Err(io::ErrorKind::ConnectionRefused.into()),
                NO_HOST => return Err(io::ErrorKind::HostUnreachable.into()),
                NO_NETWORK => return Err(io::ErrorKind::NetworkUnreachable.into()),
                TIMED_OUT => return Err(io::ErrorKind::TimedOut.into()),
                error => return Err(io::Error::other(format!("error {error}"))),
            }
        }
        if start.elapsed() > TIMEOUT {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
}

fn check(result: i32) -> io::Result<i32> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(result)
    }
}
