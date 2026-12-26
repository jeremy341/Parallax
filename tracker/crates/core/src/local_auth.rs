//! How the CLI and the desktop app talk to parallaxd's local API without ever sending the secret in `local-api.secret`.
//! Both ends show they know it with HMACs over fresh nonces, so whatever else holds the port learns nothing it can use:
//! first the daemon proves itself on [`CHALLENGE_PATH`], then the call is signed with the nonce it gave, which counts
//! once, and the reply is signed back.
//!
//! The desktop app, which does not depend on this crate, includes this file by path: only std and sha2 are used.

use sha2::{Digest, Sha256};

pub const CHALLENGE_PATH: &str = "/v1/challenge";
pub const CLIENT_NONCE_HEADER: &str = "X-Parallax-Client-Nonce";
/// The daemon's nonce, from the challenge.
pub const NONCE_HEADER: &str = "X-Parallax-Nonce";
/// The call's signature, as [`sign`] makes it.
pub const AUTH_HEADER: &str = "X-Parallax-Auth";
/// The daemon's signature on its reply to a signed call.
pub const PROOF_HEADER: &str = "X-Parallax-Proof";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn digest(body: &[u8]) -> String {
    hex(&Sha256::digest(body))
}

/// HMAC-SHA256 (RFC 2104) of the parts, each on its own line, under a label for this protocol.
pub fn mac(secret: &str, parts: &[&str]) -> String {
    let message = parts
        .iter()
        .fold(String::from("parallax-local-v1"), |m, part| m + "\n" + part);
    hex(&hmac_sha256(secret.as_bytes(), message.as_bytes()))
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > block.len() {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    inner.update(message);
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    let mut out = [0u8; 32];
    out.copy_from_slice(&outer.finalize());
    out
}

/// Compares two signatures in a time that does not depend on where they differ.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |diff, (x, y)| diff | (x ^ y))
            == 0
}

pub fn well_formed_nonce(nonce: &str) -> bool {
    (16..=128).contains(&nonce.len())
        && nonce
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

pub fn server_proof(secret: &str, client_nonce: &str, nonce: &str) -> String {
    mac(secret, &["server", client_nonce, nonce])
}

/// The two nonces of one call.
#[derive(Clone, Copy)]
pub struct Exchange<'a> {
    pub nonce: &'a str,
    pub client_nonce: &'a str,
}

impl Exchange<'_> {
    pub fn request_mac(&self, secret: &str, method: &str, path: &str, body_digest: &str) -> String {
        mac(
            secret,
            &[
                "request",
                self.nonce,
                self.client_nonce,
                method,
                path,
                body_digest,
            ],
        )
    }

    /// The value of [`AUTH_HEADER`]. The body's digest goes along so the daemon can check the signature before it reads
    /// the body.
    pub fn sign(&self, secret: &str, method: &str, path: &str, body: &[u8]) -> String {
        let body = digest(body);
        format!("{body}.{}", self.request_mac(secret, method, path, &body))
    }

    pub fn reply_proof(&self, secret: &str, status: u16, body: &[u8]) -> String {
        mac(
            secret,
            &[
                "reply",
                self.nonce,
                self.client_nonce,
                &status.to_string(),
                &digest(body),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc_4231() {
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hex(&hmac_sha256(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            )),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn every_part_of_a_call_is_signed_and_the_kinds_never_stand_in_for_each_other() {
        let call = Exchange {
            nonce: "n",
            client_nonce: "c",
        };
        let signed = call.sign("s", "POST", "/v1/pause", b"{}");
        for other in [
            call.sign("t", "POST", "/v1/pause", b"{}"),
            call.sign("s", "GET", "/v1/pause", b"{}"),
            call.sign("s", "POST", "/v1/resume", b"{}"),
            call.sign("s", "POST", "/v1/pause", b"{ }"),
            Exchange { nonce: "m", ..call }.sign("s", "POST", "/v1/pause", b"{}"),
            Exchange {
                client_nonce: "d",
                ..call
            }
            .sign("s", "POST", "/v1/pause", b"{}"),
        ] {
            assert_ne!(signed, other);
        }
        assert_ne!(server_proof("s", "c", "n"), call.reply_proof("s", 200, b""));
        assert!(same("ab", "ab") && !same("ab", "ac") && !same("ab", "abc"));
        assert!(
            well_formed_nonce("abcdefgh-1234_5678.z")
                && !well_formed_nonce("short")
                && !well_formed_nonce("abcdefgh\n12345678")
        );
    }
}
