//! The `edgeslot` tool: everything that touches the network, kept
//! out of the runtime. A repository is a folder of `.slot` files with a
//! signed index; it can be served by any static HTTP server or read as a
//! local folder. Packages keep their own signatures; the index signature
//! makes the package list and its hashes trustworthy over plain HTTP.

pub mod agent;
pub mod audit;
pub mod compose;
pub mod delta;
pub mod fetch;
pub mod fleet;
pub mod http;
pub mod import;
pub mod index;
pub mod keys;
pub mod oci;
pub mod quiet;
pub mod repo;
pub mod trial;
pub mod yaml;
