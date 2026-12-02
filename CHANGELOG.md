# Changelog

All notable changes to `rs-mailkit` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0] - 2026-12-02

### Added

- Optional synchronous SMTP transport behind the `smtp` feature: `SmtpConfig`,
  `SmtpSender`, and the injectable `SmtpTransporter` contract, with password and
  OAuth2 authentication, implicit TLS/STARTTLS, client certificates, DKIM
  signing, per-recipient bulk envelopes, and attachment support.
- `EmailAttachment::encoding` for choosing UTF-8 or Base64 string content, with
  transport-specific defaults (Base64 for Zoho CPaaS, UTF-8 for SMTP).
- `EmailAddress::display_name` and `EmailAttachment::effective_content_type`
  helpers shared by transports.

### Changed

- Extracted RFC 5322 parsing and recipient normalization into
  `core/addressing.rs`; the helpers remain exported from the crate root.
- Consolidated transport labels, mutex recovery, default-from validation, and
  bulk-result combining into `transports/common.rs`.
- Moved SMTP configuration validation onto `SmtpConfig`.

## [0.1.0] - 2026-12-01

Initial public release.

### Added

- Synchronous `MailKit` facade and `EmailSender` transport trait.
- Optional async API behind the `async` feature: `AsyncMailKit`,
  `AsyncEmailSender`, and `AsyncCpaasHttpSender`.
- Zoho CPaaS transport with payload parity, 500-recipient guard, batch
  splitting, template aliases, merge data, and attachment support.
- In-memory and console transports for tests and local development.
- Provider-agnostic HTTP layer with injectable `HttpClient` and
  `AsyncHttpClient` traits, plus `ureq` and `reqwest` implementations.
- Responsive HTML renderer, HTML-to-plain-text conversion, and RFC 5322 address
  parsing.
- Template factory and typed params for verification, password reset, 2FA,
  magic link, newsletter, and simple-message emails.
- Upload-ready HTML and plain-text template builders.
- `BulkSendResult` with always-array `raw_responses`.
- Feature gates for `http`, `cpaas` (default), and `async`.
- Parity documentation in `docs/PARITY.md`.
