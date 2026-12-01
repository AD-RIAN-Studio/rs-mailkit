//! CPaaS settings normalization shared by sync and async senders.

use crate::core::errors::ConfigurationError;
use crate::core::types::{EmailAddress, Recipient, normalize_recipient};
use crate::transports::common::TransportLabels;
use crate::transports::cpaas::types::CpaasHttpConfig;

/// Transport name used in error messages and result metadata.
pub(crate) const TRANSPORT_NAME: &str = "cpaas";

/// Error-message labels for the Zoho CPaaS transport.
pub(crate) const CPAAS_LABELS: TransportLabels = TransportLabels {
    name: TRANSPORT_NAME,
    display_name: "CpaasHttpSender",
};

/// Validated, normalized CPaaS configuration.
#[derive(Clone)]
pub(crate) struct CpaasSettings {
    api_base: String,
    auth_header: String,
    default_from: EmailAddress,
    prefer_template_alias: bool,
}

impl CpaasSettings {
    /// Validates and normalizes a [`CpaasHttpConfig`].
    pub(crate) fn from_config(config: &CpaasHttpConfig) -> Result<Self, ConfigurationError> {
        if config.api_token.is_empty() {
            return Err(ConfigurationError::new(
                "CpaasHttpSender: Missing or invalid apiToken.",
            ));
        }

        if matches!(&config.from, Recipient::Email(address) if address.is_empty()) {
            return Err(ConfigurationError::new(
                "CpaasHttpSender: Missing required default from address.",
            ));
        }

        let default_from = normalize_recipient(&config.from);
        if default_from.address.is_empty() {
            return Err(ConfigurationError::new(
                "CpaasHttpSender: Configured from address must not be empty.",
            ));
        }

        let raw_host = config.api_host.as_deref().unwrap_or("cpaas.zoho.com");
        let host = raw_host
            .strip_prefix("https://")
            .or_else(|| raw_host.strip_prefix("http://"))
            .unwrap_or(raw_host)
            .trim_end_matches('/');
        let api_base = format!("https://{host}/v1.1");

        let token = config.api_token.trim();
        let auth_header = if token.starts_with("Zoho-") {
            token.to_string()
        } else {
            format!("Zoho-enczapikey {token}")
        };

        Ok(Self {
            api_base,
            auth_header,
            default_from,
            prefer_template_alias: config.prefer_template_alias,
        })
    }

    pub(crate) fn api_base(&self) -> &str {
        &self.api_base
    }

    pub(crate) fn auth_header(&self) -> &str {
        &self.auth_header
    }

    pub(crate) fn default_from(&self) -> &EmailAddress {
        &self.default_from
    }

    pub(crate) fn prefer_template_alias(&self) -> bool {
        self.prefer_template_alias
    }
}
