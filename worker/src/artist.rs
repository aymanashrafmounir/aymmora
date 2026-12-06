use crate::albumaty::{
    CollectionKind, Track, collection_artwork, collection_page, collection_songs, link_id,
    selector, uploaded_artwork,
};
use scraper::ElementRef;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ArtistCatalog {
    pub(super) tracks: Vec<Track>,
    pub(super) albums: Vec<ArtistAlbum>,
    artwork_url: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ArtistAlbum {
    id: String,
    title: String,
    year: Option<u16>,
    artwork_url: Option<String>,
}

pub(super) async fn artist_catalog(id: &str) -> Result<Option<ArtistCatalog>, ()> {
    let kind = CollectionKind::Artist;
    let Some(document) = collection_page(id, kind).await? else {
        return Ok(None);
    };
    let Some(heading) = document.select(&selector(".artist-card h1")).next() else {
        return Err(());
    };
    let name = heading.text().collect::<String>();
    let mut tracks = collection_songs(&document, kind, name.trim());
    for track in &mut tracks {
        track.artist_id = Some(id.to_owned());
    }
    let mut seen = HashSet::new();
    let albums = document
        .select(&selector(".singer-albums li > a[href]"))
        .filter_map(album_card)
        .filter(|album| seen.insert(album.id.clone()))
        .collect();
    Ok(Some(ArtistCatalog {
        tracks,
        albums,
        artwork_url: collection_artwork(&document, kind),
    }))
}

fn album_card(link: ElementRef<'_>) -> Option<ArtistAlbum> {
    let id = link_id(&link, "/album/")?;
    let image = link.select(&selector("img")).next();
    let label = link
        .children()
        .filter_map(|node| node.value().as_text().map(|text| text.text.as_ref()))
        .collect::<String>();
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = label.strip_prefix("ألبوم ").unwrap_or(&label).trim();
    let title = if title.is_empty() {
        image.as_ref()?.value().attr("alt")?.trim()
    } else {
        title
    };
    if title.is_empty() {
        return None;
    }
    let year = link
        .select(&selector("small"))
        .next()
        .and_then(|year| year.text().collect::<String>().trim().parse::<u16>().ok())
        .filter(|year| *year >= 1900);
    Some(ArtistAlbum {
        id,
        title: title.to_owned(),
        year,
        artwork_url: image
            .and_then(|image| image.value().attr("src"))
            .and_then(uploaded_artwork),
    })
}
