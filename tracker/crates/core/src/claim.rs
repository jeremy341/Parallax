//! A frozen claim: what stood behind a submission when it was sent, hashed and signed by the server. Checking one needs
//! the file and the server's public key, nothing else.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::attest::{PublicKey, ServerKey};

pub const TYPE: &str = "parallax-claim-v2";

/// As it is stored and downloaded. `claim` is the exact text that was hashed and signed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Signed {
    pub claim: String,
    pub hash: String,
    #[serde(default)]
    pub key_id: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
    /// The chain records behind `chains_hash` in the claim, as hashed. Given to the participant and the reviewers, not
    /// to programs: they show how much was recorded outside what was sent in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chains: Option<String>,
}

pub fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

pub fn freeze(document: &Value, key: Option<&ServerKey>) -> Signed {
    let claim = crate::event::canonical_text(document);
    Signed {
        hash: hash(&claim),
        chains: None,
        key_id: key.map(|k| k.public().key_id),
        signature: key.map(|k| k.sign(claim.as_bytes())),
        claim,
    }
}

/// The claim, once the hash and the signature by one of `keys` hold. The keys must come from the server, never from
/// the file being checked.
pub fn verify(signed: &Signed, keys: &[PublicKey]) -> Result<Value> {
    if hash(&signed.claim) != signed.hash {
        bail!("the claim was changed: its hash does not match");
    }
    let (Some(key_id), Some(signature)) = (&signed.key_id, &signed.signature) else {
        bail!("the claim is not signed: the server had no key when it was made");
    };
    let Some(key) = keys.iter().find(|k| &k.key_id == key_id) else {
        bail!("none of the given keys has the id {key_id:?}");
    };
    if !key.verifies(signed.claim.as_bytes(), signature) {
        bail!("the signature does not match: this is not what the server signed");
    }
    let claim: Value = serde_json::from_str(&signed.claim).context("the claim is not JSON")?;
    if claim["type"] != TYPE {
        bail!("not a claim this version knows");
    }
    if let Some(chains) = &signed.chains {
        if claim["chains_hash"].as_str() != Some(&hash(chains)) {
            bail!("the chain records are not the ones the claim was made with");
        }
    }
    Ok(claim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_signed_text_verifies() {
        let key = ServerKey::parse("k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=").unwrap();
        let other = ServerKey::parse("k1:AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=").unwrap();
        let signed = freeze(&json!({ "type": TYPE, "counted_secs": 60 }), Some(&key));
        assert_eq!(verify(&signed, &[key.public()]).unwrap()["counted_secs"], 60);
        assert!(verify(&signed, &[other.public()]).is_err());
        assert!(verify(&signed, &[]).is_err());
        let mut changed = signed.clone();
        changed.claim = changed.claim.replace("60", "61");
        assert!(verify(&changed, &[key.public()]).is_err());
        changed.hash = blake3::hash(changed.claim.as_bytes()).to_hex().to_string();
        assert!(verify(&changed, &[key.public()]).is_err(), "a fixed up hash is still not signed");
        assert!(verify(&freeze(&json!({ "type": TYPE }), None), &[key.public()]).is_err());

        let records = r#"[{"device":1,"events":9}]"#;
        let mut with = freeze(&json!({ "type": TYPE, "chains_hash": hash(records) }), Some(&key));
        assert!(verify(&with, &[key.public()]).is_ok(), "the records may be left out");
        with.chains = Some(records.into());
        assert!(verify(&with, &[key.public()]).is_ok());
        with.chains = Some(records.replace('9', "8"));
        assert!(verify(&with, &[key.public()]).is_err());
    }
}
