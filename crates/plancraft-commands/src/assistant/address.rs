//! Adresse d'un service de l'assistant (S14.25/REQ-05 à REQ-08) : `https`, ou `http` sur
//! l'ordinateur même. L'analyse est volontairement étroite : une adresse ambiguë (identifiants,
//! caractères échappés, paramètres) est refusée, pour que l'hôte à qui la clé est rattachée soit
//! toujours celui que le client HTTP joindra.

/// Adresse acceptée, sans `/` final.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    base: String,
    origin: String,
    local: bool,
}

/// Fin d'adresse souvent copiée avec la base, retirée.
const ENDPOINTS: [&str; 2] = ["/chat/completions", "/models"];

impl Address {
    /// `None` : adresse illisible, ou `http` hors de la boucle locale.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (scheme, rest) = text.split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let (authority, path) = match rest.find('/') {
            Some(i) => rest.split_at(i),
            None => (rest, ""),
        };
        let path_ok = path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/-._~:+".contains(c));
        if !path_ok || path.split('/').any(|s| s == "." || s == "..") {
            return None;
        }
        let (host, port) = split_port(authority)?;
        let host = host.to_ascii_lowercase();
        let local = matches!(host.as_str(), "127.0.0.1" | "localhost" | "[::1]");
        let default = match scheme.as_str() {
            "https" => 443,
            "http" if local => 80,
            _ => return None,
        };
        let origin = format!("{scheme}://{host}:{}", port.unwrap_or(default));
        let mut path = path.trim_end_matches('/');
        for end in ENDPOINTS {
            path = path.strip_suffix(end).unwrap_or(path);
        }
        Some(Self {
            base: format!("{origin}{path}"),
            origin,
            local,
        })
    }

    /// Adresse complète, port écrit, sans `/` final.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// Protocole, hôte et port : ce à quoi une clé est rattachée.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Service de l'ordinateur même (boucle locale).
    pub fn is_local(&self) -> bool {
        self.local
    }
}

fn split_port(authority: &str) -> Option<(&str, Option<u16>)> {
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')? + 1;
        let (host, rest) = authority.split_at(end);
        let inner = &host[1..end - 1];
        inner.parse::<std::net::Ipv6Addr>().ok()?;
        match rest {
            "" => (host, None),
            _ => (host, Some(rest.strip_prefix(':')?)),
        }
    } else {
        let (host, port) = match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        };
        let ok = !host.is_empty()
            && !host.starts_with(['.', '-'])
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
        if !ok {
            return None;
        }
        (host, port)
    };
    let port = match port {
        Some(p) if p.chars().all(|c| c.is_ascii_digit()) => {
            Some(p.parse().ok().filter(|p| *p > 0)?)
        }
        Some(_) => return None,
        None => None,
    };
    Some((host, port))
}

#[cfg(test)]
mod tests {
    use super::Address;

    #[test]
    fn req08_adresses_acceptees() {
        for (text, base, local) in [
            (
                "https://Exemple.org/v1/",
                "https://exemple.org:443/v1",
                false,
            ),
            (
                " https://exemple.org:8443/api/chat/completions ",
                "https://exemple.org:8443/api",
                false,
            ),
            ("http://localhost:8001/v1", "http://localhost:8001/v1", true),
            ("http://127.0.0.1:1234", "http://127.0.0.1:1234", true),
            ("http://[::1]:11434/v1", "http://[::1]:11434/v1", true),
        ] {
            let a = Address::parse(text).expect(text);
            assert_eq!((a.base(), a.is_local()), (base, local), "{text}");
            assert_eq!(Address::parse(a.base()).as_ref(), Some(&a), "{text}");
        }
    }

    #[test]
    fn req08_adresses_refusees() {
        for text in [
            "",
            "exemple.org/v1",
            "http://exemple.org/v1",
            "http://192.168.1.20:11434/v1",
            "http://127.0.0.1.exemple.org/v1",
            "http://localhost.exemple.org/v1",
            "http://localhost@exemple.org/v1",
            "https://nom:cle@exemple.org/v1",
            "http://localhost\\@exemple.org/v1",
            "http://127.0.0.1:80@exemple.org/",
            "https://exemple.org#@localhost",
            "https://exemple.org/v1?cle=1",
            "https://exemple.org/%2e%2e/v1",
            "https://exemple.org/a/../v1",
            "https://exemple.org:/v1",
            "https://exemple.org:99999/v1",
            "https://exemple .org/v1",
            "https:///v1",
            "file:///etc/hostname",
            "ftp://localhost/v1",
        ] {
            assert_eq!(Address::parse(text), None, "{text}");
        }
    }
}
