//! What a server signs: receipts for uploads and, later, frozen claims. ed25519 with a key id, so keys can change.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The server's word that a chain stood at `head` with `events` events when it got them, at `at_ms` on its clock.
/// Nobody could know `nonce` before, so whatever is chained after it was written later than that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub key_id: String,
    pub device: i64,
    pub head: String,
    pub at_ms: i64,
    pub events: i64,
    pub nonce: String,
    pub sig: String,
}

impl Receipt {
    fn message(&self) -> Vec<u8> {
        crate::event::canonical_text(&json!({
            "type": "parallax-receipt-v1", "key_id": self.key_id, "device": self.device, "head": self.head,
            "at_ms": self.at_ms, "events": self.events, "nonce": self.nonce,
        }))
        .into_bytes()
    }
}

#[derive(Clone)]
pub struct ServerKey {
    pub id: String,
    key: SigningKey,
}

/// The seed is never shown.
impl std::fmt::Debug for ServerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ServerKey({})", self.id)
    }
}

fn check_id(id: &str) -> Option<&str> {
    let ok = (1..=32).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    ok.then_some(id)
}

fn bytes32(b64: &str) -> Option<[u8; 32]> {
    B64.decode(b64.trim()).ok()?.try_into().ok()
}

impl ServerKey {
    /// `id:seed`, the seed 32 bytes in base64.
    pub fn parse(text: &str) -> Option<ServerKey> {
        let (id, seed) = text.trim().split_once(':')?;
        Some(ServerKey { id: check_id(id)?.to_string(), key: SigningKey::from_bytes(&bytes32(seed)?) })
    }

    pub fn public(&self) -> PublicKey {
        PublicKey { key_id: self.id.clone(), public_key: B64.encode(self.key.verifying_key().to_bytes()) }
    }

    pub fn sign(&self, message: &[u8]) -> String {
        B64.encode(self.key.sign(message).to_bytes())
    }

    pub fn receipt(&self, device: i64, head: &str, events: i64, at_ms: i64, nonce: &str) -> Receipt {
        let mut r = Receipt {
            key_id: self.id.clone(), device, head: head.to_string(), at_ms, events, nonce: nonce.to_string(), sig: String::new(),
        };
        r.sig = self.sign(&r.message());
        r
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicKey {
    pub key_id: String,
    pub public_key: String,
}

impl PublicKey {
    /// `id:key`, the key 32 bytes in base64.
    pub fn parse(text: &str) -> Option<PublicKey> {
        let (id, key) = text.trim().split_once(':')?;
        VerifyingKey::from_bytes(&bytes32(key)?).ok()?;
        Some(PublicKey { key_id: check_id(id)?.to_string(), public_key: key.trim().to_string() })
    }

    pub fn verifies(&self, message: &[u8], sig: &str) -> bool {
        let Some(key) = bytes32(&self.public_key).and_then(|b| VerifyingKey::from_bytes(&b).ok()) else { return false };
        let Some(sig) = B64.decode(sig).ok().and_then(|b| Signature::from_slice(&b).ok()) else { return false };
        key.verify_strict(message, &sig).is_ok()
    }

    pub fn signed(&self, r: &Receipt) -> bool {
        r.key_id == self.key_id && self.verifies(&r.message(), &r.sig)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u8) -> ServerKey {
        ServerKey::parse(&format!("k{n}:{}", B64.encode([n; 32]))).unwrap()
    }

    #[test]
    fn a_receipt_is_checked_against_its_key() {
        let r = key(1).receipt(7, "ab", 3, 1000, "cd");
        assert!(key(1).public().signed(&r));
        assert!(!key(2).public().signed(&r));
        for changed in [Receipt { at_ms: 999, ..r.clone() }, Receipt { device: 8, ..r.clone() }, Receipt { head: "ac".into(), ..r.clone() }] {
            assert!(!key(1).public().signed(&changed));
        }
        assert!(!format!("{:?}", key(1)).contains(&B64.encode([1u8; 32])));
        assert!(ServerKey::parse("k1:short").is_none() && ServerKey::parse("bad id:x").is_none());
    }
}
