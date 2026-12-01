use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rs_mailkit::{
    BrandingConfig, DefaultEmailRenderer, EmailRenderer, EmailTemplateFactory, FooterResolver,
    NewsletterParams, RendererOptions,
};

fn current_year() -> i32 {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| (duration.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = mp + if mp < 10 { 3 } else { -9 };
    (if month <= 2 { y + 1 } else { y }) as i32
}

#[test]
fn outputs_a_complete_demo_newsletter_html_template() {
    let factory = EmailTemplateFactory::new(BrandingConfig {
        brand_name: Some("AD-RIAN Studio".to_string()),
        logo_url: Some(
            "https://raw.githubusercontent.com/AD-RIAN-Studio/ts-mailkit/main/assets/logo.png"
                .to_string(),
        ),
        footer: Some(FooterResolver::dynamic(|brand| {
            format!(
                "&copy; {} {brand}. All rights reserved.<br/>You received this email because you subscribed to updates. <a href=\"https://example.com/unsubscribe\" style=\"color:#6b7280;text-decoration:underline;\">Unsubscribe</a>",
                current_year()
            )
        })),
        ..Default::default()
    });

    let body_content = [
        "<p>Hello developers and builders,</p>",
        "<p>We are thrilled to share our latest release and architectural updates for <strong>ts-mailkit</strong> &mdash; the zero-runtime-dependency TypeScript library for email composition and dispatch.</p>",
        "<h3 style=\"font-size:1.15rem;margin:20px 0 10px;color:#111827;\">What is New in This Release:</h3>",
        "<ul style=\"padding-left:20px;margin:0 0 20px;\">",
        "  <li><strong>Top-Center Brand Logo:</strong> First-class support for verified HTTP(S) brand logos positioned at the top-center of your email.</li>",
        "  <li><strong>Zero Runtime Dependencies:</strong> Core transports run on the standard Fetch API across Node.js, Cloudflare Workers, Bun, and Deno.</li>",
        "  <li><strong>Pluggable Transports:</strong> Drop-in adapters for Zoho CPaaS, In-Memory testing, and Dev Console logging.</li>",
        "  <li><strong>Strictly Typed DTOs:</strong> End-to-end type safety for transactional and marketing emails.</li>",
        "</ul>",
        "<p>Explore the repository, test the components, and build beautiful transactional emails effortlessly.</p>",
    ]
    .join("");

    let newsletter_dto = factory.create_news_letter(NewsletterParams {
        subject: "September 2026 Engineering & Product Update".to_string(),
        header:
            "Introducing ts-mailkit: Modular Emails for Modern Runtimes"
                .to_string(),
        body: body_content,
        image_url: Some(
            "https://images.unsplash.com/photo-1579546929518-9e396f3cc809?w=1200&auto=format&fit=crop&q=80"
                .to_string(),
        ),
        action_url: Some(
            "https://github.com/AD-RIAN-Studio/ts-mailkit".to_string(),
        ),
        action_text: Some("Explore ts-mailkit on GitHub".to_string()),
        ..Default::default()
    });

    let renderer = DefaultEmailRenderer::new(RendererOptions {
        primary_color: Some("#4f46e5".to_string()),
        ..Default::default()
    });
    let rendered = renderer.render(&newsletter_dto).unwrap();

    let root_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-newsletter.html");
    fs::write(&root_path, &rendered.html).unwrap();

    assert!(root_path.exists());
    let metadata = fs::metadata(&root_path).unwrap();
    assert!(metadata.len() > 500);

    let file_content = fs::read_to_string(&root_path).unwrap();
    assert_eq!(file_content, rendered.html);

    assert!(file_content.contains("<!DOCTYPE html>"));
    assert!(file_content.contains("<title>September 2026 Engineering & Product Update</title>"));
    assert!(file_content.contains(
        "https://raw.githubusercontent.com/AD-RIAN-Studio/ts-mailkit/main/assets/logo.png"
    ));
    assert!(file_content.contains("https://images.unsplash.com/photo-1579546929518-9e396f3cc809"));
    assert!(file_content.contains("Introducing ts-mailkit: Modular Emails for Modern Runtimes"));
    assert!(file_content.contains("Top-Center Brand Logo"));
    assert!(file_content.contains("Explore ts-mailkit on GitHub"));
    assert!(file_content.contains("https://github.com/AD-RIAN-Studio/ts-mailkit"));
    assert!(file_content.contains("Unsubscribe"));

    assert!(
        rendered
            .text
            .contains("Explore ts-mailkit on GitHub: https://github.com/AD-RIAN-Studio/ts-mailkit")
    );
}
