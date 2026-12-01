//! Helpers shared by HTTP-based API transports.
//!
//! Provider-specific request/response parsing stays in each provider module;
//! these helpers cover behavior that is identical across providers.

use serde::Serialize;
use serde_json::Value;

use crate::core::errors::TransportError;
use crate::core::types::{BulkSendResult, SendResult};
use crate::transports::http::types::HttpError;

/// Names used in transport errors.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TransportLabels {
    /// Stable transport identifier (e.g. `"cpaas"`).
    pub(crate) name: &'static str,
    /// User-facing name used as an error-message prefix.
    pub(crate) display_name: &'static str,
}

/// Serializes a provider payload into a JSON request body.
pub(crate) fn serialize_json_payload<P: Serialize>(
    payload: &P,
    labels: TransportLabels,
) -> Result<String, TransportError> {
    serde_json::to_string(payload).map_err(|error| {
        TransportError::new(
            format!(
                "{}: Failed to serialize request: {error}",
                labels.display_name
            ),
            labels.name,
        )
        .with_cause(Box::new(error))
    })
}

/// Converts an HTTP-client failure into a provider transport error.
pub(crate) fn network_error(error: HttpError, labels: TransportLabels) -> TransportError {
    let message = error.message.clone();
    let mut transport = TransportError::new(
        format!("{}: Network request failed: {message}", labels.display_name),
        labels.name,
    );
    transport.cause = Some(Box::new(error));
    transport
}

/// Wraps a failed request from a multi-request batch.
pub(crate) fn wrap_batch_error(
    index: usize,
    total: usize,
    error: TransportError,
    labels: TransportLabels,
) -> TransportError {
    let prefix = format!("{}: ", labels.display_name);
    let reason = error
        .message
        .strip_prefix(&prefix)
        .unwrap_or(&error.message)
        .to_string();

    let mut wrapped = TransportError::new(
        format!(
            "{}: Batch request {} of {} failed - {reason}",
            labels.display_name,
            index + 1,
            total
        ),
        labels.name,
    );
    wrapped.status_code = error.status_code;
    wrapped.response_body = error.response_body.clone();
    wrapped.raw_response = error.raw_response.clone();
    wrapped.cause = Some(Box::new(error));
    wrapped
}

/// Combines successful single-send results into an always-array bulk result.
pub(crate) fn combine_bulk_results(results: Vec<SendResult>) -> BulkSendResult {
    let message_id = results.iter().find_map(|result| result.message_id.clone());
    let raw_responses = results
        .into_iter()
        .map(|result| result.raw_response.unwrap_or(Value::Null))
        .collect();

    BulkSendResult::new(message_id, raw_responses)
}
