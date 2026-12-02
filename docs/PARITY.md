# TypeScript → Rust Parity

This crate ports `ts-mailkit` v3.3.0. The module structure, public behavior,
HTML output, plain-text output, transport payloads, and error messages follow
the TypeScript implementation. This document records the mapping and the
deliberate differences.

## Module mapping

| TypeScript | Rust |
| --- | --- |
| `src/core/types.ts` | `src/core/types.rs` (data types) + `src/core/addressing.rs` (parsing/normalization) |
| `src/core/errors.ts` | `src/core/errors.rs` |
| `src/core/client.ts` | `src/core/client.rs` + `src/core/async_client.rs` |
| `src/renderers/renderer.interface.ts` | `src/renderers/renderer.rs` |
| `src/renderers/default/default-renderer.ts` | `src/renderers/default.rs` |
| `src/renderers/utils/html-to-plaintext.ts` | `src/renderers/html_to_plaintext.rs` |
| `src/templates/dto/index.ts` | `src/templates/dto.rs` |
| `src/templates/factory.ts` | `src/templates/factory.rs` |
| `src/templates/template-builder.ts` | `src/templates/template_builder.rs` |
| `src/transports/sender.interface.ts` | `src/transports/sender.rs` |
| `src/transports/memory/memory-sender.ts` | `src/transports/memory.rs` |
| `src/transports/console/console-sender.ts` | `src/transports/console.rs` |
| `src/transports/cpaas/types.ts` | `src/transports/cpaas/types.rs` |
| `src/transports/cpaas/cpaas-sender.ts` | `src/transports/cpaas/sender.rs` + `async_sender.rs` |
| `src/transports/smtp/types.ts` | `src/transports/smtp/config.rs` |
| `src/transports/smtp/smtp-sender.ts` | `src/transports/smtp/sender.rs` |
| `src/transports/smtp/nodemailer-transporter.ts` | `src/transports/smtp/transporter.rs` + `lettre_transporter.rs` |
| `src/transports/smtp/index.ts` | Feature-gated re-exports from `src/lib.rs` |
| `src/index.ts` | `src/lib.rs` |

The TypeScript library has no built-in HTTP layer (providers use global
`fetch`). Rust adds provider-agnostic modules for HTTP-based API transports and
shared transport helpers:

| Rust | Purpose |
| --- | --- |
| `src/transports/http/types.rs` | `HttpRequest`, `HttpResponse`, `HttpError` |
| `src/transports/http/sync_client.rs` | `HttpClient`, `UreqHttpClient` |
| `src/transports/http/async_client.rs` | `AsyncHttpClient`, `ReqwestAsyncHttpClient` |
| `src/transports/common.rs` | Shared transport helpers: JSON/network/batch errors, bulk-result combining, labels, default-from validation, mutex recovery |

## Type and API mapping

| TypeScript | Rust |
| --- | --- |
| `EmailAddress` | `EmailAddress` |
| `BulkRecipient` | `BulkRecipient` |
| `Recipient` (`string \| EmailAddress \| { email, name }`) | `Recipient` enum |
| `Recipient \| Recipient[]` | `RecipientList` enum |
| `EmailAttachment` | `EmailAttachment` |
| `string \| Uint8Array` content | `AttachmentContent::{Text, Bytes}` |
| `encoding?: "base64" \| "utf8"` | `Option<AttachmentEncoding>` |
| `Record<string, string>` | `HashMap<String, String>` |
| `Record<string, unknown>` | `HashMap<String, serde_json::Value>` |
| `unknown` raw response | `serde_json::Value` |
| `IEmailSender` | `EmailSender` / `AsyncEmailSender` |
| `IEmailRenderer` | `EmailRenderer` / `AsyncEmailRenderer` |
| `MailKit` | `MailKit` / `AsyncMailKit` |
| `CpaasHttpSender` | `CpaasHttpSender` / `AsyncCpaasHttpSender` |
| `SmtpSender` | `SmtpSender` |
| `SmtpConfig`, `SmtpAuth`, `SmtpPasswordAuth`, `SmtpOAuth2Auth` | Same names |
| `SmtpTlsOptions`, `SmtpDkimOptions` | `SmtpTlsOptions`, `SmtpDkimConfig` |
| `SmtpLogger` | — (see deviations) |
| nodemailer transporter seam | `SmtpTransporter` + `SmtpMailMessage` |
| `MemoryEmailSender` | `MemoryEmailSender` |
| `ConsoleEmailSender` | `ConsoleEmailSender` |
| `EmailTemplateFactory` | `EmailTemplateFactory` |
| `SendResult` | `SendResult` (single sends) |
| — | `BulkSendResult` (all bulk sends) |
| `SendMailOptions` | `SendMailOptions` |
| `BulkSendOptions` | `BulkSendOptions` |
| `KnownTemplateSendOptions` | `KnownTemplateSendOptions` |
| `BulkKnownTemplateSendOptions` | `BulkKnownTemplateSendOptions` |
| `SendBulkMailOptions` | `SendBulkMailOptions` |
| `SendTemplateOptions` | `SendTemplateOptions` |
| `parseEmailAddress` | `parse_email_address` |
| `normalizeRecipient(s)` | `normalize_recipient(s)` |
| `htmlToPlainText` / `decodeHtmlEntities` | `html_to_plain_text` / `decode_html_entities` |
| `buildHtml` / `buildPlainText` | `build_html` / `build_plain_text` |
| `buildHTMLTemplate` / `buildPlainTextTemplate` | `build_html_template` / `build_plain_text_template` |
| `createMailKit` | `create_mail_kit` / `create_async_mail_kit` |
| `getSentMails` / `getLastMail` / `count` | `sent_mails` / `last_mail` / `count` |

## Deliberate deviations

### Bulk responses are always arrays

TypeScript returns a single object from a batch endpoint when the batch fits in
one request, and an array when `loopBatch` splits it. `rs-mailkit` always returns:

```rust
pub struct BulkSendResult {
    pub success: bool,
    pub message_id: Option<String>,
    pub raw_responses: Vec<serde_json::Value>,
}
```

`raw_responses` has one entry per provider request, including a single-request
batch. Single sends keep `SendResult { raw_response: Option<Value>, .. }`.

### Constructors return `Result`

Rust has no exceptions. `MailKit::new`, `AsyncMailKit::new`,
`CpaasHttpSender::new`, `AsyncCpaasHttpSender::new`, and `SmtpSender::new`
return `Result<_, …>`.
`MailKitOptions.transport` and `AsyncMailKitOptions.transport` remain optional
so the TypeScript “requires a transport adapter” case is still testable.

### Factory defaults use `default_instance()`

Rust cannot have an inherent instance method and an associated function with the
same name. The six `create_*` methods are instance methods. The lazy default
factory is:

```rust
EmailTemplateFactory::default_instance()
    .create_email_verification(params)
```

There are no crate-level free factory functions.

### Sync and async are feature-gated

The default API is synchronous. The `async` feature provides native async traits
and the `AsyncMailKit` facade. `BlockingEmailSenderAdapter` bridges custom sync
transports into async code.

### HTTP clients are injectable traits

TypeScript injects `fetch`; Rust injects `transports::http::sync_client::HttpClient`
/ `transports::http::async_client::AsyncHttpClient` trait objects. Defaults are
`UreqHttpClient` (sync) and `ReqwestAsyncHttpClient` (async). This keeps all
tests off the network while preserving payload behavior and lets every
HTTP-based provider share the same client contracts.

### SMTP backend and options

`ts-mailkit` uses `nodemailer` through the optional `ts-mailkit/smtp` subpath.
`rs-mailkit` uses `lettre` 0.11 behind the opt-in `smtp` feature. The behavior
is preserved, with these differences:

- **Packaging**: the Rust equivalent of the subpath is a feature gate. Import
  `SmtpSender` from the crate root with `features = ["smtp"]`.
- **OAuth2**: `lettre` does not refresh tokens. `SmtpOAuth2Auth` has `user` and
  `access_token`; `clientId`, `clientSecret`, `refreshToken`, and `expires` are
  not part of the Rust config. Validation uses
  `SmtpSender: OAuth2 authentication requires user and accessToken.`
- **Unsupported nodemailer options**: `localAddress`, `greetingTimeout`,
  `socketTimeout`, `dnsTimeout`, `pool`, `maxConnections`, `maxMessages`,
  `logger`, `debug`, and `tls.passphrase` are omitted rather than silently
  ignored. `connectionTimeout` maps to lettre's single timeout (`0` disables
  it).
- **TLS**: rustls supports TLS 1.2 and 1.3 only, so `SmtpTlsVersion` exposes
  `Tlsv12` and `Tlsv13`. `ca`, `cert`, and `key` are byte vectors (PEM or DER
  for CA bundles; PEM for the client identity). `rejectUnauthorized: false`
  maps to `dangerous_accept_invalid_certs(true)`; `servername` is used as the
  TLS domain when non-empty.
- **DKIM**: one `SmtpDkimConfig` is supported. `cacheDir`, `cacheTreshold`, and
  arrays are omitted because lettre has no key cache and replaces an existing
  `DKIM-Signature` header. `SmtpDkimAlgorithm` adds `Rsa` (default) and
  `Ed25519`. RSA keys must be PKCS#1 PEM; Ed25519 keys are base64, matching
  lettre's `DkimSigningKey`.
- **Eager construction**: `SmtpSender::new` builds the lettre client and
  validates TLS/DKIM configuration immediately. `close()` drops it; the next
  send rebuilds it.
- **Error types**: constructor validation uses `ConfigurationError`; per-send
  validation (including an empty per-call `from`) uses `TransportError` because
  `EmailSender::send` fixes that error type. `SmtpSender: Configuration object
  is required.` is not representable and is omitted.
- **Results**: `SmtpSendInfo` is a crate-owned type with `message_id`,
  `response`, and `accepted`, serialized as camelCase into `raw_response`.
  Bulk sends always return a one-element `raw_responses` array for a single
  recipient.
- **Provider templates**: SMTP still does not implement
  `send_known_template` or `send_bulk_known_template`.
- **Custom transporters**: `SmtpConfig::transporter(...)` exists for tests and
  advanced clients and cannot be combined with DKIM signing.

### Attachment encoding

`EmailAttachment.encoding` is part of the 3.3 core model. CPaaS keeps its
base64 default and honors `Utf8` by encoding the text; SMTP treats strings as
UTF-8 unless `Base64` is explicit.

### Console branding

The console prefix is `[rs-mailkit:console]` instead of
`[ts-mailkit:console]`. No TypeScript test asserts this string.

### Capability error wording

`IEmailSender` is renamed `EmailSender`, and capability errors reference Rust
method names (`send_bulk`, `send_known_template`,
`send_bulk_known_template`).

### Time helpers

`Date.now()` and `new Date().getFullYear()` are replaced by standard-library
epoch helpers in `src/time.rs`. No date/time dependency is used.

### Versioning

The Rust crate starts at `0.1.0` while targeting behavioral parity with
`ts-mailkit` `3.3.0`.

## Preserved behaviors

- Nullish vs truthy fallbacks (`??` vs `||`), including `Some("")` semantics.
- Recipient trimming and empty-address filtering.
- Exact HTML and plain-text output, including whitespace, entities, and the
  sequential entity-decoding order.
- HTTP(S)-only logo validation and logo ordering.
- Zoho host/auth normalization, 500-recipient guard, `loopBatch` splitting,
  `cc`/`bcc` first-request-only behavior, and batch error messages.
- SMTP port/TLS inference (`secure ?? port === 465`), default ports, envelope
  construction (`to + cc + bcc`, `bounceAddress` as `MAIL FROM`), attachment
  content-type fallback and CID inline parts, per-recipient bulk sending with
  first-message-only `cc`/`bcc`, and fail-fast batch errors.
- Provider payload JSON shapes, including empty recipient names and omitted
  optional fields.
- Error messages, with the deviations listed above.
