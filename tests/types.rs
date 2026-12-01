use rs_mailkit::{
    EmailAddress, LegacyRecipient, Recipient, RecipientList, normalize_recipient,
    normalize_recipients, parse_email_address,
};

#[test]
fn parses_standard_email_string_without_name() {
    assert_eq!(
        parse_email_address("user@example.com"),
        EmailAddress {
            address: "user@example.com".to_string(),
            name: None,
        }
    );
    assert_eq!(
        parse_email_address("  user@example.com  "),
        EmailAddress {
            address: "user@example.com".to_string(),
            name: None,
        }
    );
}

#[test]
fn parses_rfc5322_name_and_angle_brackets() {
    assert_eq!(
        parse_email_address("Sender Name <sender@example.com>"),
        EmailAddress {
            address: "sender@example.com".to_string(),
            name: Some("Sender Name".to_string()),
        }
    );
}

#[test]
fn parses_quoted_name_format() {
    assert_eq!(
        parse_email_address("\"Sender Name\" <sender@example.com>"),
        EmailAddress {
            address: "sender@example.com".to_string(),
            name: Some("Sender Name".to_string()),
        }
    );
    assert_eq!(
        parse_email_address("'Single Quoted' <sender@example.com>"),
        EmailAddress {
            address: "sender@example.com".to_string(),
            name: Some("Single Quoted".to_string()),
        }
    );
}

#[test]
fn parses_angle_brackets_only_without_name() {
    assert_eq!(
        parse_email_address("<sender@example.com>"),
        EmailAddress {
            address: "sender@example.com".to_string(),
            name: None,
        }
    );
}

#[test]
fn handles_invalid_or_empty_input_safely() {
    assert_eq!(parse_email_address(""), EmailAddress::default());
    assert_eq!(parse_email_address("   "), EmailAddress::default());
    assert_eq!(
        parse_email_address("not-an-email"),
        EmailAddress {
            address: "not-an-email".to_string(),
            name: None,
        }
    );
}

#[test]
fn normalizes_string_recipients() {
    assert_eq!(
        normalize_recipient(&Recipient::from("  user@example.com  ")),
        EmailAddress {
            address: "user@example.com".to_string(),
            name: None,
        }
    );
}

#[test]
fn normalizes_email_address_objects() {
    assert_eq!(
        normalize_recipient(&Recipient::from(EmailAddress {
            address: "user@example.com".to_string(),
            name: Some("User".to_string()),
        })),
        EmailAddress {
            address: "user@example.com".to_string(),
            name: Some("User".to_string()),
        }
    );
}

#[test]
fn normalizes_legacy_email_name_objects() {
    assert_eq!(
        normalize_recipient(&Recipient::from(LegacyRecipient {
            email: "user@example.com".to_string(),
            name: Some("User".to_string()),
        })),
        EmailAddress {
            address: "user@example.com".to_string(),
            name: Some("User".to_string()),
        }
    );
}

#[test]
fn normalizes_array_and_filters_empty_addresses() {
    let recipients = RecipientList::Many(vec![
        Recipient::from("user1@example.com"),
        Recipient::from(EmailAddress {
            address: "user2@example.com".to_string(),
            name: Some("User Two".to_string()),
        }),
        Recipient::from(LegacyRecipient {
            email: "user3@example.com".to_string(),
            name: None,
        }),
        Recipient::from("   "),
    ]);

    let normalized = normalize_recipients(Some(&recipients));
    assert_eq!(normalized.len(), 3);
    assert_eq!(
        normalized[0],
        EmailAddress {
            address: "user1@example.com".to_string(),
            name: None,
        }
    );
    assert_eq!(
        normalized[1],
        EmailAddress {
            address: "user2@example.com".to_string(),
            name: Some("User Two".to_string()),
        }
    );
    assert_eq!(
        normalized[2],
        EmailAddress {
            address: "user3@example.com".to_string(),
            name: None,
        }
    );
}

#[test]
fn returns_empty_array_when_recipients_are_absent() {
    assert!(normalize_recipients(None).is_empty());
}
