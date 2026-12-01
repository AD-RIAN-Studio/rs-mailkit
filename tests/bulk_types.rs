use std::collections::HashMap;

use rs_mailkit::{
    BulkKnownTemplateSendOptions, BulkRecipient, BulkSendOptions, EmailTemplateDto,
    KnownTemplateSendOptions, SendBulkMailOptions,
};

#[test]
fn accepts_a_bulk_recipient_with_merge_info() {
    let recipient = BulkRecipient {
        address: "a@example.com".to_string(),
        name: Some("A".to_string()),
        merge_info: Some(HashMap::from([("user_name".to_string(), "A".to_string())])),
    };
    assert_eq!(recipient.merge_info.unwrap().get("user_name").unwrap(), "A");
}

#[test]
fn accepts_bulk_send_options() {
    let options = BulkSendOptions {
        to: vec!["a@example.com"].into(),
        subject: "Hi".to_string(),
        html: "<p>Hi</p>".to_string(),
        track_clicks: Some(true),
        loop_batch: true,
        ..Default::default()
    };
    assert_eq!(options.track_clicks, Some(true));
    assert!(options.loop_batch);
}

#[test]
fn accepts_single_and_bulk_template_send_options() {
    let single = KnownTemplateSendOptions {
        template_id: "t".to_string(),
        to: "a@example.com".into(),
        merge_info: Some(HashMap::from([("x".to_string(), "1".to_string())])),
        ..Default::default()
    };
    let bulk = BulkKnownTemplateSendOptions {
        template_id: "t".to_string(),
        to: vec![BulkRecipient {
            address: "a@example.com".to_string(),
            merge_info: Some(HashMap::from([("x".to_string(), "1".to_string())])),
            ..Default::default()
        }],
        loop_batch: true,
        ..Default::default()
    };
    assert_eq!(single.template_id, "t");
    assert_eq!(
        bulk.to[0].merge_info.as_ref().unwrap().get("x").unwrap(),
        "1"
    );
}

#[test]
fn accepts_client_bulk_mail_options() {
    let options = SendBulkMailOptions {
        template: EmailTemplateDto {
            subject: "Hi".to_string(),
            ..Default::default()
        },
        to: "a@example.com".into(),
        ..Default::default()
    };
    assert_eq!(options.template.subject, "Hi");
}
