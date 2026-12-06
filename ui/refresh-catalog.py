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
}

TRACKS = {
    "4063": ("123", ["تملى معاك", "Tamally Maak", "Tamally Ma’ak"], 270, "7d95729c-ad51-4371-a90c-dca0dcc88dcb"),
    "16938": ("121", ["كلام عينيه", "Kalam Eineh", "Kalam Ayneih"], 237, ""),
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
    if artist_id == "123":
        hits = [track for track in tracks if track["title"].strip() == "نور العين"]
        for track in hits[:1]:
            TRACKS.setdefault(track["id"], ("123", ["Nour El Ain", "Noor Al Ain"], 0, ""))
    pinned = [track for track in tracks if track["id"] in TRACKS]
    return list({track["id"]: track for track in [*pinned, *tracks[:48]]}.values())


def build():
    with ThreadPoolExecutor(max_workers=5) as pool:
        names = {}
        for result in pool.map(page_artists, ["/", "/n/", "/cat/1.html", "/cat/2.html", "/cat/3.html", "/cat/4.html"]):
            names.update(result)
        for query in ("عمرو", "شيرين", "فيروز", "أنغام"):
            data = endpoint("collections?" + urlencode({"kind": "artist", "q": query}))
            names.update((row["id"], row["title"]) for row in data["items"])
        names.update((key, value[0]) for key, value in ARTISTS.items())
        artists = [{
            "id": key, "artistId": f"artist:albumaty:{key}", "title": name,
            "aliases": ARTISTS.get(key, ("", [], ""))[1],
            "externalIds": {"albumaty": key, **({"musicbrainz": ARTISTS[key][2]} if key in ARTISTS and ARTISTS[key][2] else {})},
        } for key, name in names.items()]
        directories = {}
        for key, data in zip(ARTISTS, pool.map(lambda key: endpoint(f"collections/artist/{key}"), ARTISTS)):
            directories[key] = {**data, "tracks": featured(key, data), "albums": data["albums"][:20]}
        for number, (artist_id, _, _, _) in TRACKS.items():
            directory = directories[artist_id]
            if any(item["id"] == number for item in directory["tracks"]):
                continue
            detail = endpoint(f"tracks/{number}")
            directory["tracks"].insert(0, {**detail, "id": number, "sourceUrl": f"{ALBUMATY}/song/{number}.html"})
        metadata = {key: {"aliases": values[1], "duration": values[2], "musicbrainzId": values[3]} for key, values in TRACKS.items()}
        result = {"artists": artists, "directories": directories, "recordings": metadata}
        target = ROOT / "app" / "catalog-index.json"
        target.write_text(json.dumps(result, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
        print(f"{len(artists)} artists, {sum(len(d['tracks']) for d in directories.values())} tracks, {target.stat().st_size} bytes")


if __name__ == "__main__":
    build()
