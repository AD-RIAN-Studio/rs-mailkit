//! Async client facade and async brand-name resolution.

use std::sync::Arc;

use async_trait::async_trait;

use crate::core::addressing::{apply_from_name, apply_to_name};
use crate::core::client::SendTemplateOptions;
use crate::core::errors::{ConfigurationError, MailKitError};
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, KnownTemplateSendOptions,
    Recipient, SendBulkMailOptions, SendMailOptions, SendResult,
};
use crate::renderers::default::DefaultEmailRenderer;
use crate::renderers::html_to_plaintext::html_to_plain_text;
use crate::renderers::renderer::{AsyncEmailRenderer, RenderedEmail};
use crate::templates::dto::EmailTemplateDto;
use crate::transports::sender::AsyncEmailSender;

/// Async resolver for a dynamic brand/tenant display name.
#[async_trait]
pub trait AsyncBrandNameResolver: Send + Sync {
    /// Resolves the brand name.
    async fn resolve(&self) -> String;
}

/// Adapts a synchronous resolver to [`AsyncBrandNameResolver`].
pub struct SyncBrandNameResolver(Arc<dyn Fn() -> String + Send + Sync>);

impl SyncBrandNameResolver {
    /// Creates an async resolver from a synchronous function.
    pub fn new(resolver: Arc<dyn Fn() -> String + Send + Sync>) -> Self {
        Self(resolver)
    }
}

#[async_trait]
impl AsyncBrandNameResolver for SyncBrandNameResolver {
    async fn resolve(&self) -> String {
        (self.0)()
    }
}

/// Options for creating an [`AsyncMailKit`] client.
#[derive(Default)]
pub struct AsyncMailKitOptions {
    /// Async transport adapter.
    pub transport: Option<Arc<dyn AsyncEmailSender>>,
    /// Custom async renderer. Defaults to [`DefaultEmailRenderer`].
    pub renderer: Option<Arc<dyn AsyncEmailRenderer>>,
    /// Default sender address or recipient.
    pub default_from: Option<Recipient>,
    /// Default brand or application name.
    pub default_brand_name: Option<String>,
    /// Optional async brand/tenant resolver.
    pub brand_name_resolver: Option<Arc<dyn AsyncBrandNameResolver>>,
}

impl AsyncMailKitOptions {
    /// Creates options with the required transport.
    pub fn new(transport: Arc<dyn AsyncEmailSender>) -> Self {
        Self {
            transport: Some(transport),
            ..Default::default()
        }
    }

    /// Sets a custom async renderer.
    pub fn renderer(mut self, renderer: Arc<dyn AsyncEmailRenderer>) -> Self {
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

    /// Sets the async brand-name resolver.
    pub fn brand_name_resolver(mut self, resolver: Arc<dyn AsyncBrandNameResolver>) -> Self {
        self.brand_name_resolver = Some(resolver);
        self
    }
}

/// Async email client and orchestration service.
pub struct AsyncMailKit {
    transport: Arc<dyn AsyncEmailSender>,
    renderer: Arc<dyn AsyncEmailRenderer>,
    default_from: Option<Recipient>,
    default_brand_name: Option<String>,
    brand_name_resolver: Option<Arc<dyn AsyncBrandNameResolver>>,
}

impl AsyncMailKit {
    /// Creates an async client.
    pub fn new(options: AsyncMailKitOptions) -> Result<Self, ConfigurationError> {
        let transport = options.transport.ok_or_else(|| {
            ConfigurationError::new("MailKit: A transport adapter (AsyncEmailSender) is required.")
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

    /// Returns the underlying async transport.
    pub fn transport(&self) -> &dyn AsyncEmailSender {
        self.transport.as_ref()
    }

    /// Renders an email DTO without dispatching it.
    pub async fn render(&self, template: &EmailTemplateDto) -> Result<RenderedEmail, MailKitError> {
        Ok(self.renderer.render(template).await?)
    }

    /// Sends an email using a strongly typed template DTO.
    pub async fn send_mail(
        &self,
        options: SendTemplateOptions,
    ) -> Result<SendResult, MailKitError> {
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
        let resolved_from_name = self
            .resolve_from_name(&template, from_name.as_deref())
            .await;
        let rendered = self.renderer.render(&template).await?;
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
        .await
    }

    /// Sends the same rendered template DTO to every recipient in one batch.
    pub async fn send_bulk_mail(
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

        let resolved_from_name = self.resolve_from_name(&template, None).await;
        let rendered = self.renderer.render(&template).await?;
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
            .await
            .map_err(MailKitError::from)
    }

    /// Sends a single email using a provider-side template.
    pub async fn send_known_template(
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
            .await
            .map_err(MailKitError::from)
    }

    /// Sends a bulk email using a provider-side template.
    pub async fn send_bulk_known_template(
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
            .await
            .map_err(MailKitError::from)
    }

    /// Dispatches a raw, pre-rendered email directly through the transport.
    pub async fn send_raw(&self, options: SendMailOptions) -> Result<SendResult, MailKitError> {
        let mut options = options;
        options.from = options.from.take().or_else(|| self.default_from.clone());
        options.text = options.text.take().or_else(|| {
            if options.html.is_empty() {
                None
            } else {
                Some(html_to_plain_text(&options.html))
            }
        });
        self.transport
            .send(options)
            .await
            .map_err(MailKitError::from)
    }

    async fn resolve_from_name(
        &self,
        template: &EmailTemplateDto,
        explicit_from_name: Option<&str>,
    ) -> Option<String> {
        let mut resolved = explicit_from_name
            .map(str::to_string)
            .or_else(|| template.from_name.clone());

        if resolved.as_deref().is_none_or(str::is_empty) {
            if let Some(resolver) = &self.brand_name_resolver {
                resolved = Some(resolver.resolve().await);
            }
        }

        if resolved.as_deref().is_none_or(str::is_empty) {
            resolved = self.default_brand_name.clone();
        }

        resolved.filter(|name| !name.is_empty())
    }
}

/// Convenience factory for an [`AsyncMailKit`] client.
pub fn create_async_mail_kit(
    options: AsyncMailKitOptions,
) -> Result<AsyncMailKit, ConfigurationError> {
    AsyncMailKit::new(options)
}
