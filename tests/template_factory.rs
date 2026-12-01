use rs_mailkit::{
    BrandingConfig, EmailTemplateFactory, EmailVerificationParams, FooterResolver, MagicLinkParams,
    NewsletterParams, PasswordResetParams, SimpleMessageParams, TwoFactorParams,
};

#[test]
fn creates_email_verification_template() {
    let dto = EmailTemplateFactory::default_instance().create_email_verification(
        EmailVerificationParams {
            username: "Alex".to_string(),
            verification_url: "https://app.test/verify?token=123".to_string(),
            otp: "456789".to_string(),
            brand_name: Some("Acme Corp".to_string()),
            ..Default::default()
        },
    );

    assert_eq!(dto.subject, "Verify Your Email Address");
    assert_eq!(dto.header.as_deref(), Some("Welcome to Acme Corp!"));
    assert_eq!(dto.otp_code.as_deref(), Some("456789"));
    assert_eq!(
        dto.action_url.as_deref(),
        Some("https://app.test/verify?token=123")
    );
    assert_eq!(dto.action_text.as_deref(), Some("Verify Email"));
    assert_eq!(dto.user_name.as_deref(), Some("Alex"));
    assert_eq!(dto.from_name.as_deref(), Some("Acme Corp"));
    assert!(
        dto.footer
            .as_deref()
            .unwrap()
            .contains("Acme Corp. All rights reserved.")
    );
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("Your verification code is: 456789")
    );
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("https://app.test/verify?token=123")
    );
}

#[test]
fn creates_password_reset_template() {
    let dto = EmailTemplateFactory::default_instance().create_password_reset(PasswordResetParams {
        username: "Sam".to_string(),
        reset_url: "https://app.test/reset?token=abc".to_string(),
        otp: Some("998877".to_string()),
        brand_name: Some("FinTech Inc".to_string()),
        ..Default::default()
    });

    assert_eq!(dto.subject, "Password Reset Request");
    assert_eq!(dto.header.as_deref(), Some("Reset Your Password"));
    assert_eq!(dto.otp_code.as_deref(), Some("998877"));
    assert_eq!(
        dto.action_url.as_deref(),
        Some("https://app.test/reset?token=abc")
    );
    assert_eq!(dto.action_text.as_deref(), Some("Reset Password"));
    assert_eq!(dto.from_name.as_deref(), Some("FinTech Inc"));
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("Your OTP code is: 998877")
    );
}

#[test]
fn creates_simple_message_template() {
    let dto = EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "System Notice".to_string(),
        header: "Maintenance Alert".to_string(),
        body: "We will be undergoing scheduled maintenance.".to_string(),
        brand_name: Some("Platform Team".to_string()),
        ..Default::default()
    });

    assert_eq!(dto.subject, "System Notice");
    assert_eq!(dto.header.as_deref(), Some("Maintenance Alert"));
    assert_eq!(
        dto.body.as_deref(),
        Some("We will be undergoing scheduled maintenance.")
    );
    assert_eq!(dto.from_name.as_deref(), Some("Platform Team"));
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("We will be undergoing scheduled maintenance.")
    );
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("Platform Team. All rights reserved.")
    );
}

#[test]
fn creates_newsletter_template_with_optional_cta_and_image() {
    let dto = EmailTemplateFactory::default_instance().create_news_letter(NewsletterParams {
        subject: "Monthly Update".to_string(),
        header: "August Newsletter".to_string(),
        body: "Here is what happened this month.".to_string(),
        image_url: Some("https://img.test/hero.png".to_string()),
        action_url: Some("https://blog.test/august".to_string()),
        action_text: Some("Read More".to_string()),
        brand_name: Some("NewsHub".to_string()),
        ..Default::default()
    });

    assert_eq!(dto.subject, "Monthly Update");
    assert_eq!(dto.image_url.as_deref(), Some("https://img.test/hero.png"));
    assert_eq!(dto.action_url.as_deref(), Some("https://blog.test/august"));
    assert_eq!(dto.action_text.as_deref(), Some("Read More"));
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("Read More: https://blog.test/august")
    );
}

#[test]
fn creates_2fa_and_magic_link_templates() {
    let two_fa = EmailTemplateFactory::default_instance().create_2fa_email(TwoFactorParams {
        username: "Dana".to_string(),
        otp: "112233".to_string(),
        magic_link: Some("https://app.test/auth/2fa".to_string()),
        brand_name: Some("AuthService".to_string()),
        ..Default::default()
    });
    assert_eq!(two_fa.otp_code.as_deref(), Some("112233"));
    assert_eq!(
        two_fa.action_url.as_deref(),
        Some("https://app.test/auth/2fa")
    );

    let magic = EmailTemplateFactory::default_instance().create_magic_link_email(MagicLinkParams {
        username: "Dana".to_string(),
        magic_link: "https://app.test/magic?token=xyz".to_string(),
        brand_name: Some("AuthService".to_string()),
        ..Default::default()
    });
    assert_eq!(magic.subject, "Your Magic Link");
    assert_eq!(
        magic.action_url.as_deref(),
        Some("https://app.test/magic?token=xyz")
    );
    assert_eq!(magic.action_text.as_deref(), Some("Sign In"));
}

#[test]
fn respects_custom_branding_configuration() {
    let factory = EmailTemplateFactory::new(BrandingConfig {
        brand_name: Some("Custom Brand".to_string()),
        security_message: Some("Custom security notice.".to_string()),
        footer: Some(FooterResolver::dynamic(|brand| {
            format!("Custom Footer for {brand}")
        })),
        logo_url: Some("https://brand.test/logo.png".to_string()),
    });

    let dto = factory.create_email_verification(EmailVerificationParams {
        username: "User1".to_string(),
        verification_url: "https://verify.url".to_string(),
        otp: "1234".to_string(),
        ..Default::default()
    });

    assert_eq!(dto.header.as_deref(), Some("Welcome to Custom Brand!"));
    assert_eq!(dto.from_name.as_deref(), Some("Custom Brand"));
    assert_eq!(dto.logo_url.as_deref(), Some("https://brand.test/logo.png"));
    assert_eq!(
        dto.extra_message.as_deref(),
        Some("Custom security notice.")
    );
    assert_eq!(
        dto.footer.as_deref(),
        Some("Custom Footer for Custom Brand")
    );
}

#[test]
fn allows_overriding_logo_url_in_newsletter() {
    let factory = EmailTemplateFactory::new(BrandingConfig {
        brand_name: Some("Custom Brand".to_string()),
        logo_url: Some("https://brand.test/default-logo.png".to_string()),
        ..Default::default()
    });

    let dto = factory.create_news_letter(NewsletterParams {
        subject: "Newsletter".to_string(),
        header: "Head".to_string(),
        body: "Body".to_string(),
        logo_url: Some("https://brand.test/custom-newsletter-logo.png".to_string()),
        ..Default::default()
    });

    assert_eq!(
        dto.logo_url.as_deref(),
        Some("https://brand.test/custom-newsletter-logo.png")
    );
}

#[test]
fn honors_per_call_logo_extra_message_and_footer_overrides() {
    let factory = EmailTemplateFactory::new(BrandingConfig {
        brand_name: Some("Default Brand".to_string()),
        logo_url: Some("https://brand.test/default.png".to_string()),
        security_message: Some("Default security.".to_string()),
        footer: Some(FooterResolver::fixed("Default footer.")),
    });

    let dto = factory.create_email_verification(EmailVerificationParams {
        username: "User".to_string(),
        verification_url: "https://verify.url".to_string(),
        otp: "1234".to_string(),
        logo_url: Some("https://brand.test/custom.png".to_string()),
        extra_message: Some("Custom security note.".to_string()),
        footer: Some("Custom footer.".to_string()),
        ..Default::default()
    });

    assert_eq!(
        dto.logo_url.as_deref(),
        Some("https://brand.test/custom.png")
    );
    assert_eq!(dto.extra_message.as_deref(), Some("Custom security note."));
    assert_eq!(dto.footer.as_deref(), Some("Custom footer."));
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("Custom security note.")
    );
    assert!(
        dto.no_html_message
            .as_deref()
            .unwrap()
            .contains("Custom footer.")
    );
}

#[test]
fn honors_extra_message_and_footer_on_simple_and_newsletter() {
    let factory = EmailTemplateFactory::new(BrandingConfig {
        brand_name: Some("Brand".to_string()),
        ..Default::default()
    });

    let simple = factory.create_simple_message(SimpleMessageParams {
        subject: "S".to_string(),
        header: "H".to_string(),
        body: "B".to_string(),
        extra_message: Some("Extra note".to_string()),
        footer: Some("Simple footer".to_string()),
        ..Default::default()
    });
    assert_eq!(simple.extra_message.as_deref(), Some("Extra note"));
    assert_eq!(simple.footer.as_deref(), Some("Simple footer"));
    assert!(
        simple
            .no_html_message
            .as_deref()
            .unwrap()
            .contains("Extra note")
    );
    assert!(
        simple
            .no_html_message
            .as_deref()
            .unwrap()
            .contains("Simple footer")
    );

    let news = factory.create_news_letter(NewsletterParams {
        subject: "S".to_string(),
        header: "H".to_string(),
        body: "B".to_string(),
        extra_message: Some("News extra".to_string()),
        footer: Some("News footer".to_string()),
        ..Default::default()
    });
    assert_eq!(news.extra_message.as_deref(), Some("News extra"));
    assert_eq!(news.footer.as_deref(), Some("News footer"));
    assert!(
        news.no_html_message
            .as_deref()
            .unwrap()
            .contains("News extra")
    );
    assert!(
        news.no_html_message
            .as_deref()
            .unwrap()
            .contains("News footer")
    );
}

#[test]
fn falls_back_to_branding_defaults_when_overrides_are_omitted() {
    let factory = EmailTemplateFactory::new(BrandingConfig {
        brand_name: Some("Brand".to_string()),
        logo_url: Some("https://brand.test/logo.png".to_string()),
        security_message: Some("Default security.".to_string()),
        footer: Some(FooterResolver::fixed("Default footer.")),
    });

    let dto = factory.create_password_reset(PasswordResetParams {
        username: "User".to_string(),
        reset_url: "https://reset.url".to_string(),
        ..Default::default()
    });

    assert_eq!(dto.logo_url.as_deref(), Some("https://brand.test/logo.png"));
    assert_eq!(dto.extra_message.as_deref(), Some("Default security."));
    assert_eq!(dto.footer.as_deref(), Some("Default footer."));
}
