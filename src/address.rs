//! The address of the server, as the settings show it: HTTP or HTTPS is a choice of its
//! own, and only the rest is typed.
//!
//! Both are kept together, as [`Account::url`] wants them. `https://` alone means that
//! HTTPS is chosen, and that there is no address yet.
//!
//! [`Account::url`]: conchiglia_core::cloud::Account::url

use std::mem;
use std::net::Ipv4Addr;

const HTTP: &str = "http://";
const HTTPS: &str = "https://";

pub fn is_secure(server: &str) -> bool {
    server.starts_with(HTTPS)
}

/// What there is to type.
pub fn shown(server: &str) -> String {
    match server.strip_prefix(HTTP) {
        // Without `http://`, it would get the usual port of the server instead.
        Some(rest) => match split(rest) {
            (host, "", path) if !host.is_empty() => format!("{host}:80{path}"),
            _ => rest.to_owned(),
        },
        None => server.strip_prefix(HTTPS).unwrap_or(server).to_owned(),
    }
}

/// The address from what was typed. If that says how to connect, it wins over the choice.
pub fn typed(text: &str, secure: bool) -> String {
    let text = text.trim();
    if secure && !text.contains("://") {
        format!("{HTTPS}{text}")
    } else {
        text.to_owned()
    }
}

/// Goes from HTTP to HTTPS, or back. The ports of the two have nothing in common, so
/// `other` keeps the address that is left, for when the user changes their mind.
pub fn switch(server: &mut String, other: &mut String) {
    let secure = !is_secure(server);
    let next = if is_secure(other) == secure && host(other) == host(server) {
        mem::take(other)
    } else {
        guess(server, secure)
    };
    *other = mem::replace(server, next);
}

/// Where the same server probably answers with the other method.
fn guess(server: &str, secure: bool) -> String {
    let address = shown(server);
    let (host, _, path) = split(&address);
    // At home the server is reached directly, on its usual port. A name on the internet
    // belongs to a proxy, which uses those of the web.
    let at_home = !host.contains('.') || host.parse::<Ipv4Addr>().is_ok();
    if secure {
        format!("{HTTPS}{host}{path}")
    } else if at_home && path.is_empty() {
        host.to_owned()
    } else {
        format!("{HTTP}{host}{path}")
    }
}

fn host(server: &str) -> String {
    let address = shown(server);
    split(&address).0.to_lowercase()
}

/// The host, the port with its colon, and the path.
fn split(address: &str) -> (&str, &str, &str) {
    let (place, path) = address.split_at(address.find('/').unwrap_or(address.len()));
    let (host, port) = place.split_at(place.find(':').unwrap_or(place.len()));
    (host, port, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use conchiglia_core::cloud::Account;

    fn url(server: &str) -> String {
        let account = Account {
            server: server.into(),
            ..Default::default()
        };
        account.url()
    }

    #[test]
    fn typing_nothing_changes_nothing() {
        for (server, text) in [
            ("192.168.1.5", "192.168.1.5"),
            ("192.168.1.5:9000", "192.168.1.5:9000"),
            ("http://192.168.1.5:8766", "192.168.1.5:8766"),
            ("http://me.example", "me.example:80"),
            ("http://me.example/ds", "me.example:80/ds"),
            ("https://me.example", "me.example"),
            ("https://me.example:8443/ds", "me.example:8443/ds"),
        ] {
            assert_eq!(shown(server), text);
            let again = typed(text, is_secure(server));
            let same = [url(&again), url(&again).replace(":80", "")];
            let expected = url(server);
            assert!(
                same.contains(&expected),
                "{server} became {again}, or {same:?}"
            );
            assert_eq!(is_secure(&again), is_secure(server));
        }
        assert_eq!([shown(""), shown(HTTPS), shown(HTTP)], ["", "", ""]);
    }

    #[test]
    fn a_typed_method_wins() {
        assert_eq!(typed(" me.example ", true), "https://me.example");
        assert_eq!(typed("me.example", false), "me.example");
        assert_eq!(typed("http://me.example", true), "http://me.example");
        assert_eq!(typed("https://me.example", false), "https://me.example");
    }

    #[test]
    fn guesses_the_other_address() {
        for (before, after) in [
            // To HTTPS, which is never on the port of the server.
            ("192.168.1.5", "https://192.168.1.5"),
            ("http://192.168.1.5:8766", "https://192.168.1.5"),
            ("http://me.example/ds", "https://me.example/ds"),
            // And to HTTP.
            ("https://192.168.1.5", "http://192.168.1.5:8766"),
            ("https://server", "http://server:8766"),
            ("https://me.example", "http://me.example"),
            ("https://me.example:8443/ds", "http://me.example/ds"),
        ] {
            let mut server = before.to_owned();
            switch(&mut server, &mut String::new());
            assert_eq!(url(&server), after, "from {before}");
        }
    }

    #[test]
    fn goes_back_to_the_same_address() {
        for first in [
            "192.168.1.5",
            "me.example:9000",
            "http://me.example",
            "https://me.example:8443",
            "https://192.168.1.5",
        ] {
            let (mut server, mut other) = (first.to_owned(), String::new());
            switch(&mut server, &mut other);
            assert_ne!(is_secure(&server), is_secure(first));
            let second = server.clone();
            switch(&mut server, &mut other);
            assert_eq!(server, first);
            switch(&mut server, &mut other);
            assert_eq!(server, second);
        }
        // That of another server is of no use.
        let (mut server, mut other) = ("a.example".to_owned(), "https://b.example:1".to_owned());
        switch(&mut server, &mut other);
        assert_eq!([server, other], ["https://a.example", "a.example"]);
    }

    #[test]
    fn can_be_chosen_before_there_is_an_address() {
        let (mut server, mut other) = (String::new(), String::new());
        switch(&mut server, &mut other);
        assert!(is_secure(&server) && shown(&server).is_empty());
        let account = Account {
            enabled: true,
            server: server.clone(),
            user: "ada".into(),
            token: "abcd".into(),
        };
        assert!(!account.is_complete());
        assert_eq!(
            typed("me.example", is_secure(&server)),
            "https://me.example"
        );
        switch(&mut server, &mut other);
        assert_eq!(server, "");
    }
}
