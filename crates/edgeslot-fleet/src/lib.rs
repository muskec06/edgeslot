//! Edgeslot fleet server (D-137, D-138): device enrollment, health,
//! rollouts and the web panel, as one static binary. Protocol:
//! docs/FLEET.md.

pub mod actions;
pub mod alerts;
pub mod anchor;
pub mod api;
pub mod approval;
pub mod backup;
pub mod configs;
pub mod daily;
pub mod demo;
pub mod devdays;
pub mod devices;
pub mod diff;
pub mod dist;
pub mod fill;
pub mod groups;
pub mod history;
pub mod http;
pub mod logs;
pub mod metrics;
pub mod monthly;
pub mod observe;
pub mod oidc;
pub mod releases;
pub mod report;
pub mod rollouts;
pub mod rsa;
pub mod scope;
pub mod sites;
pub mod store;
pub mod tokens;
pub mod totp;
pub mod upgrade;
pub mod users;
pub mod web;
pub mod windows;
