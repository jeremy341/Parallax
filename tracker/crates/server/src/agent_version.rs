//! Server-side comparison for the agent version stored on a paired device.

use parallax_core::update::release_version;

/// With enforcement enabled, unknown and malformed stored device versions require an update too.
/// The caller should pass the device version recorded at pairing, not a per-request User-Agent.
pub fn needs_update(reported: Option<&str>, minimum: Option<&str>) -> bool {
    let Some(minimum) = minimum else { return false };
    let Ok(minimum) = release_version(minimum) else {
        return true;
    };
    let Some(reported) = reported else {
        return true;
    };
    match release_version(reported) {
        Ok(reported) => reported < minimum,
        Err(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::needs_update;

    #[test]
    fn compares_reported_versions_semantically() {
        assert!(!needs_update(Some("0.1.19"), None));
        assert!(needs_update(None, Some("0.1.19")));
        assert!(needs_update(Some("0.1.18"), Some("0.1.19")));
        assert!(!needs_update(Some("0.1.19"), Some("0.1.19")));
        assert!(!needs_update(Some("0.1.20"), Some("0.1.19")));
        assert!(needs_update(Some("unknown"), Some("0.1.19")));
    }
}
