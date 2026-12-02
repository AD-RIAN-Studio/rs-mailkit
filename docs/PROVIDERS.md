# Adding a Transport Provider

This guide describes how to add a new email transport to `rs-mailkit` without
creating placeholder modules or dead code. It covers the two shapes used by the
crate today:

- **HTTP API providers** such as Zoho CPaaS: JSON over HTTPS, shared by any
  future Resend/SendGrid/Postmark-style transport.
- **Non-HTTP providers** such as SMTP: a protocol client, no `HttpClient`, and
  provider-specific lifecycle methods.

A provider is a normal module under `src/transports/<provider>/` that implements
`EmailSender` (and, when it makes sense, `AsyncEmailSender`). It is not a
separate crate and it does not duplicate shared infrastructure.

---

## 1. Layout

Use only the files the provider actually needs:

```text
src/transports/<provider>/
  mod.rs            # module wiring and cfg gates
  config.rs         # public config, auth, TLS/provider settings
  types.rs          # provider request/response types (optional)
  payload.rs        # option -> provider payload mapping (optional)
  settings.rs       # validated/normalized config (optional)
  sender.rs         # synchronous EmailSender implementation
  async_sender.rs   # async implementation, only when justified
```

Rules:

- `mod.rs` only declares submodules; it does not re-export other modules'
  types.
- Public items are re-exported from `src/lib.rs`, behind the provider feature.
- Provider modules contain only provider-specific behavior. Shared JSON,
  network/batch-error, bulk-result, label, default-from validation, and mutex
  helpers live in `src/transports/common.rs`; shared HTTP contracts live in
  `src/transports/http/`.
- Do not create a provider folder until the implementation exists. Prefer a
  short design note (or this guide) over compiling placeholders.

---

## 2. Feature wiring

Providers are opt-in unless the TypeScript reference exposes them by default.

```toml
[features]
default = ["cpaas"]
http = ["dep:ureq"]
cpaas = ["http", "dep:base64"]
smtp = ["dep:lettre", "dep:base64"]
async = ["dep:async-trait", "dep:tokio", "dep:reqwest"]
```

Then gate every module and re-export:

```rust
// src/transports/mod.rs
#[cfg(feature = "smtp")]
pub mod smtp;

// src/lib.rs
#[cfg(feature = "smtp")]
pub use crate::transports::smtp::sender::SmtpSender;
#[cfg(feature = "smtp")]
pub use crate::transports::smtp::config::*;
```

Checklist:

- `cargo test --no-default-features` still builds; no provider may leak into
  the core build.
- A provider feature must not pull in an unrelated provider's dependency. In
  particular, SMTP must not imply `http`.
- Async provider code is gated with
  `#[cfg(all(feature = "<provider>", feature = "async"))]`.
- Keep the default build synchronous. A native async implementation is optional;
  `BlockingEmailSenderAdapter` covers sync providers in async applications.

---

## 3. Public API shape

- Constructor: `pub fn new(config: <Provider>Config) -> Result<Self, ConfigurationError>`.
  Do not panic on invalid input.
- `impl EmailSender`:
  - `name()` returns the stable transport id (for example `"cpaas"`, `"smtp"`).
  - `send()` returns `SendResult`.
  - `send_bulk()` returns `BulkSendResult`; set `supports_bulk()` to `true`.
  - Leave `supports_known_template()` and `supports_bulk_known_template()` at
    `false` unless the provider has a template store.
- Config follows the crate's option-struct style: flat fields,
  `#[derive(Default)]`, and a `new(...)` helper for required values. Use
  `Option<T>` for provider-optional values rather than sentinels.
- Use `Arc<dyn ...>` injection points for external I/O so tests never touch the
  network. HTTP providers accept `Arc<dyn HttpClient>` (and
  `Arc<dyn AsyncHttpClient>` under `async`).

### Result rules

- Single sends: `SendResult { success, message_id, raw_response }`.
- Every bulk path: `BulkSendResult { success, message_id, raw_responses }`.
  `raw_responses` is always a `Vec<Value>`, even when the provider handles the
  whole batch in one request.
- `serde_json::Value` is the Rust representation of TypeScript `unknown` raw
  provider data.

---

## 4. HTTP API provider checklist

1. **Validate and normalize config** in `settings.rs` (or an equivalent) and
   return `ConfigurationError`. Prefix messages with the user-facing transport
   name, for example `CpaasHttpSender: Missing or invalid apiToken.`. Reuse
   `transports::common::normalize_default_from` for the from-address checks.
2. **Define labels** once in the provider module, using the shared type:

   ```rust
   use crate::transports::common::TransportLabels;

   pub(crate) const TRANSPORT_NAME: &str = "cpaas";
   pub(crate) const CPAAS_LABELS: TransportLabels = TransportLabels {
       name: TRANSPORT_NAME,
       display_name: "CpaasHttpSender",
   };
   ```

3. **Inject the HTTP client**:

   ```rust
   pub http_client: Option<Arc<dyn HttpClient>>,
   ```

   Default to `UreqHttpClient`. Do not call `ureq` directly from the provider.
4. **Build the payload** with `serde::Serialize` types and send it through
   `HttpRequest` / `HttpResponse`. Use:
   - `common::serialize_json_payload` for request bodies.
   - `common::network_error` for transport failures.
   - `common::wrap_batch_error` for multi-request batches.
   - `results::combine_bulk_results` to produce the always-array bulk result.
5. **Parse non-2xx responses** yourself. `UreqHttpClient` is configured with
   `http_status_as_error(false)`, so provider error bodies arrive as normal
   responses and must become `TransportError` with `status_code`,
   `response_body`, and `raw_response`.
6. **Preserve provider limits** (recipient caps, batch splitting, first-request
   only `cc`/`bcc`) in the payload builder and test them explicitly.
7. **Test with the shared mock**:

   ```rust
   use common::MockHttpClient; // tests/common/mod.rs
   ```

   Queue `HttpResponse` values, assert the recorded `HttpRequest` bodies, and
   keep the tests behind the provider feature.

---

## 5. Non-HTTP provider checklist (SMTP pattern)

SMTP does not use `transports/http` or the HTTP helpers in `common.rs`.

1. **Keep the protocol crate private.** Public config and result types are
   defined by this crate; do not leak `lettre` (or another client's) types
   through the public API.
2. **Provide a neutral transporter seam.** Define a small trait that accepts a
   crate-owned message type, so unit tests can inject a fake without a network
   server:

   ```rust
   pub trait SmtpTransporter: Send + Sync {
       fn send(&self, message: &SmtpMailMessage)
           -> Result<SmtpSendInfo, SmtpTransportError>;
       fn verify(&self) -> Result<bool, SmtpTransportError>;
       fn close(&self);
   }
   ```

3. **Validate the config in the constructor** with the same error prefix as the
   provider (`SmtpSender: ...`). Validate per-message values (such as an empty
   `from` override or a bad address) at send time.
4. **Create the real client lazily** and cache it for reuse. If construction
   fails, do not cache the failure; a later call must be able to retry.
5. **Expose lifecycle methods** such as `verify()` and `close()` as inherent
   methods when the provider has a connection. `close()` must be safe before
   the first send.
6. **Capabilities:** provider-side templates are not available over SMTP, so
   leave both template capability flags at `false`. `send_bulk()` sends one
   private message per recipient and returns the always-array
   `BulkSendResult`; include `cc`/`bcc` on the first message only.
7. **Attachment semantics differ by transport.** Document the default in the
   config/type docs:
   - Zoho CPaaS: string content is base64 by default; `encoding: "utf8"` is
     encoded to base64 by the transport.
   - SMTP: string content is UTF-8 by default; `encoding: "base64"` is decoded
     by the transport.
   Byte content is always binary. Use
   `EmailAttachment::effective_content_type()` for the shared MIME fallback.
8. **Map protocol errors** into `TransportError` with the provider prefix,
   `status_code`/`response_body` when the protocol exposes them, and a JSON
   `raw_response`.
9. **Test without network access** using the transporter seam, plus an optional
   loopback integration test behind the provider feature.

---

## 6. Pitfalls

- **`--no-default-features` is part of the contract.** A provider must not
  introduce unconditional imports or test helpers.
- **No dead code.** Do not add config fields, types, or modules that the
  implementation never reads. If a TypeScript option cannot be represented,
  document the omission in `docs/PARITY.md` instead of silently accepting it.
- **Error messages are API.** Keep the `<DisplayName>:` prefix and the exact
  wording from the TypeScript reference for cases that are representable in
  Rust.
- **Bulk shape is intentional.** Never return a single object from a bulk path;
  adapt the TypeScript single-object case to a one-element
  `raw_responses` array.
- **Do not leak client types.** A `ureq`, `reqwest`, or `lettre` type in a
  public signature makes upgrades breaking; use crate-owned request/message
  types at the boundary.
- **Do not add runtime dependencies casually.** A new dependency must be
  justified by parity or testability, and must sit behind the provider feature.
- **MSRV.** Keep `rust-version = "1.86"` viable; check new dependencies against
  it before adding them.

---

## 7. Definition of done

A provider is complete when:

- It builds with only its own feature and with `--all-features`.
- `cargo clippy --all-targets --all-features -- -D warnings` is clean.
- Unit tests cover config validation, payload/message mapping, results, error
  wrapping, and bulk behavior.
- The feature is documented in `README.md` and `AGENTS.md`; deviations are
  recorded in `docs/PARITY.md`.
- `cargo test --no-default-features`, the provider feature, and
  `--all-features` all pass.
