//! Async end-to-end example using the in-memory transport.
//!
//! Run with: `cargo run --example async_memory --features async`

use std::sync::Arc;

use rs_mailkit::{
    AsyncMailKit, AsyncMailKitOptions, EmailTemplateFactory, EmailVerificationParams,
    MemoryEmailSender, SendTemplateOptions,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = AsyncMailKit::new(
        AsyncMailKitOptions::new(memory.clone())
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

    let result = mailer
        .send_mail(SendTemplateOptions {
            to: "alex@example.com".into(),
            template: dto,
            ..Default::default()
        })
        .await?;

    println!("message id: {:?}", result.message_id);
    println!("recorded emails: {}", memory.count());

    Ok(())
}
