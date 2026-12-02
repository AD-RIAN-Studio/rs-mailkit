//! SMTP transport configuration.

use std::sync::Arc;

use crate::core::types::Recipient;
use crate::transports::smtp::transporter::SmtpTransporter;

/// Configuration for [`SmtpSender`](super::sender::SmtpSender).
#[derive(Clone, Default)]
pub struct SmtpConfig {
    /// Default sender used when a send call does not provide `from`.
    pub from: Recipient,
    /// SMTP server hostname or IP address.
    pub host: String,
    /// SMTP server port.
    ///
    /// Defaults to `465` when `secure` is true, otherwise `587`.
    pub port: Option<u16>,
    /// Whether to connect over implicit TLS.
    ///
    /// Defaults to true when `port` is `465`, otherwise false (STARTTLS when
    /// available).
    pub secure: Option<bool>,
    /// SMTP authentication credentials.
    pub auth: Option<SmtpAuth>,
    /// TLS options.
    pub tls: Option<SmtpTlsOptions>,
    /// When true, do not use STARTTLS even when the server advertises it.
    ///
    /// Takes precedence over [`SmtpConfig::require_tls`] when both are true.
    pub ignore_tls: Option<bool>,
    /// When true, require a successful STARTTLS upgrade before sending.
    pub require_tls: Option<bool>,
    /// Hostname reported in the SMTP EHLO command.
    pub name: Option<String>,
    /// Connection timeout in milliseconds. `0` disables the timeout.
    pub connection_timeout: Option<u64>,
    /// DKIM signing configuration.
    ///
    /// A single configuration is supported. Unlike the TypeScript transport,
    /// an array of DKIM configurations is not representable.
    pub dkim: Option<SmtpDkimConfig>,
    /// Optional custom transporter, primarily for tests and advanced clients.
    ///
    /// A custom transporter is responsible for its own signing; it cannot be
    /// combined with [`SmtpConfig::dkim`].
    pub transporter: Option<Arc<dyn SmtpTransporter>>,
}

impl SmtpConfig {
    /// Creates a configuration with the required sender and host.
    pub fn new(from: impl Into<Recipient>, host: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            host: host.into(),
            ..Default::default()
        }
    }

    /// Sets a custom transporter.
    pub fn transporter<T>(mut self, transporter: Arc<T>) -> Self
    where
        T: SmtpTransporter + 'static,
    {
        self.transporter = Some(transporter);
        self
    }
}

/// SMTP authentication credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmtpAuth {
    /// Username/password authentication.
    Password(SmtpPasswordAuth),
    /// OAuth2 (XOAUTH2) authentication.
    OAuth2(SmtpOAuth2Auth),
}

/// Plain username/password SMTP authentication.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmtpPasswordAuth {
    /// SMTP username. Many providers require the full email address.
    pub user: String,
    /// Password or provider-specific app password.
    pub pass: String,
}

impl SmtpPasswordAuth {
    /// Creates username/password authentication.
    pub fn new(user: impl Into<String>, pass: impl Into<String>) -> Self {
        Self {
            user: user.into(),
            pass: pass.into(),
        }
    }
}

/// OAuth2 SMTP authentication (XOAUTH2).
///
/// `lettre` does not refresh OAuth2 access tokens. Refresh the token with your
/// identity provider and pass the current value; create a new sender (or
/// rebuild it) when the token changes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmtpOAuth2Auth {
    /// Email address of the authenticated account.
    pub user: String,
    /// Current OAuth2 access token.
    pub access_token: String,
}

impl SmtpOAuth2Auth {
    /// Creates OAuth2 authentication with an explicit access token.
    pub fn new(user: impl Into<String>, access_token: impl Into<String>) -> Self {
        Self {
            user: user.into(),
            access_token: access_token.into(),
        }
    }
}

/// TLS options for the SMTP connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmtpTlsOptions {
    /// Whether to reject certificates that fail verification. Defaults to true.
    ///
    /// Only disable this for local/test servers with self-signed certificates.
    pub reject_unauthorized: Option<bool>,
    /// Server name used for SNI and certificate verification.
    pub servername: Option<String>,
    /// Minimum TLS version to allow.
    pub min_version: Option<SmtpTlsVersion>,
    /// Trusted CA certificate bundles (PEM or DER).
    pub ca: Option<Vec<Vec<u8>>>,
    /// Client certificate in PEM format.
    pub cert: Option<Vec<u8>>,
    /// Client private key in PEM format.
    pub key: Option<Vec<u8>>,
}

/// Minimum TLS version accepted by the rustls backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpTlsVersion {
    /// TLS 1.2.
    Tlsv12,
    /// TLS 1.3.
    Tlsv13,
}

/// DKIM signing configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtpDkimConfig {
    /// Domain that signs the message.
    pub domain_name: String,
    /// DNS selector for the public key.
    pub key_selector: String,
    /// Private key: PKCS#1 PEM for RSA, or base64 for Ed25519.
    pub private_key: String,
    /// Signing algorithm.
    pub algorithm: SmtpDkimAlgorithm,
}

impl SmtpDkimConfig {
    /// Creates a DKIM configuration that uses RSA.
    pub fn new(
        domain_name: impl Into<String>,
        key_selector: impl Into<String>,
        private_key: impl Into<String>,
    ) -> Self {
        Self {
            domain_name: domain_name.into(),
            key_selector: key_selector.into(),
            private_key: private_key.into(),
            algorithm: SmtpDkimAlgorithm::Rsa,
        }
    }
}

/// DKIM signing algorithm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SmtpDkimAlgorithm {
    /// RSA-SHA256.
    #[default]
    Rsa,
    /// Ed25519-SHA256.
    Ed25519,
}

/// Resolves the effective port and implicit-TLS flag.
pub(crate) fn resolve_port_and_secure(config: &SmtpConfig) -> (u16, bool) {
    let secure = config.secure.unwrap_or(config.port == Some(465));
    let port = config.port.unwrap_or(if secure { 465 } else { 587 });
    (port, secure)
}

/// Effective TLS mode for the SMTP connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SmtpSecurityMode {
    /// Plaintext only.
    None,
    /// STARTTLS when the server advertises it, plaintext otherwise.
    Opportunistic,
    /// STARTTLS required.
    Required,
    /// Implicit TLS from the first byte.
    Wrapper,
}

/// Resolves the TLS mode, with implicit TLS taking precedence.
pub(crate) fn resolve_security_mode(config: &SmtpConfig, secure: bool) -> SmtpSecurityMode {
    if secure {
        SmtpSecurityMode::Wrapper
    } else if config.ignore_tls == Some(true) {
        SmtpSecurityMode::None
    } else if config.require_tls == Some(true) {
        SmtpSecurityMode::Required
    } else {
        SmtpSecurityMode::Opportunistic
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_starttls_on_port_587() {
        let config = SmtpConfig::new("from@example.com", "smtp.example.com");
        assert_eq!(resolve_port_and_secure(&config), (587, false));
        assert_eq!(
            resolve_security_mode(&config, false),
            SmtpSecurityMode::Opportunistic
        );
    }

    #[test]
    fn infers_implicit_tls_from_port_465() {
        let config = SmtpConfig {
            port: Some(465),
            ..SmtpConfig::new("from@example.com", "smtp.example.com")
        };
        assert_eq!(resolve_port_and_secure(&config), (465, true));
        assert_eq!(
            resolve_security_mode(&config, true),
            SmtpSecurityMode::Wrapper
        );
    }

    #[test]
    fn defaults_to_port_465_when_secure_is_true() {
        let config = SmtpConfig {
            secure: Some(true),
            ..SmtpConfig::new("from@example.com", "smtp.example.com")
        };
        assert_eq!(resolve_port_and_secure(&config), (465, true));
    }

    #[test]
    fn preserves_explicit_secure_false_with_port_465() {
        let config = SmtpConfig {
            secure: Some(false),
            port: Some(465),
            ..SmtpConfig::new("from@example.com", "smtp.example.com")
        };
        assert_eq!(resolve_port_and_secure(&config), (465, false));
        assert_eq!(
            resolve_security_mode(&config, false),
            SmtpSecurityMode::Opportunistic
        );
    }

    #[test]
    fn security_mode_precedence_matches_nodemailer_intent() {
        let ignore = SmtpConfig {
            ignore_tls: Some(true),
            ..SmtpConfig::new("from@example.com", "smtp.example.com")
        };
        assert_eq!(
            resolve_security_mode(&ignore, false),
            SmtpSecurityMode::None
        );

        let require = SmtpConfig {
            require_tls: Some(true),
            ..SmtpConfig::new("from@example.com", "smtp.example.com")
        };
        assert_eq!(
            resolve_security_mode(&require, false),
            SmtpSecurityMode::Required
        );

        let both = SmtpConfig {
            ignore_tls: Some(true),
            require_tls: Some(true),
            ..SmtpConfig::new("from@example.com", "smtp.example.com")
        };
        assert_eq!(resolve_security_mode(&both, false), SmtpSecurityMode::None);
        assert_eq!(
            resolve_security_mode(&both, true),
            SmtpSecurityMode::Wrapper
        );
    }
}
