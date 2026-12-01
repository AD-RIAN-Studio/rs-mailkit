//! Pluggable email transports.

#[cfg(feature = "async")]
pub mod blocking_adapter;
#[cfg(feature = "cpaas")]
pub(crate) mod common;
pub mod console;
#[cfg(feature = "cpaas")]
pub mod cpaas;
#[cfg(any(feature = "http", feature = "async"))]
pub mod http;
pub mod memory;
pub mod sender;
