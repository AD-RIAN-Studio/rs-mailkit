//! Neutral SMTP message types exchanged with a [`SmtpTransporter`].
//!
//! [`SmtpTransporter`]: super::transporter::SmtpTransporter

use std::collections::HashMap;

use crate::core::types::EmailAddress;

/// A fully resolved SMTP message.
///
/// Attachment content has already been decoded to bytes, so a transporter does
/// not need to know about [`AttachmentEncoding`](crate::core::types::AttachmentEncoding).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpMailMessage {
    /// Visible `From` header.
    pub from: EmailAddress,
    /// `To` recipients.
    pub to: Vec<EmailAddress>,
    /// `Cc` recipients.
    pub cc: Vec<EmailAddress>,
    /// `Bcc` recipients.
    pub bcc: Vec<EmailAddress>,
    /// `Reply-To` recipients.
    pub reply_to: Vec<EmailAddress>,
    /// Email subject.
    pub subject: String,
    /// HTML body.
    pub html: String,
    /// Optional plain-text body.
    pub text: Option<String>,
    /// Custom headers.
    pub headers: HashMap<String, String>,
    /// Attachments.
    pub attachments: Vec<SmtpAttachment>,
    /// SMTP envelope, which may differ from the visible headers.
    pub envelope: SmtpEnvelope,
}

/// SMTP envelope paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmtpEnvelope {
    /// Envelope sender (`MAIL FROM`).
    pub from: String,
    /// Envelope recipients (`RCPT TO`).
    pub to: Vec<String>,
}

/// An SMTP attachment with resolved binary content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpAttachment {
    /// File name.
    pub filename: String,
    /// Raw content.
    pub content: Vec<u8>,
    /// Effective content type.
    pub content_type: String,
    /// Optional content ID for inline attachments.
    pub cid: Option<String>,
}
