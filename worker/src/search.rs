use crate::albumaty::{CatalogLink, CollectionKind, Track, collection_tracks, fetch_search_page};
use crate::collections::rank_collections;
use crate::search_query::{match_key, search_pages};
use futures_util::future::{join, join_all};
use serde::Serialize;
use std::collections::HashMap;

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
    let (mut page, normalized) = search_pages(query, |page| {
        !page.songs.is_empty() || !page.artists.is_empty() || !page.albums.is_empty()
    })
    .await?;
    let key = match_key(&normalized);
    rank_collections(&mut page, &key);

    let exact_artists = page
        .artists
        .iter()
        .any(|link| match_key(&link.title) == key);
    let exact_song = page
        .songs
        .iter()
        .any(|track| match_key(&track.title) == key);
    let artists = select_collections(&page.artists, &key, true);
    let albums = if exact_song || exact_artists {
        Vec::new()
    } else {
        select_collections(
            &page.albums,
            &key,
            page.songs.len() < 5 && artists.is_empty(),
        )
    };
    let (artist_pages, album_pages) = join(
        join_all(
            artists
                .into_iter()
                .map(|link| collection_tracks(link, CollectionKind::Artist)),
        ),
        join_all(
            albums
                .into_iter()
                .map(|link| collection_tracks(link, CollectionKind::Album)),
        ),
    )
    .await;
    let pages_failed = artist_pages
        .iter()
        .chain(&album_pages)
        .any(std::result::Result::is_err);
    let artist_tracks: Vec<_> = artist_pages
        .into_iter()
        .flatten()
        .flat_map(|tracks| {
            let limit = if exact_artists { usize::MAX } else { 12 };
            tracks.into_iter().take(limit)
        })
        .collect();
    let album_tracks: Vec<_> = album_pages.into_iter().flatten().flatten().collect();
    let album_artwork: HashMap<_, _> = album_tracks
        .iter()
        .filter_map(|track| {
            track
                .artwork_url
                .as_ref()
                .map(|url| (track.id.clone(), url.clone()))
        })
        .collect();
    let (exact_titles, other_titles): (Vec<_>, _) = page
        .songs
        .into_iter()
        .partition(|track| match_key(&track.title) == key);
    let mut ordered = exact_titles;
    if exact_artists && !artist_tracks.is_empty() {
        ordered.extend(artist_tracks);
    } else {
        ordered.extend(album_tracks);
        ordered.extend(other_titles);
        ordered.extend(artist_tracks);
    }
    if ordered.is_empty() && !pages_failed {
        ordered = compound_artist_search(&normalized).await;
    }
    if ordered.is_empty()
        && pages_failed
        && (!include_collections || (page.artists.is_empty() && page.albums.is_empty()))
    {
        return Err(());
    }
    let (tracks, total) = merge_search_results(ordered, &album_artwork);
    Ok(SearchResults {
        tracks,
        total,
        collections: include_collections.then_some(CollectionMatches {
            artists: page.artists,
            albums: page.albums,
            unavailable: pages_failed,
        }),
    })
}

fn select_collections<'a>(
    links: &'a [CatalogLink],
    query: &str,
    include_partial: bool,
) -> Vec<&'a CatalogLink> {
    let exact: Vec<_> = links
        .iter()
        .filter(|link| match_key(&link.title) == query)
        .take(3)
        .collect();
    if !exact.is_empty() || !include_partial || query.chars().count() < 3 {
        return exact;
    }
    links
        .iter()
        .filter(|link| match_key(&link.title).starts_with(query))
        .take(2)
        .collect()
}

async fn compound_artist_search(query: &str) -> Vec<Track> {
    let words: Vec<_> = query.split_whitespace().collect();
    if words.len() < 2
        || !query
            .chars()
            .any(|ch| matches!(ch, '\u{0600}'..='\u{06ff}'))
    {
        return Vec::new();
    }
    let edge_queries = [
        words[..2].join(" "),
        words[words.len() - 2..].join(" "),
        words[0].to_owned(),
        words[words.len() - 1].to_owned(),
    ];
    let mut seen = std::collections::HashSet::new();
    let discovery = join_all(
        edge_queries
            .iter()
            .filter(|edge| seen.insert(edge.as_str()))
            .map(|edge| fetch_search_page(edge)),
    )
    .await;
    let query = match_key(query);
    let mut candidates = Vec::new();
    for link in discovery
        .into_iter()
        .flatten()
        .flat_map(|page| page.artists)
    {
        let artist = match_key(&link.title);
        let remaining = query
            .strip_prefix(&artist)
            .and_then(|rest| rest.strip_prefix(' '))
            .or_else(|| {
                query
                    .strip_suffix(&artist)
                    .and_then(|rest| rest.strip_suffix(' '))
            });
        if let Some(title) = remaining.filter(|title| !title.is_empty())
            && !candidates
                .iter()
                .any(|(other, _): &(CatalogLink, &str)| other.id == link.id)
        {
            candidates.push((link, title));
        }
    }
    candidates.sort_by_key(|(link, _)| std::cmp::Reverse(link.title.split_whitespace().count()));
    let results = join_all(candidates.iter().take(2).map(|(artist, title)| async move {
        let mut tracks = collection_tracks(artist, CollectionKind::Artist)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|track| match_key(&track.title).contains(*title))
            .collect::<Vec<_>>();
        tracks.sort_by_key(|track| match_key(&track.title) != *title);
        tracks
    }))
    .await;
    results.into_iter().flatten().collect()
}

fn merge_search_results(
    ordered: Vec<Track>,
    album_artwork: &HashMap<String, String>,
) -> (Vec<Track>, usize) {
    let mut rows: Vec<Track> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();
    for mut track in ordered {
        if let Some(&index) = positions.get(&track.id) {
            let existing = &mut rows[index];
            if existing.artist.is_empty() {
                existing.artist = track.artist;
            }
            if existing.artwork_url.is_none() {
                existing.artwork_url = track.artwork_url;
            }
        } else {
            if let Some(cover) = album_artwork.get(&track.id) {
                track.artwork_url = Some(cover.clone());
            }
            positions.insert(track.id.clone(), rows.len());
            rows.push(track);
        }
    }
    let total = rows.len();
    rows.truncate(MAX_RESULTS);
    (rows, total)
}
