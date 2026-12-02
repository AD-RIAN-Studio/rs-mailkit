//! Transporter contract for the synchronous SMTP sender.

use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::transports::smtp::message::SmtpMailMessage;

/// Protocol client used by [`SmtpSender`](super::sender::SmtpSender).
///
/// The default implementation is backed by `lettre`. A custom implementation
/// can be supplied through [`SmtpConfig::transporter`](super::config::SmtpConfig::transporter),
/// primarily for tests and advanced clients.
pub trait SmtpTransporter: Send + Sync {
    /// Sends one message.
    fn send(&self, message: &SmtpMailMessage) -> Result<SmtpSendInfo, SmtpTransportError>;

    /// Verifies the connection and authentication without sending a message.
    fn verify(&self) -> Result<bool, SmtpTransportError>;

    /// Closes the underlying connection/client.
    fn close(&self);
}

/// Information returned by a successful SMTP send.
///
/// Serialized into [`SendResult::raw_response`](crate::core::types::SendResult::raw_response)
/// using camelCase field names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SmtpSendInfo {
    /// Generated `Message-ID` header value, including angle brackets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// SMTP response, for example `250 2.0.0 Ok: queued`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response: Option<String>,
    /// Envelope recipients accepted by the send.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accepted: Vec<String>,
}

/// An SMTP protocol or connection failure.
#[derive(Debug)]
pub struct SmtpTransportError {
    /// Human-readable failure detail.
    pub message: String,
    /// SMTP response code, when the failure came from a server response.
    pub status_code: Option<u16>,
    /// SMTP response text, when available.
    pub response_body: Option<String>,
    source: Option<Box<dyn Error + Send + Sync + 'static>>,
}

impl SmtpTransportError {
    /// Creates an SMTP transport error.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status_code: None,
            response_body: None,
            source: None,
        }
    }

    /// Sets the SMTP response code.
    pub fn with_status_code(mut self, status_code: u16) -> Self {
        self.status_code = Some(status_code);
        self
    }

    /// Sets the SMTP response text.
    pub fn with_response_body(mut self, response_body: impl Into<String>) -> Self {
        self.response_body = Some(response_body.into());
        self
    }

    /// Sets the underlying error.
    pub fn with_source(mut self, source: Box<dyn Error + Send + Sync + 'static>) -> Self {
        self.source = Some(source);
        self
    }

    /// Builds the JSON value stored as the raw provider response.
    pub(crate) fn to_json(&self) -> Value {
        let mut value = serde_json::Map::new();
        value.insert("message".to_string(), Value::String(self.message.clone()));
        if let Some(status_code) = self.status_code {
            value.insert("responseCode".to_string(), Value::from(status_code));
        }
        if let Some(response_body) = &self.response_body {
            value.insert("response".to_string(), Value::String(response_body.clone()));
        }
        Value::Object(value)
    }
}

impl fmt::Display for SmtpTransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for SmtpTransportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_ref()
            .map(|source| source.as_ref() as &(dyn Error + 'static))
    }
}
