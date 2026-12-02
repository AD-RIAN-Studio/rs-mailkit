//! Sends a raw email over SMTP.
//!
//! Configure `SMTP_HOST`, `SMTP_USER`, `SMTP_PASS`, and optionally
//! `SMTP_PORT` and `SMTP_FROM`. Run with:
//!
//! ```bash
//! cargo run --example smtp_send --features smtp
//! ```

use std::error::Error;
use std::sync::Arc;

use rs_mailkit::{
    MailKitOptions, SendMailOptions, SmtpAuth, SmtpConfig, SmtpPasswordAuth, SmtpSender,
    create_mail_kit,
};

fn main() -> Result<(), Box<dyn Error>> {
    let host = std::env::var("SMTP_HOST")?;
    let user = std::env::var("SMTP_USER")?;
    let pass = std::env::var("SMTP_PASS")?;
    let port: Option<u16> = std::env::var("SMTP_PORT")
        .ok()
        .map(|value| value.parse())
        .transpose()?;
    let from = std::env::var("SMTP_FROM").unwrap_or_else(|_| user.clone());

    let transport = SmtpSender::new(SmtpConfig {
        port,
        auth: Some(SmtpAuth::Password(SmtpPasswordAuth::new(user, pass))),
        ..SmtpConfig::new(from, host)
    })?;

    let mailer = create_mail_kit(MailKitOptions::new(Arc::new(transport)))?;

    mailer.send_raw(SendMailOptions {
        to: "recipient@example.com".into(),
        subject: "Hello from rs-mailkit SMTP".to_string(),
        html: "<p>Hello from rs-mailkit SMTP.</p>".to_string(),
        ..Default::default()
    })?;

    Ok(())
}
