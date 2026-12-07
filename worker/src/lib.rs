mod account_api;
mod account_store;
mod account_types;
mod albumaty;
mod artist;
mod artwork;
mod collections;
mod demo_requests;
mod password;
mod recordings;
mod search;
mod search_cache;
mod search_query;

use albumaty::{track_details, valid_id};
use serde_json::json;
use worker::{Context, Env, Method, Request, Response, Result, event};

#[event(fetch)]
async fn main(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let url = req.url()?;
    let path = url.path();
    if !path.starts_with("/api/") {
        return env.assets("ASSETS")?.fetch_request(req).await;
    }

    let account_path = path == "/api/account" || path.starts_with("/api/account/");
    let origin = req.headers().get("Origin")?;
    let mut response = if account_path {
        account_api::handle(req, &env, &url).await?
    } else if req.method() != Method::Get {
        let mut response = problem(405, "Method not allowed")?;
        response.headers_mut().set("Allow", "GET")?;
        response
    } else if path == "/api/health" {
        Response::from_json(&json!({"status": "ok"}))?
    } else if path == "/api/recordings" {
        recordings::resolve(&url).await?
    } else if path == "/api/albumaty/collections" || path.starts_with("/api/albumaty/collections/")
    {
        collections::handle(&url, &env).await?
    } else if path == "/api/albumaty/search" {
        let query = url.query_pairs().find(|(key, _)| key == "q");
        let query = query.as_ref().map(|(_, query)| query.trim()).unwrap_or("");
        if query.is_empty() || query.chars().count() > 120 || query.chars().any(char::is_control) {
            problem(400, "Enter a song or artist name of up to 120 characters")?
        } else {
            let include_collections = url
                .query_pairs()
                .any(|(key, value)| key == "include" && value == "collections");
            search_cache::handle(
                &url,
                &env,
                query,
                search_cache::View::Songs {
                    include_collections,
                },
            )
            .await?
        }
    } else if let Some(key) = path.strip_prefix("/api/albumaty/artwork/") {
        artwork::handle(key).await?
    } else if let Some(id) = path
        .strip_prefix("/api/albumaty/tracks/")
        .filter(|id| valid_id(id))
    {
        match track_details(id).await {
            Ok(Some(track)) => Response::from_json(&track)?,
            Ok(None) => problem(
                404,
                "Albumaty has not published a playable MP3 for this track",
            )?,
            Err(()) => problem(502, "The Albumaty track page is temporarily unavailable")?,
        }
    } else {
        problem(404, "Endpoint not found")?
    };

    let cacheable_artwork =
        path.starts_with("/api/albumaty/artwork/") && matches!(response.status_code(), 302 | 404);
    let headers = response.headers_mut();
    headers.set(
        "Cache-Control",
        if cacheable_artwork {
            "public, max-age=1800"
        } else {
            "no-store"
        },
    )?;
    headers.set("Vary", "Origin")?;
    if let Some(origin) = origin.filter(|origin| account_api::dev_origin(&url, origin)) {
        headers.set("Access-Control-Allow-Origin", &origin)?;
        if account_path {
            headers.set("Access-Control-Allow-Credentials", "true")?;
        }
    }
    Ok(response)
}

fn problem(status: u16, message: &str) -> Result<Response> {
    Ok(Response::from_json(&json!({ "error": message }))?.with_status(status))
}

fn upstream_requests(mut response: Response, count: usize) -> Result<Response> {
    response
        .headers_mut()
        .set("X-Aymmora-Upstream-Requests", &count.to_string())?;
    Ok(response)
}
