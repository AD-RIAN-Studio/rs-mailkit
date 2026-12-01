//! Synchronous end-to-end example using the in-memory transport.
//!
//! Run with: `cargo run --example memory_send`

use std::sync::Arc;

use rs_mailkit::{
    EmailTemplateFactory, EmailVerificationParams, MailKitOptions, MemoryEmailSender,
    SendTemplateOptions, create_mail_kit,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = create_mail_kit(
        MailKitOptions::new(memory.clone())
            .default_from("no-reply@example.com")
            .default_brand_name("Acme App"),
    )?;

    let dto = EmailTemplateFactory::default_instance().create_email_verification(
        EmailVerificationParams {
            username: "Alex".to_string(),
            verification_url: "https://app.example.com/verify?token=xyz123".to_string(),
            otp: "482910".to_string(),
            ..Default::default()
        },
    );

    let result = mailer.send_mail(SendTemplateOptions {
        to: "alex@example.com".into(),
        template: dto,
        ..Default::default()
    })?;

    println!("message id: {:?}", result.message_id);
    println!("recorded emails: {}", memory.count());

    if let Some(sent) = memory.last_mail() {
        println!("subject: {}", sent.subject);
    }

    Ok(())
}
