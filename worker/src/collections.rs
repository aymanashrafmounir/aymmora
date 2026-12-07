use crate::albumaty::{CatalogLink, CollectionKind, SearchPage, collection_tracks, valid_id};
use crate::artist::artist_catalog;
use crate::problem;
use crate::search_cache::{self, View};
use crate::search_query::SearchQuery;
use serde_json::json;
use worker::{Env, Response, Result, Url};

pub(crate) async fn handle(url: &Url, env: &Env) -> Result<Response> {
    let endpoint = "/api/albumaty/collections";
    if url.path() == endpoint {
        let mut kind = None;
        let mut query = None;
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "kind" => kind = CollectionKind::from_segment(&value),
                "q" => query = Some(value.trim().to_owned()),
                _ => (),
            }
        }
        if let (Some(kind), Some(query)) = (
            kind,
            query.filter(|query| {
                !query.is_empty()
                    && query.chars().count() <= 120
                    && !query.chars().any(char::is_control)
            }),
        ) {
            return search_cache::handle(url, env, &query, View::Collections(kind)).await;
        }
        return problem(400, "Enter an artist or album name of up to 120 characters");
    }

    let route = url
        .path()
        .strip_prefix("/api/albumaty/collections/")
        .and_then(|path| path.split_once('/'))
        .and_then(|(kind, id)| CollectionKind::from_segment(kind).map(|kind| (kind, id)));
    let Some((kind, id)) = route.filter(|(_, id)| valid_id(id)) else {
        return problem(404, "Albumaty collection not found");
    };
    if matches!(kind, CollectionKind::Artist) {
        return match artist_catalog(id).await {
            Ok(Some(mut catalog)) if !catalog.albums.is_empty() || !catalog.tracks.is_empty() => {
                catalog.tracks.truncate(600);
                Response::from_json(&catalog)
            }
            Ok(_) => problem(404, "No playlists or tracks available for this artist"),
            Err(()) => problem(502, "Albumaty artist is temporarily unavailable"),
        };
    }
    let link = CatalogLink {
        id: id.to_owned(),
        title: String::new(),
    };
    match collection_tracks(&link, kind).await {
        Ok(mut tracks) if !tracks.is_empty() => {
            tracks.truncate(600);
            let artwork_url = tracks
                .first()
                .and_then(|track| track.artwork_url.as_deref());
            Response::from_json(&json!({ "tracks": tracks, "artworkUrl": artwork_url }))
        }
        Ok(_) => problem(404, "No tracks available in this Albumaty collection"),
        Err(()) => problem(502, "Albumaty collection is temporarily unavailable"),
    }
}

pub(super) fn rank_collections(page: &mut SearchPage, query: &SearchQuery) {
    for links in [&mut page.artists, &mut page.albums] {
        links.sort_by_key(|link| query.rank(&link.title));
        let mut seen = std::collections::HashSet::new();
        links.retain(|link| seen.insert(link.id.clone()));
        links.truncate(100);
    }
}
