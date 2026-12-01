//! Helpers for building upload-ready provider templates.

use crate::renderers::default::{build_html, build_plain_text};
use crate::renderers::renderer::RendererOptions;
use crate::templates::dto::EmailTemplateDto;

/// Styling options for building upload-ready templates.
pub type TemplateBuildOptions = RendererOptions;

/// Builds an upload-ready HTML template from an email DTO.
pub fn build_html_template(dto: &EmailTemplateDto) -> String {
    build_html(dto, &RendererOptions::default())
}

/// Builds an upload-ready HTML template with custom styling options.
pub fn build_html_template_with(dto: &EmailTemplateDto, options: &TemplateBuildOptions) -> String {
    build_html(dto, options)
}

/// Builds an upload-ready plain-text template from an email DTO.
pub fn build_plain_text_template(dto: &EmailTemplateDto) -> String {
    build_plain_text(dto)
}
