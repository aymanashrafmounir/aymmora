use super::{ALBUMATY, is_albumaty, link_id, metadata, page_artwork, public_html, selector};
use scraper::Html;
use serde::Serialize;
use worker::Url;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackDetails {
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) album: String,
    pub(crate) url: String,
    pub(crate) artwork_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) artist_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) album_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) duration: Option<u32>,
}

pub(crate) async fn track_page(id: &str) -> Result<Option<Html>, ()> {
    let url = Url::parse(&format!("{ALBUMATY}/song/{id}.html")).map_err(|_| ())?;
    Ok(public_html(url)
        .await?
        .map(|page| Html::parse_document(&page)))
}

pub(crate) async fn track_details(id: &str) -> Result<Option<TrackDetails>, ()> {
    let Some(document) = track_page(id).await? else {
        return Ok(None);
    };
    let Some(audio) = document
        .select(&selector("audio[src]"))
        .next()
        .and_then(|element| element.value().attr("src"))
        .and_then(|src| Url::parse(src).ok())
        .filter(|url| is_albumaty(url) && url.path().to_ascii_lowercase().ends_with(".mp3"))
    else {
        return Ok(None);
    };
    let breadcrumbs = selector(".breadcrumb a[href]");
    let collection_id = |prefix| {
        document
            .select(&breadcrumbs)
            .find_map(|link| link_id(&link, prefix))
    };
    Ok(Some(TrackDetails {
        title: metadata(&document, "og:audio:title"),
        artist: metadata(&document, "og:audio:artist"),
        album: metadata(&document, "og:audio:album"),
        url: audio.into(),
        artwork_url: song_artwork(&document),
        artist_id: collection_id("/singer/"),
        album_id: collection_id("/album/"),
        duration: document
            .select(&selector("meta[itemprop='duration']"))
            .find_map(|node| media_duration(node.attr("content")?)),
    }))
}

pub(crate) fn song_artwork(document: &Html) -> Option<String> {
    page_artwork(document, ".singerblock img[src]")
}

fn media_duration(value: &str) -> Option<u32> {
    let value = value.strip_prefix("PT")?.strip_suffix('S')?;
    let (minutes, seconds) = value.split_once('M').unwrap_or(("0", value));
    minutes
        .parse::<u32>()
        .ok()?
        .checked_mul(60)?
        .checked_add(seconds.parse().ok()?)
}
