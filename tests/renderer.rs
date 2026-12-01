use rs_mailkit::{
    DefaultEmailRenderer, EmailRenderer, EmailTemplateDto, RendererOptions, build_html,
    build_plain_text, decode_html_entities, html_to_plain_text,
};

fn sample_dto() -> EmailTemplateDto {
    EmailTemplateDto {
        subject: "Welcome to Acme".to_string(),
        header: Some("Welcome!".to_string()),
        body: Some("Thank you for joining Acme.".to_string()),
        otp_code: Some("123456".to_string()),
        action_text: Some("Get Started".to_string()),
        action_url: Some("https://acme.test/start".to_string()),
        image_url: Some("https://acme.test/hero.png".to_string()),
        extra_message: Some("Need help? Contact support.".to_string()),
        footer: Some("© 2026 Acme. All rights reserved.".to_string()),
        ..Default::default()
    }
}

#[test]
fn strips_basic_html_tags_and_converts_breaks() {
    let html = "Hello <b>world</b>!<br/>This is a <p>new paragraph</p>";
    let text = html_to_plain_text(html);
    assert!(text.contains("Hello world!"));
    assert!(text.contains("This is a"));
    assert!(text.contains("new paragraph"));
}

#[test]
fn decodes_html_entities_properly() {
    assert_eq!(
        decode_html_entities("&copy; 2026 Acme &amp; Co &lt;test&gt; &#39;quotes&#39;"),
        "© 2026 Acme & Co <test> 'quotes'"
    );
}

#[test]
fn builds_valid_html_containing_all_elements() {
    let html = build_html(
        &sample_dto(),
        &RendererOptions {
            primary_color: Some("#2563eb".to_string()),
            ..Default::default()
        },
    );

    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("<title>Welcome to Acme</title>"));
    assert!(html.contains(">Welcome!</h2>"));
    assert!(html.contains("Thank you for joining Acme."));
    assert!(html.contains("123456"));
    assert!(html.contains("https://acme.test/start"));
    assert!(html.contains("Get Started"));
    assert!(html.contains("#2563eb"));
    assert!(html.contains("https://acme.test/hero.png"));
    assert!(html.contains("Need help? Contact support."));
    assert!(html.contains("© 2026 Acme. All rights reserved."));
}

#[test]
fn default_email_renderer_returns_both_html_and_text() {
    let renderer = DefaultEmailRenderer::new(RendererOptions {
        primary_color: Some("#2563eb".to_string()),
        ..Default::default()
    });
    let rendered = renderer.render(&sample_dto()).unwrap();

    assert!(rendered.html.contains(">Welcome!</h2>"));
    assert!(rendered.text.contains("Verification Code: 123456"));
    assert!(
        rendered
            .text
            .contains("Get Started: https://acme.test/start")
    );
}

#[test]
fn build_plain_text_honors_no_html_message_override() {
    let dto = EmailTemplateDto {
        subject: "Override".to_string(),
        body: Some("<p>HTML body</p>".to_string()),
        no_html_message: Some("Custom fallback text".to_string()),
        ..Default::default()
    };
    assert_eq!(build_plain_text(&dto), "Custom fallback text");
}

#[test]
fn renders_logo_top_center_when_valid_https_url_is_provided() {
    let dto = EmailTemplateDto {
        subject: "Logo Test".to_string(),
        header: Some("Hello".to_string()),
        body: Some("Content".to_string()),
        logo_url: Some("https://cdn.example.com/logo.png".to_string()),
        from_name: Some("Acme Corp".to_string()),
        ..Default::default()
    };
    let html = build_html(&dto, &RendererOptions::default());
    assert!(html.contains("<img src=\"https://cdn.example.com/logo.png\" alt=\"Acme Corp\""));
    assert!(html.contains("max-height:48px;max-width:200px;"));
    let logo_index = html
        .find("https://cdn.example.com/logo.png")
        .expect("logo present");
    let header_index = html.find(">Hello</h2>").expect("header present");
    assert!(logo_index < header_index);
}

#[test]
fn renders_logo_top_center_when_valid_http_url_is_provided() {
    let dto = EmailTemplateDto {
        subject: "HTTP Logo".to_string(),
        header: Some("Hello".to_string()),
        body: Some("Content".to_string()),
        logo_url: Some("http://localhost:3000/logo.png".to_string()),
        ..Default::default()
    };
    let html = build_html(&dto, &RendererOptions::default());
    assert!(html.contains("<img src=\"http://localhost:3000/logo.png\""));
}

#[test]
fn does_not_render_logo_for_invalid_urls() {
    let invalid_urls = [
        "ftp://example.com/logo.png",
        "javascript:alert(1)",
        "data:image/png;base64,1234",
        "not-a-valid-url",
        "file:///path/to/logo.png",
        "",
    ];

    for invalid_url in invalid_urls {
        let dto = EmailTemplateDto {
            subject: "Invalid Logo".to_string(),
            body: Some("Content".to_string()),
            logo_url: Some(invalid_url.to_string()),
            ..Default::default()
        };
        let html = build_html(&dto, &RendererOptions::default());
        assert!(!html.contains("<img src="));
        if !invalid_url.is_empty() {
            assert!(!html.contains(invalid_url));
        }
    }
}

#[test]
fn falls_back_to_options_logo_url() {
    let dto = EmailTemplateDto {
        subject: "Default Logo".to_string(),
        body: Some("Content".to_string()),
        ..Default::default()
    };
    let html = build_html(
        &dto,
        &RendererOptions {
            logo_url: Some("https://brand.example.com/global-logo.svg".to_string()),
            ..Default::default()
        },
    );
    assert!(html.contains("<img src=\"https://brand.example.com/global-logo.svg\""));
}

#[test]
fn prefers_dto_logo_url_over_options_logo_url() {
    let dto = EmailTemplateDto {
        subject: "Override Logo".to_string(),
        body: Some("Content".to_string()),
        logo_url: Some("https://custom.example.com/custom.png".to_string()),
        ..Default::default()
    };
    let html = build_html(
        &dto,
        &RendererOptions {
            logo_url: Some("https://brand.example.com/global-logo.svg".to_string()),
            ..Default::default()
        },
    );
    assert!(html.contains("https://custom.example.com/custom.png"));
    assert!(!html.contains("https://brand.example.com/global-logo.svg"));
}
