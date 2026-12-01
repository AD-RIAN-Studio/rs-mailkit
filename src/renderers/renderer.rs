//! Renderer contracts and shared styling options.

use serde::{Deserialize, Serialize};

use crate::core::errors::TemplateError;
use crate::templates::dto::EmailTemplateDto;

/// Common styling options shared by renderers and template builders.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RendererOptions {
    /// Primary brand color for buttons and accents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<String>,
    /// Font stack used in the HTML wrapper.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// Container maximum width.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_width: Option<String>,
    /// Default logo URL displayed top-center when the DTO has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo_url: Option<String>,
}

/// Output of an email rendering process.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderedEmail {
    /// Rendered HTML document.
    pub html: String,
    /// Plain-text fallback.
    pub text: String,
}

/// Contract for email rendering engines.
pub trait EmailRenderer: Send + Sync {
    /// Renders an email DTO into HTML and plain-text strings.
    fn render(&self, dto: &EmailTemplateDto) -> Result<RenderedEmail, TemplateError>;
}

/// Async contract for email rendering engines.
#[cfg(feature = "async")]
#[async_trait::async_trait]
pub trait AsyncEmailRenderer: Send + Sync {
    /// Renders an email DTO into HTML and plain-text strings.
    async fn render(&self, dto: &EmailTemplateDto) -> Result<RenderedEmail, TemplateError>;
}

#[cfg(feature = "async")]
#[async_trait::async_trait]
impl<T: EmailRenderer + ?Sized> AsyncEmailRenderer for T {
    async fn render(&self, dto: &EmailTemplateDto) -> Result<RenderedEmail, TemplateError> {
        self.render(dto)
    }
}
