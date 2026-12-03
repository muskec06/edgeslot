//! Wire protocol types shared by the runtime and plugins.
//!
//! Message definitions arrive in later steps; for now this crate only fixes
//! the protocol version both sides must agree on.

/// Protocol version spoken over the plugin Unix socket.
pub const PROTOCOL_VERSION: u32 = 0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_version_is_pre_release() {
        assert_eq!(PROTOCOL_VERSION, 0);
    }
}
