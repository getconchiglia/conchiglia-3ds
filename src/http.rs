//! A small HTTP client, for sharing saves.
//!
//! The usual ones need timeouts on sockets, which the console does not have, and
//! would wait forever for a server that has gone away. This one never blocks, and
//! keeps the time by itself. It only speaks plain HTTP.

use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::thread::sleep;
use std::time::{Duration, Instant};

use conchiglia_core::cloud::{MAX_BODY, Request, Response, SIGNATURE_HEADER, Transport};

/// How long nothing at all may arrive or leave.
const PATIENCE: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_millis(4);
/// The console refuses to send much more at once.
const PIECE: usize = 32 * 1024;
const MAX_HEAD: usize = 16 * 1024;

/// `connect` opens a connection, giving up after a while. The console has a way of
/// its own to do that.
pub struct Http<C> {
    connect: C,
}

impl<C: Fn(SocketAddr) -> io::Result<TcpStream>> Http<C> {
    pub fn new(connect: C) -> Self {
        Self { connect }
    }
}

impl<C: Fn(SocketAddr) -> io::Result<TcpStream>> Transport for Http<C> {
    fn send(&self, request: &Request) -> io::Result<Response> {
        let (host, path) = split(&request.url)?;
        let address = if host.contains(':') {
            host.to_socket_addrs()
        } else {
            (host, 80).to_socket_addrs()
        };
        // The console has no IPv6.
        let address = address?.find(SocketAddr::is_ipv4);
        let address = address.ok_or_else(|| io::Error::new(ErrorKind::NotFound, host))?;
        let mut stream = (self.connect)(address)?;
        stream.set_nonblocking(true)?;

        let mut message = format!(
            "{} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Length: {}\r\n",
            request.method,
            request.body.len()
        );
        for (name, value) in &request.headers {
            message += &format!("{name}: {value}\r\n");
        }
        message += "\r\n";
        write(&mut stream, message.as_bytes())?;
        write(&mut stream, request.body)?;
        read(&mut stream)
    }
}

/// The host, with its port if there is one, and the path.
fn split(url: &str) -> io::Result<(&str, &str)> {
    let rest = url.strip_prefix("http://").ok_or_else(|| {
        let problem = "the console only supports http://";
        io::Error::new(ErrorKind::Unsupported, problem)
    })?;
    let at = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(at);
    // They would end up in the request.
    if host.is_empty() || url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "wrong address"));
    }
    Ok((host, if path.is_empty() { "/" } else { path }))
}

/// Repeats what cannot be done yet.
fn patiently(mut work: impl FnMut() -> io::Result<usize>) -> io::Result<usize> {
    let start = Instant::now();
    loop {
        match work() {
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                if start.elapsed() > PATIENCE {
                    return Err(ErrorKind::TimedOut.into());
                }
                sleep(PAUSE);
            }
            done => return done,
        }
    }
}

fn write(stream: &mut TcpStream, mut data: &[u8]) -> io::Result<()> {
    while !data.is_empty() {
        let piece = &data[..data.len().min(PIECE)];
        let sent = patiently(|| stream.write(piece))?;
        if sent == 0 {
            return Err(ErrorKind::WriteZero.into());
        }
        data = &data[sent..];
    }
    Ok(())
}

fn read(stream: &mut impl Read) -> io::Result<Response> {
    let wrong = || io::Error::new(ErrorKind::InvalidData, "not an HTTP answer");
    let mut data = Vec::new();
    let mut buffer = vec![0; PIECE];
    let mut more = |data: &mut Vec<u8>| {
        let count = patiently(|| stream.read(&mut buffer))?;
        data.extend_from_slice(&buffer[..count]);
        io::Result::Ok(count > 0)
    };
    let end = loop {
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        if data.len() > MAX_HEAD || !more(&mut data)? {
            return Err(wrong());
        }
    };
    let mut body = data.split_off(end + 4);
    let head = String::from_utf8(data).map_err(|_| wrong())?;
    let mut lines = head.lines();
    let status = lines.next().and_then(|l| l.split(' ').nth(1)?.parse().ok());
    let status = status.ok_or_else(wrong)?;
    let header = |name: &str| {
        let fields = head.lines().skip(1).filter_map(|l| l.split_once(':'));
        let mut found = fields.filter(|(n, _)| n.trim().eq_ignore_ascii_case(name));
        found.next().map(|(_, value)| value.trim().to_owned())
    };

    // Our server always tells the length. A proxy may not, but we asked for the
    // connection to be closed at the end.
    if header("Transfer-Encoding").is_some() {
        while body.len() <= 2 * MAX_BODY && more(&mut body)? {}
        body = join_chunks(&body).ok_or_else(wrong)?;
    } else if let Some(len) = header("Content-Length") {
        let len: usize = len.parse().map_err(|_| wrong())?;
        if len > MAX_BODY {
            return Err(wrong());
        }
        while body.len() < len {
            if !more(&mut body)? {
                return Err(ErrorKind::UnexpectedEof.into());
            }
        }
        body.truncate(len);
    } else {
        while body.len() <= MAX_BODY && more(&mut body)? {}
    }
    if body.len() > MAX_BODY {
        return Err(wrong());
    }
    Ok(Response {
        status,
        signature: header(SIGNATURE_HEADER),
        body,
    })
}

/// A body sent in pieces, each after its length.
fn join_chunks(mut data: &[u8]) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let end = data.windows(2).position(|w| w == b"\r\n")?;
        let line = std::str::from_utf8(&data[..end]).ok()?;
        let len = usize::from_str_radix(line.split(';').next()?.trim(), 16).ok()?;
        if len == 0 {
            return Some(body);
        }
        data = &data[end + 2..];
        body.extend_from_slice(data.get(..len)?);
        data = data.get(len..)?.strip_prefix(b"\r\n")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    /// Sends a request to a server that gives this answer, and returns both.
    fn exchange(answer: Vec<u8>, body: &[u8]) -> (io::Result<Response>, Vec<u8>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/a", listener.local_addr().unwrap());
        let expected = body.len();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let end = got.windows(4).position(|w| w == b"\r\n\r\n");
                if end.is_some_and(|e| got.len() >= e + 4 + expected) {
                    break;
                }
                let count = stream.read(&mut buffer).unwrap();
                got.extend_from_slice(&buffer[..count]);
            }
            // In pieces, as from a network.
            for piece in answer.chunks(700) {
                let _ = stream.write_all(piece);
            }
            got
        });
        let request = Request {
            method: "PUT",
            url,
            headers: [("a", "1".into()), ("b", "2".into()), ("c", "3".into())],
            body,
        };
        let http = Http::new(TcpStream::connect::<SocketAddr>);
        (http.send(&request), server.join().unwrap())
    }

    #[test]
    fn sends_and_receives() {
        let body: Vec<u8> = (0..300_000u32).map(|i| i as u8).collect();
        let mut answer = b"HTTP/1.1 409 Conflict\r\ncontent-length: 5000\r\n".to_vec();
        answer.extend(b"X-Conchiglia-Signature: abc\r\n\r\n");
        answer.extend(vec![7; 5000]);
        let (response, request) = exchange(answer, &body);
        let response = response.unwrap();
        assert_eq!((response.status, response.body), (409, vec![7; 5000]));
        assert_eq!(response.signature.as_deref(), Some("abc"));
        assert!(request.starts_with(b"PUT /v1/a HTTP/1.1\r\nHost: 127.0.0.1:"));
        assert!(request.ends_with(&body));
    }

    #[test]
    fn understands_proxies() {
        let answer = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n";
        assert_eq!(exchange(answer.to_vec(), b"").0.unwrap().body, b"abcde");
        let answer = b"HTTP/1.0 502 Bad\r\n\r\noops";
        let response = exchange(answer.to_vec(), b"").0.unwrap();
        assert_eq!((response.status, &*response.body), (502, &b"oops"[..]));
    }

    #[test]
    fn refuses_nonsense() {
        for answer in [
            "",
            "hello\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort",
            "HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nFFFFFFFFFFFFFFFF\r\n",
        ] {
            assert!(exchange(answer.into(), b"").0.is_err(), "{answer}");
        }
        assert!(split("https://a/b").is_err() && split("http://a b/").is_err());
        assert_eq!(split("http://a:1").unwrap(), ("a:1", "/"));
    }
}
