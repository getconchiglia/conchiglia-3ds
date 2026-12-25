//! Encrypted connections, for servers that are reached over HTTPS.
//!
//! The console has its own way to make them, which is too old for most servers.

use std::io::{self, ErrorKind};
use std::net::TcpStream;
use std::sync::{Arc, OnceLock};

use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::ServerName;
use rustls::{CertificateError, CipherSuite, ClientConfig, ClientConnection, RootCertStore};

use crate::http::patiently;

pub type Stream = rustls::StreamOwned<ClientConnection, TcpStream>;

/// Why a server is not trusted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distrust {
    /// Its certificate is not valid at this time, or the clock of the console is wrong.
    Date,
    /// Nobody we know vouches for it, or it belongs to another address.
    Certificate,
}

impl Distrust {
    /// `None` if it is about something else.
    pub fn of(error: &io::Error) -> Option<Self> {
        use CertificateError::{Expired, ExpiredContext, NotValidYet, NotValidYetContext};
        let error = error.get_ref()?.downcast_ref()?;
        let rustls::Error::InvalidCertificate(reason) = error else {
            return None;
        };
        Some(match reason {
            Expired | ExpiredContext { .. } | NotValidYet | NotValidYetContext { .. } => Self::Date,
            _ => Self::Certificate,
        })
    }
}

/// Trusts the same authorities as browsers do. It stays the same for as long as the
/// launcher runs, so that servers recognise us, and the next connections take less work.
pub fn public() -> Arc<ClientConfig> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    let config = CONFIG.get_or_init(|| {
        let roots = webpki_roots::TLS_SERVER_ROOTS.iter().cloned();
        trusting(roots.collect())
    });
    config.clone()
}

#[expect(
    deprecated,
    reason = "it has no post-quantum algorithms, but it is the one that works on the console"
)]
fn provider() -> CryptoProvider {
    ring::default_provider()
}

fn trusting(roots: RootCertStore) -> Arc<ClientConfig> {
    let mut provider = provider();
    // The processor of the console has nothing that helps with AES, and these do without.
    // Most servers go by our order.
    provider.cipher_suites.sort_by_key(|suite| {
        !matches!(
            suite.suite(),
            CipherSuite::TLS13_CHACHA20_POLY1305_SHA256
                | CipherSuite::TLS_ECDHE_ECDSA_WITH_CHACHA20_POLY1305_SHA256
                | CipherSuite::TLS_ECDHE_RSA_WITH_CHACHA20_POLY1305_SHA256
        )
    });
    let config = ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .expect("the provider has what they need")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(config)
}

/// Agrees on the keys with the server, and checks that it is the one at `host`, which may
/// have a port. The stream must not block.
pub fn open(config: Arc<ClientConfig>, host: &str, mut stream: TcpStream) -> io::Result<Stream> {
    let name = host.split(':').next().unwrap_or_default().to_owned();
    let name =
        ServerName::try_from(name).map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?;
    let mut tls = ClientConnection::new(config, name).map_err(io::Error::other)?;
    // One step at a time: our own work may take seconds on the console, and must not count
    // as waiting for the server.
    while tls.is_handshaking() {
        while tls.wants_write() {
            patiently(|| tls.write_tls(&mut stream))?;
        }
        if patiently(|| tls.read_tls(&mut stream))? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        if let Err(error) = tls.process_new_packets() {
            // Tells the server why, if it still listens.
            let _ = tls.write_tls(&mut stream);
            return Err(io::Error::new(ErrorKind::InvalidData, error));
        }
    }
    Ok(Stream::new(tls, stream))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rcgen::{CertificateParams, KeyPair, date_time_ymd};
    use rustls::ServerConfig;
    use rustls::pki_types::PrivateKeyDer;

    /// A server with a certificate for `name` that is valid until that year, and a client
    /// that trusts it.
    pub fn pair(name: &str, until: i32) -> (Arc<ServerConfig>, Arc<ClientConfig>) {
        let mut params = CertificateParams::new([name.to_owned()]).unwrap();
        params.not_before = date_time_ymd(2001, 1, 1);
        params.not_after = date_time_ymd(until, 1, 1);
        let key = KeyPair::generate().unwrap();
        let certificate = params.self_signed(&key).unwrap().der().clone();
        let mut roots = RootCertStore::empty();
        roots.add(certificate.clone()).unwrap();
        let key = PrivateKeyDer::try_from(key.serialize_der()).unwrap();
        let server = ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![certificate], key)
            .unwrap();
        (Arc::new(server), trusting(roots))
    }

    #[test]
    fn prefers_what_is_fast_on_the_console() {
        let first = public().crypto_provider().cipher_suites[0].suite();
        assert_eq!(first, CipherSuite::TLS13_CHACHA20_POLY1305_SHA256);
        assert!(Arc::ptr_eq(&public(), &public()));
    }

    #[test]
    fn other_errors_are_not_about_trust() {
        assert_eq!(Distrust::of(&ErrorKind::TimedOut.into()), None);
        assert_eq!(Distrust::of(&io::Error::other("no")), None);
        let error = rustls::Error::HandshakeNotComplete;
        assert_eq!(Distrust::of(&io::Error::other(error)), None);
    }
}
