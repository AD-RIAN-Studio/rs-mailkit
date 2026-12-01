//! Provider-agnostic HTTP request, response, and error types.

use std::error::Error;
use std::fmt;

/// An HTTP request issued by an HTTP-based transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    /// Absolute request URL.
    pub url: String,
    /// Request headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Request body.
    pub body: String,
}

/// An HTTP response returned by a synchronous or async HTTP client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// HTTP status text, when available.
    pub status_text: String,
    /// Response body decoded as UTF-8.
    pub body: String,
}

/// An HTTP transport failure.
#[derive(Debug)]
pub struct HttpError {
    /// Human-readable message.
    pub message: String,
    /// Underlying error, when available.
    pub source: Option<Box<dyn Error + Send + Sync + 'static>>,
}

impl HttpError {
    /// Creates an HTTP error without a source.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    /// Sets the underlying source error.
    pub fn with_source(mut self, source: Box<dyn Error + Send + Sync + 'static>) -> Self {
        self.source = Some(source);
        self
    }
}

impl fmt::Display for HttpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for HttpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| source.as_ref() as &(dyn Error + 'static))
    }
}
