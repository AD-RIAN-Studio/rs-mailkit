//! Shared HTTP abstractions for HTTP-based transports.
//!
//! Provider crates depend on these contracts instead of defining their own
//! request/response or client types.

#[cfg(feature = "async")]
pub mod async_client;
#[cfg(feature = "http")]
pub mod sync_client;
pub mod types;
