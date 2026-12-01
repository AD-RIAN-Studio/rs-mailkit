//! Contracts implemented by every email transport.

use crate::core::errors::TransportError;
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, KnownTemplateSendOptions,
    SendMailOptions, SendResult,
};

/// Contract that every concrete email sender/transport must satisfy.
///
/// Bulk and provider-template capabilities are optional. Transports that do not
/// implement them leave the corresponding `supports_*` flag at `false`; the
/// [`MailKit`](crate::MailKit) client then returns a `ConfigurationError`
/// instead of calling the default method.
pub trait EmailSender: Send + Sync {
    /// Unique identifier for the transport (e.g. `"cpaas"`, `"memory"`).
    fn name(&self) -> &str;

    /// Dispatches a single email.
    fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError>;

    /// Whether this transport supports [`Self::send_bulk`].
    fn supports_bulk(&self) -> bool {
        false
    }

    /// Dispatches one raw email content to many recipients.
    ///
    /// Returns a [`BulkSendResult`] whose `raw_responses` is always an array.
    fn send_bulk(&self, _options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        Err(TransportError::unsupported(self.name(), "send_bulk"))
    }

    /// Whether this transport supports [`Self::send_known_template`].
    fn supports_known_template(&self) -> bool {
        false
    }

    /// Dispatches a single email using a provider-side template.
    fn send_known_template(
        &self,
        _options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        Err(TransportError::unsupported(
            self.name(),
            "send_known_template",
        ))
    }

    /// Whether this transport supports [`Self::send_bulk_known_template`].
    fn supports_bulk_known_template(&self) -> bool {
        false
    }

    /// Dispatches a batch of provider-side template emails.
    ///
    /// Returns a [`BulkSendResult`] whose `raw_responses` is always an array.
    fn send_bulk_known_template(
        &self,
        _options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        Err(TransportError::unsupported(
            self.name(),
            "send_bulk_known_template",
        ))
    }
}

/// Async counterpart to [`EmailSender`].
#[cfg(feature = "async")]
#[async_trait::async_trait]
pub trait AsyncEmailSender: Send + Sync {
    /// Unique identifier for the transport.
    fn name(&self) -> &str;

    /// Dispatches a single email.
    async fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError>;

    /// Whether this transport supports [`Self::send_bulk`].
    fn supports_bulk(&self) -> bool {
        false
    }

    /// Dispatches one raw email content to many recipients.
    async fn send_bulk(&self, _options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        Err(TransportError::unsupported(self.name(), "send_bulk"))
    }

    /// Whether this transport supports [`Self::send_known_template`].
    fn supports_known_template(&self) -> bool {
        false
    }

    /// Dispatches a single email using a provider-side template.
    async fn send_known_template(
        &self,
        _options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        Err(TransportError::unsupported(
            self.name(),
            "send_known_template",
        ))
    }

    /// Whether this transport supports [`Self::send_bulk_known_template`].
    fn supports_bulk_known_template(&self) -> bool {
        false
    }

    /// Dispatches a batch of provider-side template emails.
    async fn send_bulk_known_template(
        &self,
        _options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        Err(TransportError::unsupported(
            self.name(),
            "send_bulk_known_template",
        ))
    }
}
