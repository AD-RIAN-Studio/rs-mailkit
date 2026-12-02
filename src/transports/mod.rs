//! Pluggable email transports.

#[cfg(feature = "async")]
pub mod blocking_adapter;
pub(crate) mod common;
pub mod console;
#[cfg(feature = "cpaas")]
pub mod cpaas;
#[cfg(any(feature = "http", feature = "async"))]
pub mod http;
pub mod memory;
pub mod sender;
#[cfg(feature = "smtp")]
pub mod smtp;
