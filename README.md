# rs-mailkit

[![Crates.io](https://img.shields.io/crates/v/rs-mailkit.svg)](https://crates.io/crates/rs-mailkit)
[![docs.rs](https://docs.rs/rs-mailkit/badge.svg)](https://docs.rs/rs-mailkit)
[![CI](https://github.com/AD-RIAN-Studio/rs-mailkit/actions/workflows/ci.yml/badge.svg)](https://github.com/AD-RIAN-Studio/rs-mailkit/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Strictly typed, modular, and composable email composition and dispatch for Rust.

`rs-mailkit` is a safe Rust port of [`ts-mailkit`](https://github.com/AD-RIAN-Studio/ts-mailkit)
(targeting v3.3.0 behavior). It keeps the same domain model, template factory,
renderer output, transport semantics, and error messages while using idiomatic
Rust naming and feature gates.

- **No unsafe code**: the crate starts with `#![forbid(unsafe_code)]`.
- **Sync by default**: Zoho CPaaS uses the lightweight blocking `ureq` client.
- **Opt-in SMTP**: enable the `smtp` feature for a synchronous `lettre`-backed
  transport with STARTTLS/implicit TLS, password/OAuth2 auth, DKIM, verify, and
  close.
- **Optional async**: enable the `async` feature for async traits, the
  `AsyncMailKit` facade, and a `reqwest` + `tokio` CPaaS sender.
- **Pluggable transports**: CPaaS, SMTP, in-memory, console, and your own
  `EmailSender` implementations.
- **Typed DTOs**: verification, password reset, 2FA, magic link, newsletter,
  and simple-message templates.
- **Bulk sending**: provider batch endpoints, per-recipient merge data, a
  500-recipient guard, and `loopBatch` splitting.

---

## Installation

Requires Rust 1.86 or newer (edition 2024).

```toml
[dependencies]
rs-mailkit = "0.1"
```

The default feature set is `cpaas`, which provides the synchronous Zoho CPaaS
transport. For memory/console-only builds:

```toml
[dependencies]
rs-mailkit = { version = "0.1", default-features = false }
```

For async support (and async CPaaS when `cpaas` is also enabled):

```toml
[dependencies]
rs-mailkit = { version = "0.1", features = ["async"] }
```

For SMTP:

```toml
[dependencies]
rs-mailkit = { version = "0.1", features = ["smtp"] }
```

### Feature flags

| Feature | Default | Adds |
| --- | --- | --- |
| `cpaas` | yes | Synchronous Zoho CPaaS transport; implies `http` and adds `base64` |
| `http` | via `cpaas` | Provider-agnostic HTTP request/response types and the `ureq` client |
| `smtp` | no | Synchronous SMTP via `lettre` (rustls and DKIM); independent of `http`/`cpaas` |
| `async` | no | `AsyncEmailSender`, `AsyncEmailRenderer`, `AsyncMailKit`, `ReqwestAsyncHttpClient`, `AsyncCpaasHttpSender` via `reqwest`/`tokio` |
| `cpaas` + `async` | — | Both sync `CpaasHttpSender` and async `AsyncCpaasHttpSender` |

HTTP-based providers share `transports::http`: enable `http` for the
synchronous `ureq` client and/or `async` for `reqwest`. SMTP uses its own
protocol client and does not need the HTTP layer.

---

## Quick start (sync)

```rust
use std::sync::Arc;
use rs_mailkit::{
    create_mail_kit, EmailTemplateFactory, EmailVerificationParams,
    MailKitOptions, MemoryEmailSender, SendTemplateOptions,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let memory = Arc::new(MemoryEmailSender::new());
    let mailer = create_mail_kit(
        MailKitOptions::new(memory.clone())
            .default_from("no-reply@example.com")
            .default_brand_name("Acme App"),
    )?;

    let template = EmailTemplateFactory::default_instance()
        .create_email_verification(EmailVerificationParams {
            username: "Alex".to_string(),
            verification_url: "https://app.example.com/verify?token=xyz123"
                .to_string(),
            otp: "482910".to_string(),
            ..Default::default()
        });

    mailer.send_mail(SendTemplateOptions {
        to: "alex@example.com".into(),
        template,
        ..Default::default()
    })?;

    assert_eq!(memory.count(), 1);
    Ok(())
}
```

### Zoho CPaaS (sync)

```rust
use std::sync::Arc;
use rs_mailkit::{
    create_mail_kit, CpaasHttpConfig, CpaasHttpSender, MailKitOptions,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let transport = CpaasHttpSender::new(
        CpaasHttpConfig::new(
            std::env::var("CPAAS_API_TOKEN")?,
            "noreply@yourdomain.com",
        )
        .api_host("cpaas.zoho.com"),
    )?;

    let mailer = create_mail_kit(
        MailKitOptions::new(Arc::new(transport))
            .default_brand_name("Acme App"),
    )?;

    Ok(())
}
```

### SMTP (sync)

Enable the `smtp` feature. The default port is `587` with STARTTLS when
available; port `465` or `secure: Some(true)` selects implicit TLS.

```rust
use std::sync::Arc;
use rs_mailkit::{
    MailKitOptions, SendMailOptions, SmtpAuth, SmtpConfig, SmtpPasswordAuth, SmtpSender,
    create_mail_kit,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let transport = SmtpSender::new(SmtpConfig {
        auth: Some(SmtpAuth::Password(SmtpPasswordAuth::new(
            std::env::var("SMTP_USER")?,
            std::env::var("SMTP_PASS")?,
        ))),
        ..SmtpConfig::new("noreply@yourdomain.com", "smtp.yourdomain.com")
    })?;

    transport.verify()?;

    let mailer = create_mail_kit(MailKitOptions::new(Arc::new(transport)))?;
    mailer.send_raw(SendMailOptions {
        to: "user@example.com".into(),
        subject: "Hello".to_string(),
        html: "<p>Hello</p>".to_string(),
        ..Default::default()
    })?;

    Ok(())
}
```

Notes:

- `send_bulk` sends one private message per recipient; `cc`/`bcc` are included
  on the first message only, and a failure stops the loop with the recipient
  index and address.
- `verify()` checks the connection without sending, and `close()` drops the
  underlying client so the next send creates a new one.
- Provider-side template methods are not available over SMTP.
- String attachment content is UTF-8 by default. Set
  `encoding: Some(AttachmentEncoding::Base64)` for already-encoded content, or
  use `AttachmentContent::Bytes` for binary data.
- OAuth2 takes an explicit access token (`SmtpOAuth2Auth`); refresh it with your
  identity provider and create a new sender when it changes.
- Async applications can wrap `SmtpSender` in `BlockingEmailSenderAdapter`.

---

## Quick start (async)

```rust
use std::sync::Arc;
use rs_mailkit::{
    AsyncMailKit, AsyncMailKitOptions, AsyncCpaasHttpSender, CpaasHttpConfig,
    EmailTemplateFactory, EmailVerificationParams, SendTemplateOptions,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let transport = AsyncCpaasHttpSender::new(CpaasHttpConfig::new(
        std::env::var("CPAAS_API_TOKEN")?,
        "noreply@yourdomain.com",
    ))?;

    let mailer = AsyncMailKit::new(
        AsyncMailKitOptions::new(Arc::new(transport))
            .default_brand_name("Acme App"),
    )?;

    let template = EmailTemplateFactory::default_instance()
        .create_email_verification(EmailVerificationParams {
            username: "Alex".to_string(),
            verification_url: "https://app.example.com/verify".to_string(),
            otp: "482910".to_string(),
            ..Default::default()
        });

    mailer
        .send_mail(SendTemplateOptions {
            to: "alex@example.com".into(),
            template,
            ..Default::default()
        })
        .await?;

    Ok(())
}
```

To use async with a custom synchronous transport, wrap it in
`BlockingEmailSenderAdapter`, which runs dispatch on Tokio's blocking pool:

```rust
use std::sync::Arc;
use rs_mailkit::{BlockingEmailSenderAdapter, MemoryEmailSender};

let transport = BlockingEmailSenderAdapter::new(Arc::new(
    MemoryEmailSender::new(),
));
```

---

## Built-in templates

`EmailTemplateFactory` provides six instance methods. The process-wide default
factory mirrors the TypeScript lazy singleton:

```rust
use rs_mailkit::{
    EmailTemplateFactory, EmailVerificationParams, MagicLinkParams,
    NewsletterParams, PasswordResetParams, SimpleMessageParams,
    TwoFactorParams,
};

let factory = EmailTemplateFactory::default_instance();

let verify = factory.create_email_verification(EmailVerificationParams {
    username: "Jordan".to_string(),
    verification_url: "https://app.com/verify?token=abc".to_string(),
    otp: "123456".to_string(),
    ..Default::default()
});

let reset = factory.create_password_reset(PasswordResetParams {
    username: "Jordan".to_string(),
    reset_url: "https://app.com/reset?token=abc".to_string(),
    otp: Some("654321".to_string()),
    ..Default::default()
});

let two_factor = factory.create_2fa_email(TwoFactorParams {
    username: "Jordan".to_string(),
    otp: "987654".to_string(),
    magic_link: Some("https://app.com/2fa/magic".to_string()),
    ..Default::default()
});

let magic = factory.create_magic_link_email(MagicLinkParams {
    username: "Jordan".to_string(),
    magic_link: "https://app.com/auth/magic".to_string(),
    ..Default::default()
});

let newsletter = factory.create_news_letter(NewsletterParams {
    subject: "Product Update".to_string(),
    header: "Introducing New Features".to_string(),
    body: "Here is what our team shipped this month.".to_string(),
    action_url: Some("https://app.com/blog/update".to_string()),
    action_text: Some("Read Release Notes".to_string()),
    ..Default::default()
});

let notice = factory.create_simple_message(SimpleMessageParams {
    subject: "Maintenance".to_string(),
    header: "Scheduled maintenance".to_string(),
    body: "The service will be briefly unavailable.".to_string(),
    ..Default::default()
});
```

### Branding and multitenancy (sync)

```rust
use rs_mailkit::{
    BrandingConfig, EmailTemplateFactory, EmailVerificationParams,
    FooterResolver,
};

let factory = EmailTemplateFactory::new(BrandingConfig {
    brand_name: Some("St. Patrick High School".to_string()),
    logo_url: Some("https://school.edu/assets/logo.png".to_string()),
    security_message: Some(
        "If you did not make this request, contact IT immediately.".to_string(),
    ),
    footer: Some(FooterResolver::dynamic(|brand| {
        format!("© 2026 {brand}. Authorized educational portal.")
    })),
});

let dto = factory.create_email_verification(EmailVerificationParams {
    username: "Student".to_string(),
    verification_url: "https://school.edu/verify".to_string(),
    otp: "554433".to_string(),
    ..Default::default()
});
```

For a dynamic tenant, use `MailKitOptions::brand_name_resolver` (sync) or
`AsyncMailKitOptions::brand_name_resolver` (async).

---

## Testing with `MemoryEmailSender`

```rust
use std::sync::Arc;
use rs_mailkit::{
    create_mail_kit, EmailTemplateFactory, EmailVerificationParams,
    MailKitOptions, MemoryEmailSender, SendTemplateOptions,
};

let memory = Arc::new(MemoryEmailSender::new());
let mailer = create_mail_kit(MailKitOptions::new(memory.clone()))?;

let dto = EmailTemplateFactory::default_instance()
    .create_email_verification(EmailVerificationParams {
        username: "Sam".to_string(),
        verification_url: "https://app.com/verify?token=123".to_string(),
        otp: "889900".to_string(),
        ..Default::default()
    });

mailer.send_mail(SendTemplateOptions {
    to: "sam@example.com".into(),
    template: dto,
    ..Default::default()
})?;

let sent = memory.last_mail().expect("one email");
assert!(sent.html.contains("889900"));
assert!(sent.text.unwrap_or_default().contains("Your verification code is: 889900"));
```

`MemoryEmailSender` also exposes `sent_mails()`, `sent_bulk_mails()`,
`sent_template_mails()`, `sent_bulk_template_mails()`, `clear()`, and `count()`.

---

## Sending raw emails

When `text` is omitted, a plain-text fallback is derived from `html`:

```rust
use std::sync::Arc;
use rs_mailkit::{create_mail_kit, MailKitOptions, MemoryEmailSender, SendMailOptions};

let mailer = create_mail_kit(MailKitOptions::new(Arc::new(
    MemoryEmailSender::new(),
)))?;

mailer.send_raw(SendMailOptions {
    to: "support@example.com".into(),
    subject: "Urgent System Alert".to_string(),
    html: "<h1>System Alert</h1><p>Failover completed successfully.</p>"
        .to_string(),
    ..Default::default()
})?;
```

---

## Parsing RFC 5322 addresses

```rust
use rs_mailkit::parse_email_address;

let recipient = parse_email_address("Jane Doe <jane@example.com>");
assert_eq!(recipient.address, "jane@example.com");
assert_eq!(recipient.name.as_deref(), Some("Jane Doe"));
```

---

## Custom transports

Implement `EmailSender` (or `AsyncEmailSender`). Bulk and provider-template
capabilities are optional; leave the corresponding `supports_*` methods at
`false` and `MailKit` returns a `ConfigurationError` when they are used.

```rust
use rs_mailkit::{EmailSender, SendMailOptions, SendResult, TransportError};

struct CustomSmtpSender;

impl EmailSender for CustomSmtpSender {
    fn name(&self) -> &str {
        "smtp"
    }

    fn send(
        &self,
        _options: SendMailOptions,
    ) -> Result<SendResult, TransportError> {
        Ok(SendResult {
            success: true,
            message_id: Some("custom-id-123".to_string()),
            raw_response: None,
        })
    }
}
```

---

## Bulk sending and provider-side templates

`MailKit` exposes four canonical send methods:

```rust
use std::sync::Arc;
use rs_mailkit::{
    create_mail_kit, BulkKnownTemplateSendOptions, BulkRecipient,
    EmailTemplateFactory, KnownTemplateSendOptions, MailKitOptions,
    MemoryEmailSender, SendBulkMailOptions, SimpleMessageParams,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mailer = create_mail_kit(MailKitOptions::new(Arc::new(
        MemoryEmailSender::new(),
    )))?;

    let newsletter = EmailTemplateFactory::default_instance()
        .create_simple_message(SimpleMessageParams {
            subject: "Bulk".to_string(),
            header: "Bulk".to_string(),
            body: "Bulk".to_string(),
            ..Default::default()
        });

    // 1. The same rendered DTO to many recipients.
    let bulk = mailer.send_bulk_mail(SendBulkMailOptions {
        to: vec!["a@example.com", "b@example.com"].into(),
        template: newsletter.clone(),
        track_clicks: Some(true),
        track_opens: Some(true),
        ..Default::default()
    })?;
    assert_eq!(bulk.raw_responses.len(), 1);

    // 2. A single provider-side template.
    mailer.send_known_template(KnownTemplateSendOptions {
        template_id: "welcome-email".to_string(),
        to: "alex@example.com".into(),
        merge_info: Some(std::collections::HashMap::from([(
            "user_name".to_string(),
            "Alex".to_string(),
        )])),
        ..Default::default()
    })?;

    // 3. A bulk provider-side template with per-recipient merge data.
    mailer.send_bulk_known_template(BulkKnownTemplateSendOptions {
        template_id: "welcome-email".to_string(),
        to: vec![
            BulkRecipient {
                address: "alex@example.com".to_string(),
                name: Some("Alex".to_string()),
                merge_info: Some(std::collections::HashMap::from([(
                    "user_name".to_string(),
                    "Alex".to_string(),
                )])),
            },
            BulkRecipient {
                address: "sam@example.com".to_string(),
                merge_info: Some(std::collections::HashMap::from([(
                    "user_name".to_string(),
                    "Sam".to_string(),
                )])),
                ..Default::default()
            },
        ],
        ..Default::default()
    })?;

    Ok(())
}
```

### Bulk results are always arrays

Every bulk method returns `BulkSendResult`. Its `raw_responses` field is a
`Vec<serde_json::Value>` with one entry per provider request, **including when
the batch fits in a single request**. Single sends (`send_mail`, `send_raw`,
`send_known_template`) return `SendResult` with one `raw_response`.

### Zoho recipient limits

Zoho CPaaS accepts at most 500 recipients per request across `to`, `cc`, and
`bcc`. `CpaasHttpSender` validates this before dispatch. Pass `loop_batch: true`
to split oversized `to` lists into sequential requests; `cc` and `bcc` are sent
on the first request only so each recipient receives exactly one copy.

---

## Building upload-ready templates

```rust
use rs_mailkit::{
    build_html_template, build_html_template_with, build_plain_text_template,
    EmailTemplateFactory, RendererOptions, SimpleMessageParams,
};

let dto = EmailTemplateFactory::default_instance().create_simple_message(
    SimpleMessageParams {
        subject: "Welcome".to_string(),
        header: "Hello".to_string(),
        body: "Thanks for joining.".to_string(),
        ..Default::default()
    },
);

let html = build_html_template(&dto);
let styled = build_html_template_with(
    &dto,
    &RendererOptions {
        primary_color: Some("#0f766e".to_string()),
        max_width: Some("640px".to_string()),
        ..Default::default()
    },
);
let text = build_plain_text_template(&dto);
```

Upload `html`/`text` as a provider-side template and send it with
`send_known_template`.

---

## Template preview

`tests/demo_template.rs` generates `demo-newsletter.html` in the crate root.
The output is byte-for-byte identical to the TypeScript library's demo
newsletter (within the same calendar year, due to the dynamic footer year).

---

## Parity and architecture

- `docs/PARITY.md` maps TypeScript modules/types to their Rust counterparts and
  lists the deliberate deviations.
- Module layout mirrors `ts-mailkit/src/`: `core`, `renderers`, `templates`,
  and `transports`.
- Provider-agnostic HTTP contracts and default clients live in
  `transports::http`; provider modules such as `transports::cpaas` contain only
  provider-specific behavior. SMTP lives in `transports::smtp` and uses its own
  protocol client.
- `#![forbid(unsafe_code)]` is enforced crate-wide.

### Deliberate deviations

- Constructors return `Result` instead of throwing (`MailKit::new`,
  `CpaasHttpSender::new`, `SmtpSender::new`, etc.).
- The default factory is `EmailTemplateFactory::default_instance()`; Rust cannot
  have an inherent instance method and associated function with the same name.
- Bulk sends always return `BulkSendResult { raw_responses: Vec<Value> }`
  instead of the TypeScript object/array conditional.
- `fetch` injection becomes the `HttpClient` / `AsyncHttpClient` traits.
- SMTP uses `lettre` instead of `nodemailer`; OAuth2 requires an explicit
  access token, and nodemailer-only options are omitted. See `docs/PARITY.md`.
- Console branding uses `[rs-mailkit:console]`.

---

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --no-default-features
cargo test --no-default-features --features http
cargo test --no-default-features --features smtp
cargo test --features cpaas
cargo test --features "cpaas smtp"
cargo test --no-default-features --features async
cargo test --all-features
cargo doc --all-features --no-deps
cargo build --examples --all-features
```

---

## License

MIT. See [`LICENSE`](LICENSE).
