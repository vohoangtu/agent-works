//! CN-52: Studio has one user, the owner, who signs in with a password. Each sign-in gets a
//! random session key that the browser sends as `Authorization: Bearer`; Studio keeps only its
//! SHA-256. Until a password is set, the access token Studio wrote at its first start stands in
//! for it, and is the setup code that sets the first password.

use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior::Immediate, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{
    Studio,
    error::{Error, Result},
    store::now,
};

const MIN_PASSWORD: usize = 8;
const MAX_PASSWORD: usize = 128;
const SESSION_DAYS: i64 = 30;
/// Wrong passwords in a row before Studio stops checking for [`LOCKOUT`].
const MAX_FAILURES: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub password: String,
}

/// The first password, set from the sign-in screen with the setup code.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupPassword {
    pub setup_code: String,
    pub password: String,
}

/// A new password, set by the signed-in owner.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangePassword {
    /// Needed once a password is set.
    #[serde(default)]
    pub current: Option<String>,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthState {
    pub password_set: bool,
}

#[derive(Debug, Serialize)]
pub struct Session {
    pub token: String,
}

/// Wrong passwords in a row, and when the last one came.
#[derive(Default)]
pub(crate) struct Failures(Mutex<(u32, Option<Instant>)>);

impl Failures {
    fn check(&self) -> Result<()> {
        let mut state = self.0.lock().expect("failures lock");
        match *state {
            (count, Some(last)) if count >= MAX_FAILURES && last.elapsed() < LOCKOUT => {
                Err(Error::TooManyAttempts)
            }
            (count, _) if count >= MAX_FAILURES => {
                *state = (0, None);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn record(&self, passed: bool) {
        let mut state = self.0.lock().expect("failures lock");
        *state = if passed {
            (0, None)
        } else {
            (state.0 + 1, Some(Instant::now()))
        };
    }
}

fn key_hash(key: &str) -> Vec<u8> {
    Sha256::digest(key.as_bytes()).to_vec()
}

/// Sessions created before this have expired.
fn expiry() -> String {
    (Utc::now() - chrono::Duration::days(SESSION_DAYS))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn password_hash(db: &Connection) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT value FROM settings WHERE key = 'password'",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

fn verify(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

fn check_new(password: &str) -> Result<()> {
    let count = password.chars().count();
    if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&count) || password.contains('\0') {
        return Err(Error::invalid(format!(
            "Mật khẩu cần từ {MIN_PASSWORD} đến {MAX_PASSWORD} ký tự."
        )));
    }
    Ok(())
}

/// Stores a new password hash and signs every browser out, then signs this one in.
fn store_password(db: &Connection, password: &str) -> Result<Session> {
    // A v4 UUID is 122 random bits from the system's generator, enough for a salt.
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|error| Error::Internal(anyhow::anyhow!("{error}")))?;
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| Error::Internal(anyhow::anyhow!("{error}")))?
        .to_string();
    db.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES ('password', ?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![hash, now()],
    )?;
    db.execute("DELETE FROM sessions", [])?;
    new_session(db)
}

fn new_session(db: &Connection) -> Result<Session> {
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    db.execute("DELETE FROM sessions WHERE created_at <= ?1", [expiry()])?;
    db.execute(
        "INSERT INTO sessions (key_hash, created_at) VALUES (?1, ?2)",
        params![key_hash(&token), now()],
    )?;
    Ok(Session { token })
}

impl Studio {
    pub(crate) fn auth_state(&self) -> Result<AuthState> {
        Ok(AuthState {
            password_set: password_hash(&self.db()?)?.is_some(),
        })
    }

    fn is_access_token(&self, key: &str) -> bool {
        bool::from(self.0.token.as_bytes().ct_eq(key.as_bytes()))
    }

    /// The key a browser sent is a live session, or the access token while no password is set.
    pub(crate) fn valid_key(&self, key: &str) -> Result<bool> {
        let db = self.db()?;
        let session: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE key_hash = ?1 AND created_at > ?2)",
            params![key_hash(key), expiry()],
            |row| row.get(0),
        )?;
        Ok(session || (self.is_access_token(key) && password_hash(&db)?.is_none()))
    }

    pub(crate) fn login(&self, login: Login) -> Result<Session> {
        self.0.failures.check()?;
        let db = self.db()?;
        let hash = password_hash(&db)?.ok_or(Error::Unauthorized(
            "Studio chưa có mật khẩu. Hãy đặt mật khẩu trước.",
        ))?;
        let passed = verify(&hash, &login.password);
        self.0.failures.record(passed);
        if !passed {
            return Err(Error::Unauthorized("Mật khẩu không đúng."));
        }
        new_session(&db)
    }

    /// Sets the first password with the setup code, from the sign-in screen.
    pub(crate) fn setup_password(&self, setup: SetupPassword) -> Result<Session> {
        check_new(&setup.password)?;
        self.0.failures.check()?;
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        if password_hash(&txn)?.is_some() {
            return Err(Error::Conflict("Studio đã có mật khẩu. Hãy đăng nhập."));
        }
        let passed = self.is_access_token(setup.setup_code.trim());
        self.0.failures.record(passed);
        if !passed {
            return Err(Error::Unauthorized("Mã cài đặt không đúng."));
        }
        let session = store_password(&txn, &setup.password)?;
        txn.commit()?;
        Ok(session)
    }

    /// Sets a new password for the signed-in owner. Every other browser is signed out.
    pub(crate) fn change_password(&self, change: ChangePassword) -> Result<Session> {
        check_new(&change.password)?;
        self.0.failures.check()?;
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        if let Some(hash) = password_hash(&txn)? {
            let passed = verify(&hash, change.current.as_deref().unwrap_or_default());
            self.0.failures.record(passed);
            if !passed {
                return Err(Error::invalid("Mật khẩu hiện tại không đúng."));
            }
        }
        let session = store_password(&txn, &change.password)?;
        txn.commit()?;
        Ok(session)
    }

    pub(crate) fn logout(&self, key: &str) -> Result<()> {
        self.db()?
            .execute("DELETE FROM sessions WHERE key_hash = ?1", [key_hash(key)])?;
        Ok(())
    }
}
