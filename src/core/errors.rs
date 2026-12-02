//! Error hierarchy for `rs-mailkit`.
//!
//! TypeScript throws `MailKitError`, `ConfigurationError`, `TransportError`,
//! and `TemplateError`. Rust returns [`MailKitError`] from client operations
//! and specialized error types from transports/renderers.

use std::error::Error;
use std::fmt;

use serde_json::Value;

/// Returns the source error from an optional boxed error.
pub(crate) fn source_ref<'a>(
    source: &'a Option<Box<dyn Error + Send + Sync + 'static>>,
) -> Option<&'a (dyn Error + 'static)> {
    source
        .as_ref()
        .map(|source| source.as_ref() as &(dyn Error + 'static))
}

/// Thrown when transport configuration is missing or invalid.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ConfigurationError {
    /// Human-readable error message.
    pub message: String,
}

impl ConfigurationError {
    /// Creates a configuration error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Thrown when template rendering or DTO validation fails.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct TemplateError {
    /// Human-readable error message.
    pub message: String,
}

impl TemplateError {
    /// Creates a template error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Thrown when an email transport fails to dispatch an email.
#[derive(Debug)]
pub struct TransportError {
    /// Human-readable error message.
    pub message: String,
    /// Identifier of the transport that failed.
    pub transport_name: String,
    /// HTTP status code, when the failure came from a provider response.
    pub status_code: Option<u16>,
    /// Raw provider response body, when available.
    pub response_body: Option<String>,
    pub(crate) raw_response: Option<Box<Value>>,
    /// Underlying error, when available.
    pub cause: Option<Box<dyn Error + Send + Sync + 'static>>,
}

impl TransportError {
    /// Creates a transport error with no provider details.
    pub fn new(message: impl Into<String>, transport_name: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            transport_name: transport_name.into(),
            status_code: None,
            response_body: None,
            raw_response: None,
            cause: None,
        }
    }

    /// Sets the HTTP status code.
    pub fn with_status_code(mut self, status_code: u16) -> Self {
        self.status_code = Some(status_code);
        self
    }

    /// Sets the raw response body.
    pub fn with_response_body(mut self, response_body: impl Into<String>) -> Self {
        self.response_body = Some(response_body.into());
        self
    }

    /// Sets the parsed raw response.
    pub fn with_raw_response(mut self, raw_response: Value) -> Self {
        self.raw_response = Some(Box::new(raw_response));
        self
    }

    /// Returns the parsed raw provider response, when available.
    pub fn raw_response(&self) -> Option<&Value> {
        self.raw_response.as_deref()
    }

    /// Sets the underlying cause.
    pub fn with_cause(mut self, cause: Box<dyn Error + Send + Sync + 'static>) -> Self {
        self.cause = Some(cause);
        self
    }

    /// Creates an error for an unsupported optional capability.
    pub(crate) fn unsupported(transport_name: &str, method: &str) -> Self {
        Self::new(
            format!("Transport `{transport_name}` does not support `{method}`."),
            transport_name,
        )
    }
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for TransportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        source_ref(&self.cause)
    }
}

/// Base error returned by client operations.
#[derive(Debug, thiserror::Error)]
pub enum MailKitError {
    /// Transport configuration is missing or invalid.
    #[error(transparent)]
    Configuration(#[from] ConfigurationError),
    /// A transport failed to dispatch an email.
    #[error(transparent)]
    Transport(#[from] TransportError),
    /// Template rendering or DTO validation failed.
    #[error(transparent)]
    Template(#[from] TemplateError),
}

impl MailKitError {
    /// Whether this error is a configuration error.
    pub fn is_configuration(&self) -> bool {
        matches!(self, Self::Configuration(_))
    }

    /// Whether this error is a transport error.
    pub fn is_transport(&self) -> bool {
        matches!(self, Self::Transport(_))
    }

    /// Whether this error is a template error.
    pub fn is_template(&self) -> bool {
        matches!(self, Self::Template(_))
    }
}
