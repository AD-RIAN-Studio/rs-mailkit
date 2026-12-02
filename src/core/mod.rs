//! Core domain models, errors, and the client facade.

pub mod addressing;
pub mod client;
pub mod errors;
pub mod types;

#[cfg(feature = "async")]
pub mod async_client;
