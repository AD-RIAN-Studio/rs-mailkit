//! Shared CPaaS payload construction, recipient limits, and batch splitting.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::core::errors::TransportError;
use crate::core::types::{
    AttachmentContent, AttachmentEncoding, BulkRecipient, BulkSendOptions, EmailAddress,
    EmailAttachment, KnownTemplateSendOptions, Recipient, RecipientList, SendMailOptions,
    normalize_recipient, normalize_recipients,
};
use crate::transports::cpaas::settings::{CpaasSettings, TRANSPORT_NAME};
use crate::transports::cpaas::types::{
    CpaasAddressObject, CpaasAttachmentPayload, CpaasBatchSendPayload, CpaasBatchTemplateRecipient,
    CpaasBatchTemplateSendPayload, CpaasRecipientWrapper, CpaasSendPayload,
    CpaasTemplateSendPayload,
};

/// Zoho CPaaS accepts at most 500 recipients per request, counted across
/// `to`, `cc`, and `bcc`.
pub(crate) const CPAAS_MAX_RECIPIENTS: usize = 500;

/// One request's worth of recipients produced by batch splitting.
pub(crate) struct RecipientChunk<T> {
    pub(crate) to: Vec<T>,
    pub(crate) cc: Vec<EmailAddress>,
    pub(crate) bcc: Vec<EmailAddress>,
}

#[derive(Clone, Default)]
struct TrackingPayload {
    track_clicks: Option<bool>,
    track_opens: Option<bool>,
    bounce_address: Option<String>,
    client_reference: Option<String>,
}

struct CommonOptions<'a> {
    cc: Option<&'a RecipientList>,
    bcc: Option<&'a RecipientList>,
    reply_to: Option<&'a RecipientList>,
    attachments: Option<&'a [EmailAttachment]>,
    tracking: TrackingPayload,
}

impl<'a> CommonOptions<'a> {
    fn from_send(options: &'a SendMailOptions) -> Self {
        Self {
            cc: options.cc.as_ref(),
            bcc: options.bcc.as_ref(),
            reply_to: options.reply_to.as_ref(),
            attachments: options.attachments.as_deref(),
            tracking: TrackingPayload::default(),
        }
    }

    fn from_bulk(options: &'a BulkSendOptions) -> Self {
        Self {
            cc: options.cc.as_ref(),
            bcc: options.bcc.as_ref(),
            reply_to: options.reply_to.as_ref(),
            attachments: options.attachments.as_deref(),
            tracking: TrackingPayload {
                track_clicks: options.track_clicks,
                track_opens: options.track_opens,
                bounce_address: options.bounce_address.clone(),
                client_reference: options.client_reference.clone(),
            },
        }
    }

    fn from_known(options: &'a KnownTemplateSendOptions) -> Self {
        Self {
            cc: options.cc.as_ref(),
            bcc: options.bcc.as_ref(),
            reply_to: options.reply_to.as_ref(),
            attachments: options.attachments.as_deref(),
            tracking: TrackingPayload {
                track_clicks: options.track_clicks,
                track_opens: options.track_opens,
                bounce_address: options.bounce_address.clone(),
                client_reference: options.client_reference.clone(),
            },
        }
    }

    fn from_bulk_known(options: &'a crate::core::types::BulkKnownTemplateSendOptions) -> Self {
        Self {
            cc: options.cc.as_ref(),
            bcc: options.bcc.as_ref(),
            reply_to: options.reply_to.as_ref(),
            attachments: options.attachments.as_deref(),
            tracking: TrackingPayload {
                track_clicks: options.track_clicks,
                track_opens: options.track_opens,
                bounce_address: options.bounce_address.clone(),
                client_reference: options.client_reference.clone(),
            },
        }
    }
}

trait CommonPayload {
    fn set_cc(&mut self, cc: Option<Vec<CpaasRecipientWrapper>>);
    fn set_bcc(&mut self, bcc: Option<Vec<CpaasRecipientWrapper>>);
    fn set_reply_to(&mut self, reply_to: Option<Vec<CpaasAddressObject>>);
    fn set_attachments(&mut self, attachments: Option<Vec<CpaasAttachmentPayload>>);

    fn set_tracking(&mut self, _tracking: TrackingPayload) {}
}

macro_rules! impl_common_payload_no_tracking {
    ($ty:ty) => {
        impl CommonPayload for $ty {
            fn set_cc(&mut self, cc: Option<Vec<CpaasRecipientWrapper>>) {
                self.cc = cc;
            }

            fn set_bcc(&mut self, bcc: Option<Vec<CpaasRecipientWrapper>>) {
                self.bcc = bcc;
            }

            fn set_reply_to(&mut self, reply_to: Option<Vec<CpaasAddressObject>>) {
                self.reply_to = reply_to;
            }

            fn set_attachments(&mut self, attachments: Option<Vec<CpaasAttachmentPayload>>) {
                self.attachments = attachments;
            }
        }
    };
}

macro_rules! impl_common_payload_with_tracking {
    ($ty:ty) => {
        impl CommonPayload for $ty {
            fn set_cc(&mut self, cc: Option<Vec<CpaasRecipientWrapper>>) {
                self.cc = cc;
            }

            fn set_bcc(&mut self, bcc: Option<Vec<CpaasRecipientWrapper>>) {
                self.bcc = bcc;
            }

            fn set_reply_to(&mut self, reply_to: Option<Vec<CpaasAddressObject>>) {
                self.reply_to = reply_to;
            }

            fn set_attachments(&mut self, attachments: Option<Vec<CpaasAttachmentPayload>>) {
                self.attachments = attachments;
            }

            fn set_tracking(&mut self, tracking: TrackingPayload) {
                self.track_clicks = tracking.track_clicks;
                self.track_opens = tracking.track_opens;
                self.bounce_address = tracking.bounce_address;
                self.client_reference = tracking.client_reference;
            }
        }
    };
}

impl_common_payload_no_tracking!(CpaasSendPayload);
impl_common_payload_with_tracking!(CpaasBatchSendPayload);
impl_common_payload_with_tracking!(CpaasTemplateSendPayload);
impl_common_payload_with_tracking!(CpaasBatchTemplateSendPayload);

/// Builds every CPaaS request payload from normalized options.
pub(crate) struct CpaasPayloadBuilder {
    settings: CpaasSettings,
}

impl CpaasPayloadBuilder {
    pub(crate) fn new(settings: CpaasSettings) -> Self {
        Self { settings }
    }

    pub(crate) fn settings(&self) -> &CpaasSettings {
        &self.settings
    }

    pub(crate) fn build_send_payload(
        &self,
        options: SendMailOptions,
    ) -> Result<CpaasSendPayload, TransportError> {
        self.assert_recipient_limit(&options.to, options.cc.as_ref(), options.bcc.as_ref())?;

        let to_recipients = normalize_recipients(Some(&options.to));
        if to_recipients.is_empty() {
            return Err(no_recipient_error());
        }

        let mut payload = CpaasSendPayload {
            from: self.resolve_from_address(options.from.as_ref()),
            to: to_recipients.iter().map(Self::wrapper).collect(),
            subject: options.subject.clone(),
            htmlbody: options.html.clone(),
            textbody: options.text.clone(),
            ..Default::default()
        };
        self.apply_common(&mut payload, &CommonOptions::from_send(&options), None);
        Ok(payload)
    }

    pub(crate) fn build_send_bulk_payloads(
        &self,
        options: BulkSendOptions,
    ) -> Result<Vec<CpaasBatchSendPayload>, TransportError> {
        let to_recipients = normalize_recipients(Some(&options.to));
        if to_recipients.is_empty() {
            return Err(no_recipient_error());
        }

        let cc = normalize_recipients(options.cc.as_ref());
        let bcc = normalize_recipients(options.bcc.as_ref());
        let chunks = self.split_recipient_chunks(to_recipients, cc, bcc, options.loop_batch)?;
        let from = self.resolve_from_address(options.from.as_ref());
        let common = CommonOptions::from_bulk(&options);
        let mut payloads = Vec::with_capacity(chunks.len());

        for chunk in chunks {
            let mut payload = CpaasBatchSendPayload {
                from: from.clone(),
                to: chunk.to.iter().map(Self::wrapper).collect(),
                subject: options.subject.clone(),
                htmlbody: options.html.clone(),
                textbody: options.text.clone(),
                ..Default::default()
            };
            self.apply_common(&mut payload, &common, Some((&chunk.cc, &chunk.bcc)));
            payloads.push(payload);
        }

        Ok(payloads)
    }

    pub(crate) fn build_template_payload(
        &self,
        options: KnownTemplateSendOptions,
    ) -> Result<CpaasTemplateSendPayload, TransportError> {
        let to_list = RecipientList::One(options.to.clone());
        self.assert_recipient_limit(&to_list, options.cc.as_ref(), options.bcc.as_ref())?;

        let to_recipients = normalize_recipients(Some(&to_list));
        if to_recipients.is_empty() {
            return Err(no_recipient_error());
        }

        let (template_key, template_alias) = self.template_ref(&options.template_id);
        let mut payload = CpaasTemplateSendPayload {
            template_key,
            template_alias,
            from: self.resolve_from_address(options.from.as_ref()),
            to: to_recipients.iter().map(Self::wrapper).collect(),
            merge_info: options.merge_info.clone(),
            ..Default::default()
        };
        self.apply_common(&mut payload, &CommonOptions::from_known(&options), None);
        Ok(payload)
    }

    pub(crate) fn build_batch_template_payloads(
        &self,
        options: crate::core::types::BulkKnownTemplateSendOptions,
    ) -> Result<Vec<CpaasBatchTemplateSendPayload>, TransportError> {
        if options.to.is_empty() {
            return Err(no_recipient_error());
        }

        let cc = normalize_recipients(options.cc.as_ref());
        let bcc = normalize_recipients(options.bcc.as_ref());
        let chunks =
            self.split_recipient_chunks(options.to.clone(), cc, bcc, options.loop_batch)?;
        let from = self.resolve_from_address(options.from.as_ref());
        let common = CommonOptions::from_bulk_known(&options);
        let (template_key, template_alias) = self.template_ref(&options.template_id);
        let mut payloads = Vec::with_capacity(chunks.len());

        for chunk in chunks {
            let to = chunk
                .to
                .iter()
                .map(|recipient| CpaasBatchTemplateRecipient {
                    email_address: Self::address_object_from_bulk(recipient),
                    merge_info: recipient.merge_info.clone(),
                })
                .collect();
            let mut payload = CpaasBatchTemplateSendPayload {
                template_key: template_key.clone(),
                template_alias: template_alias.clone(),
                from: from.clone(),
                to,
                ..Default::default()
            };
            self.apply_common(&mut payload, &common, Some((&chunk.cc, &chunk.bcc)));
            payloads.push(payload);
        }

        Ok(payloads)
    }

    fn assert_recipient_limit(
        &self,
        to: &RecipientList,
        cc: Option<&RecipientList>,
        bcc: Option<&RecipientList>,
    ) -> Result<(), TransportError> {
        let total = normalize_recipients(Some(to)).len()
            + normalize_recipients(cc).len()
            + normalize_recipients(bcc).len();

        if total > CPAAS_MAX_RECIPIENTS {
            return Err(TransportError::new(
                format!(
                    "CpaasHttpSender: Too many recipients ({total}). Zoho CPaaS accepts at most {CPAAS_MAX_RECIPIENTS} recipients per request across to, cc, and bcc."
                ),
                TRANSPORT_NAME,
            ));
        }

        Ok(())
    }

    fn split_recipient_chunks<T: Clone>(
        &self,
        to: Vec<T>,
        cc: Vec<EmailAddress>,
        bcc: Vec<EmailAddress>,
        loop_batch: bool,
    ) -> Result<Vec<RecipientChunk<T>>, TransportError> {
        let total = to.len() + cc.len() + bcc.len();
        if total <= CPAAS_MAX_RECIPIENTS {
            return Ok(vec![RecipientChunk { to, cc, bcc }]);
        }

        if !loop_batch {
            return Err(TransportError::new(
                format!(
                    "CpaasHttpSender: Too many recipients ({total}). Zoho CPaaS accepts at most {CPAAS_MAX_RECIPIENTS} recipients per request across to, cc, and bcc. Pass loopBatch: true to split the batch into sequential requests."
                ),
                TRANSPORT_NAME,
            ));
        }

        let fixed_recipients = cc.len() + bcc.len();
        if fixed_recipients >= CPAAS_MAX_RECIPIENTS {
            return Err(TransportError::new(
                format!(
                    "CpaasHttpSender: Cannot loop batch because cc and bcc total {fixed_recipients} recipients, leaving no room for a to recipient in a request. Split the cc and bcc recipients manually."
                ),
                TRANSPORT_NAME,
            ));
        }

        let mut chunks = Vec::new();
        let mut offset = 0;

        while offset < to.len() {
            let is_first = chunks.is_empty();
            let capacity = CPAAS_MAX_RECIPIENTS - if is_first { fixed_recipients } else { 0 };
            let end = (offset + capacity).min(to.len());
            let chunk_to = to[offset..end].to_vec();

            chunks.push(RecipientChunk {
                to: chunk_to,
                cc: if is_first { cc.clone() } else { Vec::new() },
                bcc: if is_first { bcc.clone() } else { Vec::new() },
            });
            offset = end;
        }

        Ok(chunks)
    }

    fn apply_common<P: CommonPayload>(
        &self,
        payload: &mut P,
        options: &CommonOptions<'_>,
        recipient_override: Option<(&[EmailAddress], &[EmailAddress])>,
    ) {
        let (cc_list, bcc_list) = match recipient_override {
            Some((cc, bcc)) => (cc.to_vec(), bcc.to_vec()),
            None => (
                normalize_recipients(options.cc),
                normalize_recipients(options.bcc),
            ),
        };

        if !cc_list.is_empty() {
            payload.set_cc(Some(cc_list.iter().map(Self::wrapper).collect()));
        }

        if !bcc_list.is_empty() {
            payload.set_bcc(Some(bcc_list.iter().map(Self::wrapper).collect()));
        }

        if let Some(reply_to) = options.reply_to {
            let reply_to_list = normalize_recipients(Some(reply_to));
            if !reply_to_list.is_empty() {
                payload.set_reply_to(Some(
                    reply_to_list
                        .iter()
                        .map(Self::address_object_with_optional_name)
                        .collect(),
                ));
            }
        }

        if let Some(attachments) = options.attachments {
            if !attachments.is_empty() {
                payload.set_attachments(Some(
                    attachments.iter().map(Self::attachment_payload).collect(),
                ));
            }
        }

        payload.set_tracking(options.tracking.clone());
    }

    fn resolve_from_address(&self, from: Option<&Recipient>) -> CpaasAddressObject {
        match from {
            Some(from) => Self::address_object_with_optional_name(&normalize_recipient(from)),
            None => Self::address_object_with_optional_name(self.settings.default_from()),
        }
    }

    fn address_object_with_optional_name(address: &EmailAddress) -> CpaasAddressObject {
        CpaasAddressObject {
            address: address.address.clone(),
            name: address.name.clone(),
        }
    }

    fn wrapper(address: &EmailAddress) -> CpaasRecipientWrapper {
        CpaasRecipientWrapper {
            email_address: CpaasAddressObject {
                address: address.address.clone(),
                name: Some(address.name.clone().unwrap_or_default()),
            },
        }
    }

    fn address_object_from_bulk(recipient: &BulkRecipient) -> CpaasAddressObject {
        CpaasAddressObject {
            address: recipient.address.clone(),
            name: Some(recipient.name.clone().unwrap_or_default()),
        }
    }

    fn attachment_payload(attachment: &EmailAttachment) -> CpaasAttachmentPayload {
        let content = match &attachment.content {
            AttachmentContent::Text(text)
                if attachment.encoding == Some(AttachmentEncoding::Utf8) =>
            {
                STANDARD.encode(text.as_bytes())
            }
            AttachmentContent::Text(text) => text.clone(),
            AttachmentContent::Bytes(bytes) => STANDARD.encode(bytes),
        };
        let mime_type = attachment
            .mime_type
            .clone()
            .filter(|mime_type| !mime_type.is_empty())
            .or_else(|| {
                attachment
                    .content_type
                    .clone()
                    .filter(|content_type| !content_type.is_empty())
            })
            .unwrap_or_else(|| "application/octet-stream".to_string());

        CpaasAttachmentPayload {
            name: Some(attachment.filename.clone()),
            content: Some(content),
            file_cache_key: None,
            mime_type: Some(mime_type),
            cid: attachment.cid.clone(),
        }
    }

    fn template_ref(&self, template_id: &str) -> (Option<String>, Option<String>) {
        if self.settings.prefer_template_alias() {
            (None, Some(template_id.to_string()))
        } else {
            (Some(template_id.to_string()), None)
        }
    }
}

fn no_recipient_error() -> TransportError {
    TransportError::new(
        "CpaasHttpSender: At least one recipient (to) must be specified.",
        TRANSPORT_NAME,
    )
}
