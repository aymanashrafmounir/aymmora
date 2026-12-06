use crate::account_types::{AccountCommand, AccountRequest, LibraryUpdate, SavedLibrary};
use crate::password::{hash_password, hash_token, hex, random_bytes, verify_password};
use crate::problem;
use serde::Deserialize;
use serde_json::json;
use std::cell::Cell;
use worker::{
    DurableObject, Env, Request, Response, Result, SqlStorage, State, durable_object, js_sys,
};

const SESSION_SECONDS: i64 = 90 * 24 * 60 * 60;
const RENEW_AFTER_SECONDS: i64 = 7 * 24 * 60 * 60;
const COOKIE: &str = "sonora_session";

#[derive(Deserialize)]
struct PasswordRecord {
    salt: String,
    digest: String,
}

#[derive(Deserialize)]
struct LibraryRecord {
    revision: i64,
    library: String,
}

#[derive(Deserialize)]
struct SessionRecord {
    expires: i64,
}

#[durable_object]
pub struct SonoraAccount {
    state: State,
    initialized: Cell<bool>,
}

impl DurableObject for SonoraAccount {
    fn new(state: State, _env: Env) -> Self {
        Self {
            state,
            initialized: Cell::new(false),
        }
    }

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        let account: AccountCommand = request.json().await?;
        let sql = self.state.storage().sql();
        if !self.initialized.get() {
            create_tables(&sql)?;
            self.initialized.set(true);
        }
        let username = &account.username;
        match account.request {
            AccountRequest::Register { password } => {
                if password_record(&sql)?.is_some() {
                    return problem(409, "This username is already in use");
                }
                let salt = hex(&random_bytes::<16>()?);
                let digest = hash_password(&password, &salt)?;
                let library = serde_json::to_string(&SavedLibrary::default())?;
                sql.exec(
                    "INSERT INTO account (id, salt, digest, library) VALUES (1, ?, ?, ?)",
                    vec![salt.into(), digest.into(), library.into()],
                )?;
                start_session(&sql, username, account.secure, 201)
            }
            AccountRequest::Login { password } => {
                let record = password_record(&sql)?;
                let (salt, digest) = record.as_ref().map_or(
                    (
                        "00000000000000000000000000000000",
                        "0000000000000000000000000000000000000000000000000000000000000000",
                    ),
                    |row| (row.salt.as_str(), row.digest.as_str()),
                );
                if !verify_password(&password, salt, digest)? || record.is_none() {
                    return problem(401, "Username or password is incorrect");
                }
                start_session(&sql, username, account.secure, 200)
            }
            AccountRequest::Read { token } => {
                authenticated(&sql, username, &token, account.secure, || {
                    read_library(&sql, username)
                })
            }
            AccountRequest::Save { token, update } => {
                authenticated(&sql, username, &token, account.secure, || {
                    save_library(&sql, update)
                })
            }
            AccountRequest::Logout { token } => {
                sql.exec(
                    "DELETE FROM sessions WHERE digest = ?",
                    vec![hash_token(&token).into()],
                )?;
                with_cookie(
                    Response::from_json(&json!({ "username": null }))?,
                    "",
                    0,
                    account.secure,
                )
            }
        }
    }
}

fn create_tables(sql: &SqlStorage) -> Result<()> {
    sql.exec(
        "CREATE TABLE IF NOT EXISTS account (
            id INTEGER PRIMARY KEY CHECK(id = 1), salt TEXT NOT NULL, digest TEXT NOT NULL,
            library TEXT NOT NULL, revision INTEGER NOT NULL DEFAULT 0
        )",
        None,
    )?;
    sql.exec(
        "CREATE TABLE IF NOT EXISTS sessions (digest TEXT PRIMARY KEY, expires INTEGER NOT NULL)",
        None,
    )?;
    Ok(())
}

fn password_record(sql: &SqlStorage) -> Result<Option<PasswordRecord>> {
    sql.exec("SELECT salt, digest FROM account WHERE id = 1", None)?
        .next::<PasswordRecord>()
        .next()
        .transpose()
}

fn now() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

fn authenticated(
    sql: &SqlStorage,
    username: &str,
    token: &str,
    secure: bool,
    respond: impl FnOnce() -> Result<Response>,
) -> Result<Response> {
    let timestamp = now();
    let digest = hash_token(token);
    let session = sql
        .exec(
            "SELECT expires FROM sessions WHERE digest = ? AND expires > ?",
            vec![digest.as_str().into(), timestamp.into()],
        )?
        .next::<SessionRecord>()
        .next()
        .transpose()?;
    let Some(session) = session else {
        return problem(401, "Sign in to continue");
    };
    let response = respond()?;
    if session.expires - timestamp > SESSION_SECONDS - RENEW_AFTER_SECONDS {
        return Ok(response);
    }
    sql.exec(
        "UPDATE sessions SET expires = ? WHERE digest = ?",
        vec![(timestamp + SESSION_SECONDS).into(), digest.into()],
    )?;
    session_cookie(response, username, token, secure)
}

fn start_session(sql: &SqlStorage, username: &str, secure: bool, status: u16) -> Result<Response> {
    let token = hex(&random_bytes::<32>()?);
    let now = now();
    sql.exec(
        "DELETE FROM sessions WHERE expires <= ? OR digest IN (
            SELECT digest FROM sessions ORDER BY expires DESC LIMIT -1 OFFSET 19
        )",
        vec![now.into()],
    )?;
    sql.exec(
        "INSERT INTO sessions (digest, expires) VALUES (?, ?)",
        vec![hash_token(&token).into(), (now + SESSION_SECONDS).into()],
    )?;
    session_cookie(
        read_library(sql, username)?.with_status(status),
        username,
        &token,
        secure,
    )
}

fn session_cookie(
    response: Response,
    username: &str,
    token: &str,
    secure: bool,
) -> Result<Response> {
    with_cookie(
        response,
        &format!("{username}.{token}"),
        SESSION_SECONDS,
        secure,
    )
}

fn with_cookie(
    mut response: Response,
    value: &str,
    max_age: i64,
    secure: bool,
) -> Result<Response> {
    let security = if secure { "; Secure" } else { "" };
    response.headers_mut().set(
        "Set-Cookie",
        &format!("{COOKIE}={value}; Path=/api/account; Max-Age={max_age}; HttpOnly; SameSite=Strict{security}"),
    )?;
    Ok(response)
}

fn read_library(sql: &SqlStorage, username: &str) -> Result<Response> {
    let row: LibraryRecord = sql
        .exec("SELECT revision, library FROM account WHERE id = 1", None)?
        .one()?;
    let library: SavedLibrary = serde_json::from_str(&row.library)?;
    Response::from_json(
        &json!({ "username": username, "revision": row.revision, "library": library }),
    )
}

fn save_library(sql: &SqlStorage, update: LibraryUpdate) -> Result<Response> {
    let library = serde_json::to_string(&update.library)?;
    let row = sql.exec(
        "UPDATE account SET library = ?, revision = revision + 1 WHERE id = 1 AND revision = ? RETURNING revision",
        vec![library.into(), update.revision.into()],
    )?.next::<serde_json::Value>().next().transpose()?;
    match row {
        Some(revision) => Response::from_json(&revision),
        None => problem(409, "Your library changed on another device"),
    }
}
