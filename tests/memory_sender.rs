use rs_mailkit::{
    BulkKnownTemplateSendOptions, BulkRecipient, BulkSendOptions, EmailSender,
    KnownTemplateSendOptions, MemoryEmailSender, RecipientList, SendMailOptions,
};
use serde_json::json;

#[test]
fn initializes_with_empty_state() {
    let sender = MemoryEmailSender::new();
    assert_eq!(sender.name(), "memory");
    assert_eq!(sender.count(), 0);
    assert!(sender.sent_mails().is_empty());
    assert!(sender.last_mail().is_none());
}

#[test]
fn records_sent_emails_in_order() {
    let sender = MemoryEmailSender::new();

    let first = sender
        .send(SendMailOptions::new(
            "alice@example.com",
            "First Mail",
            "<p>First</p>",
        ))
        .unwrap();
    assert!(first.success);
    assert!(first.message_id.as_deref().unwrap().contains("mem-1-"));
    assert_eq!(sender.count(), 1);

    let second = sender
        .send(SendMailOptions::new(
            "bob@example.com",
            "Second Mail",
            "<p>Second</p>",
        ))
        .unwrap();
    assert!(second.success);
    assert!(second.message_id.as_deref().unwrap().contains("mem-2-"));
    assert_eq!(sender.count(), 2);

    let last = sender.last_mail().unwrap();
    assert_eq!(last.subject, "Second Mail");
    assert_eq!(last.to, RecipientList::from("bob@example.com"));
}

#[test]
fn clears_recorded_emails() {
    let sender = MemoryEmailSender::new();
    sender
        .send(SendMailOptions::new("test@example.com", "Test", "Test"))
        .unwrap();
    assert_eq!(sender.count(), 1);

    sender.clear();
    assert_eq!(sender.count(), 0);
    assert!(sender.sent_mails().is_empty());
    assert!(sender.last_mail().is_none());
}

#[test]
fn returns_raw_response_on_send() {
    let sender = MemoryEmailSender::new();
    let result = sender
        .send(SendMailOptions::new("a@example.com", "S", "<p>S</p>"))
        .unwrap();
    assert_eq!(
        result.raw_response,
        Some(json!({ "id": result.message_id.clone().unwrap() }))
    );
}

#[test]
fn records_bulk_and_template_sends() {
    let sender = MemoryEmailSender::new();

    let bulk = sender
        .send_bulk(BulkSendOptions {
            to: vec!["a@example.com"].into(),
            subject: "S".to_string(),
            html: "<p>S</p>".to_string(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(bulk.raw_responses.len(), 1);

    sender
        .send_known_template(KnownTemplateSendOptions {
            template_id: "t".to_string(),
            to: "a@example.com".into(),
            ..Default::default()
        })
        .unwrap();
    sender
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "t".to_string(),
            to: vec![BulkRecipient {
                address: "a@example.com".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    assert_eq!(sender.sent_bulk_mails().len(), 1);
    assert_eq!(sender.sent_template_mails().len(), 1);
    assert_eq!(sender.sent_bulk_template_mails().len(), 1);

    sender.clear();
    assert!(sender.sent_bulk_mails().is_empty());
    assert!(sender.sent_template_mails().is_empty());
    assert!(sender.sent_bulk_template_mails().is_empty());
}
