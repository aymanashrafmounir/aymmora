use futures_util::StreamExt;
use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use worker::{Fetch, Url};

const ALBUMATY: &str = "https://www.albumaty.com";
const MAX_HTML_BYTES: usize = 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Track {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) artist_id: Option<String>,
    source_url: String,
    pub(super) artwork_url: Option<String>,
}

pub(super) async fn public_html(url: Url) -> std::result::Result<Option<String>, ()> {
    let mut response = Fetch::Url(url).send().await.map_err(|_| ())?;
    match response.status_code() {
        404 => return Ok(None),
        200 => (),
        _ => return Err(()),
    }
    let mut bytes = Vec::new();
    let mut body = response.stream().map_err(|_| ())?;
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|_| ())?;
        if bytes.len() + chunk.len() > MAX_HTML_BYTES {
            return Err(());
        }
        bytes.extend(chunk);
    }
    String::from_utf8(bytes).map(Some).map_err(|_| ())
}

#[derive(Default)]
pub(super) struct SearchPage {
    pub(super) songs: Vec<Track>,
    pub(super) artists: Vec<CatalogLink>,
    pub(super) albums: Vec<CatalogLink>,
}

#[derive(Serialize)]
pub(super) struct CatalogLink {
    pub(super) id: String,
    pub(super) title: String,
}

#[derive(Clone, Copy)]
pub(super) enum CollectionKind {
    Artist,
    Album,
}

impl CollectionKind {
    pub(super) fn from_segment(segment: &str) -> Option<Self> {
        match segment {
            "artist" => Some(Self::Artist),
            "album" => Some(Self::Album),
            _ => None,
        }
    }

    fn section(self) -> &'static str {
        match self {
            Self::Artist => "singer",
            Self::Album => "album",
        }
    }

    fn songs(self) -> &'static str {
        match self {
            Self::Artist => ".singer-songs li > a[href]",
            Self::Album => ".single-album li > a[href]",
        }
    }

    fn cover(self) -> &'static str {
        match self {
            Self::Artist => ".artist-card img[src]",
            Self::Album => ".single-album img[src]",
        }
    }
}

pub(super) async fn fetch_search_page(query: &str) -> std::result::Result<SearchPage, ()> {
    let mut url = Url::parse(&format!("{ALBUMATY}/search.php")).map_err(|_| ())?;
    url.query_pairs_mut().append_pair("q", query);
    let Some(page) = public_html(url).await? else {
        return Ok(SearchPage::default());
    };
    search_links(&page)
}

fn search_links(html: &str) -> std::result::Result<SearchPage, ()> {
    let document = Html::parse_document(html);
    if document.select(&selector(".search-block")).next().is_none() {
        return Err(());
    }
    let mut page = SearchPage::default();
    for link in document.select(&selector(".search-block li > a[href]")) {
        let label = link.text().collect::<String>().trim().to_owned();
        if label.is_empty() {
            continue;
        }
        if let Some(id) = link_id(&link, "/song/") {
            page.songs.push(make_track(id, label, "", None));
        } else if let Some(id) = link_id(&link, "/singer/") {
            page.artists.push(CatalogLink { id, title: label });
        } else if let Some(id) = link_id(&link, "/album/") {
            page.albums.push(CatalogLink { id, title: label });
        }
    }
    Ok(page)
}

pub(super) async fn collection_tracks(
    link: &CatalogLink,
    kind: CollectionKind,
) -> std::result::Result<Vec<Track>, ()> {
    let Some(document) = collection_page(&link.id, kind).await? else {
        return Ok(Vec::new());
    };
    let artist = match kind {
        CollectionKind::Artist => link.title.clone(),
        CollectionKind::Album => document
            .select(&selector(".breadcrumb a[href]"))
            .find(|link| link_id(link, "/singer/").is_some())
            .map(|link| link.text().collect::<String>().trim().to_owned())
            .unwrap_or_default(),
    };
    let mut tracks = collection_songs(&document, kind, &artist);
    if matches!(kind, CollectionKind::Artist) {
        for track in &mut tracks {
            track.artist_id = Some(link.id.clone());
        }
    }
    Ok(tracks)
}

pub(super) async fn collection_page(id: &str, kind: CollectionKind) -> Result<Option<Html>, ()> {
    let section = kind.section();
    let url = Url::parse(&format!("{ALBUMATY}/{section}/{id}.html")).map_err(|_| ())?;
    Ok(public_html(url)
        .await?
        .map(|page| Html::parse_document(&page)))
}

pub(super) fn collection_artwork(document: &Html, kind: CollectionKind) -> Option<String> {
    page_artwork(document, kind.cover())
}

pub(super) fn collection_songs(document: &Html, kind: CollectionKind, artist: &str) -> Vec<Track> {
    let artwork = collection_artwork(document, kind);
    document
        .select(&selector(kind.songs()))
        .filter_map(|link| {
            let id = link_id(&link, "/song/")?;
            let title = link.text().collect::<String>().trim().to_owned();
            (!title.is_empty()).then(|| make_track(id, title, artist, artwork.clone()))
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TrackDetails {
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) album: String,
    pub(super) url: String,
    pub(super) artwork_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) duration: Option<u32>,
}

pub(super) async fn track_page(id: &str) -> std::result::Result<Option<Html>, ()> {
    let url = Url::parse(&format!("{ALBUMATY}/song/{id}.html")).map_err(|_| ())?;
    Ok(public_html(url)
        .await?
        .map(|page| Html::parse_document(&page)))
}

pub(super) async fn track_details(id: &str) -> std::result::Result<Option<TrackDetails>, ()> {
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
    Ok(Some(TrackDetails {
        title: metadata(&document, "og:audio:title"),
        artist: metadata(&document, "og:audio:artist"),
        album: metadata(&document, "og:audio:album"),
        url: audio.into(),
        artwork_url: song_artwork(&document),
        duration: document
            .select(&selector("meta[itemprop='duration']"))
            .find_map(|node| media_duration(node.attr("content")?)),
    }))
}

pub(super) fn song_artwork(document: &Html) -> Option<String> {
    page_artwork(document, ".singerblock img[src]")
}

fn page_artwork(document: &Html, cover: &str) -> Option<String> {
    let open_graph = metadata(document, "og:image");
    std::iter::once(open_graph.as_str())
        .chain(
            document
                .select(&selector(cover))
                .filter_map(|img| img.value().attr("src")),
        )
        .find_map(uploaded_artwork)
}

pub(super) fn uploaded_artwork(source: &str) -> Option<String> {
    let url = Url::parse(ALBUMATY).ok()?.join(source).ok()?;
    (is_albumaty(&url)
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.path().starts_with("/uploads/"))
    .then(|| url.into())
}

pub(super) fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid Albumaty page selector")
}

pub(super) fn metadata(document: &Html, property: &str) -> String {
    document
        .select(&selector(&format!("meta[property='{property}']")))
        .next()
        .and_then(|meta| meta.value().attr("content"))
        .map(str::trim)
        .unwrap_or("")
        .to_owned()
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

pub(super) fn link_id(link: &ElementRef, prefix: &str) -> Option<String> {
    let href = link.value().attr("href")?;
    let base = Url::parse(ALBUMATY).ok()?;
    let url = base.join(href).ok().filter(is_albumaty)?;
    let id = url.path().strip_prefix(prefix)?.strip_suffix(".html")?;
    valid_id(id).then(|| id.to_owned())
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 10 && id.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_albumaty(url: &Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| host == "albumaty.com" || host.ends_with(".albumaty.com"))
}

fn make_track(id: String, title: String, artist: &str, artwork_url: Option<String>) -> Track {
    Track {
        source_url: format!("{ALBUMATY}/song/{id}.html"),
        id,
        title,
        artist: artist.to_owned(),
        artist_id: None,
        artwork_url,
    }
}
