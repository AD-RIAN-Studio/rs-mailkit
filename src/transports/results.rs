//! Result helpers shared by every transport.

use serde_json::Value;

use crate::core::types::{BulkSendResult, SendResult};

/// Combines successful single-send results into an always-array bulk result.
pub(crate) fn combine_bulk_results(results: Vec<SendResult>) -> BulkSendResult {
    let message_id = results.iter().find_map(|result| result.message_id.clone());
    let raw_responses = results
        .into_iter()
        .map(|result| result.raw_response.unwrap_or(Value::Null))
        .collect();

    BulkSendResult::new(message_id, raw_responses)
}
