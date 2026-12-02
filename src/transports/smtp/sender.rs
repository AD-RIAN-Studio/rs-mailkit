//! Synchronous SMTP transport.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::core::addressing::{normalize_recipient, normalize_recipients};
use crate::core::errors::{ConfigurationError, TransportError};
use crate::core::types::{
    AttachmentContent, AttachmentEncoding, BulkSendOptions, BulkSendResult, EmailAddress,
    EmailAttachment, Recipient, RecipientList, SendMailOptions, SendResult,
};
use crate::transports::common::{combine_bulk_results, lock};
use crate::transports::sender::EmailSender;
use crate::transports::smtp::config::{SMTP_LABELS, SmtpConfig};
use crate::transports::smtp::lettre_transporter::LettreSmtpTransporter;
use crate::transports::smtp::message::{SmtpAttachment, SmtpEnvelope, SmtpMailMessage};
use crate::transports::smtp::transporter::{SmtpTransportError, SmtpTransporter};

/// SMTP transport backed by `lettre`.
///
/// The transport is synchronous. Async applications can wrap it in
/// [`BlockingEmailSenderAdapter`](crate::BlockingEmailSenderAdapter).
///
/// Provider-side template methods are not supported because SMTP has no
/// template store.
pub struct SmtpSender {
    default_from: EmailAddress,
    config: SmtpConfig,
    transporter: Mutex<Option<Arc<dyn SmtpTransporter>>>,
}

impl std::fmt::Debug for SmtpSender {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SmtpSender")
            .field("host", &self.config.host)
            .field("port", &self.config.port)
            .field("secure", &self.config.secure)
            .finish_non_exhaustive()
    }
}

impl SmtpSender {
    /// Creates an SMTP sender.
    ///
    /// The underlying client is built eagerly so invalid TLS or DKIM
    /// configuration fails here rather than on the first send.
    pub fn new(config: SmtpConfig) -> Result<Self, ConfigurationError> {
        let default_from = config.validate()?;
        let transporter = create_transporter(&config)?;

        Ok(Self {
            default_from,
            config,
            transporter: Mutex::new(Some(transporter)),
        })
    }

    /// Verifies the SMTP connection and authentication without sending an email.
    pub fn verify(&self) -> Result<bool, TransportError> {
        let transporter = self.get_transporter()?;
        transporter
            .verify()
            .map_err(|error| self.wrap_error(error, Some("Connection verification failed")))
    }

    /// Closes the underlying client. A later send creates a new one.
    ///
    /// With a custom [`SmtpConfig::transporter`], `close()` is forwarded but
    /// the same transporter instance is reused by later sends.
    pub fn close(&self) {
        let transporter = { lock(&self.transporter).take() };
        if let Some(transporter) = transporter {
            transporter.close();
        }
    }

    fn get_transporter(&self) -> Result<Arc<dyn SmtpTransporter>, TransportError> {
        {
            let guard = lock(&self.transporter);
            if let Some(transporter) = guard.as_ref() {
                return Ok(Arc::clone(transporter));
            }
        }

        let transporter = create_transporter(&self.config).map_err(|error| {
            transport_error(format!("Failed to create transport - {}", error.message))
                .with_cause(Box::new(error))
        })?;
        *lock(&self.transporter) = Some(Arc::clone(&transporter));
        Ok(transporter)
    }

    fn build_message(
        &self,
        fields: SmtpMessageFields<'_>,
    ) -> Result<SmtpMailMessage, TransportError> {
        let from = fields
            .from
            .map(normalize_recipient)
            .unwrap_or_else(|| self.default_from.clone());
        if from.address.is_empty() {
            return Err(transport_error("The from address must not be empty."));
        }

        let to = normalize_recipients(Some(fields.to));
        if to.is_empty() {
            return Err(transport_error("At least one recipient is required."));
        }

        let cc = normalize_recipients(fields.cc);
        let bcc = normalize_recipients(fields.bcc);
        let reply_to = normalize_recipients(fields.reply_to);

        let envelope_to = to
            .iter()
            .chain(cc.iter())
            .chain(bcc.iter())
            .map(|recipient| recipient.address.clone())
            .collect();
        let envelope_from = fields
            .bounce_address
            .map(str::trim)
            .filter(|address| !address.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| from.address.clone());

        let attachments = match fields.attachments {
            Some(attachments) => attachments
                .iter()
                .map(to_smtp_attachment)
                .collect::<Result<Vec<_>, _>>()?,
            None => Vec::new(),
        };

        Ok(SmtpMailMessage {
            from,
            to,
            cc,
            bcc,
            reply_to,
            subject: fields.subject.to_string(),
            html: fields.html.to_string(),
            text: fields.text.map(str::to_string),
            headers: fields.headers.cloned().unwrap_or_default(),
            attachments,
            envelope: SmtpEnvelope {
                from: envelope_from,
                to: envelope_to,
            },
        })
    }

    fn deliver(
        &self,
        transporter: &dyn SmtpTransporter,
        message: &SmtpMailMessage,
        context: Option<&str>,
    ) -> Result<SendResult, TransportError> {
        let info = transporter
            .send(message)
            .map_err(|error| self.wrap_error(error, context))?;
        let raw_response = serde_json::to_value(&info).unwrap_or(Value::Null);
        Ok(SendResult::new(info.message_id, Some(raw_response)))
    }

    fn wrap_error(&self, error: SmtpTransportError, context: Option<&str>) -> TransportError {
        let prefix = match context {
            Some(context) => format!("{}: {context}", SMTP_LABELS.display_name),
            None => format!("{}: Failed to send email", SMTP_LABELS.display_name),
        };
        let raw_response = error.to_json();
        let mut transport =
            TransportError::new(format!("{prefix} - {}", error.message), SMTP_LABELS.name);
        if let Some(status_code) = error.status_code {
            transport = transport.with_status_code(status_code);
        }
        if let Some(response_body) = &error.response_body {
            transport = transport.with_response_body(response_body.clone());
        }
        transport
            .with_raw_response(raw_response)
            .with_cause(Box::new(error))
    }
}

impl EmailSender for SmtpSender {
    fn name(&self) -> &str {
        SMTP_LABELS.name
    }

    fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        let message = self.build_message(SmtpMessageFields::from_send(&options))?;
        let transporter = self.get_transporter()?;
        self.deliver(transporter.as_ref(), &message, None)
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        let recipients = normalize_recipients(Some(&options.to));
        if recipients.is_empty() {
            return Err(transport_error(
                "At least one recipient is required for bulk sending.",
            ));
        }

        let transporter = self.get_transporter()?;
        let total = recipients.len();
        let mut results = Vec::with_capacity(total);

        for (index, recipient) in recipients.iter().enumerate() {
            let to = RecipientList::One(Recipient::Address(recipient.clone()));
            let message =
                self.build_message(SmtpMessageFields::from_bulk(&options, &to, index == 0))?;
            let context = format!(
                "Batch send failed for recipient {} of {} ({})",
                index + 1,
                total,
                recipient.address
            );
            results.push(self.deliver(transporter.as_ref(), &message, Some(&context))?);
        }

        Ok(combine_bulk_results(results))
    }
}

/// Borrowed fields shared by single and bulk SMTP sends.
struct SmtpMessageFields<'a> {
    from: Option<&'a Recipient>,
    to: &'a RecipientList,
    cc: Option<&'a RecipientList>,
    bcc: Option<&'a RecipientList>,
    reply_to: Option<&'a RecipientList>,
    attachments: Option<&'a [EmailAttachment]>,
    headers: Option<&'a HashMap<String, String>>,
    subject: &'a str,
    html: &'a str,
    text: Option<&'a str>,
    bounce_address: Option<&'a str>,
}

impl<'a> SmtpMessageFields<'a> {
    fn from_send(options: &'a SendMailOptions) -> Self {
        Self {
            from: options.from.as_ref(),
            to: &options.to,
            cc: options.cc.as_ref(),
            bcc: options.bcc.as_ref(),
            reply_to: options.reply_to.as_ref(),
            attachments: options.attachments.as_deref(),
            headers: options.headers.as_ref(),
            subject: &options.subject,
            html: &options.html,
            text: options.text.as_deref(),
            bounce_address: None,
        }
    }

    fn from_bulk(
        options: &'a BulkSendOptions,
        to: &'a RecipientList,
        include_cc_bcc: bool,
    ) -> Self {
        Self {
            from: options.from.as_ref(),
            to,
            cc: if include_cc_bcc {
                options.cc.as_ref()
            } else {
                None
            },
            bcc: if include_cc_bcc {
                options.bcc.as_ref()
            } else {
                None
            },
            reply_to: options.reply_to.as_ref(),
            attachments: options.attachments.as_deref(),
            headers: options.headers.as_ref(),
            subject: &options.subject,
            html: &options.html,
            text: options.text.as_deref(),
            bounce_address: options.bounce_address.as_deref(),
        }
    }
}

fn create_transporter(config: &SmtpConfig) -> Result<Arc<dyn SmtpTransporter>, ConfigurationError> {
    match &config.transporter {
        Some(transporter) => Ok(Arc::clone(transporter)),
        None => Ok(Arc::new(LettreSmtpTransporter::new(config)?)),
    }
}

fn transport_error(message: impl Into<String>) -> TransportError {
    TransportError::new(
        format!("{}: {}", SMTP_LABELS.display_name, message.into()),
        SMTP_LABELS.name,
    )
}

fn to_smtp_attachment(attachment: &EmailAttachment) -> Result<SmtpAttachment, TransportError> {
    let content = match (&attachment.content, attachment.encoding) {
        (AttachmentContent::Text(text), Some(AttachmentEncoding::Base64)) => {
            STANDARD.decode(text).map_err(|error| {
                transport_error(format!(
                    "Failed to send email - invalid base64 attachment content for {}: {error}",
                    attachment.filename
                ))
            })?
        }
        (AttachmentContent::Text(text), _) => text.as_bytes().to_vec(),
        (AttachmentContent::Bytes(bytes), _) => bytes.clone(),
    };

    Ok(SmtpAttachment {
        filename: attachment.filename.clone(),
        content,
        content_type: attachment.effective_content_type().to_string(),
        cid: attachment
            .cid
            .as_deref()
            .filter(|cid| !cid.is_empty())
            .map(str::to_string),
    })
}
