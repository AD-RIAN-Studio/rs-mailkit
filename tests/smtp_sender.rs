#![cfg(feature = "smtp")]

mod common;

use std::collections::HashMap;
use std::sync::Arc;

use common::MockSmtpTransporter;
use rs_mailkit::{
    AttachmentContent, AttachmentEncoding, BulkSendOptions, EmailAddress, EmailAttachment,
    EmailSender, LegacyRecipient, Recipient, RecipientList, SendMailOptions, SmtpAuth, SmtpConfig,
    SmtpDkimConfig, SmtpOAuth2Auth, SmtpPasswordAuth, SmtpSendInfo, SmtpSender, SmtpTlsOptions,
    SmtpTransportError,
};
use serde_json::json;

fn base_config() -> SmtpConfig {
    SmtpConfig::new("default@example.com", "smtp.example.com")
}

fn sender_with(mock: &Arc<MockSmtpTransporter>, config: SmtpConfig) -> SmtpSender {
    SmtpSender::new(config.transporter(Arc::clone(mock))).unwrap()
}

#[test]
fn requires_valid_configuration() {
    let error = SmtpSender::new(SmtpConfig::default()).unwrap_err();
    assert_eq!(
        error.message,
        "SmtpSender: Missing required default from address."
    );

    let error = SmtpSender::new(SmtpConfig::new("   ", "smtp.example.com")).unwrap_err();
    assert_eq!(
        error.message,
        "SmtpSender: Configured from address must not be empty."
    );

    let error = SmtpSender::new(SmtpConfig::new("from@example.com", "   ")).unwrap_err();
    assert_eq!(error.message, "SmtpSender: Missing or invalid host.");

    let error = SmtpSender::new(SmtpConfig {
        port: Some(0),
        ..SmtpConfig::new("from@example.com", "smtp.example.com")
    })
    .unwrap_err();
    assert_eq!(
        error.message,
        "SmtpSender: port must be an integer between 1 and 65535."
    );

    let error = SmtpSender::new(SmtpConfig {
        auth: Some(SmtpAuth::Password(SmtpPasswordAuth::new("", ""))),
        ..SmtpConfig::new("from@example.com", "smtp.example.com")
    })
    .unwrap_err();
    assert_eq!(
        error.message,
        "SmtpSender: SMTP authentication requires non-empty user and pass."
    );

    let error = SmtpSender::new(SmtpConfig {
        auth: Some(SmtpAuth::OAuth2(SmtpOAuth2Auth::new(
            "user@example.com",
            "",
        ))),
        ..SmtpConfig::new("from@example.com", "smtp.example.com")
    })
    .unwrap_err();
    assert_eq!(
        error.message,
        "SmtpSender: OAuth2 authentication requires user and accessToken."
    );
}

#[test]
fn accepts_valid_oauth2_authentication() {
    let mock = Arc::new(MockSmtpTransporter::new());
    SmtpSender::new(
        SmtpConfig {
            auth: Some(SmtpAuth::OAuth2(SmtpOAuth2Auth::new(
                "user@example.com",
                "access-token",
            ))),
            ..base_config()
        }
        .transporter(mock),
    )
    .unwrap();
}

#[test]
fn rejects_tls_certificate_without_key() {
    let error = SmtpSender::new(SmtpConfig {
        tls: Some(SmtpTlsOptions {
            cert: Some(b"certificate".to_vec()),
            ..Default::default()
        }),
        ..base_config()
    })
    .unwrap_err();

    assert_eq!(
        error.message,
        "SmtpSender: tls.cert and tls.key must be provided together."
    );
}

#[test]
fn rejects_a_custom_transporter_combined_with_dkim() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let error = SmtpSender::new(
        SmtpConfig {
            dkim: Some(SmtpDkimConfig::new("example.com", "selector", "not-a-key")),
            ..base_config()
        }
        .transporter(mock),
    )
    .unwrap_err();

    assert_eq!(
        error.message,
        "SmtpSender: A custom transporter cannot be combined with DKIM signing."
    );
}

#[test]
fn maps_recipients_headers_and_explicit_envelopes() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender
        .send(SendMailOptions {
            from: Some(Recipient::Address(
                EmailAddress::new("override@example.com").with_name("Override"),
            )),
            to: RecipientList::Many(vec![
                Recipient::Email("to1@example.com".to_string()),
                Recipient::Address(EmailAddress {
                    address: "to2@example.com".to_string(),
                    name: Some("To Two".to_string()),
                }),
                Recipient::Legacy(LegacyRecipient {
                    email: "to3@example.com".to_string(),
                    name: Some("To Three".to_string()),
                }),
            ]),
            cc: Some(RecipientList::One(Recipient::Email(
                "cc@example.com".to_string(),
            ))),
            bcc: Some(RecipientList::One(Recipient::Address(EmailAddress {
                address: "bcc@example.com".to_string(),
                name: Some("Bcc".to_string()),
            }))),
            reply_to: Some(RecipientList::One(Recipient::Email(
                "reply@example.com".to_string(),
            ))),
            subject: "Hello".to_string(),
            html: "<p>Hello</p>".to_string(),
            text: Some("Hello".to_string()),
            headers: Some(HashMap::from([(
                "X-Custom".to_string(),
                "value".to_string(),
            )])),
            ..Default::default()
        })
        .unwrap();

    let sent = mock.sent();
    assert_eq!(sent.len(), 1);
    let message = &sent[0];

    assert_eq!(message.from.address, "override@example.com");
    assert_eq!(message.from.name.as_deref(), Some("Override"));
    assert_eq!(
        message
            .to
            .iter()
            .map(|recipient| recipient.address.as_str())
            .collect::<Vec<_>>(),
        vec!["to1@example.com", "to2@example.com", "to3@example.com"]
    );
    assert_eq!(message.to[1].name.as_deref(), Some("To Two"));
    assert_eq!(message.to[2].name.as_deref(), Some("To Three"));
    assert_eq!(message.cc[0].address, "cc@example.com");
    assert_eq!(message.bcc[0].address, "bcc@example.com");
    assert_eq!(message.bcc[0].name.as_deref(), Some("Bcc"));
    assert_eq!(message.reply_to[0].address, "reply@example.com");
    assert_eq!(message.subject, "Hello");
    assert_eq!(message.html, "<p>Hello</p>");
    assert_eq!(message.text.as_deref(), Some("Hello"));
    assert_eq!(
        message.headers.get("X-Custom").map(String::as_str),
        Some("value")
    );
    assert_eq!(message.envelope.from, "override@example.com");
    assert_eq!(
        message.envelope.to,
        vec![
            "to1@example.com",
            "to2@example.com",
            "to3@example.com",
            "cc@example.com",
            "bcc@example.com"
        ]
    );
}

#[test]
fn uses_the_configured_default_from_address() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(
        &mock,
        SmtpConfig {
            from: Recipient::Address(EmailAddress::new("sender@example.com").with_name("Sender")),
            ..base_config()
        },
    );

    sender
        .send(SendMailOptions::new("to@example.com", "Hi", "<p>Hi</p>"))
        .unwrap();

    let sent = mock.sent();
    assert_eq!(sent[0].from.address, "sender@example.com");
    assert_eq!(sent[0].from.name.as_deref(), Some("Sender"));
    assert_eq!(sent[0].envelope.from, "sender@example.com");
}

#[test]
fn preserves_an_explicitly_empty_text_body() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender
        .send(SendMailOptions {
            text: Some(String::new()),
            ..SendMailOptions::new("to@example.com", "Hi", "<p>Hi</p>")
        })
        .unwrap();

    assert_eq!(mock.sent()[0].text.as_deref(), Some(""));
}

#[test]
fn rejects_an_empty_from_override() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    let error = sender
        .send(SendMailOptions {
            from: Some(Recipient::Email("   ".to_string())),
            ..SendMailOptions::new("to@example.com", "Hi", "<p>Hi</p>")
        })
        .unwrap_err();

    assert_eq!(
        error.message,
        "SmtpSender: The from address must not be empty."
    );
    assert_eq!(mock.send_count(), 0);
}

#[test]
fn rejects_an_empty_recipient_list() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    let error = sender
        .send(SendMailOptions {
            to: RecipientList::One(Recipient::Email(String::new())),
            ..SendMailOptions::new("ignored@example.com", "Hi", "<p>Hi</p>")
        })
        .unwrap_err();

    assert_eq!(
        error.message,
        "SmtpSender: At least one recipient is required."
    );
    assert_eq!(mock.send_count(), 0);
}

#[test]
fn maps_attachments_with_encoding_content_types_and_cid() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender
        .send(SendMailOptions {
            attachments: Some(vec![
                EmailAttachment {
                    filename: "plain.txt".to_string(),
                    content: AttachmentContent::Text("hello".to_string()),
                    encoding: Some(AttachmentEncoding::Utf8),
                    mime_type: Some("text/plain".to_string()),
                    ..Default::default()
                },
                EmailAttachment {
                    filename: "data.bin".to_string(),
                    content: AttachmentContent::Text("AAEC".to_string()),
                    encoding: Some(AttachmentEncoding::Base64),
                    content_type: Some("application/octet-stream".to_string()),
                    cid: Some("cid-1".to_string()),
                    ..Default::default()
                },
                EmailAttachment {
                    filename: "raw.bin".to_string(),
                    content: AttachmentContent::Bytes(vec![1, 2, 3]),
                    ..Default::default()
                },
            ]),
            ..SendMailOptions::new("to@example.com", "Attachments", "<p>Files</p>")
        })
        .unwrap();

    let attachments = &mock.sent()[0].attachments;
    assert_eq!(attachments.len(), 3);
    assert_eq!(attachments[0].filename, "plain.txt");
    assert_eq!(attachments[0].content, b"hello");
    assert_eq!(attachments[0].content_type, "text/plain");
    assert_eq!(attachments[0].cid, None);
    assert_eq!(attachments[1].filename, "data.bin");
    assert_eq!(attachments[1].content, [0, 1, 2]);
    assert_eq!(attachments[1].content_type, "application/octet-stream");
    assert_eq!(attachments[1].cid.as_deref(), Some("cid-1"));
    assert_eq!(attachments[2].filename, "raw.bin");
    assert_eq!(attachments[2].content, [1, 2, 3]);
    assert_eq!(attachments[2].content_type, "application/octet-stream");
    assert_eq!(attachments[2].cid, None);
}

#[test]
fn rejects_invalid_explicit_base64_attachment_content() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    let error = sender
        .send(SendMailOptions {
            attachments: Some(vec![EmailAttachment {
                filename: "bad.bin".to_string(),
                content: AttachmentContent::Text("not base64!".to_string()),
                encoding: Some(AttachmentEncoding::Base64),
                ..Default::default()
            }]),
            ..SendMailOptions::new("to@example.com", "Attachments", "<p>Files</p>")
        })
        .unwrap_err();

    assert!(
        error
            .message
            .contains("invalid base64 attachment content for bad.bin")
    );
    assert_eq!(mock.send_count(), 0);
}

#[test]
fn returns_the_message_id_and_raw_response() {
    let mock = Arc::new(MockSmtpTransporter::new());
    mock.queue_info(SmtpSendInfo {
        message_id: Some("msg-123".to_string()),
        response: Some("250 OK".to_string()),
        accepted: vec!["to@example.com".to_string()],
    });
    let sender = sender_with(&mock, base_config());

    let result = sender
        .send(SendMailOptions::new("to@example.com", "Hi", "<p>Hi</p>"))
        .unwrap();

    assert!(result.success);
    assert_eq!(result.message_id.as_deref(), Some("msg-123"));
    assert_eq!(
        result.raw_response,
        Some(json!({
            "messageId": "msg-123",
            "response": "250 OK",
            "accepted": ["to@example.com"]
        }))
    );
}

#[test]
fn wraps_smtp_errors_in_transport_errors() {
    let mock = Arc::new(MockSmtpTransporter::new());
    mock.queue_error(
        SmtpTransportError::new("Mailbox not found")
            .with_status_code(550)
            .with_response_body("550 5.1.1 User unknown"),
    );
    let sender = sender_with(&mock, base_config());

    let error = sender
        .send(SendMailOptions::new("to@example.com", "Hi", "<p>Hi</p>"))
        .unwrap_err();

    assert_eq!(error.transport_name, "smtp");
    assert_eq!(error.status_code, Some(550));
    assert_eq!(
        error.response_body.as_deref(),
        Some("550 5.1.1 User unknown")
    );
    assert_eq!(
        error.message,
        "SmtpSender: Failed to send email - Mailbox not found"
    );
    assert_eq!(
        error.raw_response(),
        Some(&json!({
            "message": "Mailbox not found",
            "responseCode": 550,
            "response": "550 5.1.1 User unknown"
        }))
    );
    assert!(error.cause.is_some());
}

#[test]
fn bulk_sends_one_private_message_per_recipient_with_cc_bcc_first_only() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    let result = sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::Many(vec![
                Recipient::Email("one@example.com".to_string()),
                Recipient::Address(EmailAddress {
                    address: "two@example.com".to_string(),
                    name: Some("Two".to_string()),
                }),
                Recipient::Email("three@example.com".to_string()),
            ]),
            cc: Some(RecipientList::One(Recipient::Email(
                "cc@example.com".to_string(),
            ))),
            bcc: Some(RecipientList::One(Recipient::Email(
                "bcc@example.com".to_string(),
            ))),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            text: Some("Bulk".to_string()),
            ..Default::default()
        })
        .unwrap();

    let sent = mock.sent();
    assert_eq!(sent.len(), 3);
    assert_eq!(
        sent.iter()
            .map(|message| message
                .to
                .iter()
                .map(|recipient| recipient.address.clone())
                .collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        vec![
            vec!["one@example.com".to_string()],
            vec!["two@example.com".to_string()],
            vec!["three@example.com".to_string()]
        ]
    );
    assert_eq!(sent[0].cc[0].address, "cc@example.com");
    assert!(sent[1].cc.is_empty());
    assert!(sent[2].cc.is_empty());
    assert_eq!(sent[0].bcc[0].address, "bcc@example.com");
    assert!(sent[1].bcc.is_empty());
    assert!(sent[2].bcc.is_empty());
    assert_eq!(
        sent[0].envelope.to,
        vec!["one@example.com", "cc@example.com", "bcc@example.com"]
    );
    assert_eq!(sent[1].envelope.to, vec!["two@example.com"]);
    assert_eq!(sent[2].envelope.to, vec!["three@example.com"]);
    assert_eq!(result.message_id.as_deref(), Some("smtp-1"));
    assert_eq!(result.raw_responses.len(), 3);
    assert_eq!(result.raw_responses[0]["messageId"], "smtp-1");
}

#[test]
fn bulk_single_recipient_still_returns_an_array() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    let result = sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::One(Recipient::Email("one@example.com".to_string())),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(mock.send_count(), 1);
    assert_eq!(result.raw_responses.len(), 1);
}

#[test]
fn bulk_maps_bounce_address_to_the_envelope_sender() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::Many(vec![
                Recipient::Email("one@example.com".to_string()),
                Recipient::Email("two@example.com".to_string()),
            ]),
            bounce_address: Some("bounces@example.com".to_string()),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            ..Default::default()
        })
        .unwrap();

    let sent = mock.sent();
    assert_eq!(sent[0].envelope.from, "bounces@example.com");
    assert_eq!(sent[1].envelope.from, "bounces@example.com");
    assert_eq!(sent[0].from.address, "default@example.com");
}

#[test]
fn bulk_whitespace_bounce_address_falls_back_to_the_visible_from() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::One(Recipient::Email("one@example.com".to_string())),
            bounce_address: Some("   ".to_string()),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(mock.sent()[0].envelope.from, "default@example.com");
}

#[test]
fn bulk_rejects_an_empty_recipient_list() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    let error = sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::One(Recipient::Email(String::new())),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            ..Default::default()
        })
        .unwrap_err();

    assert_eq!(
        error.message,
        "SmtpSender: At least one recipient is required for bulk sending."
    );
    assert_eq!(mock.send_count(), 0);
}

#[test]
fn bulk_fails_fast_with_the_recipient_index_and_address() {
    let mock = Arc::new(MockSmtpTransporter::new());
    mock.queue_info(SmtpSendInfo {
        message_id: Some("first".to_string()),
        response: Some("250 OK".to_string()),
        accepted: vec!["one@example.com".to_string()],
    });
    mock.queue_error(
        SmtpTransportError::new("Rejected")
            .with_status_code(550)
            .with_response_body("550 5.1.1 User unknown"),
    );
    let sender = sender_with(&mock, base_config());

    let error = sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::Many(vec![
                Recipient::Email("one@example.com".to_string()),
                Recipient::Email("two@example.com".to_string()),
                Recipient::Email("three@example.com".to_string()),
            ]),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            ..Default::default()
        })
        .unwrap_err();

    assert_eq!(
        error.message,
        "SmtpSender: Batch send failed for recipient 2 of 3 (two@example.com) - Rejected"
    );
    assert_eq!(error.status_code, Some(550));
    assert_eq!(
        error.response_body.as_deref(),
        Some("550 5.1.1 User unknown")
    );
    assert_eq!(mock.send_count(), 1);
}

#[test]
fn reuses_the_transporter_across_sends() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender
        .send(SendMailOptions::new("one@example.com", "Hi", "<p>Hi</p>"))
        .unwrap();
    sender
        .send(SendMailOptions::new("two@example.com", "Hi", "<p>Hi</p>"))
        .unwrap();

    assert_eq!(mock.send_count(), 2);
}

#[test]
fn verifies_the_connection_and_wraps_verification_errors() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    assert!(sender.verify().unwrap());
    assert_eq!(mock.verify_calls(), 1);

    mock.set_verify_error(
        SmtpTransportError::new("Authentication failed")
            .with_status_code(535)
            .with_response_body("535 5.7.8 Authentication credentials invalid"),
    );

    let error = sender.verify().unwrap_err();
    assert_eq!(
        error.message,
        "SmtpSender: Connection verification failed - Authentication failed"
    );
    assert_eq!(error.status_code, Some(535));
    assert_eq!(
        error.response_body.as_deref(),
        Some("535 5.7.8 Authentication credentials invalid")
    );
}

#[test]
fn closes_the_transporter_and_allows_a_later_send() {
    let mock = Arc::new(MockSmtpTransporter::new());
    let sender = sender_with(&mock, base_config());

    sender.close();
    assert!(mock.is_closed());

    sender
        .send(SendMailOptions::new("one@example.com", "Hi", "<p>Hi</p>"))
        .unwrap();

    assert_eq!(mock.send_count(), 1);
}
