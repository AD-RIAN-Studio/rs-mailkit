//! The default responsive HTML and plain-text renderer.

use crate::core::errors::TemplateError;
use crate::renderers::html_to_plaintext::html_to_plain_text;
use crate::renderers::renderer::{EmailRenderer, RenderedEmail, RendererOptions};
use crate::templates::dto::EmailTemplateDto;

/// Validates whether a string is a valid HTTP or HTTPS URL with a host.
///
/// This is a focused, dependency-free counterpart to `new URL(...)` that keeps
/// the same acceptance rules used by the TypeScript library.
pub fn is_valid_http_url(url_string: &str) -> bool {
    let trimmed = url_string.trim();
    let lowered = trimmed.to_ascii_lowercase();
    let rest = if lowered.starts_with("https://") {
        &trimmed[8..]
    } else if lowered.starts_with("http://") {
        &trimmed[7..]
    } else {
        return false;
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();

    !host.is_empty()
        && !host
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
}

/// Builds a plain-text fallback string from an email DTO.
pub fn build_plain_text(dto: &EmailTemplateDto) -> String {
    if let Some(no_html_message) = dto
        .no_html_message
        .as_deref()
        .filter(|message| !message.is_empty())
    {
        return no_html_message.to_string();
    }

    let divider = "──────────────────────────────";
    let mut parts: Vec<String> = Vec::new();

    if let Some(header) = dto.header.as_deref().filter(|header| !header.is_empty()) {
        parts.push(header.to_string());
        parts.push(divider.to_string());
    }

    if let Some(body) = dto.body.as_deref().filter(|body| !body.is_empty()) {
        parts.push(html_to_plain_text(body));
    }

    if let Some(otp_code) = dto.otp_code.as_deref().filter(|code| !code.is_empty()) {
        parts.push(format!("Verification Code: {otp_code}"));
    }

    if let (Some(action_text), Some(action_url)) = (
        dto.action_text.as_deref().filter(|text| !text.is_empty()),
        dto.action_url.as_deref().filter(|url| !url.is_empty()),
    ) {
        parts.push(format!("{action_text}: {action_url}"));
    }

    if let Some(extra_message) = dto
        .extra_message
        .as_deref()
        .filter(|message| !message.is_empty())
    {
        parts.push(html_to_plain_text(extra_message));
    }

    if let Some(footer) = dto.footer.as_deref().filter(|footer| !footer.is_empty()) {
        parts.push(format!("{divider}\n{}", html_to_plain_text(footer)));
    }

    parts.join("\n\n")
}

/// Builds a responsive, styled HTML email document from an email DTO.
pub fn build_html(dto: &EmailTemplateDto, options: &RendererOptions) -> String {
    let primary_color = options
        .primary_color
        .as_deref()
        .filter(|color| !color.is_empty())
        .unwrap_or("#4f46e5");
    let font_family = options
        .font_family
        .as_deref()
        .filter(|font| !font.is_empty())
        .unwrap_or(
            "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif",
        );
    let max_width = options
        .max_width
        .as_deref()
        .filter(|width| !width.is_empty())
        .unwrap_or("600px");

    let mut parts: Vec<String> = vec![
        "<!DOCTYPE html>".to_string(),
        "<html lang=\"en\">".to_string(),
        "<head>".to_string(),
        "<meta charset=\"UTF-8\">".to_string(),
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">".to_string(),
        format!("<title>{}</title>", dto.subject),
        "</head>".to_string(),
        format!(
            "<body style=\"margin:0;padding:24px 16px;background-color:#f9fafb;font-family:{font_family};color:#1f2937;line-height:1.6;\">"
        ),
        format!(
            "<div style=\"max-width:{max_width};margin:0 auto;background-color:#ffffff;padding:32px 28px;border-radius:8px;box-shadow:0 1px 3px rgba(0,0,0,0.1);border:1px solid #f3f4f6;\">"
        ),
    ];

    let logo_candidate = dto.logo_url.as_deref().or(options.logo_url.as_deref());
    if let Some(logo_candidate) = logo_candidate {
        if is_valid_http_url(logo_candidate) {
            let valid_logo = logo_candidate.trim();
            let alt = dto
                .from_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or("Logo");
            parts.push("<div style=\"margin-bottom:24px;text-align:center;\">".to_string());
            parts.push(format!(
                "  <img src=\"{valid_logo}\" alt=\"{alt}\" style=\"max-height:48px;max-width:200px;height:auto;width:auto;display:inline-block;border:0;outline:none;text-decoration:none;\" />"
            ));
            parts.push("</div>".to_string());
        }
    }

    if let Some(image_url) = dto.image_url.as_deref().filter(|url| !url.is_empty()) {
        parts.push("<div style=\"margin-bottom:24px;text-align:center;\">".to_string());
        parts.push(format!(
            "  <img src=\"{image_url}\" alt=\"Header\" style=\"max-width:100%;height:auto;border-radius:6px;\" />"
        ));
        parts.push("</div>".to_string());
    }

    if let Some(header) = dto.header.as_deref().filter(|header| !header.is_empty()) {
        parts.push(format!(
            "<h2 style=\"margin:0 0 16px;font-size:1.5rem;font-weight:700;color:#111827;letter-spacing:-0.025em;\">{header}</h2>"
        ));
    }

    if let Some(body) = dto.body.as_deref().filter(|body| !body.is_empty()) {
        parts.push(format!(
            "<div style=\"margin:0 0 20px;font-size:1rem;color:#374151;\">{body}</div>"
        ));
    }

    if let Some(otp_code) = dto.otp_code.as_deref().filter(|code| !code.is_empty()) {
        parts.push(
            "<div style=\"margin:24px 0;padding:20px;background-color:#f3f4f6;border-radius:8px;text-align:center;\">"
                .to_string(),
        );
        parts.push(format!(
            "  <span style=\"font-size:2rem;letter-spacing:0.5rem;font-weight:700;color:#111827;font-family:monospace;\">{otp_code}</span>"
        ));
        parts.push("</div>".to_string());
    }

    if let (Some(action_url), Some(action_text)) = (
        dto.action_url.as_deref().filter(|url| !url.is_empty()),
        dto.action_text.as_deref().filter(|text| !text.is_empty()),
    ) {
        parts.push("<div style=\"margin:24px 0;text-align:center;\">".to_string());
        parts.push(format!(
            "  <a href=\"{action_url}\" style=\"display:inline-block;padding:12px 28px;background-color:{primary_color};color:#ffffff;border-radius:6px;text-decoration:none;font-weight:600;font-size:1rem;text-align:center;box-sizing:border-box;\">{action_text}</a>"
        ));
        parts.push("</div>".to_string());
    }

    if let Some(extra_message) = dto
        .extra_message
        .as_deref()
        .filter(|message| !message.is_empty())
    {
        parts.push(format!(
            "<div style=\"margin:20px 0 0;font-size:0.875rem;color:#6b7280;line-height:1.5;\">{extra_message}</div>"
        ));
    }

    if let Some(footer) = dto.footer.as_deref().filter(|footer| !footer.is_empty()) {
        parts.push(format!(
            "<div style=\"margin-top:32px;padding-top:20px;border-top:1px solid #e5e7eb;font-size:0.75rem;color:#9ca3af;text-align:center;\">{footer}</div>"
        ));
    }

    parts.push("</div>".to_string());
    parts.push("</body>".to_string());
    parts.push("</html>".to_string());
    parts.join("\n")
}

/// Default HTML and plain-text email renderer.
#[derive(Debug, Clone, Default)]
pub struct DefaultEmailRenderer {
    options: RendererOptions,
}

impl DefaultEmailRenderer {
    /// Creates a renderer with the given styling options.
    pub fn new(options: RendererOptions) -> Self {
        Self { options }
    }

    /// Returns the renderer's styling options.
    pub fn options(&self) -> &RendererOptions {
        &self.options
    }
}

impl EmailRenderer for DefaultEmailRenderer {
    fn render(&self, dto: &EmailTemplateDto) -> Result<RenderedEmail, TemplateError> {
        Ok(RenderedEmail {
            html: build_html(dto, &self.options),
            text: build_plain_text(dto),
        })
    }
}
