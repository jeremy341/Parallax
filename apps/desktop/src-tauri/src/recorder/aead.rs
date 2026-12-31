//! Sealing where there is no DPAPI: XChaCha20-Poly1305 (RustCrypto, audited by NCC Group), a new random nonce every
//! time and the context as associated data. The key is 32 random bytes that only the key store of the account keeps:
//! the Secret Service on Linux, the Keychain on macOS. It is never written to a file, and without a key store there
//! is no recording.

use std::io;
use std::sync::{Mutex, PoisonError};

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

use super::Seal;

#[cfg(target_os = "linux")]
#[path = "secret_service.rs"]
mod store;
#[cfg(target_os = "macos")]
#[path = "keychain.rs"]
mod store;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod store {
    pub fn key(_: bool) -> Result<[u8; 32], String> {
        Err("This system has no key store that Parallax knows.".to_string())
    }
}

pub const OS: Seal = Seal { close, open };

/// The first byte of everything sealed, should the way of sealing ever change.
const VERSION: u8 = 1;
const NONCE: usize = 24;

/// Asked from the key store once, and held for as long as the app runs.
static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);

pub fn ready(make: bool) -> Result<(), String> {
    let mut held = KEY.lock().unwrap_or_else(PoisonError::into_inner);
    if held.is_none() {
        *held = Some(store::key(make)?);
    }
    Ok(())
}

fn cipher() -> io::Result<XChaCha20Poly1305> {
    let held = *KEY.lock().unwrap_or_else(PoisonError::into_inner);
    let key = held.ok_or(io::ErrorKind::NotFound)?;
    Ok(XChaCha20Poly1305::new(&key.into()))
}

fn close(bytes: &[u8], context: &str) -> io::Result<Vec<u8>> {
    let mut nonce = [0; NONCE];
    getrandom::fill(&mut nonce).map_err(|_| io::ErrorKind::Other)?;
    let payload = Payload {
        msg: bytes,
        aad: context.as_bytes(),
    };
    let sealed = cipher()?
        .encrypt(XNonce::from_slice(&nonce), payload)
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    Ok([&[VERSION][..], &nonce, &sealed].concat())
}

fn open(bytes: &[u8], context: &str) -> io::Result<Vec<u8>> {
    let [VERSION, rest @ ..] = bytes else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    if rest.len() < NONCE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (nonce, sealed) = rest.split_at(NONCE);
    let payload = Payload {
        msg: sealed,
        aad: context.as_bytes(),
    };
    cipher()?
        .decrypt(XNonce::from_slice(nonce), payload)
        .map_err(|_| io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_context_and_key_open_what_was_sealed_and_a_changed_byte_does_not() {
        *KEY.lock().unwrap() = Some([7; 32]);
        let secret = b"a picture of the screen".repeat(40);
        let mut sealed = close(&secret, "run/1").unwrap();
        assert!(!sealed.windows(9).any(|part| part == b"a picture"));
        assert_ne!(close(&secret, "run/1").unwrap(), sealed, "a new nonce");
        assert_eq!(open(&sealed, "run/1").unwrap(), secret);
        assert!(open(&sealed, "run/2").is_err());
        *KEY.lock().unwrap() = Some([8; 32]);
        assert!(open(&sealed, "run/1").is_err(), "another key");
        *KEY.lock().unwrap() = Some([7; 32]);
        let last = sealed.len() - 1;
        sealed[last] ^= 1;
        assert!(open(&sealed, "run/1").is_err());
        assert!(open(b"not sealed", "run/1").is_err());
        assert!(open(&[VERSION, 1, 2], "run/1").is_err());
        *KEY.lock().unwrap() = None;
        assert!(close(&secret, "run/1").is_err(), "no key, nothing kept");
    }
}
