//! Blocking HTTP client contract and the default `ureq` implementation.

use crate::transports::http::types::{HttpError, HttpRequest, HttpResponse};

/// Synchronous HTTP transport contract.
///
/// HTTP-based transports accept this as a trait object so tests and callers can
/// inject custom clients without making network calls.
pub trait HttpClient: Send + Sync {
    /// Executes a request and returns the raw response.
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError>;
}

/// Default synchronous client built on `ureq`.
///
/// The agent is configured with `http_status_as_error(false)` so 4xx/5xx
/// responses are returned as normal [`HttpResponse`] values and their bodies
/// can be parsed by providers instead of becoming client errors.
pub struct UreqHttpClient {
    agent: ureq::Agent,
}

impl UreqHttpClient {
    /// Creates a client with the default `ureq` configuration.
    pub fn new() -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
        }
    }
}

impl Default for UreqHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for UreqHttpClient {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        let mut builder = self.agent.post(&request.url);
        for (name, value) in &request.headers {
            builder = builder.header(name.as_str(), value.as_str());
        }

        let mut response = builder
            .send(request.body.as_str())
            .map_err(|error| HttpError::new(error.to_string()).with_source(Box::new(error)))?;

        let status = response.status().as_u16();
        let status_text = response
            .status()
            .canonical_reason()
            .unwrap_or("")
            .to_string();
        let body = response
            .body_mut()
            .read_to_string()
            .map_err(|error| HttpError::new(error.to_string()).with_source(Box::new(error)))?;

        Ok(HttpResponse {
            status,
            status_text,
            body,
        })
    }
}
