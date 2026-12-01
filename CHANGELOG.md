# Changelog

All notable changes to `rs-mailkit` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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
