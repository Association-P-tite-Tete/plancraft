//! Vérification des jetons d'accès JWT (RFC 7519) avec les clés publiques de l'émetteur (JWK,
//! RFC 7517), par `ring`. Algorithmes asymétriques seulement : `none` et HMAC sont refusés.

use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use serde_json::Value;

use super::{unb64, AuthError};

/// Algorithmes de signature acceptés.
pub const ALGORITHMS: &[&str] = &[
    "RS256", "RS384", "RS512", "PS256", "PS384", "PS512", "ES256", "ES384", "EdDSA",
];

/// Jeton découpé : en-tête, revendications et signature.
#[derive(Debug, Clone)]
pub struct Jwt {
    pub header: Value,
    pub claims: Value,
    signed: String,
    signature: Vec<u8>,
}

impl Jwt {
    /// Découpe un jeton compact `en-tête.charge.signature`.
    pub fn parse(token: &str) -> Result<Self, AuthError> {
        let mut parts = token.split('.');
        let (Some(h), Some(c), Some(s), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(AuthError::new("token_malformed", ""));
        };
        let json = |part: &str| -> Result<Value, AuthError> {
            serde_json::from_slice(&unb64(part)?)
                .map_err(|_| AuthError::new("token_malformed", "json"))
        };
        Ok(Self {
            header: json(h)?,
            claims: json(c)?,
            signed: format!("{h}.{c}"),
            signature: unb64(s)?,
        })
    }

    pub fn alg(&self) -> &str {
        self.header["alg"].as_str().unwrap_or_default()
    }

    pub fn kid(&self) -> Option<&str> {
        self.header["kid"].as_str()
    }

    /// Vérifie la signature avec la clé `jwk`.
    pub fn verify_signature(&self, jwk: &Value) -> Result<(), AuthError> {
        let alg = self.alg();
        if !ALGORITHMS.contains(&alg) {
            return Err(AuthError::new("algorithm_refused", alg));
        }
        // Une clé qui annonce son algorithme ne sert qu'à lui.
        if let Some(a) = jwk["alg"].as_str() {
            if a != alg {
                return Err(AuthError::new("key_unsuitable", a));
            }
        }
        let field = |name: &str| -> Result<Vec<u8>, AuthError> {
            unb64(
                jwk[name]
                    .as_str()
                    .ok_or_else(|| AuthError::new("invalid_key", name))?,
            )
        };
        let msg = self.signed.as_bytes();
        let bad = |_| AuthError::new("signature_invalid", "");
        match (alg, jwk["kty"].as_str()) {
            (a, Some("RSA")) if a.starts_with("RS") || a.starts_with("PS") => {
                let params: &signature::RsaParameters = match a {
                    "RS256" => &signature::RSA_PKCS1_2048_8192_SHA256,
                    "RS384" => &signature::RSA_PKCS1_2048_8192_SHA384,
                    "RS512" => &signature::RSA_PKCS1_2048_8192_SHA512,
                    "PS256" => &signature::RSA_PSS_2048_8192_SHA256,
                    "PS384" => &signature::RSA_PSS_2048_8192_SHA384,
                    _ => &signature::RSA_PSS_2048_8192_SHA512,
                };
                RsaPublicKeyComponents {
                    n: field("n")?,
                    e: field("e")?,
                }
                .verify(params, msg, &self.signature)
                .map_err(bad)
            }
            ("ES256" | "ES384", Some("EC")) => {
                let (crv, alg): (_, &'static dyn signature::VerificationAlgorithm) =
                    if self.alg() == "ES256" {
                        ("P-256", &signature::ECDSA_P256_SHA256_FIXED)
                    } else {
                        ("P-384", &signature::ECDSA_P384_SHA384_FIXED)
                    };
                if jwk["crv"].as_str() != Some(crv) {
                    return Err(AuthError::new("key_unsuitable", crv));
                }
                let mut point = vec![0x04];
                point.extend(field("x")?);
                point.extend(field("y")?);
                UnparsedPublicKey::new(alg, point)
                    .verify(msg, &self.signature)
                    .map_err(bad)
            }
            ("EdDSA", Some("OKP")) if jwk["crv"].as_str() == Some("Ed25519") => {
                UnparsedPublicKey::new(&signature::ED25519, field("x")?)
                    .verify(msg, &self.signature)
                    .map_err(bad)
            }
            _ => Err(AuthError::new("key_unsuitable", alg)),
        }
    }
}

/// Revendications d'un jeton d'accès : émetteur, audience, validité dans le temps.
pub fn check_claims(
    claims: &Value,
    issuer: &str,
    audience: &str,
    now: u64,
    leeway: u64,
) -> Result<(), AuthError> {
    if claims["iss"].as_str() != Some(issuer) {
        return Err(AuthError::new("issuer_unexpected", ""));
    }
    let aud_ok = match &claims["aud"] {
        Value::String(a) => same_resource(a, audience),
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .any(|a| same_resource(a, audience)),
        _ => false,
    };
    if !aud_ok {
        return Err(AuthError::new("invalid_audience", ""));
    }
    let exp = claims["exp"]
        .as_u64()
        .ok_or_else(|| AuthError::new("token_no_expiry", ""))?;
    if exp + leeway <= now {
        return Err(AuthError::new("token_expired", ""));
    }
    if let Some(nbf) = claims["nbf"].as_u64() {
        if nbf > now + leeway {
            return Err(AuthError::new("token_not_yet_valid", ""));
        }
    }
    Ok(())
}

/// Même ressource : comparaison exacte, à la barre oblique finale près.
fn same_resource(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::b64;
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
    use serde_json::json;

    fn key() -> (EcdsaKeyPair, Value) {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let p = pair.public_key().as_ref();
        let jwk = json!({ "kty": "EC", "crv": "P-256", "kid": "k1",
                          "x": b64(&p[1..33]), "y": b64(&p[33..65]) });
        (pair, jwk)
    }

    fn sign(pair: &EcdsaKeyPair, header: Value, claims: Value) -> String {
        let signed = format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(claims.to_string().as_bytes())
        );
        let sig = pair
            .sign(&ring::rand::SystemRandom::new(), signed.as_bytes())
            .unwrap();
        format!("{signed}.{}", b64(sig.as_ref()))
    }

    #[test]
    fn signature_es256() {
        let (pair, jwk) = key();
        let t = sign(
            &pair,
            json!({"alg": "ES256", "kid": "k1"}),
            json!({"sub": "a"}),
        );
        let jwt = Jwt::parse(&t).unwrap();
        jwt.verify_signature(&jwk).unwrap();
        // Charge modifiée : refus.
        let forged = format!(
            "{}.{}.{}",
            t.split('.').next().unwrap(),
            b64(json!({"sub": "b"}).to_string().as_bytes()),
            t.split('.').nth(2).unwrap()
        );
        assert!(Jwt::parse(&forged).unwrap().verify_signature(&jwk).is_err());
        // Autre clé : refus.
        let (_, other) = key();
        assert!(jwt.verify_signature(&other).is_err());
    }

    #[test]
    fn algorithmes_refuses() {
        let (_, jwk) = key();
        for alg in ["none", "HS256"] {
            let t = format!(
                "{}.{}.",
                b64(json!({"alg": alg}).to_string().as_bytes()),
                b64(b"{}")
            );
            let e = Jwt::parse(&t).unwrap().verify_signature(&jwk).unwrap_err();
            assert_eq!(e.code, "algorithm_refused");
        }
    }

    #[test]
    fn revendications() {
        let ok = json!({"iss": "https://as", "aud": "https://mcp/mcp", "exp": 1000});
        check_claims(&ok, "https://as", "https://mcp/mcp", 900, 0).unwrap();
        let list = json!({"iss": "https://as", "aud": ["x", "https://mcp/mcp/"], "exp": 1000});
        check_claims(&list, "https://as", "https://mcp/mcp", 900, 0).unwrap();
        let aud = json!({"iss": "https://as", "aud": "https://autre/mcp", "exp": 1000});
        assert_eq!(
            check_claims(&aud, "https://as", "https://mcp/mcp", 900, 0)
                .unwrap_err()
                .code,
            "invalid_audience"
        );
        assert!(check_claims(&ok, "https://autre", "https://mcp/mcp", 900, 0).is_err());
        assert!(check_claims(&ok, "https://as", "https://mcp/mcp", 1000, 0).is_err());
        let nbf = json!({"iss": "https://as", "aud": "https://mcp/mcp", "exp": 2000, "nbf": 1500});
        assert!(check_claims(&nbf, "https://as", "https://mcp/mcp", 900, 60).is_err());
        let sans_exp = json!({"iss": "https://as", "aud": "https://mcp/mcp"});
        assert!(check_claims(&sans_exp, "https://as", "https://mcp/mcp", 900, 0).is_err());
    }
}
