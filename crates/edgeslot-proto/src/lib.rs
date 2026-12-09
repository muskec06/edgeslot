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
pub const PROTOCOL_VERSION: u32 = 3;

/// Environment variable holding the control socket's fd number.
pub const CONTROL_FD_ENV: &str = "EDGESLOT_CONTROL_FD";

/// Environment variable holding the plugin's name.
pub const PLUGIN_NAME_ENV: &str = "EDGESLOT_PLUGIN";

/// Environment variable naming the file where a plugin that declares
/// `[fleet] preview` keeps its latest values (a JSON object), for the fleet
/// panel. Set only for such plugins.
pub const PREVIEW_ENV: &str = "EDGESLOT_PREVIEW";

/// That file's name in the plugin's work folder.
pub const PREVIEW_FILE: &str = ".edgeslot-preview.json";

/// At most this many preview values are sent.
pub const PREVIEW_MAX: usize = 16;
