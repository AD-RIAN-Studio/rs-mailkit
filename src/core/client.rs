//! The main email client and orchestration service.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::core::errors::{ConfigurationError, MailKitError};
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, EmailAddress, EmailAttachment,
    KnownTemplateSendOptions, Recipient, RecipientList, SendBulkMailOptions, SendMailOptions,
    SendResult, normalize_recipient,
};
use crate::renderers::default::DefaultEmailRenderer;
use crate::renderers::html_to_plaintext::html_to_plain_text;
use crate::renderers::renderer::{EmailRenderer, RenderedEmail};
use crate::templates::dto::EmailTemplateDto;
use crate::transports::sender::EmailSender;

/// Resolver for a dynamic brand/tenant display name.
pub type BrandNameResolver = Arc<dyn Fn() -> String + Send + Sync>;

/// Options for rendering and sending a templated email DTO.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SendTemplateOptions {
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
    /// One or more recipient email addresses.
    pub to: RecipientList,
    /// Templated email DTO to render and send.
    pub template: EmailTemplateDto,
    /// Optional recipient display name when `to` is a plain string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_name: Option<String>,
    /// Optional sender display name override for this email.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
}

/// Options for creating a [`MailKit`] client.
#[derive(Default)]
pub struct MailKitOptions {
    /// Transport adapter used to dispatch emails.
    pub transport: Option<Arc<dyn EmailSender>>,
    /// Custom renderer. Defaults to [`DefaultEmailRenderer`].
    pub renderer: Option<Arc<dyn EmailRenderer>>,
    /// Default sender address or recipient.
    pub default_from: Option<Recipient>,
    /// Default brand or application name.
    pub default_brand_name: Option<String>,
    /// Optional synchronous resolver for a dynamic brand/tenant name.
    pub brand_name_resolver: Option<BrandNameResolver>,
}

impl MailKitOptions {
    /// Creates options with the required transport.
    pub fn new(transport: Arc<dyn EmailSender>) -> Self {
        Self {
            transport: Some(transport),
            ..Default::default()
        }
    }

    /// Sets a custom renderer.
    pub fn renderer(mut self, renderer: Arc<dyn EmailRenderer>) -> Self {
        self.renderer = Some(renderer);
        self
    }

    /// Sets the default sender.
    pub fn default_from(mut self, from: impl Into<Recipient>) -> Self {
        self.default_from = Some(from.into());
        self
    }

    /// Sets the default brand name.
    pub fn default_brand_name(mut self, brand_name: impl Into<String>) -> Self {
        self.default_brand_name = Some(brand_name.into());
        self
    }

    /// Sets the dynamic brand-name resolver.
    pub fn brand_name_resolver(mut self, resolver: BrandNameResolver) -> Self {
        self.brand_name_resolver = Some(resolver);
        self
    }
}

/// Main email client and orchestration service.
pub struct MailKit {
    transport: Arc<dyn EmailSender>,
    renderer: Arc<dyn EmailRenderer>,
    default_from: Option<Recipient>,
    default_brand_name: Option<String>,
    brand_name_resolver: Option<BrandNameResolver>,
}

impl MailKit {
    /// Creates a client.
    ///
    /// Returns [`ConfigurationError`] when no transport was provided, mirroring
    /// the TypeScript constructor.
    pub fn new(options: MailKitOptions) -> Result<Self, ConfigurationError> {
        let transport = options.transport.ok_or_else(|| {
            ConfigurationError::new("MailKit: A transport adapter (EmailSender) is required.")
        })?;
        let renderer = options
            .renderer
            .unwrap_or_else(|| Arc::new(DefaultEmailRenderer::default()));

        Ok(Self {
            transport,
            renderer,
            default_from: options.default_from,
            default_brand_name: options.default_brand_name,
            brand_name_resolver: options.brand_name_resolver,
        })
    }

    /// Returns the underlying transport.
    pub fn transport(&self) -> &dyn EmailSender {
        self.transport.as_ref()
    }

    /// Renders an email DTO without dispatching it.
    pub fn render(&self, template: &EmailTemplateDto) -> Result<RenderedEmail, MailKitError> {
        Ok(self.renderer.render(template)?)
    }

    /// Sends an email using a strongly typed template DTO.
    pub fn send_mail(&self, options: SendTemplateOptions) -> Result<SendResult, MailKitError> {
        let SendTemplateOptions {
            from,
            cc,
            bcc,
            reply_to,
            attachments,
            headers,
            tags,
            metadata,
            to,
            template,
            to_name,
            from_name,
        } = options;

        let recipient_name = to_name.or_else(|| template.user_name.clone());
        let resolved_from_name = self.resolve_from_name(&template, from_name.as_deref());
        let rendered = self.renderer.render(&template)?;
        let RenderedEmail { html, text } = rendered;
        let plaintext_body = template.no_html_message.clone().or(Some(text));
        let to = apply_to_name(&to, recipient_name.as_deref());
        let from = apply_from_name(
            from.or_else(|| self.default_from.clone()),
            resolved_from_name.as_deref(),
        );

        self.send_raw(SendMailOptions {
            from,
            cc,
            bcc,
            reply_to,
            attachments,
            headers,
            tags,
            metadata,
            to,
            subject: template.subject,
            html,
            text: plaintext_body,
        })
    }

    /// Sends the same rendered template DTO to every recipient in one batch.
    pub fn send_bulk_mail(
        &self,
        options: SendBulkMailOptions,
    ) -> Result<BulkSendResult, MailKitError> {
        if !self.transport.supports_bulk() {
            return Err(ConfigurationError::new(
                "MailKit: The configured transport does not support bulk sending (send_bulk).",
            )
            .into());
        }

        let SendBulkMailOptions {
            from,
            cc,
            bcc,
            reply_to,
            attachments,
            headers,
            tags,
            metadata,
            track_clicks,
            track_opens,
            bounce_address,
            client_reference,
            loop_batch,
            template,
            to,
        } = options;

        let resolved_from_name = self.resolve_from_name(&template, None);
        let rendered = self.renderer.render(&template)?;
        let RenderedEmail { html, text } = rendered;
        let plaintext_body = template.no_html_message.clone().or(Some(text));
        let from = apply_from_name(
            from.or_else(|| self.default_from.clone()),
            resolved_from_name.as_deref(),
        );

        self.transport
            .send_bulk(BulkSendOptions {
                from,
                cc,
                bcc,
                reply_to,
                attachments,
                headers,
                tags,
                metadata,
                to,
                subject: template.subject,
                html,
                text: plaintext_body,
                track_clicks,
                track_opens,
                bounce_address,
                client_reference,
                loop_batch,
            })
            .map_err(MailKitError::from)
    }

    /// Sends a single email using a provider-side template.
    pub fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, MailKitError> {
        if !self.transport.supports_known_template() {
            return Err(ConfigurationError::new(
                "MailKit: The configured transport does not support template sending (send_known_template).",
            )
            .into());
        }

        let mut options = options;
        options.from = options.from.or_else(|| self.default_from.clone());
        self.transport
            .send_known_template(options)
            .map_err(MailKitError::from)
    }

    /// Sends a bulk email using a provider-side template.
    pub fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, MailKitError> {
        if !self.transport.supports_bulk_known_template() {
            return Err(ConfigurationError::new(
                "MailKit: The configured transport does not support bulk template sending (send_bulk_known_template).",
            )
            .into());
        }

        let mut options = options;
        options.from = options.from.or_else(|| self.default_from.clone());
        self.transport
            .send_bulk_known_template(options)
            .map_err(MailKitError::from)
    }

    /// Dispatches a raw, pre-rendered email directly through the transport.
    ///
    /// When `text` is omitted, plain text is derived from `html`.
    pub fn send_raw(&self, options: SendMailOptions) -> Result<SendResult, MailKitError> {
        let mut options = options;
        options.from = options.from.take().or_else(|| self.default_from.clone());
        options.text = options.text.take().or_else(|| {
            if options.html.is_empty() {
                None
            } else {
                Some(html_to_plain_text(&options.html))
            }
        });
        self.transport.send(options).map_err(MailKitError::from)
    }

    fn resolve_from_name(
        &self,
        template: &EmailTemplateDto,
        explicit_from_name: Option<&str>,
    ) -> Option<String> {
        let mut resolved = explicit_from_name
            .map(str::to_string)
            .or_else(|| template.from_name.clone());

        if resolved.as_deref().is_none_or(str::is_empty) {
            if let Some(resolver) = &self.brand_name_resolver {
                resolved = Some(resolver());
            }
        }

        if resolved.as_deref().is_none_or(str::is_empty) {
            resolved = self.default_brand_name.clone();
        }

        resolved.filter(|name| !name.is_empty())
    }
}

pub(crate) fn apply_to_name(to: &RecipientList, recipient_name: Option<&str>) -> RecipientList {
    match (to, recipient_name.filter(|name| !name.is_empty())) {
        (RecipientList::One(Recipient::Email(address)), Some(name)) => {
            RecipientList::One(Recipient::Address(EmailAddress {
                address: address.clone(),
                name: Some(name.to_string()),
            }))
        }
        (to, _) => to.clone(),
    }
}

pub(crate) fn apply_from_name(
    from: Option<Recipient>,
    from_name: Option<&str>,
) -> Option<Recipient> {
    match (from, from_name.filter(|name| !name.is_empty())) {
        (Some(from), Some(name)) => {
            let normalized = normalize_recipient(&from);
            Some(Recipient::Address(EmailAddress {
                address: normalized.address,
                name: Some(name.to_string()),
            }))
        }
        (from, _) => from,
    }
}

/// Convenience factory for a [`MailKit`] client.
pub fn create_mail_kit(options: MailKitOptions) -> Result<MailKit, ConfigurationError> {
    MailKit::new(options)
}
