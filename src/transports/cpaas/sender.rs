//! Synchronous Zoho CPaaS HTTP transport.

use std::sync::Arc;

use serde::Serialize;
use serde_json::{Value, json};

use crate::core::errors::{ConfigurationError, TransportError};
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, KnownTemplateSendOptions,
    SendMailOptions, SendResult,
};
use crate::transports::common::{network_error, serialize_json_payload, wrap_batch_error};
use crate::transports::cpaas::payload::CpaasPayloadBuilder;
use crate::transports::cpaas::settings::{CPAAS_LABELS, CpaasSettings, TRANSPORT_NAME};
use crate::transports::cpaas::types::CpaasHttpConfig;
use crate::transports::http::sync_client::{HttpClient, UreqHttpClient};
use crate::transports::http::types::{HttpRequest, HttpResponse};
use crate::transports::results::combine_bulk_results;
use crate::transports::sender::EmailSender;

/// Zoho CPaaS transactional email HTTP transport adapter.
///
/// Uses the blocking `ureq` client by default, so it works without an async
/// runtime.
pub struct CpaasHttpSender {
    builder: CpaasPayloadBuilder,
    http: Arc<dyn HttpClient>,
}

impl CpaasHttpSender {
    /// Creates a CPaaS sender.
    pub fn new(config: CpaasHttpConfig) -> Result<Self, ConfigurationError> {
        let settings = CpaasSettings::from_config(&config)?;
        let http = config
            .http_client
            .clone()
            .unwrap_or_else(|| Arc::new(UreqHttpClient::new()));

        Ok(Self {
            builder: CpaasPayloadBuilder::new(settings),
            http,
        })
    }

    fn post<P: Serialize>(&self, url: &str, payload: &P) -> Result<SendResult, TransportError> {
        let body = serialize_json_payload(payload, CPAAS_LABELS)?;
        let request = build_http_request(self.builder.settings(), url, body);
        let response = self
            .http
            .execute(request)
            .map_err(|error| network_error(error, CPAAS_LABELS))?;
        parse_http_response(response)
    }

    fn post_many<P: Serialize>(
        &self,
        url: &str,
        payloads: &[P],
    ) -> Result<BulkSendResult, TransportError> {
        let total = payloads.len();
        let mut results = Vec::with_capacity(total);

        for (index, payload) in payloads.iter().enumerate() {
            match self.post(url, payload) {
                Ok(result) => results.push(result),
                Err(error) => {
                    if total == 1 {
                        return Err(error);
                    }
                    return Err(wrap_batch_error(index, total, error, CPAAS_LABELS));
                }
            }
        }

        Ok(combine_bulk_results(results))
    }
}

impl EmailSender for CpaasHttpSender {
    fn name(&self) -> &str {
        TRANSPORT_NAME
    }

    fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        let payload = self.builder.build_send_payload(options)?;
        let url = format!("{}/email", self.builder.settings().api_base());
        self.post(&url, &payload)
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        let payloads = self.builder.build_send_bulk_payloads(options)?;
        let url = format!("{}/email/batch", self.builder.settings().api_base());
        self.post_many(&url, &payloads)
    }

    fn supports_known_template(&self) -> bool {
        true
    }

    fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        let payload = self.builder.build_template_payload(options)?;
        let url = format!("{}/email/template", self.builder.settings().api_base());
        self.post(&url, &payload)
    }

    fn supports_bulk_known_template(&self) -> bool {
        true
    }

    fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        let payloads = self.builder.build_batch_template_payloads(options)?;
        let url = format!(
            "{}/email/template/batch",
            self.builder.settings().api_base()
        );
        self.post_many(&url, &payloads)
    }
}

pub(crate) fn build_http_request(settings: &CpaasSettings, url: &str, body: String) -> HttpRequest {
    HttpRequest {
        url: url.to_string(),
        headers: vec![
            ("Accept".to_string(), "application/json".to_string()),
            ("Content-Type".to_string(), "application/json".to_string()),
            (
                "Authorization".to_string(),
                settings.auth_header().to_string(),
            ),
        ],
        body,
    }
}

pub(crate) fn parse_http_response(response: HttpResponse) -> Result<SendResult, TransportError> {
    let HttpResponse {
        status,
        status_text,
        body,
    } = response;

    let response_data: Value = if body.is_empty() {
        json!({})
    } else {
        serde_json::from_str(&body).unwrap_or_else(|_| json!({ "raw": body.clone() }))
    };

    if !(200..300).contains(&status) {
        let error_message = response_data
            .pointer("/data/message")
            .and_then(Value::as_str)
            .or_else(|| {
                response_data
                    .pointer("/error/message")
                    .and_then(Value::as_str)
            })
            .or_else(|| response_data.get("message").and_then(Value::as_str))
            .map(str::to_string)
            .unwrap_or_else(|| {
                let detail = if body.is_empty() {
                    status_text.as_str()
                } else {
                    body.as_str()
                };
                format!("HTTP {status}: {detail}")
            });

        return Err(TransportError::new(
            format!("CpaasHttpSender: Failed to send email - {error_message}"),
            TRANSPORT_NAME,
        )
        .with_status_code(status)
        .with_response_body(body)
        .with_raw_response(response_data));
    }

    let message_id = response_data
        .pointer("/data/0/message_id")
        .and_then(Value::as_str)
        .map(str::to_string);

    Ok(SendResult::new(message_id, Some(response_data)))
}
