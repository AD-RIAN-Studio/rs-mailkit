# AGENTS.md

## Project Overview

`rs-mailkit` is a safe Rust port of `ts-mailkit` v3.3.0. It preserves the
TypeScript library's domain model, module boundaries, renderer output, error
messages, transport semantics, and test coverage while using idiomatic Rust
naming.

- **Crate name**: `rs-mailkit`
- **Library import**: `use rs_mailkit::...`
- **Default build**: synchronous; Zoho CPaaS uses `ureq`.
- **Optional async**: `async` feature adds async traits, `AsyncMailKit`, and a
  `reqwest`/`tokio` CPaaS sender.
- **Optional SMTP**: `smtp` feature adds a synchronous `lettre`-backed
  `SmtpSender`.
- **Safety**: `#![forbid(unsafe_code)]` at the crate root.
- **Parity target**: [`ts-mailkit` 3.3.0](https://github.com/AD-RIAN-Studio/ts-mailkit).

---

## Essential Commands

Always run from the crate root:

```bash
# Format
cargo fmt --all
cargo fmt --all -- --check

# Lint
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
cargo clippy --all-targets --no-default-features --features smtp -- -D warnings

# Test matrix
cargo test --no-default-features       # core, renderer, templates, memory, console
cargo test --no-default-features --features http   # shared HTTP layer only
cargo test --no-default-features --features smtp   # SMTP only
cargo test --features cpaas            # sync CPaaS (also the default)
cargo test --features "cpaas smtp"     # sync CPaaS + SMTP
cargo test --no-default-features --features async
cargo test --all-features              # sync + async + CPaaS + SMTP

# Docs and examples
cargo test --doc --all-features
cargo doc --all-features --no-deps
cargo build --examples --all-features
```

### Full verification sequence

```bash
cargo fmt --all -- --check && \
cargo clippy --all-targets --all-features -- -D warnings && \
cargo clippy --all-targets --no-default-features -- -D warnings && \
cargo clippy --all-targets --no-default-features --features smtp -- -D warnings && \
cargo test --no-default-features && \
cargo test --no-default-features --features http && \
cargo test --no-default-features --features smtp && \
cargo test --features cpaas && \
cargo test --features "cpaas smtp" && \
cargo test --no-default-features --features async && \
cargo test --all-features && \
cargo doc --all-features --no-deps && \
cargo build --examples --all-features
```

---

## Architectural Boundaries

- `src/core/`: domain models and option types (`types.rs`), RFC 5322 address
  parsing and recipient normalization (`addressing.rs`), error hierarchy
  (`errors.rs`), sync client (`client.rs`), and async client (`async_client.rs`).
- `src/renderers/`: renderer contracts, default responsive HTML renderer, and
  HTML-to-plain-text utilities.
- `src/templates/`: `EmailTemplateDto` and params schemas (`dto.rs`), the
  branding/template factory (`factory.rs`), and upload-ready builders
  (`template_builder.rs`).
- `src/transports/`: `EmailSender`/`AsyncEmailSender` traits, memory, console,
  blocking adapter, shared HTTP infrastructure, and provider transports.
- `src/transports/http/`: provider-agnostic HTTP request/response types,
  `HttpClient`/`AsyncHttpClient`, `UreqHttpClient`, and `ReqwestAsyncHttpClient`.
- `src/transports/common.rs`: shared transport helpers, including HTTP JSON
  serialization and network/batch-error wrapping, bulk-result combining,
  transport labels, default-from validation, and mutex-poisoning recovery.
- `src/transports/cpaas/`: only Zoho-specific config, payload/response types,
  settings, payload builder, sync sender, and async sender.
- `src/transports/smtp/`: only SMTP config, neutral message/transporter
  contracts, the internal `lettre` adapter, and the sync sender.

### Feature gates

- `http`: provider-agnostic synchronous HTTP types and the `ureq` client.
- `cpaas` (default): synchronous CPaaS; implies `http` and adds `base64`.
- `smtp`: synchronous SMTP via `lettre`; independent of `http`/`cpaas` and adds
  `base64` for attachment decoding.
- `async`: async traits, facade, `reqwest`, `tokio`, and `AsyncHttpClient`.
  Async CPaaS is available when combined with `cpaas`.
- Async CPaaS code is gated with
  `#[cfg(all(feature = "cpaas", feature = "async"))]`.
- `--no-default-features` must compile and test without any HTTP, SMTP, or
  async dependency.

---

## Toolchain & Dependency Rules

- **No unsafe code**. Do not remove `#![forbid(unsafe_code)]`.
- Keep the default build synchronous. Do not add Tokio/Reqwest to non-async code
  paths.
- Use `ureq` in the shared HTTP layer and synchronous providers; use `reqwest`
  only behind `async`.
- Use `lettre` only behind `smtp`; do not leak its types through the public API.
- Keep provider-agnostic HTTP/client code in `src/transports/http/` and shared
  transport helpers in `src/transports/common.rs`; provider folders should only
  contain provider-specific behavior.
- Do not add runtime dependencies without a clear parity or testability reason.
- Prefer existing dependencies: `serde`, `serde_json`, `thiserror`, `regex`,
  `base64`, `ureq`, `lettre`, `async-trait`, `reqwest`, `tokio`.
- `serde_json::Value` represents the TypeScript `unknown` raw provider response.

---

## Code Conventions

- **API naming**: idiomatic Rust (`EmailSender`, `MailKit`, `send_mail`,
  `send_raw`). Do not add camelCase methods.
- **Single source of truth**: define each type once in its canonical module.
  Only `src/lib.rs` re-exports public items; submodules must not create aliases
  or re-export other modules' types.
- **Type modules**: data-only modules such as `types.rs` hold data shapes and
  their inherent constructors. Reusable free-function helpers belong to the
  owning behavior module or `src/transports/common.rs`.
- **Option structs**: flat fields like the TypeScript object literals, with
  `#[derive(Default)]` and `..Default::default()` at call sites.
- **Bulk results**: every bulk path returns `BulkSendResult` with
  `raw_responses: Vec<Value>` (always an array, including single-request
  batches). Single sends return `SendResult`.
- **HTTP testability**: transports accept `Arc<dyn HttpClient>` /
  `Arc<dyn AsyncHttpClient>` so tests can inject mocks without network access.
- **SMTP testability**: `SmtpConfig::transporter(...)` accepts a
  `SmtpTransporter` implementation so tests can inject a mock; `lettre` stays
  inside `src/transports/smtp/lettre_transporter.rs`.
- **Shared normalizers**: use `EmailAttachment::effective_content_type()` for
  the MIME fallback and `EmailAddress::display_name()` for non-empty display
  names instead of re-implementing those checks.
- **Parity**: copy HTML/plain-text strings, whitespace, entities, and error
  messages verbatim. Preserve TypeScript nullish vs truthy fallback behavior.
- **Lazy singleton**: keep `EmailTemplateFactory::default_instance()` lazy via
  `OnceLock`; avoid eager module-scope initialization.
- **Time**: use `src/time.rs` helpers for epoch milliseconds and the current
  year; do not add a date/time crate.
- **Tests**: port the TypeScript suite one-to-one where possible. The only
  intentional bulk-response assertion change is the always-array
  `raw_responses`.

---

## Reference Data

The TypeScript implementation
([`AD-RIAN-Studio/ts-mailkit`](https://github.com/AD-RIAN-Studio/ts-mailkit))
is the behavioral reference:

- `src/core/types.ts`, `src/core/errors.ts`, `src/core/client.ts`
- `src/renderers/default/default-renderer.ts`
- `src/renderers/utils/html-to-plaintext.ts`
- `src/templates/dto/index.ts`, `src/templates/factory.ts`
- `src/transports/cpaas/cpaas-sender.ts`, `src/transports/cpaas/types.ts`
- `src/transports/smtp/types.ts`, `src/transports/smtp/smtp-sender.ts`,
  `src/transports/smtp/nodemailer-transporter.ts`
- `test/unit/*.test.ts`

Do not modify the TypeScript repository from this project.
