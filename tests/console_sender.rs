use std::sync::{Arc, Mutex};

use rs_mailkit::{
    BulkSendOptions, ConsoleEmailSender, ConsoleEmailSenderOptions, EmailSender, SendMailOptions,
};

fn capturing_sender(include_html: bool) -> (ConsoleEmailSender, Arc<Mutex<Vec<String>>>) {
    let logs = Arc::new(Mutex::new(Vec::new()));
    let logger_logs = Arc::clone(&logs);
    let sender = ConsoleEmailSender::new(ConsoleEmailSenderOptions {
        logger: Some(Arc::new(move |message: &str| {
            logger_logs.lock().unwrap().push(message.to_string());
        })),
        include_html,
    });
    (sender, logs)
}

#[test]
fn prints_the_expected_dispatch_summary() {
    let (sender, logs) = capturing_sender(false);

    let result = sender
        .send(SendMailOptions {
            text: Some("Plain text body".to_string()),
            ..SendMailOptions::new(
                rs_mailkit::EmailAddress {
                    address: "jane@example.com".to_string(),
                    name: Some("Jane Doe".to_string()),
                },
                "Console Subject",
                "<p>HTML body</p>",
            )
        })
        .unwrap();

    assert!(result.success);
    assert!(
        result
            .message_id
            .as_deref()
            .unwrap()
            .starts_with("console-1-")
    );

    let logs = logs.lock().unwrap();
    let output = logs.last().unwrap();
    assert!(output.contains("[rs-mailkit:console] DISPATCHED EMAIL"));
    assert!(output.contains("Subject: Console Subject"));
    assert!(output.contains("To:      Jane Doe <jane@example.com>"));
    assert!(output.contains("Text Body:"));
    assert!(output.contains("Plain text body"));
    assert!(!output.contains("HTML Body:"));
}

#[test]
fn includes_html_when_enabled() {
    let (sender, logs) = capturing_sender(true);

    sender
        .send(SendMailOptions::new(
            "a@example.com",
            "HTML",
            "<p>HTML body</p>",
        ))
        .unwrap();

    let logs = logs.lock().unwrap();
    let output = logs.last().unwrap();
    assert!(output.contains("HTML Body:"));
    assert!(output.contains("<p>HTML body</p>"));
}

#[test]
fn bulk_sends_return_a_one_element_raw_response_array() {
    let (sender, _logs) = capturing_sender(false);

    let result = sender
        .send_bulk(BulkSendOptions {
            to: vec!["a@example.com", "b@example.com"].into(),
            subject: "Bulk".to_string(),
            html: "<p>Bulk</p>".to_string(),
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(result.raw_responses.len(), 1);
}
