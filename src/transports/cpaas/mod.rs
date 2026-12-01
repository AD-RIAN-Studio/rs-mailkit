//! Zoho CPaaS transport types and senders.
//!
//! Shared HTTP contracts live in [`crate::transports::http`]; common JSON and
//! bulk helpers live in `crate::transports::common`.

#[cfg(feature = "async")]
pub mod async_sender;
pub(crate) mod payload;
pub mod sender;
pub(crate) mod settings;
pub mod types;
