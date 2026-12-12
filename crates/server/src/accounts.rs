//! Accounts, password hashing and ratings, backed by SQLite.
//!
//! Passwords are hashed with Argon2id and never stored or logged in clear.
//! Sessions are plain random tokens: the server keeps only the token string,
//! and clients replay it on later connections.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

/// Every new account starts here.
pub const START_RATING: u32 = 1200;
const K_FACTOR: f64 = 32.0;
const MIN_PASSWORD: usize = 6;
const MAX_NAME: usize = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub name: String,
    pub rating: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    BadName,
    BadPassword,
    NameTaken,
    UnknownAccount,
    WrongPassword,
    Internal,
}

impl AuthError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::BadName => {
                "Usernames need 3-24 characters: letters, digits, dashes or underscores."
            }
            Self::BadPassword => "Passwords need at least 6 characters.",
            Self::NameTaken => "That username is already taken.",
            Self::UnknownAccount => "No account with that username.",
            Self::WrongPassword => "That password is not correct.",
            Self::Internal => "The account database is unavailable.",
        }
    }
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for AuthError {}

/// How many rating points `rating` moves after a game against `opponent`,
/// where `score` is 1.0 for a win, 0.5 for a draw and 0.0 for a loss.
pub fn elo_delta(rating: u32, opponent: u32, score: f64) -> i64 {
    let expected = 1.0 / (1.0 + 10f64.powf((f64::from(opponent) - f64::from(rating)) / 400.0));
    (K_FACTOR * (score - expected)).round() as i64
}

pub fn valid_name(name: &str) -> bool {
    let count = name.chars().count();
    (3..=MAX_NAME).contains(&count)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

pub struct Accounts {
    connection: Mutex<Connection>,
}

impl Accounts {
    /// Open (or create) the account database at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AuthError> {
        let connection = Connection::open(path).map_err(|_| AuthError::Internal)?;
        Self::from_connection(connection)
    }

    /// An ephemeral database, used by tests and by `app(rooms)`.
    pub fn in_memory() -> Result<Self, AuthError> {
        let connection = Connection::open_in_memory().map_err(|_| AuthError::Internal)?;
        Self::from_connection(connection)
    }

    fn from_connection(connection: Connection) -> Result<Self, AuthError> {
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA foreign_keys = ON;
                 CREATE TABLE IF NOT EXISTS accounts (
                     id         INTEGER PRIMARY KEY,
                     name       TEXT NOT NULL,
                     name_key   TEXT NOT NULL UNIQUE,
                     password   TEXT NOT NULL,
                     rating     INTEGER NOT NULL DEFAULT 1200,
                     created_at INTEGER NOT NULL
                 );
                 CREATE TABLE IF NOT EXISTS sessions (
                     token      TEXT PRIMARY KEY,
                     account_id INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
                     created_at INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS sessions_by_account
                     ON sessions(account_id);",
            )
            .map_err(|_| AuthError::Internal)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn register(&self, name: &str, password: &str) -> Result<Account, AuthError> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(AuthError::BadName);
        }
        if password.chars().count() < MIN_PASSWORD {
            return Err(AuthError::BadPassword);
        }
        let name_key = name.to_lowercase();
        let hash = hash_password(password)?;
        let mut connection = self.connection.lock().map_err(|_| AuthError::Internal)?;
        let transaction = connection.transaction().map_err(|_| AuthError::Internal)?;
        let taken: Option<i64> = transaction
            .query_row(
                "SELECT id FROM accounts WHERE name_key = ?1",
                params![name_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| AuthError::Internal)?;
        if taken.is_some() {
            return Err(AuthError::NameTaken);
        }
        transaction
            .execute(
                "INSERT INTO accounts (name, name_key, password, rating, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![name, name_key, hash, START_RATING, now()],
            )
            .map_err(|_| AuthError::Internal)?;
        let id = transaction.last_insert_rowid();
        transaction.commit().map_err(|_| AuthError::Internal)?;
        Ok(Account {
            id,
            name: name.to_string(),
            rating: START_RATING,
        })
    }

    pub fn login(&self, name: &str, password: &str) -> Result<Account, AuthError> {
        let name_key = name.trim().to_lowercase();
        let connection = self.connection.lock().map_err(|_| AuthError::Internal)?;
        let row: Option<(i64, String, String, u32)> = connection
            .query_row(
                "SELECT id, name, password, rating FROM accounts WHERE name_key = ?1",
                params![name_key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|_| AuthError::Internal)?;
        let Some((id, name, hash, rating)) = row else {
            return Err(AuthError::UnknownAccount);
        };
        let parsed = PasswordHash::new(&hash).map_err(|_| AuthError::Internal)?;
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .map_err(|_| AuthError::WrongPassword)?;
        Ok(Account { id, name, rating })
    }

    /// Create a session token for a signed-in account.
    pub fn issue_token(&self, account_id: i64) -> Result<String, AuthError> {
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let connection = self.connection.lock().map_err(|_| AuthError::Internal)?;
        connection
            .execute(
                "INSERT INTO sessions (token, account_id, created_at) VALUES (?1, ?2, ?3)",
                params![token, account_id, now()],
            )
            .map_err(|_| AuthError::Internal)?;
        Ok(token)
    }

    /// Resolve a replayed token to its account, if the session still exists.
    pub fn account_for_token(&self, token: &str) -> Result<Option<Account>, AuthError> {
        let connection = self.connection.lock().map_err(|_| AuthError::Internal)?;
        connection
            .query_row(
                "SELECT a.id, a.name, a.rating
                 FROM sessions s JOIN accounts a ON a.id = s.account_id
                 WHERE s.token = ?1",
                params![token],
                |row| {
                    Ok(Account {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        rating: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(|_| AuthError::Internal)
    }

    pub fn revoke_token(&self, token: &str) -> Result<(), AuthError> {
        let connection = self.connection.lock().map_err(|_| AuthError::Internal)?;
        connection
            .execute("DELETE FROM sessions WHERE token = ?1", params![token])
            .map_err(|_| AuthError::Internal)?;
        Ok(())
    }

    pub fn set_rating(&self, account_id: i64, rating: u32) -> Result<(), AuthError> {
        let connection = self.connection.lock().map_err(|_| AuthError::Internal)?;
        connection
            .execute(
                "UPDATE accounts SET rating = ?1 WHERE id = ?2",
                params![rating, account_id],
            )
            .map_err(|_| AuthError::Internal)?;
        Ok(())
    }
}

fn hash_password(password: &str) -> Result<String, AuthError> {
    let mut salt = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt);
    let salt = SaltString::encode_b64(&salt).map_err(|_| AuthError::Internal)?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|_| AuthError::Internal)?
        .to_string())
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_login_and_token_round_trip() {
        let accounts = Accounts::in_memory().unwrap();
        let account = accounts.register("Nefertiti", "hunter22").unwrap();
        assert_eq!(account.rating, START_RATING);
        assert_eq!(accounts.login("nefertiti", "hunter22").unwrap(), account);
        assert_eq!(
            accounts.login("Nefertiti", "wrong-pass").unwrap_err(),
            AuthError::WrongPassword
        );

        let token = accounts.issue_token(account.id).unwrap();
        assert_eq!(
            accounts.account_for_token(&token).unwrap(),
            Some(account.clone())
        );
        accounts.revoke_token(&token).unwrap();
        assert_eq!(accounts.account_for_token(&token).unwrap(), None);
    }

    #[test]
    fn names_and_passwords_are_validated() {
        let accounts = Accounts::in_memory().unwrap();
        assert_eq!(
            accounts.register("ab", "hunter22").unwrap_err(),
            AuthError::BadName
        );
        assert_eq!(
            accounts.register("bad name", "hunter22").unwrap_err(),
            AuthError::BadName
        );
        assert_eq!(
            accounts.register("Nefertiti", "short").unwrap_err(),
            AuthError::BadPassword
        );
        accounts.register("Nefertiti", "hunter22").unwrap();
        assert_eq!(
            accounts.register("NEFERTITI", "hunter22").unwrap_err(),
            AuthError::NameTaken
        );
    }

    #[test]
    fn ratings_follow_elo() {
        assert!(elo_delta(1200, 1200, 1.0) > 0);
        assert!(elo_delta(1200, 1200, 0.0) < 0);
        assert_eq!(elo_delta(1200, 1200, 0.5), 0);
        // Beating a much stronger opponent is worth more than beating a weaker one.
        assert!(elo_delta(1200, 1800, 1.0) > elo_delta(1200, 900, 1.0));
    }

    #[test]
    fn ratings_persist() {
        let accounts = Accounts::in_memory().unwrap();
        let account = accounts.register("Nefertiti", "hunter22").unwrap();
        accounts.set_rating(account.id, 1250).unwrap();
        assert_eq!(
            accounts.login("Nefertiti", "hunter22").unwrap().rating,
            1250
        );
    }
}
