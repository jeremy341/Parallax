//! The key in the login keychain of macOS. Never run on a Mac, only type-checked.

use security_framework::passwords::{get_generic_password, set_generic_password};

const SERVICE: &str = "app.parallax.desktop";
const ACCOUNT: &str = "recording key";
/// `errSecItemNotFound`
const NOT_FOUND: i32 = -25300;

/// The key, or with `make` a new one if the keychain has none. A keychain that refuses or is locked is an error, never
/// a reason for a new key.
pub fn key(make: bool) -> Result<[u8; 32], String> {
    let refused = |error: security_framework::base::Error| format!("The keychain refused: {error}");
    match get_generic_password(SERVICE, ACCOUNT) {
        Ok(key) => key
            .try_into()
            .map_err(|_| "The recording key in the keychain is damaged.".to_string()),
        Err(error) if error.code() == NOT_FOUND && make => {
            let mut key = [0_u8; 32];
            getrandom::fill(&mut key).map_err(|_| "No random bytes to make a key from.".to_string())?;
            set_generic_password(SERVICE, ACCOUNT, &key).map_err(refused)?;
            Ok(key)
        }
        Err(error) if error.code() == NOT_FOUND => {
            Err("The keychain has no recording key yet.".to_string())
        }
        Err(error) => Err(refused(error)),
    }
}
