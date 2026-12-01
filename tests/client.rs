use std::sync::Arc;

use rs_mailkit::{
    BulkKnownTemplateSendOptions, BulkRecipient, EmailAddress, EmailSender, EmailTemplateDto,
    EmailTemplateFactory, KnownTemplateSendOptions, MailKit, MailKitError, MailKitOptions,
    MemoryEmailSender, Recipient, RecipientList, SendBulkMailOptions, SendMailOptions, SendResult,
    SendTemplateOptions, SimpleMessageParams, TransportError, create_mail_kit,
};

#[test]
fn requires_a_transport_adapter() {
    match MailKit::new(MailKitOptions::default()) {
        Ok(_) => panic!("expected a ConfigurationError"),
        Err(error) => {
            assert!(error.message.contains("transport adapter"));
        }
    }
}

#[test]
fn sends_email_using_typed_template_dto() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = create_mail_kit(
        MailKitOptions::new(memory.clone()).default_from(EmailAddress {
            address: "no-reply@myapp.test".to_string(),
            name: Some("My App".to_string()),
        }),
    )
    .unwrap();

    let dto = EmailTemplateFactory::default_instance().create_email_verification(
        rs_mailkit::EmailVerificationParams {
            username: "Jordan".to_string(),
            verification_url: "https://myapp.test/verify?token=abc".to_string(),
            otp: "123789".to_string(),
            brand_name: Some("My App".to_string()),
            ..Default::default()
        },
    );

    let result = mailer
        .send_mail(SendTemplateOptions {
            to: "jordan@example.com".into(),
            template: dto,
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(memory.count(), 1);

    let sent = memory.last_mail().unwrap();
    assert_eq!(sent.subject, "Verify Your Email Address");
    assert!(sent.html.contains("123789"));
    assert!(
        sent.text
            .as_deref()
            .unwrap()
            .contains("Your verification code is: 123789")
    );
    assert_eq!(
        sent.to,
        RecipientList::One(Recipient::Address(EmailAddress {
            address: "jordan@example.com".to_string(),
            name: Some("Jordan".to_string()),
        }))
    );
}

#[test]
fn supports_dynamic_brand_name_resolver() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = MailKit::new(
        MailKitOptions::new(memory.clone())
            .default_from("noreply@multitenant.test")
            .brand_name_resolver(Arc::new(|| "Tenant School #42".to_string())),
    )
    .unwrap();

    let dto = EmailTemplateDto {
        subject: "Dynamic Tenant Subject".to_string(),
        header: Some("Notice".to_string()),
        body: Some("Hello".to_string()),
        ..Default::default()
    };

    mailer
        .send_mail(SendTemplateOptions {
            to: "student@example.com".into(),
            template: dto,
            ..Default::default()
        })
        .unwrap();

    let sent = memory.last_mail().unwrap();
    assert_eq!(
        sent.from,
        Some(Recipient::Address(EmailAddress {
            address: "noreply@multitenant.test".to_string(),
            name: Some("Tenant School #42".to_string()),
        }))
    );
}

#[test]
fn supports_send_raw_with_explicit_and_auto_derived_text() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = MailKit::new(MailKitOptions::new(memory.clone())).unwrap();

    mailer
        .send_raw(SendMailOptions {
            to: "raw@example.com".into(),
            subject: "Raw Email".to_string(),
            html: "<b>Raw HTML</b>".to_string(),
            text: Some("Explicit Text".to_string()),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(memory.count(), 1);
    assert_eq!(memory.last_mail().unwrap().subject, "Raw Email");
    assert_eq!(
        memory.last_mail().unwrap().text.as_deref(),
        Some("Explicit Text")
    );

    mailer
        .send_raw(SendMailOptions {
            to: "auto@example.com".into(),
            subject: "Auto Text".to_string(),
            html: "<h1>Title</h1><p>Paragraph text.</p>".to_string(),
            ..Default::default()
        })
        .unwrap();

    assert_eq!(memory.count(), 2);
    let last = memory.last_mail().unwrap();
    assert_eq!(last.subject, "Auto Text");
    assert_eq!(last.html, "<h1>Title</h1><p>Paragraph text.</p>");
    assert_eq!(last.text.as_deref(), Some("Title\n\nParagraph text."));
}

#[test]
fn renders_without_sending() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = MailKit::new(MailKitOptions::new(memory.clone())).unwrap();

    let dto = EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "Header".to_string(),
        header: "Subject".to_string(),
        body: "Message Body".to_string(),
        ..Default::default()
    });
    let rendered = mailer.render(&dto).unwrap();

    assert!(rendered.html.contains("Message Body"));
    assert!(rendered.text.contains("Message Body"));
    assert_eq!(memory.count(), 0);
}

#[test]
fn send_mail_sends_an_email() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer =
        create_mail_kit(MailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"))
            .unwrap();
    let dto = EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "Subject".to_string(),
        header: "Header".to_string(),
        body: "Body".to_string(),
        ..Default::default()
    });

    mailer
        .send_mail(SendTemplateOptions {
            to: "a@example.com".into(),
            template: dto,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(memory.count(), 1);
}

#[test]
fn send_bulk_mail_delegates_to_transport_send_bulk() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer =
        create_mail_kit(MailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"))
            .unwrap();
    let dto = EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "Bulk Subject".to_string(),
        header: "Header".to_string(),
        body: "Bulk Body".to_string(),
        ..Default::default()
    });

    let result = mailer
        .send_bulk_mail(SendBulkMailOptions {
            to: vec!["a@example.com", "b@example.com"].into(),
            template: dto,
            track_clicks: Some(true),
            loop_batch: true,
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(result.raw_responses.len(), 1);
    assert_eq!(memory.count(), 0);

    let bulk = memory.sent_bulk_mails();
    assert_eq!(bulk.len(), 1);
    assert_eq!(
        bulk[0].to,
        RecipientList::from(vec!["a@example.com", "b@example.com"])
    );
    assert_eq!(bulk[0].subject, "Bulk Subject");
    assert_eq!(bulk[0].track_clicks, Some(true));
    assert!(bulk[0].loop_batch);
}

#[test]
fn send_known_template_delegates_to_transport() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer =
        create_mail_kit(MailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"))
            .unwrap();

    let result = mailer
        .send_known_template(KnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to: "a@example.com".into(),
            merge_info: Some(std::collections::HashMap::from([(
                "user_name".to_string(),
                "A".to_string(),
            )])),
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    let templates = memory.sent_template_mails();
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].template_id, "welcome");
    assert_eq!(
        templates[0].from,
        Some(Recipient::from("no-reply@myapp.test"))
    );
}

#[test]
fn send_bulk_known_template_delegates_to_transport() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer =
        create_mail_kit(MailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"))
            .unwrap();

    let result = mailer
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to: vec![BulkRecipient {
                address: "a@example.com".to_string(),
                merge_info: Some(std::collections::HashMap::from([(
                    "user_name".to_string(),
                    "A".to_string(),
                )])),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap();

    assert!(result.success);
    assert_eq!(result.raw_responses.len(), 1);
    let templates = memory.sent_bulk_template_mails();
    assert_eq!(templates.len(), 1);
    assert_eq!(templates[0].template_id, "welcome");
}

struct MinimalTransport;

impl EmailSender for MinimalTransport {
    fn name(&self) -> &str {
        "minimal"
    }

    fn send(&self, _options: SendMailOptions) -> Result<SendResult, TransportError> {
        Ok(SendResult {
            success: true,
            ..Default::default()
        })
    }
}

#[test]
fn throws_configuration_error_when_transport_lacks_capabilities() {
    let mailer = create_mail_kit(MailKitOptions::new(Arc::new(MinimalTransport))).unwrap();
    let template =
        EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
            subject: "Subject".to_string(),
            header: "Header".to_string(),
            body: "Body".to_string(),
            ..Default::default()
        });

    let bulk_error = mailer
        .send_bulk_mail(SendBulkMailOptions {
            to: "a@example.com".into(),
            template,
            ..Default::default()
        })
        .unwrap_err();
    assert!(matches!(bulk_error, MailKitError::Configuration(_)));

    let template_error = mailer
        .send_known_template(KnownTemplateSendOptions {
            template_id: "t".to_string(),
            to: "a@example.com".into(),
            ..Default::default()
        })
        .unwrap_err();
    assert!(matches!(template_error, MailKitError::Configuration(_)));

    let bulk_template_error = mailer
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "t".to_string(),
            to: vec![BulkRecipient {
                address: "a@example.com".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        })
        .unwrap_err();
    assert!(matches!(
        bulk_template_error,
        MailKitError::Configuration(_)
    ));
}
