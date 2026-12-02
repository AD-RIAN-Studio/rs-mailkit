//! Email address parsing and recipient normalization.
//!
//! These helpers are shared by the core client and every transport. They live
//! here rather than in [`crate::core::types`] so that module stays limited to
//! data shapes.

use std::sync::LazyLock;

use regex::Regex;

use crate::core::types::{EmailAddress, Recipient, RecipientList};

static EMAIL_ADDRESS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^(?:["']?([^"']+)["']?\s+)?<?([^\s<>@]+@[^\s<>@]+)>?$"#)
        .expect("valid email address regex")
});

/// Parses an RFC 5322 formatted address string into an [`EmailAddress`].
///
/// Supports `"user@example.com"`, `"Sender Name <sender@example.com>"`, and
/// quoted display names.
pub fn parse_email_address(input: &str) -> EmailAddress {
    if input.is_empty() {
        return EmailAddress::default();
    }

    let trimmed = input.trim();
    if trimmed.is_empty() {
        return EmailAddress::default();
    }

    match EMAIL_ADDRESS_RE.captures(trimmed) {
        Some(captures) => {
            let name = captures
                .get(1)
                .map(|value| value.as_str().trim().to_string())
                .filter(|value| !value.is_empty());
            let address = captures
                .get(2)
                .map(|value| value.as_str().trim().to_string())
                .unwrap_or_default();
            EmailAddress { address, name }
        }
        None => EmailAddress {
            address: trimmed.to_string(),
            name: None,
        },
    }
}

/// Normalizes a [`Recipient`] into an [`EmailAddress`].
pub fn normalize_recipient(recipient: &Recipient) -> EmailAddress {
    match recipient {
        Recipient::Email(address) => EmailAddress {
            address: address.trim().to_string(),
            name: None,
        },
        Recipient::Legacy(legacy) => EmailAddress {
            address: legacy.email.trim().to_string(),
            name: legacy.name.as_ref().map(|name| name.trim().to_string()),
        },
        Recipient::Address(address) => EmailAddress {
            address: address.address.trim().to_string(),
            name: address.name.as_ref().map(|name| name.trim().to_string()),
        },
    }
}

/// Normalizes one or many recipients, filtering out empty addresses.
pub fn normalize_recipients(recipients: Option<&RecipientList>) -> Vec<EmailAddress> {
    recipients
        .map(|list| {
            list.iter()
                .map(normalize_recipient)
                .filter(|recipient| !recipient.address.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn apply_to_name(to: &RecipientList, recipient_name: Option<&str>) -> RecipientList {
    match (to, recipient_name.filter(|name| !name.is_empty())) {
        (RecipientList::One(Recipient::Email(address)), Some(name)) => RecipientList::One(
            Recipient::Address(EmailAddress::new(address.clone()).with_name(name)),
        ),
        (to, _) => to.clone(),
    }
}

pub(crate) fn apply_from_name(
    from: Option<Recipient>,
    from_name: Option<&str>,
) -> Option<Recipient> {
    match (from, from_name.filter(|name| !name.is_empty())) {
        (Some(from), Some(name)) => {
            let normalized = normalize_recipient(&from);
            Some(Recipient::Address(
                EmailAddress::new(normalized.address).with_name(name),
            ))
        }
        (from, _) => from,
    }
}
