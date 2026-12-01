//! Async HTTP client contract and the default `reqwest` implementation.

use async_trait::async_trait;

use crate::core::errors::ConfigurationError;
use crate::transports::http::types::{HttpError, HttpRequest, HttpResponse};

/// Async HTTP transport contract.
///
/// HTTP-based async transports accept this as a trait object so tests and
/// callers can inject custom clients without making network calls.
#[async_trait]
pub trait AsyncHttpClient: Send + Sync {
    /// Executes a request and returns the raw response.
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError>;
}

/// Default async client built on `reqwest` with rustls.
pub struct ReqwestAsyncHttpClient {
    client: reqwest::Client,
}

impl ReqwestAsyncHttpClient {
    /// Creates a `reqwest` client.
    pub fn new() -> Result<Self, ConfigurationError> {
        let client = reqwest::Client::builder().build().map_err(|error| {
            ConfigurationError::new(format!(
                "ReqwestAsyncHttpClient: Failed to build HTTP client: {error}"
            ))
        })?;
        Ok(Self { client })
    }
}

fn http_error(error: reqwest::Error) -> HttpError {
    HttpError::new(error.to_string()).with_source(Box::new(error))
}

#[async_trait]
impl AsyncHttpClient for ReqwestAsyncHttpClient {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        let HttpRequest { url, headers, body } = request;

        let mut builder = self.client.post(&url);
        for (name, value) in &headers {
            builder = builder.header(name.as_str(), value.as_str());
        }

        let response = builder.body(body).send().await.map_err(http_error)?;
        let status = response.status().as_u16();
        let status_text = response
            .status()
            .canonical_reason()
            .unwrap_or("")
            .to_string();
        let body = response.text().await.map_err(http_error)?;

        Ok(HttpResponse {
            status,
            status_text,
            body,
        })
    }
}
