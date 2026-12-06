use crate::albumaty::{CatalogLink, Track};
use crate::collections::rank_collections;
use crate::search_query::search_page;
use serde::Serialize;
use std::collections::HashSet;

const MAX_RESULTS: usize = 600;

#[derive(Serialize)]
pub(super) struct SearchResults {
    tracks: Vec<Track>,
    total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    collections: Option<CollectionMatches>,
}

#[derive(Serialize)]
struct CollectionMatches {
    artists: Vec<CatalogLink>,
    albums: Vec<CatalogLink>,
    unavailable: bool,
}

pub(super) async fn search(query: &str, include_collections: bool) -> Result<SearchResults, ()> {
    let (mut page, query) = search_page(query).await?;
    page.songs.sort_by_key(|track| query.rank(&track.title));
    let mut seen = HashSet::new();
    page.songs.retain(|track| seen.insert(track.id.clone()));
    let total = page.songs.len();
    page.songs.truncate(MAX_RESULTS);

    let collections = if include_collections {
        rank_collections(&mut page, &query);
        Some(CollectionMatches {
            artists: page.artists,
            albums: page.albums,
            unavailable: false,
        })
    } else {
        None
    };
    Ok(SearchResults {
        tracks: page.songs,
        total,
        collections,
    })
}
