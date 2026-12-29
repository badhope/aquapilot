//! Local user accounts: registration validation, Argon2id password hashing and
//! opaque bearer session tokens. Raw passwords and raw session tokens are never
//! persisted or logged; only PHC password hashes and SHA-256 token digests are
//! stored in SQLite.

use std::time::{SystemTime, UNIX_EPOCH};

use argon2::password_hash::SaltString;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::http::StatusCode;
use email_address::{EmailAddress, Options};
use rand_core::{OsRng, RngCore};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::error::{ApiError, FieldError};
use crate::store::UserRecord;

/// Session lifetime: 30 days. Sessions are opaque random bearers; only their
/// SHA-256 digest is stored so a database leak does not expose live sessions.
pub const SESSION_TTL_SECONDS: i64 = 30 * 24 * 60 * 60;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
}

#[derive(Debug, Clone)]
pub struct ValidRegister {
    pub username: String,
    pub email: String,
    pub password: String,
}

pub fn validate_register(request: RegisterRequest) -> Result<ValidRegister, ApiError> {
    let username = request.username.trim().to_owned();
    let email = request.email.trim().to_ascii_lowercase();
    let password = request.password;
    let mut errors = Vec::new();
    let username_len = username.chars().count();
    if !(3..=32).contains(&username_len) {
        errors.push(FieldError {
            field: "username".to_owned(),
            code: "out_of_range".to_owned(),
            detail: "账号名需为 3–32 个字符".to_owned(),
        });
    } else if !username
        .chars()
        .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.'))
    {
        errors.push(FieldError {
            field: "username".to_owned(),
            code: "invalid_format".to_owned(),
            detail: "账号名只能包含中文、字母、数字、下划线、短横线或点".to_owned(),
        });
    }
    if email.is_empty() || email.len() > 254 || !valid_email(&email) {
        errors.push(FieldError {
            field: "email".to_owned(),
            code: "invalid_format".to_owned(),
            detail: "请输入有效的邮箱地址".to_owned(),
        });
    }
    let password_len = password.chars().count();
    if !(8..=128).contains(&password_len) {
        errors.push(FieldError {
            field: "password".to_owned(),
            code: "out_of_range".to_owned(),
            detail: "密码需为 8–128 个字符".to_owned(),
        });
    }
    if !errors.is_empty() {
        return Err(ApiError::invalid_request(errors));
    }
    Ok(ValidRegister {
        username,
        email,
        password,
    })
}

pub fn validate_login(request: LoginRequest) -> Result<(String, String), ApiError> {
    let identifier = request.identifier.trim().to_owned();
    if identifier.is_empty() || request.password.is_empty() {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "identifier".to_owned(),
            code: "required".to_owned(),
            detail: "请输入账号名/邮箱和密码".to_owned(),
        }]));
    }
    if identifier.len() > 254 || request.password.chars().count() > 128 {
        return Err(ApiError::invalid_request(vec![FieldError {
            field: "identifier".to_owned(),
            code: "out_of_range".to_owned(),
            detail: "账号名/邮箱或密码长度超出限制".to_owned(),
        }]));
    }
    Ok((identifier, request.password))
}

/// RFC 5321/5322-style mailbox validation via `email_address`: requires a
/// dotted domain (TLD), forbids domain literals and display text, enforces
/// local-part/domain/subdomain length limits, and rejects whitespace/control
/// characters that would be ambiguous in the single-line login/register form.
fn valid_email(email: &str) -> bool {
    if email.len() > 254
        || email
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return false;
    }
    let options = Options::default()
        .with_required_tld()
        .without_domain_literal()
        .without_display_text();
    EmailAddress::parse_with_options(email, options).is_ok()
}

pub fn hash_password(password: &str) -> Result<String, ApiError> {
    // Use password-hash's standard PHC salt generator backed by the OS RNG
    // instead of hand-feeding UUID bytes into encode_b64.
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| {
            tracing::error!(error = %error, "argon2 password hashing failed");
            ApiError::internal("PASSWORD_HASH_FAILED", "could not hash password")
        })
}

pub fn verify_password(password: &str, encoded_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(encoded_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// Generate a fresh opaque session token. The raw token is returned to the
/// caller once; persistence stores only its SHA-256 digest.
pub fn new_session_token() -> (String, String) {
    // 32 random bytes from the OS CSPRNG (256 bits of entropy), rendered as hex.
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let raw = format!("aqs_{}", hex::encode(bytes));
    let digest = session_token_hash(&raw);
    (raw, digest)
}

pub fn session_token_hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or_default()
}

pub fn public_user(user: &UserRecord) -> Value {
    json!({
        "id": user.id,
        "username": user.username,
        "email": user.email,
        "role": user.role,
        "email_verified": user.email_verified,
        "created_at": user.created_at,
        "last_login_at": user.last_login_at,
    })
}

pub fn invalid_credentials() -> ApiError {
    let mut error = ApiError::new(
        StatusCode::UNAUTHORIZED,
        "INVALID_CREDENTIALS",
        "Invalid credentials",
        "账号名/邮箱或密码不正确",
    );
    error.instance = "urn:aquapilot:auth".to_owned();
    error
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_registration_fields() {
        let ok = validate_register(RegisterRequest {
            username: " 小明_01 ".to_owned(),
            email: " User@Example.COM ".to_owned(),
            password: "password123".to_owned(),
        })
        .expect("valid");
        assert_eq!(ok.username, "小明_01");
        assert_eq!(ok.email, "user@example.com");

        let bad = validate_register(RegisterRequest {
            username: "a b".to_owned(),
            email: "not-an-email".to_owned(),
            password: "short".to_owned(),
        })
        .expect_err("invalid");
        assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(bad.errors.len(), 3);
    }

    #[test]
    fn email_validation_uses_strict_mailbox_rules() {
        for valid in [
            "user@example.com",
            "user.name+tag@sub.example.co.uk",
            "a@b.co",
        ] {
            assert!(valid_email(valid), "{valid} should be valid");
        }
        for invalid in [
            "not-an-email",
            "user@localhost",
            "user@example",
            "user@example..com",
            "user@-example.com",
            "user@example-.com",
            "user@@example.com",
            "user name@example.com",
            "Name <user@example.com>",
            "user@[127.0.0.1]",
            "user@example.com\n",
            ".user@example.com",
            "user..name@example.com",
        ] {
            assert!(!valid_email(invalid), "{invalid} should be invalid");
        }
        let long_local = format!("{}@example.com", "a".repeat(65));
        assert!(!valid_email(&long_local));
    }

    #[test]
    fn password_hash_round_trip_and_rejects_wrong_password() {
        let hash = hash_password("correct horse battery staple").expect("hash");
        let second = hash_password("correct horse battery staple").expect("second hash");
        assert!(hash.starts_with("$argon2"));
        assert_ne!(
            hash, second,
            "fresh random salt must produce distinct PHC hashes"
        );
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(verify_password("correct horse battery staple", &second));
        assert!(!verify_password("wrong password", &hash));
        assert!(!verify_password("anything", "not-a-phc-string"));
    }

    #[test]
    fn session_token_is_opaque_and_hashes_to_a_stable_digest() {
        let (first, digest_one) = new_session_token();
        let (second, digest_two) = new_session_token();
        assert!(first.starts_with("aqs_"));
        assert_ne!(first, second);
        assert_eq!(digest_one, session_token_hash(&first));
        assert_ne!(digest_one, digest_two);
        assert_eq!(digest_one.len(), 64);
    }
}
