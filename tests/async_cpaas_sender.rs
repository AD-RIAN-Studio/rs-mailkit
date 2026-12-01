#![cfg(all(feature = "cpaas", feature = "async"))]

mod common;

use std::sync::Arc;

use common::{MockAsyncHttpClient, body_json, header_value, json_response};
use rs_mailkit::{
    AsyncCpaasHttpSender, AsyncEmailSender, AsyncHttpClient, BulkKnownTemplateSendOptions,
    BulkRecipient, BulkSendOptions, CpaasHttpConfig, EmailAddress, KnownTemplateSendOptions,
    Recipient, SendMailOptions,
};
use serde_json::json;

fn sender_with(
    mock: Arc<MockAsyncHttpClient>,
    token: &str,
    from: impl Into<Recipient>,
) -> AsyncCpaasHttpSender {
    let client: Arc<dyn AsyncHttpClient> = mock;
    AsyncCpaasHttpSender::new(CpaasHttpConfig::new(token, from).async_http_client(client)).unwrap()
}

fn recipients(count: usize, prefix: &str) -> Vec<String> {
    (0..count)
        .map(|index| format!("{prefix}{index}@example.com"))
        .collect()
}

#[tokio::test]
async fn sends_a_single_email() {
    let mock = Arc::new(MockAsyncHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "message_id": "async-msg" }] }),
    )));
    let sender = sender_with(
        mock.clone(),
        "token",
        EmailAddress {
            address: "verified@domain.com".to_string(),
            name: Some("My Brand".to_string()),
        },
    );

    let result = sender
        .send(SendMailOptions {
            to: "recipient@example.com".into(),
            subject: "Hello".to_string(),
            html: "<p>Hello</p>".to_string(),
            text: Some("Hello".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();

    assert!(result.success);
    assert_eq!(result.message_id.as_deref(), Some("async-msg"));

    let request = &mock.requests()[0];
    assert_eq!(request.url, "https://cpaas.zoho.com/v1.1/email");
    assert_eq!(
        header_value(request, "Authorization").as_deref(),
        Some("Zoho-enczapikey token")
    );
    let body = body_json(request);
    assert_eq!(body["subject"], "Hello");
    assert_eq!(
        body["to"],
        json!([{ "email_address": { "address": "recipient@example.com", "name": "" } }])
    );
}

#[tokio::test]
async fn uses_template_alias_when_preferred() {
    let mock = Arc::new(MockAsyncHttpClient::with_response(json_response(
        200,
        json!({ "data": [{ "code": "EM_104" }] }),
    )));
    let client: Arc<dyn AsyncHttpClient> = mock.clone();
    let sender = AsyncCpaasHttpSender::new(
        CpaasHttpConfig::new("token", "from@domain.com")
            .prefer_template_alias(true)
            .async_http_client(client),
    )
    .unwrap();

    sender
        .send_known_template(KnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to: "user@example.com".into(),
            ..Default::default()
        })
        .await
        .unwrap();

    let body = body_json(&mock.requests()[0]);
    assert_eq!(body["template_alias"], "welcome");
    assert!(body.get("template_key").is_none());
}

#[tokio::test]
async fn loops_bulk_sends_and_returns_an_array() {
    let first = json!({
        "data": [{ "code": "EM_104", "message": "OK" }],
        "request_id": "req-1"
    });
    let second = json!({
        "data": [{ "code": "EM_104", "message": "OK" }],
        "request_id": "req-2"
    });
    let mock = Arc::new(MockAsyncHttpClient::new(vec![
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
        .await
        .unwrap();

    assert_eq!(mock.call_count(), 2);
    let requests = mock.requests();
    assert_eq!(body_json(&requests[0])["to"].as_array().unwrap().len(), 500);
    assert_eq!(body_json(&requests[1])["to"].as_array().unwrap().len(), 200);
    assert_eq!(result.raw_responses, vec![first, second]);
}

#[tokio::test]
async fn loops_bulk_template_sends_preserving_merge_info() {
    let mock = Arc::new(MockAsyncHttpClient::new(vec![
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

    let result = sender
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to,
            loop_batch: true,
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(mock.call_count(), 2);
    assert_eq!(result.raw_responses.len(), 2);
    let requests = mock.requests();
    assert_eq!(
        body_json(&requests[0])["to"][0]["merge_info"],
        json!({ "user_name": "User 0" })
    );
    assert_eq!(
        body_json(&requests[1])["to"][0]["merge_info"],
        json!({ "user_name": "User 500" })
    );
}

#[tokio::test]
async fn reports_which_looped_request_failed() {
    let mock = Arc::new(MockAsyncHttpClient::new(vec![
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
        .await
        .unwrap_err();

    assert!(error.message.contains("Batch request 2 of 2 failed"));
    assert_eq!(mock.call_count(), 2);
}

#[tokio::test]
async fn enforces_the_recipient_limit_before_making_a_request() {
    let mock = Arc::new(MockAsyncHttpClient::new(Vec::new()));
    let sender = sender_with(mock.clone(), "token", "from@domain.com");

    let error = sender
        .send_bulk(BulkSendOptions {
            to: recipients(501, "user").into(),
            subject: "Too many".to_string(),
            html: "<p>Too many</p>".to_string(),
            ..Default::default()
        })
        .await
        .unwrap_err();

    assert!(error.message.contains("500"));
    assert_eq!(mock.call_count(), 0);
}
