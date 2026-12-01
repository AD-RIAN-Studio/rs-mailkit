//! Adapter from a synchronous [`EmailSender`] to [`AsyncEmailSender`].

use std::sync::Arc;

use crate::core::errors::TransportError;
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, KnownTemplateSendOptions,
    SendMailOptions, SendResult,
};
use crate::transports::sender::{AsyncEmailSender, EmailSender};

/// Wraps a synchronous transport and runs each dispatch on Tokio's blocking
/// thread pool.
pub struct BlockingEmailSenderAdapter<T: EmailSender + 'static> {
    inner: Arc<T>,
}

impl<T: EmailSender + 'static> BlockingEmailSenderAdapter<T> {
    /// Creates an adapter around a synchronous transport.
    pub fn new(inner: Arc<T>) -> Self {
        Self { inner }
    }

    /// Returns the wrapped transport.
    pub fn inner(&self) -> &Arc<T> {
        &self.inner
    }
}

fn join_error(name: &str, error: tokio::task::JoinError) -> TransportError {
    TransportError::new(
        format!("{name}: blocking transport task failed: {error}"),
        name,
    )
    .with_cause(Box::new(error))
}

#[async_trait::async_trait]
impl<T: EmailSender + 'static> AsyncEmailSender for BlockingEmailSenderAdapter<T> {
    fn name(&self) -> &str {
        self.inner.name()
    }

    async fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        let name = self.inner.name().to_string();
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || inner.send(options))
            .await
            .map_err(|error| join_error(&name, error))?
    }

    fn supports_bulk(&self) -> bool {
        self.inner.supports_bulk()
    }

    async fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        let name = self.inner.name().to_string();
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || inner.send_bulk(options))
            .await
            .map_err(|error| join_error(&name, error))?
    }

    fn supports_known_template(&self) -> bool {
        self.inner.supports_known_template()
    }

    async fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        let name = self.inner.name().to_string();
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || inner.send_known_template(options))
            .await
            .map_err(|error| join_error(&name, error))?
    }

    fn supports_bulk_known_template(&self) -> bool {
        self.inner.supports_bulk_known_template()
    }

    async fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        let name = self.inner.name().to_string();
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || inner.send_bulk_known_template(options))
            .await
            .map_err(|error| join_error(&name, error))?
    }
}
