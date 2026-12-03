//! Convenience SDK for Rust plugins. Plugins do not need it: any executable
//! that speaks the protocol over the Unix socket is a valid plugin.

pub use edgeslot_proto::PROTOCOL_VERSION;

/// Returns the SDK version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert!(!super::version().is_empty());
    }
}
