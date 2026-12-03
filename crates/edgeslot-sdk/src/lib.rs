//! Convenience SDK for Rust plugins. Plugins do not need it: any executable
//! that speaks the protocol over the inherited control socket is a plugin.
//!
//! ```no_run
//! let client = edgeslot_sdk::Client::from_env()?;
//! let mut out = client.publisher("meter/raw")?;
//! out.send(b"hello")?;
//! # Ok::<(), std::io::Error>(())
//! ```

mod client;
pub mod map;
mod ring;

pub use client::Client;
pub use edgeslot_proto::PROTOCOL_VERSION;
pub use ring::{Publisher, Subscriber, TopicInfo};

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
