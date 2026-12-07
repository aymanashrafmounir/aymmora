"""Build the portable metadata index using public Albumaty pages and verified MusicBrainz links."""

import json
import re
from concurrent.futures import ThreadPoolExecutor
from html.parser import HTMLParser
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, urlopen

ALBUMATY = "https://www.albumaty.com"
WORKER = "http://127.0.0.1:8787/api/albumaty/"
ROOT = Path(__file__).resolve().parents[1]

# MusicBrainz links depend on corroborating discographies, not on similar names.
ARTISTS = {
    "123": ("عمرو دياب", ["Amr Diab", "3amr diab"], "ba26c1ff-e5e2-42c2-b1d7-b6f82ebc37ac"),
    "121": ("شيرين عبد الوهاب", ["شيرين", "Sherine", "Shereen", "Sherine Abdel Wahab", "شيرين عبدالوهاب"], "0f1a5afe-2675-48e3-b1bb-907152cc1db8"),
    "127": ("عمرو مصطفي", ["عمرو مصطفى", "Amr Mostafa", "3amr mostafa"], ""),
    "144": ("محمد منير", ["Mohamed Mounir", "Mohamed Monir", "Mohammed Mounir", "Mo7amed Monir"], ""),
    "8": ("اصالة", ["أصالة نصري", "Asala", "Assala", "Assala Nasri"], ""),
    "307": ("كاظم الساهر", ["Kadim Al Sahir", "Kazem Al Saher", "Kadim Al-Sahir"], ""),
    "152": ("نانسي عجرم", ["Nancy Ajram", "Nancy 3ajram"], "c5fb9677-b013-4cd7-b89b-bb6e73ad851b"),
    "132": ("فيروز", ["Fairuz", "Fayrouz", "Fairouz"], ""),
    "1006": ("عبير نعمة", ["Abeer Nehme", "Abeer Neama", "3abeer Nehme"], ""),
    "13": ("انغام", ["أنغام", "Angham", "Angam"], ""),
    "206": ("محمد رمضان", ["Mohamed Ramadan", "Mo7amed Ramadan"], ""),
    "6": ("اليسا", ["إليسا", "Elissa", "Elisa"], ""),
    "102": ("رامي صبري", ["Ramy Sabry", "Rami Sabry", "Ramy Sabri", "Rami Sabri"], ""),
}

FULL_DIRECTORIES = {"102"}
SPOTIFY_ARTISTS = {"102": "5LtHZB7vU02HtNoOzNcVhc"}

TRACKS = {
    "4063": ("123", ["تملى معاك", "Tamally Maak", "Tamally Ma’ak"], 270, "7d95729c-ad51-4371-a90c-dca0dcc88dcb"),
    "16938": ("121", ["كلام عينيه", "Kalam Eineh", "Kalam Ayneih"], 237, ""),
    "13053": ("102", ["محبتش", "ما حبتش", "Mahabetsh"], 0, ""),
    "53298": ("102", ["Ayamy", "Ayami"], 0, ""),
    "28572": ("102", ["Ymken Kher", "Yemken Kheir"], 0, ""),
}


class ArtistLinks(HTMLParser):
    def __init__(self):
        super().__init__()
        self.artists = {}
        self.current = None

    def handle_starttag(self, tag, attrs):
        if tag != "a":
            return
        url = urlsplit(dict(attrs).get("href") or "")
        match = re.fullmatch(r"/singer/(\d{1,10})\.html", url.path)
        self.current = (match[1], []) if match and url.netloc in {"", "www.albumaty.com", "albumaty.com"} else None

    def handle_data(self, text):
        if self.current:
            self.current[1].append(text)

    def handle_endtag(self, tag):
        if tag != "a" or not self.current:
            return
        artist_id, parts = self.current
        name = " ".join("".join(parts).split())
        if name:
            self.artists[artist_id] = name
        self.current = None


def request(url):
    with urlopen(Request(url, headers={"User-Agent": "AymmoraCatalog/1.0 (personal metadata index)"}), timeout=25) as response:
        return response.read().decode("utf-8")


def endpoint(path):
    return json.loads(request(WORKER + path))


def page_artists(path):
    parser = ArtistLinks()
    try:
        parser.feed(request(ALBUMATY + path))
    except HTTPError as error:
        if error.code != 404:
            raise
    return parser.artists


def featured(artist_id, catalog):
    tracks = catalog["tracks"]
    if artist_id in FULL_DIRECTORIES:
        return tracks
    if artist_id == "123":
        hits = [track for track in tracks if track["title"].strip() == "نور العين"]
        for track in hits[:1]:
            TRACKS.setdefault(track["id"], ("123", ["Nour El Ain", "Noor Al Ain"], 0, ""))
    pinned = [track for track in tracks if track["id"] in TRACKS]
    return list({track["id"]: track for track in [*pinned, *tracks[:48]]}.values())


def artist_entry(key, name):
    title, aliases, musicbrainz = ARTISTS.get(key, (name, [], ""))
    external_ids = {"albumaty": key}
    if musicbrainz:
        external_ids["musicbrainz"] = musicbrainz
    if key in SPOTIFY_ARTISTS:
        external_ids["spotify"] = SPOTIFY_ARTISTS[key]
    return {"id": key, "artistId": f"artist:albumaty:{key}", "title": title,
            "aliases": aliases, "externalIds": external_ids}


def artist_directory(key, data):
    albums = data["albums"] if key in FULL_DIRECTORIES else data["albums"][:20]
    return {**data, "tracks": featured(key, data), "albums": albums}


def recording_metadata(key):
    _, aliases, duration, musicbrainz = TRACKS[key]
    return {"aliases": aliases, "duration": duration, "musicbrainzId": musicbrainz}


def attach_album_metadata(directories, album_catalogs):
    for directory in directories.values():
        memberships = {}
        for album in directory["albums"]:
            details = album_catalogs.get(album["id"], {})
            for track in details.get("tracks", []):
                memberships.setdefault(track["id"], []).append((album, details.get("artworkUrl")))
        for track in directory["tracks"]:
            albums = memberships.get(track["id"], [])
            if len(albums) != 1:
                continue
            album, cover = albums[0]
            track.update(album=album["title"], albumId=album["id"])
            if cover or album.get("artworkUrl"):
                track["artworkUrl"] = cover or album["artworkUrl"]


def load_album_metadata(album_id):
    try:
        return endpoint(f"collections/album/{album_id}")
    except HTTPError as error:
        if error.code == 404:
            return {}
        raise


def attach_track_credits(directories, credits):
    for directory in directories.values():
        for track in directory["tracks"]:
            details = credits.get(track["id"])
            if details is None:
                continue
            for key in ("album", "albumId", "artworkUrl", "duration"):
                if details.get(key):
                    track[key] = details[key]
            track["creditsChecked"] = True


def missing_credits(directories):
    return list(dict.fromkeys(
        track["id"] for directory in directories.values() for track in directory["tracks"]
        if not track.get("albumId")
    ))


def load_track_credits(track_id):
    try:
        return endpoint(f"tracks/{track_id}")
    except HTTPError as error:
        if error.code == 404:
            return None
        raise


def build():
    with ThreadPoolExecutor(max_workers=5) as pool:
        names = {}
        for result in pool.map(page_artists, ["/", "/n/", "/cat/1.html", "/cat/2.html", "/cat/3.html", "/cat/4.html"]):
            names.update(result)
        for query in ("عمرو", "شيرين", "فيروز", "أنغام"):
            data = endpoint("collections?" + urlencode({"kind": "artist", "q": query}))
            names.update((row["id"], row["title"]) for row in data["items"])
        names.update((key, value[0]) for key, value in ARTISTS.items())
        artists = [artist_entry(key, name) for key, name in names.items()]
        directories = {}
        for key, data in zip(ARTISTS, pool.map(lambda key: endpoint(f"collections/artist/{key}"), ARTISTS)):
            directories[key] = artist_directory(key, data)
        album_ids = list(dict.fromkeys(album["id"] for directory in directories.values() for album in directory["albums"]))
        album_catalogs = dict(zip(album_ids, pool.map(load_album_metadata, album_ids)))
        attach_album_metadata(directories, album_catalogs)
        track_ids = missing_credits(directories)
        attach_track_credits(directories, dict(zip(track_ids, pool.map(load_track_credits, track_ids))))
        for number, (artist_id, _, _, _) in TRACKS.items():
            directory = directories[artist_id]
            if any(item["id"] == number for item in directory["tracks"]):
                continue
            detail = endpoint(f"tracks/{number}")
            directory["tracks"].insert(0, {**detail, "id": number, "sourceUrl": f"{ALBUMATY}/song/{number}.html"})
        metadata = {key: recording_metadata(key) for key in TRACKS}
        result = {"artists": artists, "directories": directories, "recordings": metadata}
        target = ROOT / "app" / "catalog-index.json"
        target.write_text(json.dumps(result, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
        print(f"{len(artists)} artists, {sum(len(d['tracks']) for d in directories.values())} tracks, {target.stat().st_size} bytes")


if __name__ == "__main__":
    build()
