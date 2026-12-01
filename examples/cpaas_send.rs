//! Live Zoho CPaaS example.
//!
//! Requires:
//! - `CPAAS_API_TOKEN` environment variable
//! - `CPAAS_FROM` environment variable (a verified sender address)
//! - `CPAAS_TO` environment variable (optional recipient, defaults to the sender)
//!
//! Run with: `cargo run --example cpaas_send`

use std::sync::Arc;

use rs_mailkit::{
    CpaasHttpConfig, CpaasHttpSender, EmailTemplateFactory, MailKitOptions, SendTemplateOptions,
    SimpleMessageParams, create_mail_kit,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(api_token) = std::env::var("CPAAS_API_TOKEN").ok() else {
        eprintln!("Set CPAAS_API_TOKEN to run this example.");
        return Ok(());
    };
    let Some(from) = std::env::var("CPAAS_FROM").ok() else {
        eprintln!("Set CPAAS_FROM to run this example.");
        return Ok(());
    };
    let to = std::env::var("CPAAS_TO").unwrap_or_else(|_| from.clone());

    let transport = CpaasHttpSender::new(CpaasHttpConfig::new(api_token, from))?;
    let mailer = create_mail_kit(MailKitOptions::new(Arc::new(transport)))?;

    let dto = EmailTemplateFactory::default_instance().create_simple_message(SimpleMessageParams {
        subject: "rs-mailkit live example".to_string(),
        header: "Hello from rs-mailkit".to_string(),
        body: "This message was sent through the Zoho CPaaS transport.".to_string(),
        ..Default::default()
    });

    let result = mailer.send_mail(SendTemplateOptions {
        to: to.into(),
        template: dto,
        ..Default::default()
    })?;

    println!("sent: {:?}", result.message_id);
    Ok(())
}
