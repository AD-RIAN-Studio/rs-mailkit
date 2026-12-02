//! Async Zoho CPaaS HTTP transport built on `reqwest`.

use std::sync::Arc;

use serde::Serialize;

use crate::core::errors::{ConfigurationError, TransportError};
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, KnownTemplateSendOptions,
    SendMailOptions, SendResult,
};
use crate::transports::common::{network_error, serialize_json_payload, wrap_batch_error};
use crate::transports::cpaas::payload::CpaasPayloadBuilder;
use crate::transports::cpaas::sender::{build_http_request, parse_http_response};
use crate::transports::cpaas::settings::{CPAAS_LABELS, CpaasSettings, TRANSPORT_NAME};
use crate::transports::cpaas::types::CpaasHttpConfig;
use crate::transports::http::async_client::{AsyncHttpClient, ReqwestAsyncHttpClient};
use crate::transports::results::combine_bulk_results;
use crate::transports::sender::AsyncEmailSender;

/// Async Zoho CPaaS transactional email HTTP transport adapter.
pub struct AsyncCpaasHttpSender {
    builder: CpaasPayloadBuilder,
    http: Arc<dyn AsyncHttpClient>,
}

impl AsyncCpaasHttpSender {
    /// Creates an async CPaaS sender.
    pub fn new(config: CpaasHttpConfig) -> Result<Self, ConfigurationError> {
        let settings = CpaasSettings::from_config(&config)?;
        let http: Arc<dyn AsyncHttpClient> = match config.async_http_client.clone() {
            Some(client) => client,
            None => Arc::new(ReqwestAsyncHttpClient::new()?),
        };

        Ok(Self {
            builder: CpaasPayloadBuilder::new(settings),
            http,
        })
    }

    async fn post_body(&self, url: &str, body: String) -> Result<SendResult, TransportError> {
        let request = build_http_request(self.builder.settings(), url, body);
        let response = self
            .http
            .execute(request)
            .await
            .map_err(|error| network_error(error, CPAAS_LABELS))?;
        parse_http_response(response)
    }

    async fn post_many_bodies(
        &self,
        url: &str,
        bodies: Vec<String>,
    ) -> Result<BulkSendResult, TransportError> {
        let total = bodies.len();
        let mut results = Vec::with_capacity(total);

        for (index, body) in bodies.into_iter().enumerate() {
            match self.post_body(url, body).await {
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

    fn serialize_many<P: Serialize>(payloads: &[P]) -> Result<Vec<String>, TransportError> {
        payloads
            .iter()
            .map(|payload| serialize_json_payload(payload, CPAAS_LABELS))
            .collect()
    }
}

#[async_trait::async_trait]
impl AsyncEmailSender for AsyncCpaasHttpSender {
    fn name(&self) -> &str {
        TRANSPORT_NAME
    }

    async fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        let payload = self.builder.build_send_payload(options)?;
        let body = serialize_json_payload(&payload, CPAAS_LABELS)?;
        let url = format!("{}/email", self.builder.settings().api_base());
        self.post_body(&url, body).await
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    async fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        let payloads = self.builder.build_send_bulk_payloads(options)?;
        let bodies = Self::serialize_many(&payloads)?;
        let url = format!("{}/email/batch", self.builder.settings().api_base());
        self.post_many_bodies(&url, bodies).await
    }

    fn supports_known_template(&self) -> bool {
        true
    }

    async fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        let payload = self.builder.build_template_payload(options)?;
        let body = serialize_json_payload(&payload, CPAAS_LABELS)?;
        let url = format!("{}/email/template", self.builder.settings().api_base());
        self.post_body(&url, body).await
    }

    fn supports_bulk_known_template(&self) -> bool {
        true
    }

    async fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        let payloads = self.builder.build_batch_template_payloads(options)?;
        let bodies = Self::serialize_many(&payloads)?;
        let url = format!(
            "{}/email/template/batch",
            self.builder.settings().api_base()
        );
        self.post_many_bodies(&url, bodies).await
    }
}
