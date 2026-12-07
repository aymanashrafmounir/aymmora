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
    collections: CollectionMatches,
}

#[derive(Serialize)]
struct CollectionMatches {
    artists: Vec<CatalogLink>,
    albums: Vec<CatalogLink>,
    unavailable: bool,
}

impl SearchResults {
    pub(super) fn is_empty(&self) -> bool {
        self.tracks.is_empty()
            && self.collections.artists.is_empty()
            && self.collections.albums.is_empty()
    }
}

pub(super) async fn search(query: crate::search_query::SearchQuery) -> Result<SearchResults, ()> {
    let (mut page, query) = search_page(query).await?;
    page.songs.sort_by_key(|track| query.rank(&track.title));
    let mut seen = HashSet::new();
    page.songs.retain(|track| seen.insert(track.id.clone()));
    let total = page.songs.len();
    page.songs.truncate(MAX_RESULTS);

    rank_collections(&mut page, &query);
    let collections = CollectionMatches {
        artists: page.artists,
        albums: page.albums,
        unavailable: false,
    };
    Ok(SearchResults {
        tracks: page.songs,
        total,
        collections,
    })
}
