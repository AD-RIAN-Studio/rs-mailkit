//! In-memory email sender for tests, local development, and CI.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use serde_json::json;

use crate::core::errors::TransportError;
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, KnownTemplateSendOptions,
    SendMailOptions, SendResult,
};
use crate::time::now_millis;
use crate::transports::sender::EmailSender;

#[cfg(feature = "async")]
use crate::transports::sender::AsyncEmailSender;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// In-memory email sender that captures every dispatched email.
#[derive(Debug, Default)]
pub struct MemoryEmailSender {
    sent_mails: Mutex<Vec<SendMailOptions>>,
    sent_bulk_mails: Mutex<Vec<BulkSendOptions>>,
    sent_template_mails: Mutex<Vec<KnownTemplateSendOptions>>,
    sent_bulk_template_mails: Mutex<Vec<BulkKnownTemplateSendOptions>>,
    next_id: AtomicUsize,
}

impl MemoryEmailSender {
    /// Creates an empty in-memory sender.
    pub fn new() -> Self {
        Self::default()
    }

    fn next_message_id(&self, prefix: Option<&str>) -> String {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let millis = now_millis();
        match prefix {
            Some(prefix) => format!("mem-{prefix}-{id}-{millis}"),
            None => format!("mem-{id}-{millis}"),
        }
    }

    fn single_result(&self, prefix: Option<&str>) -> SendResult {
        let message_id = self.next_message_id(prefix);
        SendResult::new(Some(message_id.clone()), Some(json!({ "id": message_id })))
    }

    fn bulk_result(&self, prefix: &str) -> BulkSendResult {
        let message_id = self.next_message_id(Some(prefix));
        BulkSendResult::new(Some(message_id.clone()), vec![json!({ "id": message_id })])
    }

    /// Returns a copy of all single emails sent through this sender.
    pub fn sent_mails(&self) -> Vec<SendMailOptions> {
        lock(&self.sent_mails).clone()
    }

    /// Returns the most recent single email, if any.
    pub fn last_mail(&self) -> Option<SendMailOptions> {
        lock(&self.sent_mails).last().cloned()
    }

    /// Returns a copy of all bulk emails sent through this sender.
    pub fn sent_bulk_mails(&self) -> Vec<BulkSendOptions> {
        lock(&self.sent_bulk_mails).clone()
    }

    /// Returns a copy of all single known-template emails.
    pub fn sent_template_mails(&self) -> Vec<KnownTemplateSendOptions> {
        lock(&self.sent_template_mails).clone()
    }

    /// Returns a copy of all bulk known-template emails.
    pub fn sent_bulk_template_mails(&self) -> Vec<BulkKnownTemplateSendOptions> {
        lock(&self.sent_bulk_template_mails).clone()
    }

    /// Clears every recorded email.
    pub fn clear(&self) {
        lock(&self.sent_mails).clear();
        lock(&self.sent_bulk_mails).clear();
        lock(&self.sent_template_mails).clear();
        lock(&self.sent_bulk_template_mails).clear();
    }

    /// Returns the total count of single emails sent.
    pub fn count(&self) -> usize {
        lock(&self.sent_mails).len()
    }
}

impl EmailSender for MemoryEmailSender {
    fn name(&self) -> &str {
        "memory"
    }

    fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        lock(&self.sent_mails).push(options);
        Ok(self.single_result(None))
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        lock(&self.sent_bulk_mails).push(options);
        Ok(self.bulk_result("bulk"))
    }

    fn supports_known_template(&self) -> bool {
        true
    }

    fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        lock(&self.sent_template_mails).push(options);
        Ok(self.single_result(Some("tpl")))
    }

    fn supports_bulk_known_template(&self) -> bool {
        true
    }

    fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        lock(&self.sent_bulk_template_mails).push(options);
        Ok(self.bulk_result("bulk-tpl"))
    }
}

#[cfg(feature = "async")]
#[async_trait::async_trait]
impl AsyncEmailSender for MemoryEmailSender {
    fn name(&self) -> &str {
        "memory"
    }

    async fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        EmailSender::send(self, options)
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    async fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        EmailSender::send_bulk(self, options)
    }

    fn supports_known_template(&self) -> bool {
        true
    }

    async fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        EmailSender::send_known_template(self, options)
    }

    fn supports_bulk_known_template(&self) -> bool {
        true
    }

    async fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        EmailSender::send_bulk_known_template(self, options)
    }
}
