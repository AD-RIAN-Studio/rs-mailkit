#![cfg(feature = "cpaas")]

mod common;

use std::sync::Arc;

use common::{MockHttpClient, body_json, header_value, http_error, json_response};
use rs_mailkit::{
    AttachmentContent, AttachmentEncoding, BulkKnownTemplateSendOptions, BulkRecipient,
    BulkSendOptions, CpaasHttpConfig, CpaasHttpSender, EmailAddress, EmailAttachment, EmailSender,
    HttpClient, KnownTemplateSendOptions, Recipient, RecipientList, SendMailOptions,
};
use serde_json::json;

fn sender_with(
    mock: Arc<MockHttpClient>,
    token: &str,
    from: impl Into<Recipient>,
) -> CpaasHttpSender {
    let client: Arc<dyn HttpClient> = mock;
    CpaasHttpSender::new(CpaasHttpConfig::new(token, from).http_client(client)).unwrap()
}

fn recipients(count: usize, prefix: &str) -> Vec<String> {
    (0..count)
        .map(|index| format!("{prefix}{index}@example.com"))
        .collect()
}

#[test]
fn validates_required_configuration() {
    assert!(CpaasHttpSender::new(CpaasHttpConfig::new("", "noreply@domain.com")).is_err());
    assert!(CpaasHttpSender::new(CpaasHttpConfig::new("token123", "")).is_err());
    assert!(
        CpaasHttpSender::new(CpaasHttpConfig::new(
            "token123",
            EmailAddress {
                address: String::new(),
                ..Default::default()
            }
        ))
        .is_err()
    );
    assert!(CpaasHttpSender::new(CpaasHttpConfig::new("token123", "   ")).is_err());
}

#[test]
fn normalizes_authorization_header_and_default_host() {
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "message_id": "msg-123" }] }),
    )));
    let sender = sender_with(
        mock.clone(),
        "test_token",
        EmailAddress {
            address: "verified@domain.com".to_string(),
            name: Some("My Brand".to_string()),
        },
    );

    let result = sender
        .send(SendMailOptions {
            to: "recipient@example.com".into(),
            subject: "Hello World".to_string(),
            html: "<h1>Hi</h1>".to_string(),
            text: Some("Hi".to_string()),
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(result.message_id.as_deref(), Some("msg-123"));
    assert_eq!(
        result.raw_response,
        Some(json!({ "data": [{ "message_id": "msg-123" }] }))
    );

    let request = &mock.requests()[0];
    assert_eq!(request.url, "https://cpaas.zoho.com/v1.1/email");
    assert_eq!(
        header_value(request, "Authorization").as_deref(),
        Some("Zoho-enczapikey test_token")
    );
    assert_eq!(
        header_value(request, "Content-Type").as_deref(),
        Some("application/json")
    );

    let body = body_json(request);
    assert_eq!(
        body["from"],
        json!({ "address": "verified@domain.com", "name": "My Brand" })
    );
    assert_eq!(
        body["to"],
        json!([{ "email_address": { "address": "recipient@example.com", "name": "" } }])
    );
    assert_eq!(body["subject"], "Hello World");
    assert_eq!(body["htmlbody"], "<h1>Hi</h1>");
    assert_eq!(body["textbody"], "Hi");
}

#[test]
fn handles_custom_host_token_prefix_and_multiple_recipients() {
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "message_id": "eu-msg-999" }] }),
    )));
    let client: Arc<dyn HttpClient> = mock.clone();
    let sender = CpaasHttpSender::new(
        CpaasHttpConfig::new("Zoho-enczapikey eu_custom_token", "system@eu.domain.com")
            .api_host("cpaas.zoho.eu")
            .http_client(client),
    )
    .unwrap();

    sender
        .send(SendMailOptions {
            to: RecipientList::Many(vec![
                Recipient::Address(EmailAddress {
                    address: "to1@example.com".to_string(),
                    name: Some("To One".to_string()),
                }),
                Recipient::Email("to2@example.com".to_string()),
            ]),
            cc: Some("cc1@example.com".into()),
            bcc: Some(RecipientList::One(Recipient::Legacy(
                rs_mailkit::LegacyRecipient {
                    email: "bcc1@example.com".to_string(),
                    name: Some("Bcc One".to_string()),
                },
            ))),
            reply_to: Some("support@domain.com".into()),
            subject: "Multi-recipient".to_string(),
            html: "<p>Content</p>".to_string(),
            attachments: Some(vec![EmailAttachment {
                filename: "invoice.pdf".to_string(),
                content: AttachmentContent::Text("JVBERi0xLjQK...".to_string()),
                mime_type: Some("application/pdf".to_string()),
                ..Default::default()
            }]),
            ..Default::default()
        })
        .unwrap();

    let request = &mock.requests()[0];
    assert_eq!(request.url, "https://cpaas.zoho.eu/v1.1/email");
    assert_eq!(
        header_value(request, "Authorization").as_deref(),
        Some("Zoho-enczapikey eu_custom_token")
    );
    let body = body_json(request);
    assert_eq!(
        body["to"],
        json!([
            { "email_address": { "address": "to1@example.com", "name": "To One" } },
            { "email_address": { "address": "to2@example.com", "name": "" } }
        ])
    );
    assert_eq!(
        body["cc"],
        json!([{ "email_address": { "address": "cc1@example.com", "name": "" } }])
    );
    assert_eq!(
        body["bcc"],
        json!([{ "email_address": { "address": "bcc1@example.com", "name": "Bcc One" } }])
    );
    assert_eq!(
        body["reply_to"],
        json!([{ "address": "support@domain.com" }])
    );
    assert_eq!(
        body["attachments"],
        json!([{
            "name": "invoice.pdf",
            "content": "JVBERi0xLjQK...",
            "mime_type": "application/pdf"
        }])
    );
}

#[test]
fn sends_bulk_email_via_the_batch_endpoint() {
    let response = json!({
        "data": [{ "code": "EM_104", "message": "OK" }],
        "message": "OK",
        "request_id": "req-1"
    });
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        response.clone(),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let result = sender
        .send_bulk(BulkSendOptions {
            to: RecipientList::Many(vec![
                Recipient::Email("a@example.com".to_string()),
                Recipient::Address(EmailAddress {
                    address: "b@example.com".to_string(),
                    name: Some("B".to_string()),
                }),
            ]),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            text: Some("Bulk".to_string()),
            track_clicks: Some(true),
            track_opens: Some(true),
            client_reference: Some("batch-1".to_string()),
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(result.raw_responses, vec![response]);

    let request = &mock.requests()[0];
    assert_eq!(request.url, "https://cpaas.zoho.com/v1.1/email/batch");
    let body = body_json(request);
    assert_eq!(
        body["to"],
        json!([
            { "email_address": { "address": "a@example.com", "name": "" } },
            { "email_address": { "address": "b@example.com", "name": "B" } }
        ])
    );
    assert_eq!(body["track_clicks"], true);
    assert_eq!(body["track_opens"], true);
    assert_eq!(body["client_reference"], "batch-1");
}

#[test]
fn sends_a_single_known_template() {
    let response = json!({ "data": [{ "code": "EM_104", "message": "OK" }], "message": "OK" });
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        response.clone(),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let result = sender
        .send_known_template(KnownTemplateSendOptions {
            template_id: "1234567890".to_string(),
            to: "user@example.com".into(),
            merge_info: Some(std::collections::HashMap::from([(
                "user_name".to_string(),
                "Rudra".to_string(),
            )])),
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(result.raw_response, Some(response));

    let request = &mock.requests()[0];
    assert_eq!(request.url, "https://cpaas.zoho.com/v1.1/email/template");
    let body = body_json(request);
    assert_eq!(body["template_key"], "1234567890");
    assert!(body.get("template_alias").is_none());
    assert_eq!(body["merge_info"], json!({ "user_name": "Rudra" }));
    assert_eq!(
        body["to"],
        json!([{ "email_address": { "address": "user@example.com", "name": "" } }])
    );
}

#[test]
fn uses_template_alias_when_preferred() {
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "code": "EM_104", "message": "OK" }] }),
    )));
    let client: Arc<dyn HttpClient> = mock.clone();
    let sender = CpaasHttpSender::new(
        CpaasHttpConfig::new("token", "from@domain.com")
            .prefer_template_alias(true)
            .http_client(client),
    )
    .unwrap();

    sender
        .send_known_template(KnownTemplateSendOptions {
            template_id: "account-confirmation".to_string(),
            to: "user@example.com".into(),
            ..Default::default()
        })
        .unwrap();

    let body = body_json(&mock.requests()[0]);
    assert_eq!(body["template_alias"], "account-confirmation");
    assert!(body.get("template_key").is_none());
}

#[test]
fn sends_a_bulk_known_template_with_per_recipient_merge_info() {
    let response = json!({ "data": [{ "code": "EM_104", "message": "OK" }] });
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        response.clone(),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let result = sender
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to: vec![
                BulkRecipient {
                    address: "a@example.com".to_string(),
                    name: Some("A".to_string()),
                    merge_info: Some(std::collections::HashMap::from([(
                        "user_name".to_string(),
                        "A".to_string(),
                    )])),
                },
                BulkRecipient {
                    address: "b@example.com".to_string(),
                    merge_info: Some(std::collections::HashMap::from([(
                        "user_name".to_string(),
                        "B".to_string(),
                    )])),
                    ..Default::default()
                },
            ],
            ..Default::default()
        })
        .unwrap();

    assert_eq!(result.raw_responses, vec![response]);

    let request = &mock.requests()[0];
    assert_eq!(
        request.url,
        "https://cpaas.zoho.com/v1.1/email/template/batch"
    );
    let body = body_json(request);
    assert_eq!(body["template_key"], "welcome");
    assert_eq!(
        body["to"],
        json!([
            {
                "email_address": { "address": "a@example.com", "name": "A" },
                "merge_info": { "user_name": "A" }
            },
            {
                "email_address": { "address": "b@example.com", "name": "" },
                "merge_info": { "user_name": "B" }
            }
        ])
    );
}

#[test]
fn throws_transport_error_on_http_error_status_with_raw_response() {
    let error_body = json!({
        "data": { "error_code": "TM_3004", "message": "Invalid request" },
        "message": "error"
    });
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        400,
        error_body.clone(),
    )));
    let sender = sender_with(mock, "bad_token", "system@domain.com");

    let error = sender
        .send(SendMailOptions::new(
            "user@example.com",
            "Test",
            "<p>Test</p>",
        ))
        .unwrap_err();

    assert_eq!(error.status_code, Some(400));
    assert_eq!(error.raw_response(), Some(&error_body));
    assert!(error.message.contains("Invalid request"));
}

#[test]
fn rejects_more_than_500_recipients_before_making_a_request() {
    let mock = Arc::new(MockHttpClient::new(Vec::new()));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let error = sender
        .send(SendMailOptions {
            to: recipients(400, "to").into(),
            cc: Some(recipients(60, "cc").into()),
            bcc: Some(recipients(41, "bcc").into()),
            subject: "Too many".to_string(),
            html: "<p>Too many</p>".to_string(),
            ..Default::default()
        })
        .unwrap_err();

    assert!(error.message.contains("500"));
    assert_eq!(mock.call_count(), 0);
}

#[test]
fn allows_exactly_500_recipients() {
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "message_id": "ok-500" }] }),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let result = sender
        .send(SendMailOptions {
            to: recipients(500, "user").into(),
            subject: "Exactly 500".to_string(),
            html: "<p>Exactly 500</p>".to_string(),
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(mock.call_count(), 1);
}

#[test]
fn splits_bulk_sends_when_loop_batch_is_enabled() {
    let first = json!({
        "data": [{ "code": "EM_104", "message": "OK" }],
        "message": "OK",
        "request_id": "req-1"
    });
    let second = json!({
        "data": [{ "code": "EM_104", "message": "OK" }],
        "message": "OK",
        "request_id": "req-2"
    });
    let mock = Arc::new(MockHttpClient::new(vec![
        json_response(200, first.clone()),
        json_response(200, second.clone()),
    ]));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let result = sender
        .send_bulk(BulkSendOptions {
            to: recipients(700, "user").into(),
            subject: "Looped".to_string(),
            html: "<p>Looped</p>".to_string(),
            loop_batch: true,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(mock.call_count(), 2);
    let requests = mock.requests();
    let first_body = body_json(&requests[0]);
    let second_body = body_json(&requests[1]);
    assert_eq!(first_body["to"].as_array().unwrap().len(), 500);
    assert_eq!(second_body["to"].as_array().unwrap().len(), 200);
    assert_eq!(
        first_body["to"][0]["email_address"]["address"],
        "user0@example.com"
    );
    assert_eq!(
        second_body["to"][0]["email_address"]["address"],
        "user500@example.com"
    );
    assert!(result.success);
    assert_eq!(result.raw_responses, vec![first, second]);
}

#[test]
fn splits_bulk_template_sends_and_preserves_merge_info() {
    let mock = Arc::new(MockHttpClient::new(vec![
        json_response(
            200,
            json!({ "data": [{ "code": "EM_104", "message": "OK" }] }),
        ),
        json_response(
            200,
            json!({ "data": [{ "code": "EM_104", "message": "OK" }] }),
        ),
    ]));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let to = (0..501)
        .map(|index| BulkRecipient {
            address: format!("user{index}@example.com"),
            merge_info: Some(std::collections::HashMap::from([(
                "user_name".to_string(),
                format!("User {index}"),
            )])),
            ..Default::default()
        })
        .collect();

    sender
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to,
            loop_batch: true,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(mock.call_count(), 2);
    let requests = mock.requests();
    let first_body = body_json(&requests[0]);
    let second_body = body_json(&requests[1]);
    assert_eq!(first_body["to"].as_array().unwrap().len(), 500);
    assert_eq!(second_body["to"].as_array().unwrap().len(), 1);
    assert_eq!(
        first_body["to"][0]["merge_info"],
        json!({ "user_name": "User 0" })
    );
    assert_eq!(
        second_body["to"][0]["merge_info"],
        json!({ "user_name": "User 500" })
    );
}

#[test]
fn attaches_cc_and_bcc_to_the_first_looped_request_only() {
    let mock = Arc::new(MockHttpClient::new(vec![
        json_response(
            200,
            json!({ "data": [{ "code": "EM_104", "message": "OK" }] }),
        ),
        json_response(
            200,
            json!({ "data": [{ "code": "EM_104", "message": "OK" }] }),
        ),
    ]));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    sender
        .send_bulk(BulkSendOptions {
            to: recipients(600, "to").into(),
            cc: Some(recipients(10, "cc").into()),
            bcc: Some(recipients(5, "bcc").into()),
            subject: "Looped".to_string(),
            html: "<p>Looped</p>".to_string(),
            loop_batch: true,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(mock.call_count(), 2);
    let requests = mock.requests();
    let first_body = body_json(&requests[0]);
    let second_body = body_json(&requests[1]);
    assert_eq!(first_body["to"].as_array().unwrap().len(), 485);
    assert_eq!(first_body["cc"].as_array().unwrap().len(), 10);
    assert_eq!(first_body["bcc"].as_array().unwrap().len(), 5);
    assert_eq!(second_body["to"].as_array().unwrap().len(), 115);
    assert!(second_body.get("cc").is_none());
    assert!(second_body.get("bcc").is_none());
}

#[test]
fn keeps_a_single_request_for_exactly_500_recipients_with_loop_batch() {
    let response = json!({ "data": [{ "code": "EM_104" }] });
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        response.clone(),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let result = sender
        .send_bulk(BulkSendOptions {
            to: recipients(500, "user").into(),
            subject: "Exactly 500".to_string(),
            html: "<p>Exactly 500</p>".to_string(),
            loop_batch: true,
            ..Default::default()
        })
        .unwrap();

    assert_eq!(mock.call_count(), 1);
    assert!(result.success);
    assert_eq!(result.raw_responses, vec![response]);
}

#[test]
fn reports_which_looped_request_failed() {
    let mock = Arc::new(MockHttpClient::new(vec![
        json_response(
            200,
            json!({ "data": [{ "code": "EM_104", "message": "OK" }] }),
        ),
        json_response(
            400,
            json!({ "data": { "error_code": "TM_3004", "message": "Invalid request" } }),
        ),
    ]));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let error = sender
        .send_bulk(BulkSendOptions {
            to: recipients(700, "user").into(),
            subject: "Looped".to_string(),
            html: "<p>Looped</p>".to_string(),
            loop_batch: true,
            ..Default::default()
        })
        .unwrap_err();

    assert!(error.message.contains("Batch request 2 of 2 failed"));
    assert_eq!(mock.call_count(), 2);
}

#[test]
fn enforces_the_recipient_limit_on_bulk_and_template_sends() {
    let mock = Arc::new(MockHttpClient::new(Vec::new()));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");
    let too_many = recipients(501, "user");

    assert!(
        sender
            .send_bulk(BulkSendOptions {
                to: too_many.clone().into(),
                subject: "S".to_string(),
                html: "<p>S</p>".to_string(),
                ..Default::default()
            })
            .is_err()
    );

    assert!(
        sender
            .send_known_template(KnownTemplateSendOptions {
                template_id: "t".to_string(),
                to: "user@example.com".into(),
                cc: Some(too_many.clone().into()),
                ..Default::default()
            })
            .is_err()
    );

    assert!(
        sender
            .send_bulk_known_template(BulkKnownTemplateSendOptions {
                template_id: "t".to_string(),
                to: too_many
                    .iter()
                    .map(|address| BulkRecipient {
                        address: address.clone(),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            })
            .is_err()
    );

    assert_eq!(mock.call_count(), 0);
}

#[test]
fn base64_encodes_byte_attachment_content() {
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "message_id": "msg" }] }),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    sender
        .send(SendMailOptions {
            to: "user@example.com".into(),
            subject: "Attachment".to_string(),
            html: "<p>Attachment</p>".to_string(),
            attachments: Some(vec![EmailAttachment {
                filename: "hello.txt".to_string(),
                content: AttachmentContent::Bytes(b"hello".to_vec()),
                content_type: Some("text/plain".to_string()),
                ..Default::default()
            }]),
            ..Default::default()
        })
        .unwrap();

    let body = body_json(&mock.requests()[0]);
    assert_eq!(body["attachments"][0]["content"], "aGVsbG8=");
    assert_eq!(body["attachments"][0]["mime_type"], "text/plain");
}

#[test]
fn encodes_explicit_utf8_attachments_and_preserves_base64_attachments() {
    let mock = Arc::new(MockHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "message_id": "att-1" }] }),
    )));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    sender
        .send(SendMailOptions {
            to: "to@example.com".into(),
            subject: "Attachments".to_string(),
            html: "<p>Files</p>".to_string(),
            attachments: Some(vec![
                EmailAttachment {
                    filename: "plain.txt".to_string(),
                    content: AttachmentContent::Text("Hello, world!".to_string()),
                    encoding: Some(AttachmentEncoding::Utf8),
                    ..Default::default()
                },
                EmailAttachment {
                    filename: "explicit.bin".to_string(),
                    content: AttachmentContent::Text("AAEC".to_string()),
                    encoding: Some(AttachmentEncoding::Base64),
                    ..Default::default()
                },
                EmailAttachment {
                    filename: "legacy.bin".to_string(),
                    content: AttachmentContent::Text("AAEC".to_string()),
                    ..Default::default()
                },
                EmailAttachment {
                    filename: "raw.bin".to_string(),
                    content: AttachmentContent::Bytes(vec![1, 2, 3]),
                    ..Default::default()
                },
            ]),
            ..Default::default()
        })
        .unwrap();

    let body = body_json(&mock.requests()[0]);
    assert_eq!(
        body["attachments"],
        json!([
            {
                "name": "plain.txt",
                "content": "SGVsbG8sIHdvcmxkIQ==",
                "mime_type": "application/octet-stream"
            },
            {
                "name": "explicit.bin",
                "content": "AAEC",
                "mime_type": "application/octet-stream"
            },
            {
                "name": "legacy.bin",
                "content": "AAEC",
                "mime_type": "application/octet-stream"
            },
            {
                "name": "raw.bin",
                "content": "AQID",
                "mime_type": "application/octet-stream"
            }
        ])
    );
}

#[test]
fn wraps_network_errors_with_transport_error() {
    let mock = Arc::new(MockHttpClient::with_response(http_error("boom")));
    let sender = sender_with(mock, "token", "from@domain.com");

    let error = sender
        .send(SendMailOptions::new(
            "user@example.com",
            "Test",
            "<p>Test</p>",
        ))
        .unwrap_err();

    assert!(error.message.contains("Network request failed: boom"));
    assert!(error.cause.is_some());
}
