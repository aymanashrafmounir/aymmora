use crate::account_types::{
    AccountCommand, AccountRequest, Credentials, LibraryUpdate, LogoutTarget,
};
use crate::problem;
use futures_util::StreamExt;
use serde::de::DeserializeOwned;
use serde_json::json;
use worker::{Env, Method, Request, RequestInit, Response, Result, Url, console_error};

const ACCOUNT: &str = "/api/account";
const BODY_LIMIT: usize = 256 * 1024;

pub(crate) fn dev_origin(url: &Url, origin: &str) -> bool {
    matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
        && matches!(origin, "http://127.0.0.1:41731" | "http://localhost:41731")
}

pub(crate) async fn handle(req: Request, env: &Env, url: &Url) -> Result<Response> {
    match route(req, env, url).await {
        Ok(response) => Ok(response),
        Err(error) => {
            console_error!("Account API operation failed: {}", error);
            problem(503, "Account service is temporarily unavailable")
        }
    }
}

async fn route(mut req: Request, env: &Env, url: &Url) -> Result<Response> {
    let method = req.method();
    let path = url.path();
    if method == Method::Options {
        if req
            .headers()
            .get("Origin")?
            .is_some_and(|origin| dev_origin(url, &origin))
        {
            let mut response = Response::empty()?.with_status(204);
            let headers = response.headers_mut();
            headers.set("Access-Control-Allow-Methods", "GET, POST, PUT")?;
            headers.set("Access-Control-Allow-Headers", "Content-Type")?;
            return Ok(response);
        }
        return problem(403, "Origin not allowed");
    }
    if method != Method::Get
        && !req.headers().get("Origin")?.is_some_and(|origin| {
            origin == url.origin().ascii_serialization() || dev_origin(url, &origin)
        })
    {
        return problem(403, "Origin not allowed");
    }

    let secure = url.scheme() == "https";
    let (username, request) = match (method, path) {
        (Method::Post, "/api/account/demo") => {
            let Some(submission) = body(&mut req, 2048).await? else {
                return problem(400, "Enter a valid email address for the demo request");
            };
            return crate::demo_requests::send(submission, env, req.headers()).await;
        }
        (Method::Post, "/api/account/login") => {
            let Some(credentials) = body::<Credentials>(&mut req, 2048).await? else {
                return problem(400, "Enter a username and password");
            };
            let username = credentials.username.trim().to_ascii_lowercase();
            let password = credentials.password;
            if !valid_username(&username) || !(12..=256).contains(&password.len()) {
                return problem(
                    400,
                    "Use a 3–32 character username and a password of at least 12 characters",
                );
            }
            let limiter = env.rate_limiter("ACCOUNT_AUTH_LIMIT")?;
            let ip = req
                .headers()
                .get("CF-Connecting-IP")?
                .unwrap_or_else(|| "local".into());
            if !limiter.limit(format!("ip:{ip}")).await?.success
                || !limiter.limit(format!("user:{username}")).await?.success
            {
                return problem(429, "Too many attempts. Try again in a minute");
            }
            (username, AccountRequest::Login { password })
        }
        (Method::Get, ACCOUNT) => {
            let Some((username, token)) = session(&req)? else {
                return Response::from_json(&json!({ "username": null }));
            };
            (username, AccountRequest::Read { token })
        }
        (Method::Put, "/api/account/library") => {
            let Some((username, token)) = session(&req)? else {
                return problem(401, "Sign in to continue");
            };
            let Some(update) = body::<LibraryUpdate>(&mut req, BODY_LIMIT).await? else {
                return problem(400, "Invalid library or library size limit reached");
            };
            if update.username != username {
                return problem(401, "Your signed-in account changed");
            }
            if !update.library.valid() || update.revision < 0 {
                return problem(400, "Invalid library or library size limit reached");
            }
            (username, AccountRequest::Save { token, update })
        }
        (Method::Post, "/api/account/logout") => {
            let Some((username, token)) = session(&req)? else {
                return Response::from_json(&json!({ "username": null }));
            };
            if !body::<LogoutTarget>(&mut req, 2048)
                .await?
                .is_some_and(|target| target.username == username)
            {
                return problem(401, "Your signed-in account changed");
            }
            (username, AccountRequest::Logout { token })
        }
        _ => return problem(404, "Endpoint not found"),
    };

    let stub = env.durable_object("ACCOUNTS")?.get_by_name(&username)?;
    let body = serde_json::to_string(&AccountCommand {
        username,
        secure,
        request,
    })?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_body(Some(body.into()));
    let response = stub
        .fetch_with_request(Request::new_with_init("https://account.internal/", &init)?)
        .await?;
    let headers = response.headers().clone();
    Ok(response.with_headers(headers))
}

fn session(req: &Request) -> Result<Option<(String, String)>> {
    let Some(cookies) = req.headers().get("Cookie")? else {
        return Ok(None);
    };
    Ok(cookies
        .split(';')
        .find_map(|item| item.trim().strip_prefix("sonora_session="))
        .and_then(|value| value.split_once('.'))
        .filter(|(username, token)| {
            valid_username(username)
                && token.len() == 64
                && token.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(|(username, token)| (username.to_owned(), token.to_owned())))
}

fn valid_username(username: &str) -> bool {
    (3..=32).contains(&username.len())
        && username.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

async fn body<T: DeserializeOwned>(req: &mut Request, limit: usize) -> Result<Option<T>> {
    if !req.headers().get("Content-Type")?.is_some_and(|header| {
        header
            .split(';')
            .next()
            .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
    }) {
        return Ok(None);
    }
    let mut result = Vec::new();
    let mut chunks = req.stream()?;
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk?;
        if result.len() + chunk.len() > limit {
            return Ok(None);
        }
        result.extend(chunk);
    }
    Ok(serde_json::from_slice(&result).ok())
}
