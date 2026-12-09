//! Modbus (RTU and TCP) read-only client pieces for the `modbus-reader`
//! plugin, plus a small simulator used by tests and for manual trials.
//!
//! Only function codes 3 (read holding registers) and 4 (read input
//! registers) are implemented: this plugin never writes to a device.

pub mod config;
pub mod frame;
pub mod preview;
pub mod record;
pub mod sim;
pub mod transport;
