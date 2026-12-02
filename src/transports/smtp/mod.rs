//! Synchronous SMTP transport.
//!
//! Everything in this module is gated by the `smtp` feature. The `lettre`
//! dependency stays behind the internal adapter; none of its types appear in
//! the exported API.

pub mod config;
pub(crate) mod lettre_transporter;
pub mod message;
pub mod sender;
pub mod transporter;
