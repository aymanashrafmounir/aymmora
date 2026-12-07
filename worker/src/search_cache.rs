use crate::albumaty::CollectionKind;
use crate::search::search;
use crate::search_query::SearchQuery;
use crate::{problem, upstream_requests};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;
use worker::{Cache, Date, Delay, Env, Response, Result, Url};

const MAX_ENTRIES: usize = 64;
const FOUND_SECONDS: u64 = 300;
const MISS_SECONDS: u64 = 30;

struct Entry {
    result: Rc<Value>,
    expires: u64,
}

thread_local! {
    static ENTRIES: RefCell<HashMap<String, Entry>> = RefCell::default();
    static IN_FLIGHT: RefCell<HashSet<String>> = RefCell::default();
}

struct SearchGuard<'a>(&'a str);

impl<'a> SearchGuard<'a> {
    fn claim(key: &'a str) -> Option<Self> {
        IN_FLIGHT
            .with_borrow_mut(|keys| keys.insert(key.to_owned()))
            .then(|| Self(key))
    }
}

impl Drop for SearchGuard<'_> {
    fn drop(&mut self) {
        IN_FLIGHT.with_borrow_mut(|keys| keys.remove(self.0));
    }
}

pub(super) enum View {
    Songs { include_collections: bool },
    Collections(CollectionKind),
}

impl View {
    fn respond(self, result: &Value) -> Result<Response> {
        match self {
            Self::Songs {
                include_collections: true,
            } => Response::from_json(result),
            Self::Songs {
                include_collections: false,
            } => Response::from_json(
                &json!({ "tracks": result["tracks"], "total": result["total"] }),
            ),
            Self::Collections(kind) => {
                let key = match kind {
                    CollectionKind::Artist => "artists",
                    CollectionKind::Album => "albums",
                };
                Response::from_json(&json!({ "items": result["collections"][key] }))
            }
        }
    }
}

pub(super) async fn handle(url: &Url, env: &Env, input: &str, view: View) -> Result<Response> {
    let query = SearchQuery::new(input);
    if query.key().is_empty() {
        let empty = json!({
            "tracks": [], "total": 0,
            "collections": { "artists": [], "albums": [], "unavailable": false }
        });
        return measured(view.respond(&empty)?, "empty", 0);
    }
    let mut cache_url = url.clone();
    cache_url.set_path("/_cache/albumaty-search/v1");
    cache_url.set_query(None);
    cache_url.query_pairs_mut().append_pair("q", query.key());
    let key = cache_url.as_str();
    if let Some(result) = cached(key) {
        return measured(view.respond(&result)?, "hit", 0);
    }
    let cache = Cache::default();
    if let Ok(Some(mut response)) = cache.get(key, false).await
        && let Ok(result) = response.json::<Value>().await
    {
        return measured(view.respond(&result)?, "hit", 0);
    }
    if let Some(result) = cached(key) {
        return measured(view.respond(&result)?, "hit", 0);
    }
    let Some(_guard) = SearchGuard::claim(key) else {
        // Each request waits on its own timer. Worker fetch promises belong to the initiating request.
        for _ in 0..40 {
            Delay::from(Duration::from_millis(150)).await;
            if let Some(result) = cached(key) {
                return measured(view.respond(&result)?, "shared", 0);
            }
            if !IN_FLIGHT.with_borrow(|keys| keys.contains(key)) {
                break;
            }
        }
        return measured(
            problem(503, "Albumaty search is temporarily unavailable")?,
            "shared",
            0,
        );
    };
    if !env
        .rate_limiter("CATALOG_MISS_LIMIT")?
        .limit("catalog".to_owned())
        .await?
        .success
    {
        return measured(
            problem(429, "Online search limit reached. Try again shortly.")?,
            "limited",
            0,
        );
    }
    let Ok(results) = search(query).await else {
        return measured(
            problem(502, "Albumaty search is temporarily unavailable")?,
            "miss",
            1,
        );
    };
    let ttl = if results.is_empty() {
        MISS_SECONDS
    } else {
        FOUND_SECONDS
    };
    let result = Rc::new(serde_json::to_value(results)?);
    let now = Date::now().as_millis();
    ENTRIES.with_borrow_mut(|entries| {
        entries.retain(|_, entry| entry.expires > now);
        if entries.len() == MAX_ENTRIES
            && let Some(oldest) = entries
                .iter()
                .min_by_key(|(_, entry)| entry.expires)
                .map(|(key, _)| key.clone())
        {
            entries.remove(&oldest);
        }
        entries.insert(
            key.to_owned(),
            Entry {
                result: Rc::clone(&result),
                expires: now + ttl * 1000,
            },
        );
    });
    let mut public = Response::from_json(result.as_ref())?;
    public
        .headers_mut()
        .set("Cache-Control", &format!("public, max-age={ttl}"))?;
    let _ = cache.put(key, public).await;
    measured(view.respond(&result)?, "miss", 1)
}

fn cached(key: &str) -> Option<Rc<Value>> {
    ENTRIES.with_borrow(|entries| {
        entries
            .get(key)
            .filter(|entry| entry.expires > Date::now().as_millis())
            .map(|entry| Rc::clone(&entry.result))
    })
}

fn measured(mut response: Response, state: &str, upstream: usize) -> Result<Response> {
    response.headers_mut().set("X-Aymmora-Cache", state)?;
    upstream_requests(response, upstream)
}
