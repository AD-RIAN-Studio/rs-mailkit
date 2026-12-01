#![cfg(feature = "async")]

use std::sync::Arc;

use async_trait::async_trait;
use rs_mailkit::{
    AsyncEmailSender, AsyncMailKit, AsyncMailKitOptions, BulkKnownTemplateSendOptions,
    BulkRecipient, EmailAddress, EmailTemplateDto, EmailTemplateFactory, EmailVerificationParams,
    KnownTemplateSendOptions, MailKitError, MemoryEmailSender, Recipient, RecipientList,
    SendBulkMailOptions, SendMailOptions, SendResult, SendTemplateOptions, SimpleMessageParams,
    SyncBrandNameResolver, TransportError,
};

#[tokio::test]
async fn requires_a_transport_adapter() {
    match AsyncMailKit::new(AsyncMailKitOptions::default()) {
        Ok(_) => panic!("expected a ConfigurationError"),
        Err(error) => assert!(error.message.contains("transport adapter")),
    }
}

#[tokio::test]
async fn sends_email_using_typed_template_dto() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = AsyncMailKit::new(
        AsyncMailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"),
    )
    .unwrap();

    let dto = EmailTemplateFactory::default_instance().create_email_verification(
        EmailVerificationParams {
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
        .await
        .unwrap();

    assert!(result.success);
    assert_eq!(memory.count(), 1);

    let sent = memory.last_mail().unwrap();
    assert_eq!(sent.subject, "Verify Your Email Address");
    assert!(sent.html.contains("123789"));
    assert_eq!(
        sent.to,
        RecipientList::One(Recipient::Address(EmailAddress {
            address: "jordan@example.com".to_string(),
            name: Some("Jordan".to_string()),
        }))
    );
}

#[tokio::test]
async fn supports_dynamic_brand_name_resolver() {
    let memory = Arc::new(MemoryEmailSender::new());
    let resolver = Arc::new(SyncBrandNameResolver::new(Arc::new(|| {
        "Tenant School #42".to_string()
    })));
    let mailer = AsyncMailKit::new(
        AsyncMailKitOptions::new(memory.clone())
            .default_from("noreply@multitenant.test")
            .brand_name_resolver(resolver),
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
        .await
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

#[tokio::test]
async fn supports_send_raw_with_explicit_and_auto_derived_text() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = AsyncMailKit::new(AsyncMailKitOptions::new(memory.clone())).unwrap();

    mailer
        .send_raw(SendMailOptions {
            to: "raw@example.com".into(),
            subject: "Raw Email".to_string(),
            html: "<b>Raw HTML</b>".to_string(),
            text: Some("Explicit Text".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();

    assert_eq!(memory.count(), 1);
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
        .await
        .unwrap();

    assert_eq!(
        memory.last_mail().unwrap().text.as_deref(),
        Some("Title\n\nParagraph text.")
    );
}

#[tokio::test]
async fn send_bulk_mail_returns_an_always_array_result() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = AsyncMailKit::new(
        AsyncMailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"),
    )
    .unwrap();
    let template =
        EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
            subject: "Bulk Subject".to_string(),
            header: "Header".to_string(),
            body: "Bulk Body".to_string(),
            ..Default::default()
        });

    let result = mailer
        .send_bulk_mail(SendBulkMailOptions {
            to: vec!["a@example.com", "b@example.com"].into(),
            template,
            track_clicks: Some(true),
            loop_batch: true,
            ..Default::default()
        })
        .await
        .unwrap();

    assert!(result.success);
    assert_eq!(result.raw_responses.len(), 1);
    assert_eq!(memory.count(), 0);

    let bulk = memory.sent_bulk_mails();
    assert_eq!(bulk.len(), 1);
    assert_eq!(bulk[0].subject, "Bulk Subject");
    assert_eq!(bulk[0].track_clicks, Some(true));
    assert!(bulk[0].loop_batch);
}

#[tokio::test]
async fn delegates_known_template_sends() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = AsyncMailKit::new(
        AsyncMailKitOptions::new(memory.clone()).default_from("no-reply@myapp.test"),
    )
    .unwrap();

    let single = mailer
        .send_known_template(KnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to: "a@example.com".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(single.success);

    let bulk = mailer
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "welcome".to_string(),
            to: vec![BulkRecipient {
                address: "a@example.com".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(bulk.success);
    assert_eq!(bulk.raw_responses.len(), 1);

    assert_eq!(memory.sent_template_mails().len(), 1);
    assert_eq!(memory.sent_bulk_template_mails().len(), 1);
}

#[tokio::test]
async fn renders_without_sending() {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = AsyncMailKit::new(AsyncMailKitOptions::new(memory.clone())).unwrap();

    let dto = EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "Subject".to_string(),
        header: "Header".to_string(),
        body: "Message Body".to_string(),
        ..Default::default()
    });
    let rendered = mailer.render(&dto).await.unwrap();

    assert!(rendered.html.contains("Message Body"));
    assert_eq!(memory.count(), 0);
}

struct MinimalAsyncTransport;

#[async_trait]
impl AsyncEmailSender for MinimalAsyncTransport {
    fn name(&self) -> &str {
        "minimal-async"
    }

    async fn send(&self, _options: SendMailOptions) -> Result<SendResult, TransportError> {
        Ok(SendResult {
            success: true,
            ..Default::default()
        })
    }
}

#[tokio::test]
async fn returns_configuration_errors_for_unsupported_capabilities() {
    let mailer =
        AsyncMailKit::new(AsyncMailKitOptions::new(Arc::new(MinimalAsyncTransport))).unwrap();
    let template =
        EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
            subject: "Subject".to_string(),
            header: "Header".to_string(),
            body: "Body".to_string(),
            ..Default::default()
        });

    let error = mailer
        .send_bulk_mail(SendBulkMailOptions {
            to: "a@example.com".into(),
            template,
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(matches!(error, MailKitError::Configuration(_)));

    let error = mailer
        .send_known_template(KnownTemplateSendOptions {
            template_id: "t".to_string(),
            to: "a@example.com".into(),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(matches!(error, MailKitError::Configuration(_)));

    let error = mailer
        .send_bulk_known_template(BulkKnownTemplateSendOptions {
            template_id: "t".to_string(),
            to: vec![BulkRecipient {
                address: "a@example.com".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(matches!(error, MailKitError::Configuration(_)));
}
