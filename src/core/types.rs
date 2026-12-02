//! Core domain types shared by every transport, renderer, and client.
//!
//! The TypeScript library expresses several shapes as unions
//! (`string | EmailAddress | { email, name }`, `Recipient | Recipient[]`,
//! `string | Uint8Array`). Rust expresses those as enums with `From`
//! conversions so call sites stay ergonomic.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Standard email address representation with an optional display name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EmailAddress {
    /// The email address.
    pub address: String,
    /// Optional display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl EmailAddress {
    /// Creates an address without a display name.
    pub fn new(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            name: None,
        }
    }

    /// Adds or replaces the display name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Legacy/standard `{ email, name }` recipient shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LegacyRecipient {
    /// The email address.
    pub email: String,
    /// Optional display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl LegacyRecipient {
    /// Creates a legacy recipient.
    pub fn new(email: impl Into<String>, name: Option<String>) -> Self {
        Self {
            email: email.into(),
            name,
        }
    }
}

/// Flexible recipient representation mirroring the TypeScript union
/// `string | EmailAddress | { email, name }`.
///
/// Variant order matters for deserialization: a `{ email, name }` object is
/// interpreted as [`Recipient::Legacy`] before [`Recipient::Address`], matching
/// the TypeScript `"email" in recipient` check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Recipient {
    /// A plain address string.
    Email(String),
    /// A legacy `{ email, name }` object.
    Legacy(LegacyRecipient),
    /// A canonical `{ address, name }` object.
    Address(EmailAddress),
}

impl Default for Recipient {
    fn default() -> Self {
        Self::Email(String::new())
    }
}

impl From<&str> for Recipient {
    fn from(value: &str) -> Self {
        Self::Email(value.to_string())
    }
}

impl From<String> for Recipient {
    fn from(value: String) -> Self {
        Self::Email(value)
    }
}

impl From<&String> for Recipient {
    fn from(value: &String) -> Self {
        Self::Email(value.clone())
    }
}

impl From<EmailAddress> for Recipient {
    fn from(value: EmailAddress) -> Self {
        Self::Address(value)
    }
}

impl From<LegacyRecipient> for Recipient {
    fn from(value: LegacyRecipient) -> Self {
        Self::Legacy(value)
    }
}

/// One or many recipients, mirroring `Recipient | Recipient[]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RecipientList {
    /// A single recipient.
    One(Recipient),
    /// A list of recipients.
    Many(Vec<Recipient>),
}

impl Default for RecipientList {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl RecipientList {
    /// Iterates over the recipients.
    pub fn iter(&self) -> std::slice::Iter<'_, Recipient> {
        match self {
            Self::One(recipient) => std::slice::from_ref(recipient).iter(),
            Self::Many(recipients) => recipients.iter(),
        }
    }

    /// Number of recipients in the list.
    pub fn len(&self) -> usize {
        match self {
            Self::One(_) => 1,
            Self::Many(recipients) => recipients.len(),
        }
    }

    /// Whether the list contains no recipients.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Clones the recipients into a vector.
    pub fn to_vec(&self) -> Vec<Recipient> {
        self.iter().cloned().collect()
    }

    /// Splits the list into a vector of recipients.
    pub fn into_vec(self) -> Vec<Recipient> {
        match self {
            Self::One(recipient) => vec![recipient],
            Self::Many(recipients) => recipients,
        }
    }
}

impl<'a> IntoIterator for &'a RecipientList {
    type Item = &'a Recipient;
    type IntoIter = std::slice::Iter<'a, Recipient>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl From<Recipient> for RecipientList {
    fn from(value: Recipient) -> Self {
        Self::One(value)
    }
}

impl From<EmailAddress> for RecipientList {
    fn from(value: EmailAddress) -> Self {
        Self::One(Recipient::Address(value))
    }
}

impl From<LegacyRecipient> for RecipientList {
    fn from(value: LegacyRecipient) -> Self {
        Self::One(Recipient::Legacy(value))
    }
}

impl From<&str> for RecipientList {
    fn from(value: &str) -> Self {
        Self::One(Recipient::Email(value.to_string()))
    }
}

impl From<String> for RecipientList {
    fn from(value: String) -> Self {
        Self::One(Recipient::Email(value))
    }
}

impl<T: Into<Recipient>> From<Vec<T>> for RecipientList {
    fn from(value: Vec<T>) -> Self {
        Self::Many(value.into_iter().map(Into::into).collect())
    }
}

/// A recipient with optional provider-side merge variables.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BulkRecipient {
    /// The email address.
    pub address: String,
    /// Optional display name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Provider-side merge variables (e.g. Zoho CPaaS `merge_info`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_info: Option<HashMap<String, String>>,
}

impl From<EmailAddress> for BulkRecipient {
    fn from(value: EmailAddress) -> Self {
        Self {
            address: value.address,
            name: value.name,
            merge_info: None,
        }
    }
}

impl From<BulkRecipient> for EmailAddress {
    fn from(value: BulkRecipient) -> Self {
        Self {
            address: value.address,
            name: value.name,
        }
    }
}

/// Email attachment representation.
///
/// String content is treated according to [`EmailAttachment::encoding`].
/// The transport-specific default is base64 for Zoho CPaaS and UTF-8 for
/// SMTP; byte content is always encoded automatically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EmailAttachment {
    /// File name.
    pub filename: String,
    /// File content.
    pub content: AttachmentContent,
    /// How a string `content` value is interpreted.
    ///
    /// Defaults are transport-specific: Zoho CPaaS treats strings as base64;
    /// SMTP treats strings as UTF-8. Ignored for byte content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding: Option<AttachmentEncoding>,
    /// Optional MIME type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    /// Optional content type alias.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Optional content ID for inline attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cid: Option<String>,
}

impl EmailAttachment {
    /// Creates an attachment.
    pub fn new(filename: impl Into<String>, content: impl Into<AttachmentContent>) -> Self {
        Self {
            filename: filename.into(),
            content: content.into(),
            encoding: None,
            mime_type: None,
            content_type: None,
            cid: None,
        }
    }
}

impl Default for EmailAttachment {
    fn default() -> Self {
        Self {
            filename: String::new(),
            content: AttachmentContent::Text(String::new()),
            encoding: None,
            mime_type: None,
            content_type: None,
            cid: None,
        }
    }
}

/// How a string attachment's `content` is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AttachmentEncoding {
    /// The string is already base64-encoded.
    Base64,
    /// The string is plain UTF-8 text and is encoded by the transport.
    Utf8,
}

/// Attachment content: base64 text or raw bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttachmentContent {
    /// Already-encoded base64 text.
    Text(String),
    /// Raw bytes, encoded to base64 by the CPaaS transport.
    Bytes(Vec<u8>),
}

impl Default for AttachmentContent {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl From<&str> for AttachmentContent {
    fn from(value: &str) -> Self {
        Self::Text(value.to_string())
    }
}

impl From<String> for AttachmentContent {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl From<Vec<u8>> for AttachmentContent {
    fn from(value: Vec<u8>) -> Self {
        Self::Bytes(value)
    }
}

impl From<&[u8]> for AttachmentContent {
    fn from(value: &[u8]) -> Self {
        Self::Bytes(value.to_vec())
    }
}

static EMAIL_ADDRESS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^(?:["']?([^"']+)["']?\s+)?<?([^\s<>@]+@[^\s<>@]+)>?$"#)
        .expect("valid email address regex")
});

/// Parses an RFC 5322 formatted address string into an [`EmailAddress`].
///
/// Supports `"user@example.com"`, `"Sender Name <sender@example.com>"`, and
/// quoted display names.
pub fn parse_email_address(input: &str) -> EmailAddress {
    if input.is_empty() {
        return EmailAddress::default();
    }

    let trimmed = input.trim();
    if trimmed.is_empty() {
        return EmailAddress::default();
    }

    match EMAIL_ADDRESS_RE.captures(trimmed) {
        Some(captures) => {
            let name = captures
                .get(1)
                .map(|value| value.as_str().trim().to_string())
                .filter(|value| !value.is_empty());
            let address = captures
                .get(2)
                .map(|value| value.as_str().trim().to_string())
                .unwrap_or_default();
            EmailAddress { address, name }
        }
        None => EmailAddress {
            address: trimmed.to_string(),
            name: None,
        },
    }
}

/// Normalizes a [`Recipient`] into an [`EmailAddress`].
pub fn normalize_recipient(recipient: &Recipient) -> EmailAddress {
    match recipient {
        Recipient::Email(address) => EmailAddress {
            address: address.trim().to_string(),
            name: None,
        },
        Recipient::Legacy(legacy) => EmailAddress {
            address: legacy.email.trim().to_string(),
            name: legacy.name.as_ref().map(|name| name.trim().to_string()),
        },
        Recipient::Address(address) => EmailAddress {
            address: address.address.trim().to_string(),
            name: address.name.as_ref().map(|name| name.trim().to_string()),
        },
    }
}

/// Normalizes one or many recipients, filtering out empty addresses.
pub fn normalize_recipients(recipients: Option<&RecipientList>) -> Vec<EmailAddress> {
    recipients
        .map(|list| {
            list.iter()
                .map(normalize_recipient)
                .filter(|recipient| !recipient.address.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Common sender and recipient addressing options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MailAddressOptions {
    /// Optional sender address override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Recipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<RecipientList>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<RecipientList>,
    /// Optional Reply-To recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<RecipientList>,
    /// Optional file attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmailAttachment>>,
}

/// Common custom header, tag, and metadata options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MailMetadataOptions {
    /// Optional custom headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
    /// Optional tags for tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Optional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
}

/// Common provider tracking and reference options.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrackingOptions {
    /// Enable or disable click tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Enable or disable open tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Verified bounce (Return-Path) address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Custom reference string to identify the email in your system.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
}

/// Options for sending an email through a transport adapter.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SendMailOptions {
    /// Optional sender address override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Recipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<RecipientList>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<RecipientList>,
    /// Optional Reply-To recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<RecipientList>,
    /// Optional file attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmailAttachment>>,
    /// Optional custom headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
    /// Optional tags for tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Optional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// One or more recipients.
    pub to: RecipientList,
    /// Email subject.
    pub subject: String,
    /// HTML body.
    pub html: String,
    /// Optional plain-text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl SendMailOptions {
    /// Creates options with the required mail fields and defaults elsewhere.
    pub fn new(
        to: impl Into<RecipientList>,
        subject: impl Into<String>,
        html: impl Into<String>,
    ) -> Self {
        Self {
            to: to.into(),
            subject: subject.into(),
            html: html.into(),
            ..Default::default()
        }
    }
}

/// Transport-level batch of a single raw email content to many recipients.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BulkSendOptions {
    /// Optional sender address override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Recipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<RecipientList>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<RecipientList>,
    /// Optional Reply-To recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<RecipientList>,
    /// Optional file attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmailAttachment>>,
    /// Optional custom headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
    /// Optional tags for tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Optional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// One or more recipients.
    pub to: RecipientList,
    /// Email subject.
    pub subject: String,
    /// HTML body.
    pub html: String,
    /// Optional plain-text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Enable or disable click tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Enable or disable open tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Verified bounce (Return-Path) address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Custom reference string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
    /// Split batches that exceed the transport's per-request limit.
    pub loop_batch: bool,
}

/// Options for sending a single email using a provider-side template.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KnownTemplateSendOptions {
    /// Optional sender address override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Recipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<RecipientList>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<RecipientList>,
    /// Optional Reply-To recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<RecipientList>,
    /// Optional file attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmailAttachment>>,
    /// Enable or disable click tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Enable or disable open tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Verified bounce (Return-Path) address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Custom reference string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
    /// Provider-side template identifier.
    pub template_id: String,
    /// Recipient email address.
    pub to: Recipient,
    /// Template variable substitutions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merge_info: Option<HashMap<String, String>>,
}

/// Options for sending a batch of emails using a provider-side template.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BulkKnownTemplateSendOptions {
    /// Optional sender address override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Recipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<RecipientList>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<RecipientList>,
    /// Optional Reply-To recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<RecipientList>,
    /// Optional file attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmailAttachment>>,
    /// Enable or disable click tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Enable or disable open tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Verified bounce (Return-Path) address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Custom reference string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
    /// Split batches that exceed the transport's per-request limit.
    pub loop_batch: bool,
    /// Provider-side template identifier.
    pub template_id: String,
    /// Recipients with optional per-recipient merge data.
    pub to: Vec<BulkRecipient>,
}

/// Client-level options for sending the same template DTO to many recipients.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SendBulkMailOptions {
    /// Optional sender address override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Recipient>,
    /// Optional CC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<RecipientList>,
    /// Optional BCC recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bcc: Option<RecipientList>,
    /// Optional Reply-To recipients.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<RecipientList>,
    /// Optional file attachments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<EmailAttachment>>,
    /// Optional custom headers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
    /// Optional tags for tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Optional metadata.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, String>>,
    /// Enable or disable click tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_clicks: Option<bool>,
    /// Enable or disable open tracking.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_opens: Option<bool>,
    /// Verified bounce (Return-Path) address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounce_address: Option<String>,
    /// Custom reference string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_reference: Option<String>,
    /// Split batches that exceed the transport's per-request limit.
    pub loop_batch: bool,
    /// Templated email DTO rendered once and sent to every recipient.
    pub template: crate::templates::dto::EmailTemplateDto,
    /// One or more recipient email addresses.
    pub to: RecipientList,
}

/// Result returned by a single-email dispatch.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SendResult {
    /// Whether dispatch succeeded.
    pub success: bool,
    /// Provider message identifier, when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// Raw provider response (e.g. Zoho CPaaS JSON body).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_response: Option<Value>,
}

impl SendResult {
    /// Creates a successful result.
    pub fn new(message_id: Option<String>, raw_response: Option<Value>) -> Self {
        Self {
            success: true,
            message_id,
            raw_response,
        }
    }
}

/// Result returned by every bulk dispatch.
///
/// `raw_responses` is always an array with one entry per provider request,
/// including when a batch fits in a single request.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BulkSendResult {
    /// Whether dispatch succeeded.
    pub success: bool,
    /// First available provider message identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// Raw provider responses in request order.
    pub raw_responses: Vec<Value>,
}

impl BulkSendResult {
    /// Creates a successful bulk result.
    pub fn new(message_id: Option<String>, raw_responses: Vec<Value>) -> Self {
        Self {
            success: true,
            message_id,
            raw_responses,
        }
    }
}
