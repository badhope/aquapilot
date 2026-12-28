//! Optional bearer-token auth, role checks and a tiny per-subject rate limiter.
//!
//! Auth is off by default for a single-user local install. When
//! `AQUAPILOT_TOKENS=token:viewer,...` or `AQUAPILOT_API_TOKEN=...` is set,
//! mutating endpoints require a matching bearer token. A local install can keep
//! the UI tokenless only while auth is disabled; the API and UI use the same
//! process.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use axum::http::{header, HeaderMap, StatusCode};
use governor::clock::DefaultClock;
use governor::state::keyed::DefaultKeyedStateStore;
use governor::{Quota, RateLimiter};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::error::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Viewer = 0,
    Operator = 1,
    Admin = 2,
}

impl Role {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "viewer" | "read" => Some(Self::Viewer),
            "operator" | "write" => Some(Self::Operator),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Operator => "operator",
            Self::Admin => "admin",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    /// Audit subject shown to operators (role only, no token material).
    pub subject: String,
    /// Rate-limit key: stable per token, so two operator tokens do not share a bucket.
    pub rate_subject: String,
    pub role: Role,
}

type KeyedRateLimiter = RateLimiter<String, DefaultKeyedStateStore<String>, DefaultClock>;

#[derive(Clone)]
pub struct Security {
    tokens: Arc<Vec<([u8; 32], Role)>>,
    rate_limit_per_minute: u32,
    rate_limiter: Option<Arc<KeyedRateLimiter>>,
    rate_checks: Arc<AtomicU64>,
    accounts_enabled: bool,
    guest_read: bool,
    registration_enabled: bool,
}

fn build_rate_limiter(rate_limit_per_minute: u32) -> Option<Arc<KeyedRateLimiter>> {
    NonZeroU32::new(rate_limit_per_minute)
        .map(|limit| Arc::new(KeyedRateLimiter::keyed(Quota::per_minute(limit))))
}

impl Security {
    pub fn from_env() -> Self {
        let mut tokens = Vec::new();
        if let Ok(raw) = std::env::var("AQUAPILOT_TOKENS") {
            for entry in raw.split(',').filter(|entry| !entry.trim().is_empty()) {
                let mut parts = entry.splitn(2, ':');
                let token = parts.next().unwrap_or_default().trim();
                let role = parts.next().and_then(Role::parse).unwrap_or(Role::Viewer);
                if !token.is_empty() {
                    tokens.push((hash_token(token), role));
                }
            }
        }
        if let Ok(token) = std::env::var("AQUAPILOT_API_TOKEN") {
            if !token.trim().is_empty() {
                tokens.push((hash_token(token.trim()), Role::Admin));
            }
        }
        let rate_limit_per_minute = std::env::var("AQUAPILOT_RATE_LIMIT_PER_MIN")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(30);
        let accounts_enabled = env_flag("AQUAPILOT_ACCOUNTS", false);
        let guest_read = accounts_enabled && env_flag("AQUAPILOT_GUEST_READ", false);
        // Registration is open by default when accounts are enabled; an explicit
        // false/0 value closes it without requiring a code change.
        let registration_enabled =
            accounts_enabled && env_flag("AQUAPILOT_REGISTRATION_ENABLED", true);
        Self {
            tokens: Arc::new(tokens),
            rate_limit_per_minute,
            rate_limiter: build_rate_limiter(rate_limit_per_minute),
            rate_checks: Arc::new(AtomicU64::new(0)),
            accounts_enabled,
            guest_read,
            registration_enabled,
        }
    }

    pub fn with_tokens(tokens: &[(&str, Role)], rate_limit_per_minute: u32) -> Self {
        let tokens = tokens
            .iter()
            .map(|(token, role)| (hash_token(token), *role))
            .collect();
        Self {
            tokens: Arc::new(tokens),
            rate_limit_per_minute,
            rate_limiter: build_rate_limiter(rate_limit_per_minute),
            rate_checks: Arc::new(AtomicU64::new(0)),
            accounts_enabled: false,
            guest_read: false,
            registration_enabled: false,
        }
    }

    /// Enable local user accounts (register/login/session tokens) on top of the
    /// optional static env tokens. Used by tests and by explicit configuration.
    pub fn with_accounts(
        tokens: &[(&str, Role)],
        rate_limit_per_minute: u32,
        guest_read: bool,
        registration_enabled: bool,
    ) -> Self {
        let mut security = Self::with_tokens(tokens, rate_limit_per_minute);
        security.accounts_enabled = true;
        security.guest_read = guest_read;
        security.registration_enabled = registration_enabled;
        security
    }

    pub fn enabled(&self) -> bool {
        !self.tokens.is_empty() || self.accounts_enabled
    }

    pub fn accounts_enabled(&self) -> bool {
        self.accounts_enabled
    }

    pub fn guest_read(&self) -> bool {
        self.guest_read
    }

    pub fn registration_enabled(&self) -> bool {
        self.registration_enabled
    }

    /// Constant-time token lookup over the stored SHA-256 digests. Every
    /// configured token is compared (no early exit) so lookup time does not
    /// reveal token prefix/position information.
    fn find_role(&self, digest: &[u8; 32]) -> Option<Role> {
        let mut matched = None;
        for (stored, role) in self.tokens.iter() {
            if bool::from(stored.ct_eq(digest)) {
                matched = Some(*role);
            }
        }
        matched
    }

    /// Role of the bearer token in `headers`, or `None` when auth is disabled,
    /// the header is missing/malformed, or the token is unknown. The public
    /// `/api/auth-required` probe uses this so the web console only renders
    /// the actions the presented token can actually perform.
    pub fn role_of(&self, headers: &HeaderMap) -> Option<Role> {
        if !self.enabled() {
            return None;
        }
        let header = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
        let (scheme, token) = header.split_once(' ')?;
        if !scheme.eq_ignore_ascii_case("bearer") {
            return None;
        }
        let token = token.trim();
        if token.is_empty() {
            return None;
        }
        self.find_role(&hash_token(token))
    }

    pub fn authorize(&self, headers: &HeaderMap, required: Role) -> Result<AuthContext, ApiError> {
        if !self.enabled() {
            return Ok(AuthContext {
                subject: "local-dev".to_owned(),
                rate_subject: "local-dev".to_owned(),
                role: Role::Admin,
            });
        }
        let header = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| unauthorized("missing bearer token"))?;
        let (scheme, token) = header
            .split_once(' ')
            .ok_or_else(|| unauthorized("Authorization must be Bearer <token>"))?;
        if !scheme.eq_ignore_ascii_case("bearer") {
            return Err(unauthorized("Authorization must be Bearer <token>"));
        }
        let token = token.trim();
        if token.is_empty() {
            return Err(unauthorized("empty bearer token"));
        }
        let fingerprint = hash_token(token);
        let role = self
            .find_role(&fingerprint)
            .ok_or_else(|| unauthorized("unknown bearer token"))?;
        if role < required {
            return Err(role_forbidden(required, role));
        }
        let fingerprint_hex = hex::encode(fingerprint);
        Ok(AuthContext {
            subject: format!("token:{}#{}", role.as_str(), &fingerprint_hex[..8]),
            rate_subject: format!("token:{}", &fingerprint_hex[..12]),
            role,
        })
    }

    /// Per-subject GCRA rate limiter from `governor`. A value of 0 disables the
    /// limiter. Stale keys are pruned periodically so arbitrary login
    /// identifiers cannot grow the limiter state without bound.
    pub fn check_rate(&self, subject: &str) -> Result<(), ApiError> {
        let Some(limiter) = &self.rate_limiter else {
            return Ok(());
        };
        match limiter.check_key(&subject.to_owned()) {
            Ok(()) => {
                let checks = self.rate_checks.fetch_add(1, Ordering::Relaxed);
                if checks.is_multiple_of(512) {
                    limiter.retain_recent();
                }
                Ok(())
            }
            Err(rejection) => {
                let wait = rejection.wait_time_from(Instant::now());
                let retry_after = wait.as_millis().div_ceil(1000).max(1) as u64;
                let mut error = ApiError::new(
                    StatusCode::TOO_MANY_REQUESTS,
                    "RATE_LIMITED",
                    "Rate limit exceeded",
                    format!(
                        "subject exceeded {} requests per minute; retry after {} s",
                        self.rate_limit_per_minute, retry_after
                    ),
                );
                error.retry_after = Some(retry_after);
                Err(error)
            }
        }
    }
}

pub(crate) fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let header = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = header.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

pub(crate) fn role_forbidden(required: Role, role: Role) -> ApiError {
    let mut error = ApiError::new(
        StatusCode::FORBIDDEN,
        "ROLE_FORBIDDEN",
        "Insufficient role",
        format!(
            "requires {} role; token has {}",
            required.as_str(),
            role.as_str()
        ),
    );
    error.instance = "urn:aquapilot:auth".to_owned();
    error
}

pub(crate) fn unauthorized(detail: &str) -> ApiError {
    let mut error = ApiError::new(
        StatusCode::UNAUTHORIZED,
        "UNAUTHORIZED",
        "Authentication required",
        detail,
    );
    error.instance = "urn:aquapilot:auth".to_owned();
    error.www_authenticate = Some("Bearer realm=\"aquapilot\"");
    error
}

fn env_flag(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => true,
            "0" | "false" | "no" | "off" => false,
            _ => default,
        },
        Err(_) => default,
    }
}

fn hash_token(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn bearer(token: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {token}")).expect("header"),
        );
        headers
    }

    #[test]
    fn roles_are_enforced_and_missing_token_is_401() {
        let security = Security::with_tokens(
            &[
                ("read", Role::Viewer),
                ("ops", Role::Operator),
                ("root", Role::Admin),
            ],
            0,
        );
        assert_eq!(
            security
                .authorize(&HeaderMap::new(), Role::Viewer)
                .unwrap_err()
                .status,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            security
                .authorize(&bearer("nope"), Role::Operator)
                .unwrap_err()
                .status,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            security
                .authorize(&bearer("read"), Role::Operator)
                .unwrap_err()
                .status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            security
                .authorize(&bearer("ops"), Role::Operator)
                .unwrap()
                .role,
            Role::Operator
        );
        assert_eq!(
            security
                .authorize(&bearer("root"), Role::Admin)
                .unwrap()
                .role,
            Role::Admin
        );
    }

    #[test]
    fn operator_tokens_do_not_share_one_rate_bucket() {
        let security =
            Security::with_tokens(&[("ops-a", Role::Operator), ("ops-b", Role::Operator)], 2);
        let a = security
            .authorize(&bearer("ops-a"), Role::Operator)
            .expect("ops-a");
        let b = security
            .authorize(&bearer("ops-b"), Role::Operator)
            .expect("ops-b");
        assert_ne!(a.rate_subject, b.rate_subject);
        security.check_rate(&a.rate_subject).expect("a1");
        security.check_rate(&a.rate_subject).expect("a2");
        assert!(security.check_rate(&a.rate_subject).is_err());
        security.check_rate(&b.rate_subject).expect("b1");
    }

    #[test]
    fn rate_limit_is_per_subject_and_has_retry_after() {
        let security = Security::with_tokens(&[("ops", Role::Operator)], 2);
        security.check_rate("ops").expect("first");
        security.check_rate("ops").expect("second");
        let error = security.check_rate("ops").expect_err("third");
        assert_eq!(error.status, StatusCode::TOO_MANY_REQUESTS);
        let retry_after = error.retry_after.expect("retry after");
        assert!((1..=60).contains(&retry_after), "retry_after={retry_after}");
        assert!(security.check_rate("other").is_ok());
        let disabled = Security::with_tokens(&[("ops", Role::Operator)], 0);
        for _ in 0..64 {
            disabled.check_rate("ops").expect("limiter disabled");
        }
    }
}
