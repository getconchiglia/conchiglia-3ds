//! A small HTTP client, for sharing saves.
//!
//! The usual ones need timeouts on sockets, which the console does not have, and
//! would wait forever for a server that has gone away. This one never blocks, and
//! keeps the time by itself. Over HTTPS, [`tls`] does the rest.

use std::cell::{Cell, OnceCell};
use std::io::{self, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use conchiglia_core::cloud::{MAX_BODY, Request, Response, SIGNATURE_HEADER, Transport};
use rustls::ClientConfig;

use crate::tls;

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
    /// The last connection, for the next request.
    open: Cell<Option<Open>>,
    /// Whom to trust over HTTPS.
    trust: OnceCell<Arc<ClientConfig>>,
}

/// A connection that the server keeps open, and where it leads.
struct Open {
    is_secure: bool,
    host: String,
    stream: Box<dyn Stream>,
}

impl Open {
    fn leads_to(&self, address: &Address) -> bool {
        (self.is_secure, &*self.host) == (address.is_secure, address.host)
    }
}

/// Encrypted or not.
trait Stream: Read + Write {}

impl<S: Read + Write> Stream for S {}

impl<C: Fn(SocketAddr) -> io::Result<TcpStream>> Http<C> {
    pub fn new(connect: C) -> Self {
        Self {
            connect,
            open: Cell::default(),
            trust: OnceCell::new(),
        }
    }

    fn connect(
        &self,
        &Address {
            is_secure, host, ..
        }: &Address,
    ) -> io::Result<Box<dyn Stream>> {
        let address = if host.contains(':') {
            host.to_socket_addrs()
        } else {
            (host, if is_secure { 443 } else { 80 }).to_socket_addrs()
        };
        // The console has no IPv6.
        let address = address?.find(SocketAddr::is_ipv4);
        let address = address.ok_or_else(|| io::Error::new(ErrorKind::NotFound, host))?;
        let stream = (self.connect)(address)?;
        stream.set_nonblocking(true)?;
        if !is_secure {
            return Ok(Box::new(stream));
        }
        let trust = self.trust.get_or_init(tls::public).clone();
        Ok(Box::new(tls::open(trust, host, stream)?))
    }

    /// Gets a file that may not fit in memory. Goes where the server sends it, but never from
    /// HTTPS to HTTP.
    pub fn fetch(&self, url: &str, program: &str, each: &mut Piece) -> io::Result<()> {
        /// More than any server needs.
        const TURNS: usize = 4;
        let mut url = url.to_owned();
        for _ in 0..TURNS {
            let address = split(&url)?;
            let Address { host, path, .. } = address;
            let head = format!(
                "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {program}\r\nAccept: */*\r\n\
                 Accept-Encoding: identity\r\nConnection: close\r\n\r\n"
            );
            let mut stream = self.connect(&address)?;
            write(&mut stream, head.as_bytes())?;
            patiently(|| stream.flush().map(|()| 0))?;
            let Some(next) = receive(&mut stream, each)? else {
                return Ok(());
            };
            if address.is_secure && !next.starts_with("https://") {
                return Err(wrong());
            }
            url = next;
        }
        Err(wrong())
    }

    /// Keeps the connection open if the server does.
    fn finish(
        &self,
        address: &Address,
        stream: Box<dyn Stream>,
        (response, goes_on): Answer,
    ) -> Response {
        if goes_on {
            self.open.set(Some(Open {
                is_secure: address.is_secure,
                host: address.host.to_owned(),
                stream,
            }));
        }
        response
    }
}

/// And whether the server waits for another request.
type Answer = (Response, bool);

impl<C: Fn(SocketAddr) -> io::Result<TcpStream>> Transport for Http<C> {
    fn send(&self, request: &Request) -> io::Result<Response> {
        let address = split(&request.url)?;
        let Address { host, path, .. } = address;
        let mut head = format!(
            "{} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n",
            request.method,
            request.body.len()
        );
        for (name, value) in &request.headers {
            head += &format!("{name}: {value}\r\n");
        }
        head += "\r\n";
        let open = self.open.take().filter(|open| open.leads_to(&address));
        if let Some(Open { mut stream, .. }) = open {
            match exchange(&mut stream, &head, request.body) {
                Ok(answer) => return Ok(self.finish(&address, stream, answer)),
                Err(error) if error.kind() == ErrorKind::TimedOut => return Err(error),
                // The server may have closed it in the meantime. If it did what we asked
                // all the same, it says so when it is asked again.
                Err(_) => {}
            }
        }
        let mut stream = self.connect(&address)?;
        let answer = exchange(&mut stream, &head, request.body)?;
        Ok(self.finish(&address, stream, answer))
    }
}

fn exchange(stream: &mut impl Stream, head: &str, body: &[u8]) -> io::Result<Answer> {
    // Together, if they are short: the network waits for more after a small piece.
    let (first, rest) = body.split_at(body.len().min(PIECE.saturating_sub(head.len())));
    write(stream, &[head.as_bytes(), first].concat())?;
    write(stream, rest)?;
    // Encryption may still hold the end of it.
    patiently(|| stream.flush().map(|()| 0))?;
    read(stream)
}

/// What an URL is made of.
struct Address<'a> {
    is_secure: bool,
    /// With its port, if there is one.
    host: &'a str,
    path: &'a str,
}

fn split(url: &str) -> io::Result<Address<'_>> {
    let (is_secure, rest) = match url.split_once("://") {
        Some(("https", rest)) => (true, rest),
        Some(("http", rest)) => (false, rest),
        _ => {
            let problem = "the address has to begin with http:// or https://";
            return Err(io::Error::new(ErrorKind::Unsupported, problem));
        }
    };
    let at = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(at);
    // They would end up in the request.
    if host.is_empty() || url.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "wrong address"));
    }
    Ok(Address {
        is_secure,
        host,
        path: if path.is_empty() { "/" } else { path },
    })
}

/// Repeats what cannot be done yet.
pub(crate) fn patiently(mut work: impl FnMut() -> io::Result<usize>) -> io::Result<usize> {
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

fn write(stream: &mut impl Write, mut data: &[u8]) -> io::Result<()> {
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

fn wrong() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "not an HTTP answer")
}

/// What comes before the body of an answer.
struct Head {
    status: u16,
    text: String,
}

impl Head {
    fn get(&self, name: &str) -> Option<String> {
        let fields = self.text.lines().skip(1).filter_map(|l| l.split_once(':'));
        let mut found = fields.filter(|(n, _)| n.trim().eq_ignore_ascii_case(name));
        found.next().map(|(_, value)| value.trim().to_owned())
    }
}

/// Returns what has already arrived of the body too. `data` is what has arrived in all.
fn read_head(mut data: Vec<u8>, more: &mut More) -> io::Result<(Head, Vec<u8>)> {
    let end = find(&mut data, 0, b"\r\n\r\n", more)?.ok_or_else(wrong)?;
    let body = data.split_off(end + 4);
    let text = String::from_utf8(data).map_err(|_| wrong())?;
    let line = text.lines().next();
    let status = line.and_then(|l| l.split(' ').nth(1)?.parse().ok());
    let status = status.ok_or_else(wrong)?;
    Ok((Head { status, text }, body))
}

fn read(stream: &mut impl Read) -> io::Result<Answer> {
    let data = Vec::new();
    let mut buffer = vec![0; PIECE];
    let mut more = |data: &mut Vec<u8>| {
        let count = patiently(|| stream.read(&mut buffer))?;
        data.extend_from_slice(&buffer[..count]);
        io::Result::Ok(count > 0)
    };
    let (head, mut body) = read_head(data, &mut more)?;
    let header = |name: &str| head.get(name);

    let mut goes_on = !header("Connection").is_some_and(|c| c.eq_ignore_ascii_case("close"))
        && !head.text.starts_with("HTTP/1.0");
    // Our server always tells the length. A proxy may not.
    if header("Transfer-Encoding").is_some() {
        body = read_chunks(body, &mut more)?.ok_or_else(wrong)?;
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
        goes_on = false;
        while body.len() <= MAX_BODY && more(&mut body)? {}
    }
    if body.len() > MAX_BODY {
        return Err(wrong());
    }
    let response = Response {
        status: head.status,
        signature: header(SIGNATURE_HEADER),
        body,
    };
    Ok((response, goes_on))
}

/// Reads a file, and gives it to `each` a piece at a time. Returns where to look for it instead,
/// if the server says so.
fn receive(stream: &mut impl Read, each: &mut Piece) -> io::Result<Option<String>> {
    let mut buffer = vec![0; PIECE];
    let (head, first) = read_head(Vec::new(), &mut |data| {
        let count = patiently(|| stream.read(&mut buffer))?;
        data.extend_from_slice(&buffer[..count]);
        Ok(count > 0)
    })?;
    match head.status {
        200 => {}
        301 | 302 | 303 | 307 | 308 => return head.get("Location").ok_or_else(wrong).map(Some),
        status => return Err(io::Error::other(format!("HTTP {status}"))),
    }
    // Whoever has files knows how long they are.
    let len = head.get("Content-Length").and_then(|len| len.parse().ok());
    let mut left: usize = len.ok_or_else(wrong)?;
    let first = &first[..first.len().min(left)];
    each(first)?;
    left -= first.len();
    while left > 0 {
        let room = left.min(PIECE);
        let count = patiently(|| stream.read(&mut buffer[..room]))?;
        if count == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        each(&buffer[..count])?;
        left -= count;
    }
    Ok(None)
}

/// Gets the next part of a file. An error stops the download.
pub type Piece<'a> = dyn FnMut(&[u8]) -> io::Result<()> + 'a;

/// Adds what arrives next, and returns whether there was anything.
type More<'a> = dyn FnMut(&mut Vec<u8>) -> io::Result<bool> + 'a;

/// Reads a body that comes in pieces, each after its length. `data` is what has already
/// arrived. `None` if it makes no sense.
fn read_chunks(mut data: Vec<u8>, more: &mut More) -> io::Result<Option<Vec<u8>>> {
    let mut body = Vec::new();
    loop {
        let Some(end) = find(&mut data, 0, b"\r\n", more)? else {
            return Ok(None);
        };
        let line = std::str::from_utf8(&data[..end]).unwrap_or_default();
        let len = line.split(';').next().unwrap_or_default().trim();
        let len = usize::from_str_radix(len, 16).ok();
        let Some(len) = len.filter(|len| body.len() + len <= MAX_BODY) else {
            return Ok(None);
        };
        if len == 0 {
            // There may be more headers, which end like the others.
            let end = find(&mut data, end, b"\r\n\r\n", more)?;
            return Ok(end.map(|_| body));
        }
        let start = end + 2;
        while data.len() < start + len + 2 {
            if !more(&mut data)? {
                return Ok(None);
            }
        }
        body.extend_from_slice(&data[start..start + len]);
        if !data[start + len..].starts_with(b"\r\n") {
            return Ok(None);
        }
        data.drain(..start + len + 2);
    }
}

/// Where `end` is in what arrives. `None` if it does not come soon.
fn find(data: &mut Vec<u8>, from: usize, end: &[u8], more: &mut More) -> io::Result<Option<usize>> {
    loop {
        if let Some(at) = data[from..].windows(end.len()).position(|w| w == end) {
            return Ok(Some(from + at));
        }
        if data.len() > from + MAX_HEAD || !more(data)? {
            return Ok(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    /// The address of a server that gives these answers, one for each connection.
    fn serve(answers: Vec<String>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 4096];
                let _ = stream.read(&mut request).unwrap();
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        url
    }

    #[test]
    fn files_come_in_pieces_from_wherever_they_are() {
        let connect = |address: SocketAddr| TcpStream::connect(address);
        let http = Http::new(connect);
        let get = |url: &str| {
            let mut file = Vec::new();
            let result = http.fetch(url, "test/1", &mut |piece| {
                file.extend_from_slice(piece);
                Ok(())
            });
            result.map(|()| file)
        };
        let long = "a long file ".repeat(20_000);
        let len = long.len();
        let there = serve(vec![format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {len}\r\n\r\n{long}and more"
        )]);
        let here = serve(vec![format!(
            "HTTP/1.1 302 Found\r\nlocation: {there}/b?c=d\r\nContent-Length: 0\r\n\r\n"
        )]);
        assert_eq!(get(&here).unwrap(), long.as_bytes());

        let cut = serve(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc".into(),
        ]);
        assert_eq!(get(&cut).unwrap_err().kind(), ErrorKind::UnexpectedEof);
        let missing = serve(vec!["HTTP/1.1 404 Not Found\r\n\r\n".into()]);
        assert_eq!(get(&missing).unwrap_err().to_string(), "HTTP 404");
        // A server that sends us in circles.
        let circle = "HTTP/1.1 302 Found\r\nLocation: /\r\n\r\n".to_owned();
        assert!(get(&serve(vec![circle; 9])).is_err());

        // The user has thought better of it.
        let url = serve(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc".into(),
        ]);
        let stop = &mut |_: &[u8]| Err(ErrorKind::ConnectionAborted.into());
        let stopped = http.fetch(&url, "test/1", stop).unwrap_err();
        assert_eq!(stopped.kind(), ErrorKind::ConnectionAborted);
    }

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

    /// Reads a request without a body.
    fn receive(stream: &mut TcpStream) -> bool {
        let mut got = Vec::new();
        let mut buffer = [0; 512];
        while !got.ends_with(b"\r\n\r\n") {
            match stream.read(&mut buffer).unwrap() {
                0 => return false,
                count => got.extend_from_slice(&buffer[..count]),
            }
        }
        true
    }

    #[test]
    fn goes_on_with_the_same_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let whole = "HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\na";
        let pieces = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nb\r\n0\r\n\r\n";
        let last = "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 1\r\n\r\nc";
        let server = thread::spawn(move || {
            // The first connection is lost while nothing is asked, the second is closed as
            // announced, and the third by us.
            for answers in [&[whole, pieces][..], &[whole, last], &[pieces]] {
                let (mut stream, _) = listener.accept().unwrap();
                for answer in answers {
                    assert!(receive(&mut stream));
                    stream.write_all(answer.as_bytes()).unwrap();
                }
            }
        });
        let connections = Cell::new(0);
        let http = Http::new(|address| {
            connections.set(connections.get() + 1);
            TcpStream::connect::<SocketAddr>(address)
        });
        let mut bodies = Vec::new();
        for expected in [1, 1, 2, 2, 3] {
            let request = Request {
                method: "GET",
                url: format!("http://{host}/"),
                headers: [("a", "1".into()), ("b", "2".into()), ("c", "3".into())],
                body: &[],
            };
            bodies.extend(http.send(&request).unwrap().body);
            assert_eq!(connections.get(), expected);
            // Long enough to notice that it was closed.
            sleep(Duration::from_millis(30));
        }
        assert_eq!(bodies, b"abacb");
        server.join().unwrap();
    }

    #[test]
    fn refuses_nonsense() {
        for answer in [
            "",
            "hello\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort",
            "HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nFFFFFFFFFFFFFFFF\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nab",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nabc\r\n0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na\r\n",
        ] {
            assert!(exchange(answer.into(), b"").0.is_err(), "{answer}");
        }
        for url in ["ftp://a/b", "a/b", "http://a b/", "https:///b"] {
            assert!(split(url).is_err(), "{url}");
        }
        let parts = |url| split(url).map(|a| (a.is_secure, a.host, a.path)).unwrap();
        assert_eq!(parts("http://a:1"), (false, "a:1", "/"));
        assert_eq!(parts("https://a/b://c"), (true, "a", "/b://c"));
    }

    /// Asks a server with a certificate for `name`, valid until that year, for as many
    /// answers of this size, and returns them with the number of connections.
    fn over_tls(
        (name, until): (&str, i32),
        is_known: bool,
        sizes: &[usize],
    ) -> (Vec<io::Result<Vec<u8>>>, usize) {
        let (server, client) = tls::tests::pair(name, until);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let server = thread::spawn(move || {
            let mut connections = 0;
            for stream in listener.incoming() {
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                connections += 1;
                let tls = rustls::ServerConnection::new(server.clone()).unwrap();
                let mut stream = rustls::StreamOwned::new(tls, stream.unwrap());
                // Until the client goes away: each body comes back as it is.
                let mut got = Vec::new();
                let mut buffer = [0; 4096];
                while let Ok(count @ 1..) = stream.read(&mut buffer) {
                    got.extend_from_slice(&buffer[..count]);
                    let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") else {
                        continue;
                    };
                    let head = String::from_utf8(got[..at].to_vec()).unwrap();
                    let len = head.split_once("Content-Length: ").unwrap().1;
                    let len: usize = len.lines().next().unwrap().parse().unwrap();
                    if got.len() < at + 4 + len {
                        continue;
                    }
                    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {len}\r\n\r\n");
                    stream.write_all(head.as_bytes()).unwrap();
                    stream.write_all(&got[at + 4..]).unwrap();
                    stream.flush().unwrap();
                    got.clear();
                }
            }
            connections
        });
        let http = Http::new(TcpStream::connect::<SocketAddr>);
        if is_known {
            http.trust.set(client).unwrap();
        }
        let answers = sizes.iter().map(|size| {
            let body: Vec<u8> = (0..*size).map(|i| (i / 7) as u8).collect();
            let request = Request {
                method: "PUT",
                url: format!("https://localhost:{port}/v2/a"),
                headers: [("a", "1".into()), ("b", "2".into()), ("c", "3".into())],
                body: &body,
            };
            let response = http.send(&request)?;
            assert_eq!(response.body, body);
            Ok(response.body)
        });
        let answers = answers.collect();
        drop(http);
        stop.store(true, Ordering::Relaxed);
        TcpStream::connect(("127.0.0.1", port)).unwrap();
        (answers, server.join().unwrap())
    }

    #[test]
    fn speaks_https() {
        // More than fits in the buffers of both sides, and the same connection for all.
        let sizes = [0, 5, 3_000_000, 1];
        let (answers, connections) = over_tls(("localhost", 2999), true, &sizes);
        let received: Vec<usize> = answers.into_iter().map(|a| a.unwrap().len()).collect();
        assert_eq!((received, connections), (sizes.to_vec(), 1));
    }

    #[test]
    fn only_trusts_the_right_server() {
        let distrust = |certificate, is_known| {
            let (mut answers, _) = over_tls(certificate, is_known, &[1]);
            tls::Distrust::of(&answers.remove(0).unwrap_err())
        };
        let (date, certificate) = (tls::Distrust::Date, tls::Distrust::Certificate);
        assert_eq!(distrust(("localhost", 2002), true), Some(date));
        assert_eq!(distrust(("other.example", 2999), true), Some(certificate));
        assert_eq!(distrust(("localhost", 2999), false), Some(certificate));
    }

    #[test]
    fn does_not_mix_connections() {
        let http = Http::new(TcpStream::connect::<SocketAddr>);
        let open = |url| {
            let Address {
                is_secure, host, ..
            } = split(url).unwrap();
            let (host, stream) = (host.to_owned(), Box::new(io::Cursor::new(Vec::new())) as _);
            http.open.set(Some(Open {
                is_secure,
                host,
                stream,
            }));
            http.open.take().unwrap()
        };
        let leads = |from, to| open(from).leads_to(&split(to).unwrap());
        assert!(leads("https://a/1", "https://a/2"));
        assert!(!leads("https://a", "http://a") && !leads("http://a", "https://a"));
        assert!(!leads("https://a", "https://b") && !leads("https://a", "https://a:1"));
    }

    #[test]
    fn a_server_without_encryption_is_an_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]);
            let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
        });
        let request = Request {
            method: "GET",
            url: format!("https://localhost:{port}/"),
            headers: [("a", "1".into()), ("b", "2".into()), ("c", "3".into())],
            body: &[],
        };
        let http = Http::new(TcpStream::connect::<SocketAddr>);
        let error = http.send(&request).map(|r| r.status).unwrap_err();
        assert_eq!(tls::Distrust::of(&error), None);
        server.join().unwrap();
    }
}
