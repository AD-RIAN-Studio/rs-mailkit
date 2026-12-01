//! Factory for pre-populated, type-safe email template DTOs.

use std::sync::{Arc, OnceLock};

use crate::renderers::html_to_plaintext::html_to_plain_text;
use crate::templates::dto::{
    EmailTemplateDto, EmailVerificationParams, MagicLinkParams, NewsletterParams,
    PasswordResetParams, SimpleMessageParams, TwoFactorParams,
};
use crate::time::current_year;

/// Default security message used by verification, reset, 2FA, and magic-link
/// templates.
pub const DEFAULT_SECURITY_MESSAGE: &str = "If you did not request this, please ignore this email or contact support if you have concerns.";

/// Footer resolver for branding configuration.
#[derive(Clone)]
pub enum FooterResolver {
    /// A fixed footer string.
    Fixed(String),
    /// A function that receives the resolved brand name.
    Dynamic(Arc<dyn Fn(&str) -> String + Send + Sync>),
}

impl FooterResolver {
    /// Creates a fixed footer.
    pub fn fixed(value: impl Into<String>) -> Self {
        Self::Fixed(value.into())
    }

    /// Creates a dynamic footer.
    pub fn dynamic<F>(resolver: F) -> Self
    where
        F: Fn(&str) -> String + Send + Sync + 'static,
    {
        Self::Dynamic(Arc::new(resolver))
    }
}

/// Branding defaults for an [`EmailTemplateFactory`].
#[derive(Clone, Default)]
pub struct BrandingConfig {
    /// Default brand, application, or company name.
    pub brand_name: Option<String>,
    /// Optional custom security/disclaimer advisory message.
    pub security_message: Option<String>,
    /// Optional custom footer generator or fixed footer.
    pub footer: Option<FooterResolver>,
    /// Optional default logo URL.
    pub logo_url: Option<String>,
}

fn default_footer(brand_name: &str) -> String {
    format!(
        "&copy; {} {brand_name}. All rights reserved.",
        current_year()
    )
}

/// Factory for creating pre-populated, type-safe email template DTOs.
pub struct EmailTemplateFactory {
    default_brand_name: String,
    default_security_message: String,
    footer_resolver: Arc<dyn Fn(&str) -> String + Send + Sync>,
    default_logo_url: Option<String>,
}

impl Default for EmailTemplateFactory {
    fn default() -> Self {
        Self::new(BrandingConfig::default())
    }
}

impl EmailTemplateFactory {
    /// Creates a factory with the given branding configuration.
    pub fn new(config: BrandingConfig) -> Self {
        let default_brand_name = config
            .brand_name
            .unwrap_or_else(|| "Application".to_string());
        let default_security_message = config
            .security_message
            .unwrap_or_else(|| DEFAULT_SECURITY_MESSAGE.to_string());
        let footer_resolver: Arc<dyn Fn(&str) -> String + Send + Sync> = match config.footer {
            Some(FooterResolver::Fixed(footer)) => Arc::new(move |_| footer.clone()),
            Some(FooterResolver::Dynamic(resolver)) => resolver,
            None => Arc::new(default_footer),
        };

        Self {
            default_brand_name,
            default_security_message,
            footer_resolver,
            default_logo_url: config.logo_url,
        }
    }

    /// Returns the process-wide lazy default factory.
    ///
    /// This mirrors `EmailTemplateFactory.defaultInstance` in the TypeScript
    /// library and avoids any eager module-scope initialization.
    pub fn default_instance() -> &'static Self {
        static INSTANCE: OnceLock<EmailTemplateFactory> = OnceLock::new();
        INSTANCE.get_or_init(Self::default)
    }

    fn resolve_brand(&self, override_name: Option<&str>) -> String {
        override_name
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| self.default_brand_name.clone())
    }

    fn build_footer(&self, brand_name: &str) -> String {
        (self.footer_resolver)(brand_name)
    }

    fn arrange_plain_text_with_extras(
        &self,
        base: String,
        extra_message: Option<&str>,
        footer: Option<&str>,
    ) -> String {
        let mut parts = vec![base];
        if let Some(extra_message) = extra_message.filter(|message| !message.is_empty()) {
            parts.push(html_to_plain_text(extra_message));
        }
        if let Some(footer) = footer.filter(|footer| !footer.is_empty()) {
            parts.push(html_to_plain_text(footer));
        }
        parts.join("\n\n")
    }

    /// Welcome / email-verification email sent after registration.
    pub fn create_email_verification(&self, params: EmailVerificationParams) -> EmailTemplateDto {
        let brand = self.resolve_brand(params.brand_name.as_deref());
        let body = format!(
            "Hi {},<br/>Thank you for signing up. Use the code below or click the button to verify your email address.",
            params.username
        );
        let resolved_extra_message = params
            .extra_message
            .clone()
            .or_else(|| Some(self.default_security_message.clone()));
        let resolved_footer = params
            .footer
            .clone()
            .or_else(|| Some(self.build_footer(&brand)));
        let plain_text_body = format!(
            "{}\n\nYour verification code is: {}\n\nAlternatively, verify here:\n{}",
            html_to_plain_text(&body),
            params.otp,
            params.verification_url
        );
        let no_html_message = self.arrange_plain_text_with_extras(
            plain_text_body,
            resolved_extra_message.as_deref(),
            resolved_footer.as_deref(),
        );

        EmailTemplateDto {
            subject: "Verify Your Email Address".to_string(),
            header: Some(format!("Welcome to {brand}!")),
            body: Some(body),
            logo_url: params
                .logo_url
                .clone()
                .or_else(|| self.default_logo_url.clone()),
            otp_code: Some(params.otp),
            action_url: Some(params.verification_url),
            action_text: Some("Verify Email".to_string()),
            extra_message: resolved_extra_message,
            footer: resolved_footer,
            user_name: Some(params.username),
            from_name: Some(brand),
            no_html_message: Some(no_html_message),
            ..Default::default()
        }
    }

    /// Password-reset email with an optional OTP code and action link.
    pub fn create_password_reset(&self, params: PasswordResetParams) -> EmailTemplateDto {
        let brand = self.resolve_brand(params.brand_name.as_deref());
        let body = format!(
            "Hi {},<br/>We received a request to reset your password. Use the OTP code below or click the button to proceed.",
            params.username
        );
        let otp_value = params.otp.as_deref().unwrap_or("");
        let plain_text_otp = if otp_value.is_empty() {
            String::new()
        } else {
            format!("\n\nYour OTP code is: {otp_value}")
        };
        let resolved_extra_message = params
            .extra_message
            .clone()
            .or_else(|| Some(self.default_security_message.clone()));
        let resolved_footer = params
            .footer
            .clone()
            .or_else(|| Some(self.build_footer(&brand)));
        let plain_text_body = format!(
            "{}{plain_text_otp}\n\nAlternatively, you can use the following link to reset your password:\n{}",
            html_to_plain_text(&body),
            params.reset_url
        );
        let no_html_message = self.arrange_plain_text_with_extras(
            plain_text_body,
            resolved_extra_message.as_deref(),
            resolved_footer.as_deref(),
        );

        EmailTemplateDto {
            subject: "Password Reset Request".to_string(),
            header: Some("Reset Your Password".to_string()),
            body: Some(body),
            logo_url: params
                .logo_url
                .clone()
                .or_else(|| self.default_logo_url.clone()),
            otp_code: params.otp.filter(|otp| !otp.is_empty()),
            action_url: Some(params.reset_url),
            action_text: Some("Reset Password".to_string()),
            extra_message: resolved_extra_message,
            footer: resolved_footer,
            user_name: Some(params.username),
            from_name: Some(brand),
            no_html_message: Some(no_html_message),
            ..Default::default()
        }
    }

    /// Generic plain message email (no action button, no OTP).
    pub fn create_simple_message(&self, params: SimpleMessageParams) -> EmailTemplateDto {
        let brand = self.resolve_brand(params.brand_name.as_deref());
        let resolved_footer = params
            .footer
            .clone()
            .or_else(|| Some(self.build_footer(&brand)));
        let no_html_message = self.arrange_plain_text_with_extras(
            html_to_plain_text(&params.body),
            params.extra_message.as_deref(),
            resolved_footer.as_deref(),
        );

        EmailTemplateDto {
            subject: params.subject,
            header: Some(params.header),
            body: Some(params.body),
            logo_url: params
                .logo_url
                .clone()
                .or_else(|| self.default_logo_url.clone()),
            extra_message: params.extra_message,
            footer: resolved_footer,
            from_name: Some(brand),
            no_html_message: Some(no_html_message),
            ..Default::default()
        }
    }

    /// Newsletter / announcement email with optional hero image and CTA.
    pub fn create_news_letter(&self, params: NewsletterParams) -> EmailTemplateDto {
        let brand = self.resolve_brand(params.brand_name.as_deref());
        let resolved_footer = params
            .footer
            .clone()
            .or_else(|| Some(self.build_footer(&brand)));
        let mut plain_text_body = html_to_plain_text(&params.body);
        if let Some(action_url) = params.action_url.as_deref().filter(|url| !url.is_empty()) {
            let action_text = params
                .action_text
                .as_deref()
                .filter(|text| !text.is_empty())
                .unwrap_or("Learn more");
            plain_text_body.push_str(&format!("\n\n{action_text}: {action_url}"));
        }
        let no_html_message = self.arrange_plain_text_with_extras(
            plain_text_body,
            params.extra_message.as_deref(),
            resolved_footer.as_deref(),
        );

        EmailTemplateDto {
            subject: params.subject,
            header: Some(params.header),
            body: Some(params.body),
            logo_url: params
                .logo_url
                .clone()
                .or_else(|| self.default_logo_url.clone()),
            image_url: params.image_url,
            action_url: params.action_url,
            action_text: params.action_text,
            extra_message: params.extra_message,
            footer: resolved_footer,
            from_name: Some(brand),
            no_html_message: Some(no_html_message),
            ..Default::default()
        }
    }

    /// Two-factor authentication email with OTP and optional magic link.
    pub fn create_2fa_email(&self, params: TwoFactorParams) -> EmailTemplateDto {
        let brand = self.resolve_brand(params.brand_name.as_deref());
        let body = format!(
            "Hi {},<br/>Use the code below or click the button to complete your login.",
            params.username
        );
        let magic_link = params.magic_link.as_deref().unwrap_or("");
        let plain_link = if magic_link.is_empty() {
            String::new()
        } else {
            format!("\n\nAlternatively, verify here:\n{magic_link}")
        };
        let resolved_extra_message = params
            .extra_message
            .clone()
            .or_else(|| Some(self.default_security_message.clone()));
        let resolved_footer = params
            .footer
            .clone()
            .or_else(|| Some(self.build_footer(&brand)));
        let plain_text_body = format!(
            "{}\n\nYour verification code is: {}{}",
            html_to_plain_text(&body),
            params.otp,
            plain_link
        );
        let no_html_message = self.arrange_plain_text_with_extras(
            plain_text_body,
            resolved_extra_message.as_deref(),
            resolved_footer.as_deref(),
        );
        let action_url = params.magic_link.clone().filter(|link| !link.is_empty());
        let action_text = action_url.as_ref().map(|_| "Verify Login".to_string());

        EmailTemplateDto {
            subject: "Your Login Verification Code".to_string(),
            header: Some("Two-Factor Authentication".to_string()),
            body: Some(body),
            logo_url: params
                .logo_url
                .clone()
                .or_else(|| self.default_logo_url.clone()),
            otp_code: Some(params.otp),
            action_url,
            action_text,
            extra_message: resolved_extra_message,
            footer: resolved_footer,
            user_name: Some(params.username),
            from_name: Some(brand),
            no_html_message: Some(no_html_message),
            ..Default::default()
        }
    }

    /// Magic link sign-in email (no OTP, button only).
    pub fn create_magic_link_email(&self, params: MagicLinkParams) -> EmailTemplateDto {
        let brand = self.resolve_brand(params.brand_name.as_deref());
        let body = format!(
            "Hi {},<br/>Click the button below to sign in. No password needed.",
            params.username
        );
        let resolved_extra_message = params
            .extra_message
            .clone()
            .or_else(|| Some(self.default_security_message.clone()));
        let resolved_footer = params
            .footer
            .clone()
            .or_else(|| Some(self.build_footer(&brand)));
        let plain_text_body = format!(
            "{}\n\nSign in here:\n{}",
            html_to_plain_text(&body),
            params.magic_link
        );
        let no_html_message = self.arrange_plain_text_with_extras(
            plain_text_body,
            resolved_extra_message.as_deref(),
            resolved_footer.as_deref(),
        );

        EmailTemplateDto {
            subject: "Your Magic Link".to_string(),
            header: Some(format!("Sign In to {brand}")),
            body: Some(body),
            logo_url: params
                .logo_url
                .clone()
                .or_else(|| self.default_logo_url.clone()),
            action_url: Some(params.magic_link),
            action_text: Some("Sign In".to_string()),
            extra_message: resolved_extra_message,
            footer: resolved_footer,
            user_name: Some(params.username),
            from_name: Some(brand),
            no_html_message: Some(no_html_message),
            ..Default::default()
        }
    }
}
