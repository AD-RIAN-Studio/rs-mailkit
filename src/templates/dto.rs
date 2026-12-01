//! Data transfer objects and parameter schemas for templated emails.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Data Transfer Object for templated emails.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EmailTemplateDto {
    /// Email subject line.
    pub subject: String,
    /// Optional logo URL displayed top-center. Must be a valid http(s) URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Primary headline/header in the email content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// Optional hero image URL displayed at the top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// Main message content (supports HTML/paragraphs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Verification or one-time password code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub otp_code: Option<String>,
    /// Primary Call-to-Action button URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_url: Option<String>,
    /// Primary Call-to-Action button text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_text: Option<String>,
    /// Optional disclaimer, security advisory, or secondary note.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Footer content (copyright notice, unsubscribe, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
    /// Name of the recipient for personalization.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_name: Option<String>,
    /// Sender display name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
    /// Pre-built plain-text fallback.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_html_message: Option<String>,
    /// Arbitrary metadata or tracking attributes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HashMap<String, serde_json::Value>>,
}

impl EmailTemplateDto {
    /// Creates a DTO with a subject and defaults for every other field.
    pub fn new(subject: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            ..Default::default()
        }
    }
}

/// Parameters for creating an email verification message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EmailVerificationParams {
    /// Recipient username.
    pub username: String,
    /// Verification URL.
    pub verification_url: String,
    /// One-time password.
    pub otp: String,
    /// Brand name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Security/advisory message override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Logo URL override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Footer override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

/// Parameters for creating a password reset message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PasswordResetParams {
    /// Recipient username.
    pub username: String,
    /// Password reset URL.
    pub reset_url: String,
    /// Optional one-time password.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub otp: Option<String>,
    /// Brand name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Security/advisory message override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Logo URL override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Footer override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

/// Parameters for creating a 2FA code message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TwoFactorParams {
    /// Recipient username.
    pub username: String,
    /// One-time password.
    pub otp: String,
    /// Optional magic link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub magic_link: Option<String>,
    /// Brand name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Security/advisory message override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Logo URL override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Footer override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

/// Parameters for creating a magic link sign-in message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MagicLinkParams {
    /// Recipient username.
    pub username: String,
    /// Magic link URL.
    pub magic_link: String,
    /// Brand name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Security/advisory message override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Logo URL override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Footer override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

/// Parameters for creating a newsletter or announcement message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewsletterParams {
    /// Email subject.
    pub subject: String,
    /// Email header.
    pub header: String,
    /// Email body.
    pub body: String,
    /// Optional hero image URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// Optional Call-to-Action URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_url: Option<String>,
    /// Optional Call-to-Action text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_text: Option<String>,
    /// Brand name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Security/advisory message override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Logo URL override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Footer override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

/// Parameters for creating a simple notification message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SimpleMessageParams {
    /// Email subject.
    pub subject: String,
    /// Email header.
    pub header: String,
    /// Email body.
    pub body: String,
    /// Brand name override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brand_name: Option<String>,
    /// Security/advisory message override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_message: Option<String>,
    /// Logo URL override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
    /// Footer override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}
