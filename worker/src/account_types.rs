use crate::albumaty::{uploaded_artwork, valid_id};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SavedTrack {
    id: String,
    title: String,
    artist: String,
}

impl SavedTrack {
    fn valid(&self) -> bool {
        valid_id(&self.id) && valid_text(&self.title, 240) && valid_text(&self.artist, 160)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SavedPlaylist {
    id: String,
    name: String,
    tracks: Vec<SavedTrack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cover_url: Option<String>,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SavedLibrary {
    liked_tracks: Vec<SavedTrack>,
    playlists: Vec<SavedPlaylist>,
}

impl SavedLibrary {
    pub(crate) fn valid(&self) -> bool {
        self.liked_tracks.len() <= 1_000
            && self.liked_tracks.iter().all(SavedTrack::valid)
            && self.playlists.len() <= 100
            && self.playlists.iter().all(|playlist| {
                (1..=80).contains(&playlist.id.len())
                    && playlist
                        .id
                        .bytes()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
                    && !playlist.name.trim().is_empty()
                    && valid_text(&playlist.name, 120)
                    && playlist.cover_url.as_deref().is_none_or(|url| {
                        url.len() <= 1_024 && uploaded_artwork(url).as_deref() == Some(url)
                    })
                    && playlist.tracks.len() <= 600
                    && playlist.tracks.iter().all(SavedTrack::valid)
            })
    }
}

fn valid_text(text: &str, max: usize) -> bool {
    text.chars().count() <= max && !text.chars().any(char::is_control)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LibraryUpdate {
    pub(crate) username: String,
    pub(crate) revision: i64,
    pub(crate) library: SavedLibrary,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LogoutTarget {
    pub(crate) username: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Credentials {
    pub(crate) username: String,
    pub(crate) password: String,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(crate) enum AccountRequest {
    Register {
        password: String,
    },
    Login {
        password: String,
    },
    Read {
        token: String,
    },
    Save {
        token: String,
        update: LibraryUpdate,
    },
    Logout {
        token: String,
    },
}

#[derive(Deserialize, Serialize)]
pub(crate) struct AccountCommand {
    pub(crate) username: String,
    pub(crate) secure: bool,
    pub(crate) request: AccountRequest,
}
