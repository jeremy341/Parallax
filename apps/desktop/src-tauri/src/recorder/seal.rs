//! Encryption of everything the recorder keeps. On Windows it is the protection Windows gives each account (DPAPI):
//! Windows holds the keys and checks that nothing was altered. Elsewhere it is `aead.rs`, with a key that the key
//! store of the account holds.
//!
//! It keeps other accounts, and whoever gets hold of the disk, from reading the files. It does not keep out a program
//! that runs as the same user.

use std::io;

/// `context` says what the bytes are. They only open again under the same one, so files cannot be swapped.
#[derive(Clone, Copy)]
pub struct Seal {
    pub close: fn(bytes: &[u8], context: &str) -> io::Result<Vec<u8>>,
    pub open: fn(bytes: &[u8], context: &str) -> io::Result<Vec<u8>>,
}

#[cfg(windows)]
pub const OS: Seal = Seal {
    close: dpapi::close,
    open: dpapi::open,
};

/// Whether what is sealed can be opened and new things sealed. Windows always can. `make` says that the user asked
/// for it just now: only then is a key made, or the user asked to unlock the key store. The error says why not.
#[cfg(windows)]
pub fn ready(_make: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
#[path = "aead.rs"]
mod aead;
#[cfg(not(windows))]
pub use aead::{ready, OS};

#[cfg(windows)]
mod dpapi {
    use std::io;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn blob(bytes: &[u8]) -> io::Result<CRYPT_INTEGER_BLOB> {
        Ok(CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidInput)?,
            pbData: bytes.as_ptr().cast_mut(),
        })
    }

    /// Copies what Windows allocated and gives it back.
    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if out.pbData.is_null() {
            return Vec::new();
        }
        // SAFETY: the call that filled `out` succeeded, so it points to that many bytes, freed once here.
        unsafe {
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            LocalFree(Some(HLOCAL(out.pbData.cast())));
            bytes
        }
    }

    pub fn close(bytes: &[u8], context: &str) -> io::Result<Vec<u8>> {
        let (input, context) = (blob(bytes)?, blob(context.as_bytes())?);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: the inputs outlive the call, which only reads them.
        unsafe {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                Some(&context),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        Ok(take(out))
    }

    pub fn open(bytes: &[u8], context: &str) -> io::Result<Vec<u8>> {
        let (input, context) = (blob(bytes)?, blob(context.as_bytes())?);
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: the inputs outlive the call, which only reads them.
        unsafe {
            CryptUnprotectData(
                &input,
                None,
                Some(&context),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        Ok(take(out))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_the_same_context_opens_what_was_sealed_and_a_changed_byte_does_not() {
            let secret = b"a picture of the screen".repeat(40);
            let mut sealed = close(&secret, "run/1").unwrap();
            assert!(!sealed.windows(9).any(|part| part == b"a picture"));
            assert_eq!(open(&sealed, "run/1").unwrap(), secret);
            assert!(open(&sealed, "run/2").is_err());
            let last = sealed.len() - 1;
            sealed[last] ^= 1;
            assert!(open(&sealed, "run/1").is_err());
            assert!(open(b"not sealed", "run/1").is_err());
        }
    }
}
