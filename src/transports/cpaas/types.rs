//! Zoho CPaaS configuration, request payloads, and response types.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::core::types::Recipient;

#[cfg(feature = "async")]
use crate::transports::http::async_client::AsyncHttpClient;
use crate::transports::http::sync_client::HttpClient;

/// Configuration for [`CpaasHttpSender`](super::sender::CpaasHttpSender) and
/// [`AsyncCpaasHttpSender`](super::async_sender::AsyncCpaasHttpSender).
#[derive(Clone)]
pub struct CpaasHttpConfig {
    /// Zoho CPaaS API host domain (e.g. `cpaas.zoho.com`).
    pub api_host: Option<String>,
    /// Zoho CPaaS API key.
    pub api_token: String,
    /// Default verified sender email address.
    pub from: Recipient,
    /// When `true`, template sends use `template_alias` instead of
    /// `template_key`.
    pub prefer_template_alias: bool,
    /// Optional custom synchronous HTTP client.
    pub http_client: Option<Arc<dyn HttpClient>>,
    /// Optional custom async HTTP client.
    #[cfg(feature = "async")]
    pub async_http_client: Option<Arc<dyn AsyncHttpClient>>,
}

impl CpaasHttpConfig {
    /// Creates a configuration with the required token and sender.
    pub fn new(api_token: impl Into<String>, from: impl Into<Recipient>) -> Self {
        Self {
            api_host: None,
            api_token: api_token.into(),
            from: from.into(),
            prefer_template_alias: false,
            http_client: None,
            #[cfg(feature = "async")]
            async_http_client: None,
        }
    }

    /// Sets the API host.
    pub fn api_host(mut self, api_host: impl Into<String>) -> Self {
        self.api_host = Some(api_host.into());
        self
    }

    /// Enables or disables template-alias selection.
    pub fn prefer_template_alias(mut self, enabled: bool) -> Self {
        self.prefer_template_alias = enabled;
        self
    }

    /// Sets a custom synchronous HTTP client.
    pub fn http_client(mut self, client: Arc<dyn HttpClient>) -> Self {
        self.http_client = Some(client);
        self
    }

    /// Sets a custom async HTTP client.
    #[cfg(feature = "async")]
    pub fn async_http_client(mut self, client: Arc<dyn AsyncHttpClient>) -> Self {
        self.async_http_client = Some(client);
        self
    }
}

/// A `{ address, name }` object in a CPaaS payload.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasAddressObject {
    /// Email address.
    pub address: String,
    /// Optional display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A `{ email_address }` recipient wrapper.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasRecipientWrapper {
    /// Address object.
    pub email_address: CpaasAddressObject,
}

/// A batch-template recipient with optional merge data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasBatchTemplateRecipient {
    /// Address object.
    pub email_address: CpaasAddressObject,
    /// Per-recipient merge variables.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_info: Option<HashMap<String, String>>,
}

/// An attachment in a CPaaS payload.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasAttachmentPayload {
    /// File name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Base64-encoded content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Key of a cached uploaded file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_cache_key: Option<String>,
    /// MIME type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// Content ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cid: Option<String>,
}

/// Single-send payload (`POST /v1.1/email`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasSendPayload {
    /// Sender.
    pub from: CpaasAddressObject,
    /// Recipients.
    pub to: Vec<CpaasRecipientWrapper>,
    /// Subject.
    pub subject: String,
    /// HTML body.
    pub htmlbody: String,
    /// Optional plain-text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textbody: Option<String>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional Reply-To addresses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Vec<CpaasAddressObject>>,
    /// Optional attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<CpaasAttachmentPayload>>,
}

/// Batch-send payload (`POST /v1.1/email/batch`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasBatchSendPayload {
    /// Sender.
    pub from: CpaasAddressObject,
    /// Recipients.
    pub to: Vec<CpaasRecipientWrapper>,
    /// Subject.
    pub subject: String,
    /// HTML body.
    pub htmlbody: String,
    /// Optional plain-text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub textbody: Option<String>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional Reply-To addresses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Vec<CpaasAddressObject>>,
    /// Optional attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<CpaasAttachmentPayload>>,
    /// Click tracking flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Open tracking flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Bounce address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Client reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
}

/// Single known-template payload (`POST /v1.1/email/template`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasTemplateSendPayload {
    /// Template key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_key: Option<String>,
    /// Template alias.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_alias: Option<String>,
    /// Sender.
    pub from: CpaasAddressObject,
    /// Recipients.
    pub to: Vec<CpaasRecipientWrapper>,
    /// Merge variables.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_info: Option<HashMap<String, String>>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional Reply-To addresses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Vec<CpaasAddressObject>>,
    /// Optional attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<CpaasAttachmentPayload>>,
    /// Click tracking flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Open tracking flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Bounce address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Client reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
}

/// Batch known-template payload (`POST /v1.1/email/template/batch`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasBatchTemplateSendPayload {
    /// Template key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_key: Option<String>,
    /// Template alias.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_alias: Option<String>,
    /// Sender.
    pub from: CpaasAddressObject,
    /// Recipients with merge data.
    pub to: Vec<CpaasBatchTemplateRecipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<Vec<CpaasRecipientWrapper>>,
    /// Optional Reply-To addresses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Vec<CpaasAddressObject>>,
    /// Optional attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<CpaasAttachmentPayload>>,
    /// Click tracking flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Open tracking flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Bounce address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Client reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
}

/// One entry in a Zoho CPaaS success `data` array.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasResponseItem {
    /// Response code, e.g. `"EM_104"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Human-readable message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Message ID returned by the single-send endpoint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
}

/// Zoho CPaaS success response body.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasSuccessResponse {
    /// Response entries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Vec<CpaasResponseItem>>,
    /// Provider message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Request identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

/// Zoho CPaaS error `data`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasErrorData {
    /// Error code, e.g. `"TM_3004"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// Error message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Zoho CPaaS error response body.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpaasErrorResponse {
    /// Error details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<CpaasErrorData>,
    /// Provider message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
