//! Terminal logger transport for development and debugging.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::json;

use crate::core::errors::TransportError;
use crate::core::types::{
    BulkKnownTemplateSendOptions, BulkSendOptions, BulkSendResult, EmailAddress,
    KnownTemplateSendOptions, Recipient, RecipientList, SendMailOptions, SendResult,
    normalize_recipients,
};
use crate::time::now_millis;
use crate::transports::sender::EmailSender;

#[cfg(feature = "async")]
use crate::transports::sender::AsyncEmailSender;

/// Console log printer.
pub type ConsoleLogger = Arc<dyn Fn(&str) + Send + Sync>;

/// Options for [`ConsoleEmailSender`].
#[derive(Clone, Default)]
pub struct ConsoleEmailSenderOptions {
    /// Log level or custom log printer. Defaults to `println!`.
    pub logger: Option<ConsoleLogger>,
    /// Whether to include the full HTML body in console output.
    pub include_html: bool,
}

struct DispatchLog {
    kind: &'static str,
    to: Vec<EmailAddress>,
    from: Option<Recipient>,
    subject: Option<String>,
    template_id: Option<String>,
    text: Option<String>,
    html: Option<String>,
}

/// Console logger transport that prints dispatched emails to stdout.
pub struct ConsoleEmailSender {
    log: Arc<dyn Fn(&str) + Send + Sync>,
    include_html: bool,
    next_id: AtomicUsize,
}

impl Default for ConsoleEmailSender {
    fn default() -> Self {
        Self::new(ConsoleEmailSenderOptions::default())
    }
}

impl ConsoleEmailSender {
    /// Creates a console sender with the given options.
    pub fn new(options: ConsoleEmailSenderOptions) -> Self {
        let log = options
            .logger
            .unwrap_or_else(|| Arc::new(|message: &str| println!("{message}")));
        Self {
            log,
            include_html: options.include_html,
            next_id: AtomicUsize::new(0),
        }
    }

    fn log_dispatch(&self, entry: DispatchLog) -> SendResult {
        let to = entry
            .to
            .iter()
            .map(
                |recipient| match recipient.name.as_deref().filter(|name| !name.is_empty()) {
                    Some(name) => format!("{name} <{}>", recipient.address),
                    None => recipient.address.clone(),
                },
            )
            .collect::<Vec<_>>()
            .join(", ");
        let from = entry
            .from
            .as_ref()
            .and_then(|from| serde_json::to_string(from).ok())
            .unwrap_or_else(|| "(default)".to_string());
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let message_id = format!("console-{id}-{}", now_millis());

        let separator = "─".repeat(60);
        let mut lines = vec![
            format!("\n┌{separator}┐"),
            format!(
                "│ [rs-mailkit:console] DISPATCHED {} ({message_id})",
                entry.kind
            ),
            format!("├{separator}┤"),
            format!("│ From:    {from}"),
            format!("│ To:      {to}"),
        ];

        if let Some(subject) = entry.subject {
            lines.push(format!("│ Subject: {subject}"));
        }
        if let Some(template_id) = entry.template_id {
            lines.push(format!("│ Template: {template_id}"));
        }
        lines.push(format!("├{separator}┤"));

        if let Some(text) = entry.text.filter(|text| !text.is_empty()) {
            lines.push("│ Text Body:".to_string());
            for line in text.split('\n') {
                lines.push(format!("│   {line}"));
            }
        }

        if self.include_html {
            if let Some(html) = entry.html.filter(|html| !html.is_empty()) {
                lines.push("│ HTML Body:".to_string());
                for line in html.split('\n') {
                    lines.push(format!("│   {line}"));
                }
            }
        }

        lines.push(format!("└{separator}┘\n"));
        (self.log)(&lines.join("\n"));

        SendResult::new(Some(message_id), Some(json!({ "logged": true })))
    }
}

impl EmailSender for ConsoleEmailSender {
    fn name(&self) -> &str {
        "console"
    }

    fn send(&self, options: SendMailOptions) -> Result<SendResult, TransportError> {
        Ok(self.log_dispatch(DispatchLog {
            kind: "EMAIL",
            to: normalize_recipients(Some(&options.to)),
            from: options.from,
            subject: Some(options.subject),
            template_id: None,
            text: options.text,
            html: Some(options.html),
        }))
    }

    fn supports_bulk(&self) -> bool {
        true
    }

    fn send_bulk(&self, options: BulkSendOptions) -> Result<BulkSendResult, TransportError> {
        let result = self.log_dispatch(DispatchLog {
            kind: "BULK EMAIL",
            to: normalize_recipients(Some(&options.to)),
            from: options.from,
            subject: Some(options.subject),
            template_id: None,
            text: options.text,
            html: Some(options.html),
        });
        Ok(BulkSendResult::new(
            result.message_id,
            result.raw_response.into_iter().collect(),
        ))
    }

    fn supports_known_template(&self) -> bool {
        true
    }

    fn send_known_template(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<SendResult, TransportError> {
        Ok(self.log_dispatch(DispatchLog {
            kind: "TEMPLATE EMAIL",
            to: normalize_recipients(Some(&RecipientList::One(options.to))),
            from: options.from,
            subject: None,
            template_id: Some(options.template_id),
            text: None,
            html: None,
        }))
    }

    fn supports_bulk_known_template(&self) -> bool {
        true
    }

    fn send_bulk_known_template(
        &self,
        options: BulkKnownTemplateSendOptions,
    ) -> Result<BulkSendResult, TransportError> {
        let to = options
            .to
            .iter()
            .map(|recipient| EmailAddress {
                address: recipient.address.trim().to_string(),
                name: recipient.name.as_ref().map(|name| name.trim().to_string()),
            })
            .filter(|recipient| !recipient.address.is_empty())
            .collect();
        let result = self.log_dispatch(DispatchLog {
            kind: "BULK TEMPLATE EMAIL",
            to,
            from: options.from,
            subject: None,
            template_id: Some(options.template_id),
            text: None,
            html: None,
        });
        Ok(BulkSendResult::new(
            result.message_id,
            result.raw_response.into_iter().collect(),
        ))
    }
}

#[cfg(feature = "async")]
#[async_trait::async_trait]
impl AsyncEmailSender for ConsoleEmailSender {
    fn name(&self) -> &str {
        "console"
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
