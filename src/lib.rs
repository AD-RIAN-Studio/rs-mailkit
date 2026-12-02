//! Strictly typed, modular, and composable email composition and dispatch.
//!
//! `rs-mailkit` is a Rust port of the `ts-mailkit` library. The default build
//! is fully synchronous and uses `ureq` for the Zoho CPaaS transport. Enable
//! the `smtp` feature for the synchronous `lettre`-backed `SmtpSender`, and
//! the `async` feature for async transports and the [`AsyncMailKit`] facade.
//!
//! # Quick start
//!
//! ```
//! use std::sync::Arc;
//! use rs_mailkit::{
//!     create_mail_kit, EmailTemplateFactory, EmailVerificationParams,
//!     MailKitOptions, MemoryEmailSender, SendTemplateOptions,
//! };
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let transport = Arc::new(MemoryEmailSender::new());
//! let mailer = create_mail_kit(MailKitOptions::new(transport.clone()))?;
//!
//! let dto = EmailTemplateFactory::default_instance().create_email_verification(
//!     EmailVerificationParams {
//!         username: "Alex".into(),
//!         verification_url: "https://app.example.com/verify?token=xyz".into(),
//!         otp: "482910".into(),
//!         ..Default::default()
//!     },
//! );
//!
//! mailer.send_mail(SendTemplateOptions {
//!     to: "alex@example.com".into(),
//!     template: dto,
//!     ..Default::default()
//! })?;
//! # Ok(())
//! # }
//! ```
//!
//! [`AsyncMailKit`]: core::async_client::AsyncMailKit

#![forbid(unsafe_code)]

pub mod core;
pub mod renderers;
pub mod templates;
pub mod transports;

mod time;

pub use crate::core::addressing::{normalize_recipient, normalize_recipients, parse_email_address};
pub use crate::core::client::{MailKit, MailKitOptions, SendTemplateOptions, create_mail_kit};
pub use crate::core::errors::{ConfigurationError, MailKitError, TemplateError, TransportError};
pub use crate::core::types::*;

#[cfg(feature = "async")]
pub use crate::core::async_client::{
    AsyncBrandNameResolver, AsyncMailKit, AsyncMailKitOptions, SyncBrandNameResolver,
    create_async_mail_kit,
};

pub use crate::renderers::default::{
    DefaultEmailRenderer, build_html, build_plain_text, is_valid_http_url,
};
pub use crate::renderers::html_to_plaintext::{decode_html_entities, html_to_plain_text};
pub use crate::renderers::renderer::{EmailRenderer, RenderedEmail, RendererOptions};

#[cfg(feature = "async")]
pub use crate::renderers::renderer::AsyncEmailRenderer;

pub use crate::templates::dto::*;
pub use crate::templates::factory::{
    BrandingConfig, DEFAULT_SECURITY_MESSAGE, EmailTemplateFactory, FooterResolver,
};
pub use crate::templates::template_builder::{
    TemplateBuildOptions, build_html_template, build_html_template_with, build_plain_text_template,
};

pub use crate::transports::console::{ConsoleEmailSender, ConsoleEmailSenderOptions};
pub use crate::transports::memory::MemoryEmailSender;
pub use crate::transports::sender::EmailSender;

#[cfg(feature = "async")]
pub use crate::transports::blocking_adapter::BlockingEmailSenderAdapter;
#[cfg(feature = "async")]
pub use crate::transports::sender::AsyncEmailSender;

#[cfg(any(feature = "http", feature = "async"))]
pub use crate::transports::http::types::{HttpError, HttpRequest, HttpResponse};

#[cfg(feature = "async")]
pub use crate::transports::http::async_client::{AsyncHttpClient, ReqwestAsyncHttpClient};
#[cfg(feature = "http")]
pub use crate::transports::http::sync_client::{HttpClient, UreqHttpClient};

#[cfg(feature = "cpaas")]
pub use crate::transports::cpaas::sender::CpaasHttpSender;
#[cfg(feature = "cpaas")]
pub use crate::transports::cpaas::types::*;

#[cfg(all(feature = "cpaas", feature = "async"))]
pub use crate::transports::cpaas::async_sender::AsyncCpaasHttpSender;

#[cfg(feature = "smtp")]
pub use crate::transports::smtp::config::*;
#[cfg(feature = "smtp")]
pub use crate::transports::smtp::message::*;
#[cfg(feature = "smtp")]
pub use crate::transports::smtp::sender::SmtpSender;
#[cfg(feature = "smtp")]
pub use crate::transports::smtp::transporter::*;
