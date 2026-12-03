//! Wire protocol shared by the runtime and plugins.
//!
//! - [`msg`]: control messages and their length-prefixed binary encoding.
//! - [`wire`]: sending/receiving messages (and file descriptors) over the
//!   plugin's `SOCK_SEQPACKET` control socket.
//! - [`layout`]: byte layout of the shared-memory topic rings.

pub mod fake;
pub mod layout;
pub mod msg;
pub mod wire;

/// Protocol version spoken over the plugin control socket.
pub const PROTOCOL_VERSION: u32 = 2;

/// Environment variable holding the control socket's fd number.
pub const CONTROL_FD_ENV: &str = "EDGESLOT_CONTROL_FD";

/// Environment variable holding the plugin's name.
pub const PLUGIN_NAME_ENV: &str = "EDGESLOT_PLUGIN";
