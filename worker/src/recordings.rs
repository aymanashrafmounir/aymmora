use crate::albumaty::{TrackDetails, metadata, public_html, selector, track_details, valid_id};
use crate::search_query::match_key;
use crate::{problem, upstream_requests};
use scraper::Html;
use serde::Serialize;
use worker::{Response, Result, Url};

const ESM3: &str = "https://www.esm3.com";
const TAMALLY_MBID: &str = "recording:musicbrainz:7d95729c-ad51-4371-a90c-dca0dcc88dcb";
const BLINDING_LIGHTS_MBID: &str = "recording:musicbrainz:1a67e215-a19e-40c9-9b12-732de134bf5f";

#[derive(Serialize)]
struct Source {
    url: String,
    label: &'static str,
    duration: Option<u32>,
}

#[derive(Serialize)]
struct Recording {
    #[serde(flatten)]
    metadata: TrackDetails,
    sources: Vec<Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    youtube: Option<&'static str>,
}

#[derive(Serialize)]
struct OfficialVideo {
    youtube: &'static str,
}

pub(super) async fn resolve(url: &Url) -> Result<Response> {
    let id = url
        .query_pairs()
        .find(|(key, _)| key == "id")
        .map(|(_, value)| value);
    if id.as_deref() == Some(BLINDING_LIGHTS_MBID) {
        return upstream_requests(
            Response::from_json(&OfficialVideo {
                youtube: "fHI8X4OXluQ",
            })?,
            0,
        );
    }
    let Some(albumaty_id) = url
        .query_pairs()
        .find(|(key, _)| key == "albumaty")
        .map(|(_, value)| value)
        .filter(|value| valid_id(value))
    else {
        return problem(400, "Missing recording reference");
    };
    if !id.is_some_and(|id| {
        id == format!("recording:albumaty-{albumaty_id}")
            || (id == TAMALLY_MBID && albumaty_id == "4063")
    }) {
        return problem(400, "Recording reference does not match the catalog");
    }
    let youtube = (albumaty_id == "4063").then_some("jt4n_lu_7Ck");
    let mut requests = 1;
    let response = match track_details(&albumaty_id).await {
        Ok(Some(metadata)) => {
            let mut sources = Vec::new();
            if let Some(esm3_id) =
                known_esm3_recording(&albumaty_id).filter(|_| metadata.duration.is_some())
            {
                requests += 1;
                sources
                    .extend(esm3_source(&format!("{ESM3}/song-{esm3_id}.html"), &metadata).await);
            }
            sources.push(Source {
                url: metadata.url.clone(),
                label: "Albumaty",
                duration: metadata.duration,
            });
            Response::from_json(&Recording {
                metadata,
                sources,
                youtube,
            })
        }
        _ if youtube.is_some() => Response::from_json(&OfficialVideo {
            youtube: youtube.unwrap_or_default(),
        }),
        Ok(None) => problem(404, "Albumaty has not published a playable recording"),
        Err(()) => problem(502, "Recording metadata is temporarily unavailable"),
    }?;
    upstream_requests(response, requests)
}

fn known_esm3_recording(id: &str) -> Option<&'static str> {
    match id {
        "4063" => Some("2639"),
        "16938" => Some("277916"),
        _ => None,
    }
}

async fn esm3_source(url: &str, track: &TrackDetails) -> Option<Source> {
    let html = public_html(Url::parse(url).ok()?).await.ok()??;
    let document = Html::parse_document(&html);
    let title = metadata(&document, "og:title");
    let title = title.trim().trim_end_matches("MP3").trim();
    let title = title.strip_prefix("تحميل اغنية ").unwrap_or(title);
    let (name, artist) = title.rsplit_once(" - ")?;
    let (expected_title, expected_artist) = match url {
        "https://www.esm3.com/song-277916.html" if track.artist == "شيرين" => {
            ("كلام عينيه", "شيرين عبد الوهاب")
        }
        _ => (track.title.as_str(), track.artist.as_str()),
    };
    if match_key(name) != match_key(expected_title)
        || match_key(artist) != match_key(expected_artist)
    {
        return None;
    }
    let duration = document
        .select(&selector(".meta-item"))
        .find_map(|element| {
            let value = element.text().collect::<String>();
            let value = value.trim().strip_prefix("المدة")?.trim();
            let (minutes, seconds) = value.trim_start_matches(':').trim().split_once(':')?;
            Some(
                minutes
                    .trim()
                    .parse::<u32>()
                    .ok()?
                    .checked_mul(60)?
                    .checked_add(seconds.split_whitespace().next()?.parse().ok()?)?,
            )
        })?;
    if duration.abs_diff(track.duration?) > 12 {
        return None;
    }
    let url = document
        .select(&selector("audio[src]"))
        .next()?
        .attr("src")?;
    let url = Url::parse(url).ok()?;
    (url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| host.ends_with(".esm3.com"))
        && url.path().starts_with("/music/")
        && url.path().ends_with(".mp3"))
    .then(|| Source {
        url: url.into(),
        label: "Esm3",
        duration: Some(duration),
    })
}
