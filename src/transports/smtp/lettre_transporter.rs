//! `lettre`-backed implementation of [`SmtpTransporter`].

use std::error::Error as StdError;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use lettre::address::Envelope;
use lettre::message::dkim::{DkimConfig, DkimSigningAlgorithm, DkimSigningKey};
use lettre::message::header::{ContentType, HeaderName, HeaderValue, MessageId};
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::Error as LettreSmtpError;
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::transport::smtp::client::{
    Certificate, Identity, Tls, TlsParameters, TlsParametersBuilder, TlsVersion,
};
use lettre::transport::smtp::extension::ClientId;
use lettre::{Address, Message, SmtpTransport, Transport};

use crate::core::errors::ConfigurationError;
use crate::core::types::EmailAddress;
use crate::transports::smtp::config::{
    SmtpAuth, SmtpConfig, SmtpDkimAlgorithm, SmtpSecurityMode, SmtpTlsVersion,
    resolve_port_and_secure, resolve_security_mode,
};
use crate::transports::smtp::message::{SmtpAttachment, SmtpMailMessage};
use crate::transports::smtp::transporter::{SmtpSendInfo, SmtpTransportError, SmtpTransporter};

/// Synchronous SMTP client backed by `lettre`.
pub(crate) struct LettreSmtpTransporter {
    transport: SmtpTransport,
    dkim: Option<Arc<DkimConfig>>,
}

impl LettreSmtpTransporter {
    /// Builds a lettre transport from the validated configuration.
    pub(crate) fn new(config: &SmtpConfig) -> Result<Self, ConfigurationError> {
        let host = config.host.trim().to_string();
        let (port, secure) = resolve_port_and_secure(config);
        let security_mode = resolve_security_mode(config, secure);

        let tls = match security_mode {
            SmtpSecurityMode::None => Tls::None,
            SmtpSecurityMode::Wrapper => Tls::Wrapper(build_tls_parameters(config, &host)?),
            SmtpSecurityMode::Required => Tls::Required(build_tls_parameters(config, &host)?),
            SmtpSecurityMode::Opportunistic => {
                Tls::Opportunistic(build_tls_parameters(config, &host)?)
            }
        };

        let mut builder = SmtpTransport::builder_dangerous(host).port(port).tls(tls);

        if let Some(auth) = &config.auth {
            match auth {
                SmtpAuth::Password(auth) => {
                    builder = builder
                        .credentials(Credentials::new(auth.user.clone(), auth.pass.clone()))
                        .authentication(vec![Mechanism::Plain, Mechanism::Login]);
                }
                SmtpAuth::OAuth2(auth) => {
                    builder = builder
                        .credentials(Credentials::new(
                            auth.user.clone(),
                            auth.access_token.clone(),
                        ))
                        .authentication(vec![Mechanism::Xoauth2]);
                }
            }
        }

        if let Some(name) = config
            .name
            .as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            builder = builder.hello_name(ClientId::Domain(name.to_string()));
        }

        if let Some(timeout) = config.connection_timeout {
            builder = builder.timeout((timeout > 0).then(|| Duration::from_millis(timeout)));
        }

        let dkim = build_dkim(config)?;

        Ok(Self {
            transport: builder.build(),
            dkim,
        })
    }
}

impl SmtpTransporter for LettreSmtpTransporter {
    fn send(&self, message: &SmtpMailMessage) -> Result<SmtpSendInfo, SmtpTransportError> {
        let message = build_lettre_message(message, self.dkim.as_deref())?;
        let message_id = message
            .headers()
            .get::<MessageId>()
            .map(|id| id.as_ref().to_string());
        let accepted = message
            .envelope()
            .to()
            .iter()
            .map(ToString::to_string)
            .collect();

        let response = self.transport.send(&message).map_err(map_lettre_error)?;
        let code = u16::from(response.code());
        let text = response.message().collect::<Vec<_>>().join(" ");
        let response_text = if text.is_empty() {
            code.to_string()
        } else {
            format!("{code} {text}")
        };

        Ok(SmtpSendInfo {
            message_id,
            response: Some(response_text),
            accepted,
        })
    }

    fn verify(&self) -> Result<bool, SmtpTransportError> {
        self.transport.test_connection().map_err(map_lettre_error)
    }

    fn close(&self) {
        self.transport.shutdown();
    }
}

fn build_tls_parameters(
    config: &SmtpConfig,
    host: &str,
) -> Result<TlsParameters, ConfigurationError> {
    let options = config.tls.as_ref();
    let domain = options
        .and_then(|options| options.servername.as_deref())
        .filter(|servername| !servername.is_empty())
        .unwrap_or(host)
        .to_string();
    let mut builder = TlsParametersBuilder::new(domain);

    if let Some(options) = options {
        if options.reject_unauthorized == Some(false) {
            builder = builder.dangerous_accept_invalid_certs(true);
        }

        if let Some(min_version) = options.min_version {
            builder = builder.set_min_tls_version(match min_version {
                SmtpTlsVersion::Tlsv12 => TlsVersion::Tlsv12,
                SmtpTlsVersion::Tlsv13 => TlsVersion::Tlsv13,
            });
        }

        if let Some(ca) = &options.ca {
            for bundle in ca {
                let certificate = build_certificate(bundle).map_err(|error| {
                    ConfigurationError::new(format!("SmtpSender: Invalid CA certificate - {error}"))
                })?;
                builder = builder.add_root_certificate(certificate);
            }
        }

        match (&options.cert, &options.key) {
            (Some(cert), Some(key)) => {
                let identity = Identity::from_pem(cert, key).map_err(|error| {
                    ConfigurationError::new(format!(
                        "SmtpSender: Invalid client certificate or key - {error}"
                    ))
                })?;
                builder = builder.identify_with(identity);
            }
            (None, None) => {}
            _ => {
                return Err(ConfigurationError::new(
                    "SmtpSender: tls.cert and tls.key must be provided together.",
                ));
            }
        }
    }

    builder.build().map_err(|error| {
        ConfigurationError::new(format!("SmtpSender: Invalid TLS configuration - {error}"))
    })
}

fn build_certificate(bytes: &[u8]) -> Result<Certificate, LettreSmtpError> {
    let looks_pem = bytes
        .windows(b"-----BEGIN".len())
        .any(|window| window == b"-----BEGIN");
    if looks_pem {
        Certificate::from_pem(bytes)
    } else {
        Certificate::from_der(bytes.to_vec())
    }
}

fn build_dkim(config: &SmtpConfig) -> Result<Option<Arc<DkimConfig>>, ConfigurationError> {
    let Some(options) = &config.dkim else {
        return Ok(None);
    };

    let algorithm = match options.algorithm {
        SmtpDkimAlgorithm::Rsa => DkimSigningAlgorithm::Rsa,
        SmtpDkimAlgorithm::Ed25519 => DkimSigningAlgorithm::Ed25519,
    };
    let key = DkimSigningKey::new(&options.private_key, algorithm).map_err(|error| {
        ConfigurationError::new(format!("SmtpSender: Invalid DKIM private key - {error}"))
    })?;

    Ok(Some(Arc::new(DkimConfig::default_config(
        options.key_selector.clone(),
        options.domain_name.clone(),
        key,
    ))))
}

fn build_lettre_message(
    message: &SmtpMailMessage,
    dkim: Option<&DkimConfig>,
) -> Result<Message, SmtpTransportError> {
    let mut builder = Message::builder()
        .from(mailbox(&message.from)?)
        .subject(message.subject.clone())
        .message_id(None);

    for recipient in &message.to {
        builder = builder.to(mailbox(recipient)?);
    }
    for recipient in &message.cc {
        builder = builder.cc(mailbox(recipient)?);
    }
    for recipient in &message.bcc {
        builder = builder.bcc(mailbox(recipient)?);
    }
    for recipient in &message.reply_to {
        builder = builder.reply_to(mailbox(recipient)?);
    }

    builder = builder.envelope(envelope(message)?);

    for (name, value) in &message.headers {
        let header_name = HeaderName::new_from_ascii(name.clone()).map_err(|error| {
            SmtpTransportError::new(format!("invalid header name {name}: {error}"))
        })?;
        builder = builder.raw_header(HeaderValue::new(header_name, value.clone()));
    }

    let built = if message.attachments.is_empty() {
        match &message.text {
            Some(text) => builder.multipart(MultiPart::alternative_plain_html(
                text.clone(),
                message.html.clone(),
            )),
            None => builder
                .header(ContentType::TEXT_HTML)
                .body(message.html.clone()),
        }
    } else {
        let body = match &message.text {
            Some(text) => MultiPart::alternative_plain_html(text.clone(), message.html.clone()),
            None => MultiPart::alternative().singlepart(SinglePart::html(message.html.clone())),
        };
        let mut mixed = MultiPart::mixed().multipart(body);
        for attachment in &message.attachments {
            mixed = mixed.singlepart(attachment_part(attachment)?);
        }
        builder.multipart(mixed)
    };
    let mut built = built
        .map_err(|error| SmtpTransportError::new(format!("failed to build message: {error}")))?;

    if let Some(dkim) = dkim {
        built.sign(dkim);
    }

    Ok(built)
}

fn mailbox(address: &EmailAddress) -> Result<Mailbox, SmtpTransportError> {
    let email = Address::from_str(&address.address).map_err(|error| {
        SmtpTransportError::new(format!(
            "invalid email address {}: {error}",
            address.address
        ))
    })?;
    let name = address.name.clone().filter(|name| !name.is_empty());
    Ok(Mailbox::new(name, email))
}

fn envelope(message: &SmtpMailMessage) -> Result<Envelope, SmtpTransportError> {
    let from = Address::from_str(&message.envelope.from).map_err(|error| {
        SmtpTransportError::new(format!(
            "invalid envelope sender {}: {error}",
            message.envelope.from
        ))
    })?;
    let to = message
        .envelope
        .to
        .iter()
        .map(|address| {
            Address::from_str(address).map_err(|error| {
                SmtpTransportError::new(format!("invalid envelope recipient {address}: {error}"))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    Envelope::new(Some(from), to)
        .map_err(|error| SmtpTransportError::new(format!("invalid envelope: {error}")))
}

fn attachment_part(attachment: &SmtpAttachment) -> Result<SinglePart, SmtpTransportError> {
    let content_type = ContentType::parse(&attachment.content_type).map_err(|error| {
        SmtpTransportError::new(format!(
            "invalid attachment content type {}: {error}",
            attachment.content_type
        ))
    })?;

    let builder = match attachment.cid.as_deref().filter(|cid| !cid.is_empty()) {
        Some(cid) => Attachment::new_inline_with_name(cid.to_string(), attachment.filename.clone()),
        None => Attachment::new(attachment.filename.clone()),
    };

    Ok(builder.body(attachment.content.clone(), content_type))
}

fn map_lettre_error(error: LettreSmtpError) -> SmtpTransportError {
    let status_code = error.status().map(u16::from);
    let response_body = status_code
        .and_then(|code| StdError::source(&error).map(|source| format!("{code} {source}")));

    let mut mapped = SmtpTransportError::new(error.to_string());
    if let Some(status_code) = status_code {
        mapped = mapped.with_status_code(status_code);
    }
    if let Some(response_body) = response_body {
        mapped = mapped.with_response_body(response_body);
    }
    mapped.with_source(Box::new(error))
}
