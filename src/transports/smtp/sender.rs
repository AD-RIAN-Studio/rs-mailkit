//! Synchronous SMTP transport.

use std::sync::{Arc, Mutex, MutexGuard};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::core::errors::{ConfigurationError, TransportError};
use crate::core::types::{
    AttachmentContent, AttachmentEncoding, BulkSendOptions, BulkSendResult, EmailAddress,
    EmailAttachment, Recipient, RecipientList, SendMailOptions, SendResult, normalize_recipient,
    normalize_recipients,
};
use crate::transports::results::combine_bulk_results;
use crate::transports::sender::EmailSender;
use crate::transports::smtp::config::{SmtpAuth, SmtpConfig};
use crate::transports::smtp::lettre_transporter::LettreSmtpTransporter;
use crate::transports::smtp::message::{SmtpAttachment, SmtpEnvelope, SmtpMailMessage};
use crate::transports::smtp::transporter::{SmtpTransportError, SmtpTransporter};

/// Transport name used in results and errors.
pub(crate) const TRANSPORT_NAME: &str = "smtp";

const DISPLAY_NAME: &str = "SmtpSender";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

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
        validate_config(&config)?;
        let default_from = normalize_recipient(&config.from);
        let sender = Self {
            default_from,
            config,
            transporter: Mutex::new(None),
        };
        let transporter = sender.build_transporter()?;
        *lock(&sender.transporter) = Some(transporter);
        Ok(sender)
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

    fn build_transporter(&self) -> Result<Arc<dyn SmtpTransporter>, ConfigurationError> {
        if let Some(transporter) = &self.config.transporter {
            return Ok(Arc::clone(transporter));
        }

        Ok(Arc::new(LettreSmtpTransporter::new(&self.config)?))
    }

    fn get_transporter(&self) -> Result<Arc<dyn SmtpTransporter>, TransportError> {
        {
            let guard = lock(&self.transporter);
            if let Some(transporter) = guard.as_ref() {
                return Ok(Arc::clone(transporter));
            }
        }

        let transporter = self.build_transporter().map_err(|error| {
            TransportError::new(
                format!(
                    "{DISPLAY_NAME}: Failed to create transport - {}",
                    error.message
                ),
                TRANSPORT_NAME,
            )
            .with_cause(Box::new(error))
        })?;
        *lock(&self.transporter) = Some(Arc::clone(&transporter));
        Ok(transporter)
    }

    fn build_message(
        &self,
        options: &SendMailOptions,
        bounce_address: Option<&str>,
    ) -> Result<SmtpMailMessage, TransportError> {
        let from = options
            .from
            .as_ref()
            .map(normalize_recipient)
            .unwrap_or_else(|| self.default_from.clone());
        if from.address.is_empty() {
            return Err(TransportError::new(
                "SmtpSender: The from address must not be empty.",
                TRANSPORT_NAME,
            ));
        }

        let to = normalize_recipients(Some(&options.to));
        if to.is_empty() {
            return Err(TransportError::new(
                "SmtpSender: At least one recipient is required.",
                TRANSPORT_NAME,
            ));
        }

        let cc = normalize_recipients(options.cc.as_ref());
        let bcc = normalize_recipients(options.bcc.as_ref());
        let reply_to = normalize_recipients(options.reply_to.as_ref());

        let envelope_to = to
            .iter()
            .chain(cc.iter())
            .chain(bcc.iter())
            .map(|recipient| recipient.address.clone())
            .collect();
        let envelope_from = bounce_address
            .map(str::trim)
            .filter(|address| !address.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| from.address.clone());

        let attachments = match &options.attachments {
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
            subject: options.subject.clone(),
            html: options.html.clone(),
            text: options.text.clone(),
            headers: options.headers.clone().unwrap_or_default(),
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
            Some(context) => format!("{DISPLAY_NAME}: {context}"),
            None => format!("{DISPLAY_NAME}: Failed to send email"),
        };
        let raw_response = error.to_json();
        let mut transport =
            TransportError::new(format!("{prefix} - {}", error.message), TRANSPORT_NAME);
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
        TRANSPORT_NAME
    }

    fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        let message = self.build_message(&options, None)?;
        let transporter = self.get_transporter()?;
        self.deliver(transporter.as_ref(), &message, None)
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        let recipients = normalize_recipients(Some(&options.to));
        if recipients.is_empty() {
            return Err(TransportError::new(
                "SmtpSender: At least one recipient is required for bulk sending.",
                TRANSPORT_NAME,
            ));
        }

        let transporter = self.get_transporter()?;
        let total = recipients.len();
        let mut results = Vec::with_capacity(total);

        for (index, recipient) in recipients.iter().enumerate() {
            let send_options = bulk_to_send_options(&options, recipient, index == 0);
            let message = self.build_message(&send_options, options.bounce_address.as_deref())?;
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

fn validate_config(config: &SmtpConfig) -> Result<(), ConfigurationError> {
    if matches!(&config.from, Recipient::Email(address) if address.is_empty()) {
        return Err(ConfigurationError::new(
            "SmtpSender: Missing required default from address.",
        ));
    }

    let default_from = normalize_recipient(&config.from);
    if default_from.address.is_empty() {
        return Err(ConfigurationError::new(
            "SmtpSender: Configured from address must not be empty.",
        ));
    }

    if config.host.trim().is_empty() {
        return Err(ConfigurationError::new(
            "SmtpSender: Missing or invalid host.",
        ));
    }

    if config.port == Some(0) {
        return Err(ConfigurationError::new(
            "SmtpSender: port must be an integer between 1 and 65535.",
        ));
    }

    if let Some(auth) = &config.auth {
        validate_auth(auth)?;
    }

    if config.transporter.is_some() && config.dkim.is_some() {
        return Err(ConfigurationError::new(
            "SmtpSender: A custom transporter cannot be combined with DKIM signing.",
        ));
    }

    if let Some(tls) = &config.tls {
        match (&tls.cert, &tls.key) {
            (Some(_), Some(_)) | (None, None) => {}
            _ => {
                return Err(ConfigurationError::new(
                    "SmtpSender: tls.cert and tls.key must be provided together.",
                ));
            }
        }
    }

    Ok(())
}

fn validate_auth(auth: &SmtpAuth) -> Result<(), ConfigurationError> {
    match auth {
        SmtpAuth::Password(auth) if auth.user.trim().is_empty() || auth.pass.is_empty() => {
            Err(ConfigurationError::new(
                "SmtpSender: SMTP authentication requires non-empty user and pass.",
            ))
        }
        SmtpAuth::OAuth2(auth)
            if auth.user.trim().is_empty() || auth.access_token.trim().is_empty() =>
        {
            Err(ConfigurationError::new(
                "SmtpSender: OAuth2 authentication requires user and accessToken.",
            ))
        }
        _ => Ok(()),
    }
}

fn bulk_to_send_options(
    options: &BulkSendOptions,
    recipient: &EmailAddress,
    include_cc_bcc: bool,
) -> SendMailOptions {
    SendMailOptions {
        from: options.from.clone(),
        cc: if include_cc_bcc {
            options.cc.clone()
        } else {
            None
        },
        bcc: if include_cc_bcc {
            options.bcc.clone()
        } else {
            None
        },
        reply_to: options.reply_to.clone(),
        attachments: options.attachments.clone(),
        headers: options.headers.clone(),
        tags: options.tags.clone(),
        metadata: options.metadata.clone(),
        to: RecipientList::One(Recipient::Address(recipient.clone())),
        subject: options.subject.clone(),
        html: options.html.clone(),
        text: options.text.clone(),
    }
}

fn to_smtp_attachment(attachment: &EmailAttachment) -> Result<SmtpAttachment, TransportError> {
    let content = match (&attachment.content, attachment.encoding) {
        (AttachmentContent::Text(text), Some(AttachmentEncoding::Base64)) => STANDARD
            .decode(text)
            .map_err(|error| {
                TransportError::new(
                    format!(
                        "SmtpSender: Failed to send email - invalid base64 attachment content for {}: {error}",
                        attachment.filename
                    ),
                    TRANSPORT_NAME,
                )
            })?,
        (AttachmentContent::Text(text), _) => text.as_bytes().to_vec(),
        (AttachmentContent::Bytes(bytes), _) => bytes.clone(),
    };

    let content_type = attachment
        .mime_type
        .as_deref()
        .filter(|mime_type| !mime_type.is_empty())
        .or_else(|| {
            attachment
                .content_type
                .as_deref()
                .filter(|content_type| !content_type.is_empty())
        })
        .unwrap_or("application/octet-stream")
        .to_string();

    let cid = attachment
        .cid
        .as_deref()
        .filter(|cid| !cid.is_empty())
        .map(str::to_string);

    Ok(SmtpAttachment {
        filename: attachment.filename.clone(),
        content,
        content_type,
        cid,
    })
}
