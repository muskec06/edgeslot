//! Pieces of the `mqtt-bridge` plugin: a minimal MQTT 3.1.1 publisher
//! codec, the outbox (memory queue that spills to a bounded disk spool),
//! record-to-JSON formatting, and a tiny broker for tests.

pub mod broker;
pub mod config;
pub mod format;
pub mod mqtt;
pub mod outbox;
