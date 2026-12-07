"""Exercise identity search and offline playback on a local Wrangler server."""

import asyncio
import os
import subprocess
from pathlib import Path
from statistics import quantiles
from tempfile import TemporaryDirectory

from playwright.async_api import Error, async_playwright, expect

BASE = os.getenv("AYMMORA_VERIFY_URL", "http://127.0.0.1:8787/")
AMR = "artist:albumaty:123"
SHERINE = "artist:albumaty:121"
TAMALLY = "recording:musicbrainz:7d95729c-ad51-4371-a90c-dca0dcc88dcb"

ARTISTS = {
    AMR: ["عمرو دياب", "عمرو ديـاب", "Amr Diab", "3amr diab"],
    SHERINE: ["شيرين", "Sherine", "Shereen"],
    "artist:albumaty:152": ["Nancy Ajram", "Nancy 3ajram"],
    "artist:albumaty:144": ["محمد منير", "مُحَمَّد\u200f مُنِير", "Mo7amed Monir"],
    "artist:albumaty:13": ["Angham"],
    "artist:albumaty:1006": ["عبير نعمة", "عبير نعمه", "3abeer Nehme"],
    "artist:albumaty:102": ["رامي صبرى", "رامي صبري", "Ramy Sabry", "Rami Sabri"],
}
TITLES = [
    "تملي معاك عمرو دياب", "تملى معاك", "Tamally Maak Amr Diab",
    "تملي Amr Diab", "عمرو دياب Tamally Maak", "Amr Tamally Diab Maak", "تملى معاک",
]


async def main():
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(channel="msedge")
        context = await browser.new_context(
            viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True
        )
        page = await context.new_page()
        calls = []
        page.on("request", lambda request: calls.append(request.url) if "/api/albumaty/search" in request.url else None)
        await page.goto(BASE, wait_until="domcontentloaded")
        await page.evaluate("async () => { const {loadLocalCatalog} = await import('./local-catalog.js'); await loadLocalCatalog(); }")
        await page.evaluate("async () => { await navigator.serviceWorker.ready; }")
        await page.wait_for_function("navigator.serviceWorker.controller")
        rows = page.locator("#searchResultsList")
        field = page.locator("#searchInput")

        def artist(identity):
            return rows.locator(f'[data-artist-id="{identity}"]')

        recording = rows.locator(f'[data-recording-id="{TAMALLY}"]')
        for identity, queries in ARTISTS.items():
            for query in queries:
                await field.fill(query)
                await expect(artist(identity)).to_have_count(1)
                if identity == AMR:
                    await expect(rows.locator(".track-row").first).to_have_attribute("data-recording-id", TAMALLY)
        for query in TITLES:
            await field.fill(query)
            await expect(recording).to_have_count(1)
            await expect(rows.locator(".track-row").first).to_have_attribute("data-recording-id", TAMALLY)
        for query, identity in [("Tamer 7osny", "71"), ("Mohamed Hamaki", "155"), ("Hany Shaker", "151")]:
            await field.fill(query)
            await expect(artist(f"artist:albumaty:{identity}")).to_have_count(1)
        await field.fill("تامر حسني")
        tamer = artist("artist:albumaty:71")
        await expect(tamer.locator(".search-collection-name")).to_have_text("تامر حسنى")
        await expect(rows.get_by_role("heading", name="Best result")).to_be_visible()
        await field.fill("عمرو")
        await expect(artist("artist:albumaty:127")).to_be_visible()
        ids = await rows.locator("[data-artist-id]").evaluate_all("(rows) => rows.map((row) => row.dataset.artistId)")
        assert len(ids) == len(set(ids)) >= 2
        await field.fill("تملي معاك لايف")
        await expect(recording).to_have_count(0)
        await field.fill("Amr Diab")
        await expect(artist(AMR)).to_have_count(1)
        await verify_spelling_order(page)
        await verify_timing(page, calls)
        await verify_latest_query(page, field, artist)
        await verify_live_variant(page, field, rows, recording)
        await verify_submit_budget(page, field, rows)
        await verify_recording_match(page, field, recording)
        await verify_offline(page, context, field, artist, rows, recording)
        print("Verified Arabic spelling order, identities, request limits, stale requests and offline playback.")
        await browser.close()


async def verify_spelling_order(page):
    await page.evaluate("""async () => {
      const [{ LocalCatalog }, { default: sqliteInit }, { searchKey }] = await Promise.all([
        import('./local-catalog.js'), import('./catalog-sqlite.js'), import('./search-keys.js')
      ]);
      for (const [expected, variant] of [
        ['حاجة غريبة', 'حاجه غريبه'], ['على الهوا', 'علي الهواء'], ['محمد فؤاد', 'محمد فواد'],
        ['كلام عينيه', 'کلام عینیه'], ['إيمان', 'ايمان'], ['رئيس', 'رييس'], ['3amr', '٣amr']
      ]) {
        if (searchKey(expected) !== searchKey(variant)) throw new Error(variant);
      }
      const sqlite = await sqliteInit();
      const db = new sqlite.oo1.DB(':memory:');
      try {
        const catalog = new LocalCatalog(db, {
          artists: [{id: '90101', title: 'منة'}, {id: '90102', title: 'منه', aliases: ['منة']}], directories: {}
        });
        catalog.merge({ artists: [], songs: { tracks: [
          {id: 'albumaty-90111', title: 'نور الحياة', artistId: '90101'},
          {id: 'albumaty-90112', title: 'نور الحياه', aliases: ['نور الحياة'], artistId: '90102'}
        ] } });
        for (const [typed, artistId, song, trackId] of [
          ['منة', '90101', 'نور الحياة', 'albumaty-90111'],
          ['منه', '90102', 'نور الحياه', 'albumaty-90112']
        ]) {
          const artistResult = catalog.find(typed);
          const songResult = catalog.find(song);
          if (artistResult.bestArtist?.id !== artistId || new Set(artistResult.artists.map(a => a.id)).size !== 2)
            throw new Error('Artists with similar spellings were reordered or merged');
          if (songResult.bestTrack?.id !== trackId || new Set(songResult.tracks.map(t => t.id)).size !== 2)
            throw new Error('Recordings with similar spellings were reordered or merged');
        }
      } finally { db.close(); }
    }""")


async def verify_timing(page, calls):
    queries = [query for samples in ARTISTS.values() for query in samples] + TITLES + ["عمرو"]
    before = len(calls)
    figures = await page.evaluate("""async (queries) => {
      const field = document.querySelector('#searchInput');
      const elapsed = [];
      for (let i = 0; i < 96; i++) {
        const start = performance.now();
        field.value = queries[i % queries.length];
        field.dispatchEvent(new InputEvent('input', { bubbles: true }));
        await new Promise(requestAnimationFrame);
        const result = document.querySelector('#searchResultsList .track-row, #searchResultsList .search-collection');
        if (!result || result.getBoundingClientRect().height <= 0) throw new Error('No visible match');
        elapsed.push(performance.now() - start);
      }
      return elapsed;
    }""", queries)
    assert len(calls) == before, calls[before:]
    print(f"Edge {page.context.browser.version}, Windows, mobile viewport 390×844, 96 warm queries, "
          f"p95 {quantiles(figures, n=100)[94]:.2f} ms to visible layout, 0 online search requests.")


async def verify_latest_query(page, field, artist):
    started = asyncio.Event()
    completed = asyncio.Event()

    async def late_reply(route):
        started.set()
        await asyncio.sleep(0.65)
        payload = {"tracks": [], "collections": {"artists": [{"id": "123", "title": "عمرو دياب"}], "albums": []}}
        try:
            await route.fulfill(json=payload)
        except Error:
            pass
        completed.set()

    pattern = "**/api/albumaty/search?*"
    await page.route(pattern, late_reply)
    await field.fill("old remote fixture")
    await field.press("Enter")
    await asyncio.wait_for(started.wait(), timeout=5)
    await field.clear()
    await field.fill("Sherine")
    await asyncio.wait_for(completed.wait(), timeout=5)
    await expect(artist(SHERINE)).to_have_count(1)
    await expect(artist(AMR)).to_have_count(0)
    await page.unroute(pattern, late_reply)


async def verify_live_variant(page, field, rows, recording):
    async def live_release(route):
        await route.fulfill(json={"tracks": [
            {"id": "4063", "title": "تملي معاك", "artist": "عمرو دياب", "artistId": "123"},
            {"id": "99999999", "title": "تملي معاك لايف", "artist": "عمرو دياب", "artistId": "123"},
        ]})

    pattern = "**/api/albumaty/search?*"
    await page.route(pattern, live_release)
    await field.fill("تملي معاك لايف")
    await field.press("Enter")
    await expect(rows.locator(".track-row").first).to_have_attribute("data-recording-id", "recording:albumaty-99999999")
    await expect(recording).to_have_count(0)
    await page.unroute(pattern, live_release)


async def verify_submit_budget(page, field, rows):
    requests = []
    pattern = "**/api/albumaty/{search,collections}/**"
    search = "**/api/albumaty/search?*"

    async def catalog_reply(route):
        requests.append(route.request.url)
        await asyncio.sleep(0.35)
        await route.fulfill(json={"tracks": [
            {"id": "99999998", "title": "صوت الحياة البنفسجية", "artist": "تامر حسنى", "artistId": "71"}
        ], "albums": []})

    await page.route(pattern, catalog_reply)
    await page.route(search, catalog_reply)
    try:
        await field.fill("صوت الحياه البنفسجية")
        await page.wait_for_timeout(450)
        assert not requests, requests
        await field.press("Enter")
        await field.press("Enter")
        found = rows.locator('[data-track-id="albumaty-99999998"]')
        await expect(found).to_have_count(1)
        assert len(requests) == 1 and "/api/albumaty/search?" in requests[0], requests
        await field.press("Enter")
        await expect(found).to_have_count(1)
        await page.wait_for_timeout(450)
        assert len(requests) == 1, requests
    finally:
        await page.unroute(search, catalog_reply)
        await page.unroute(pattern, catalog_reply)


async def verify_recording_match(page, field, recording):
    await page.evaluate("""async () => {
      const { matchCatalogRecording } = await import('./recording-match.js');
      const studio = { title: 'Song', artist: 'Singer', duration: 240, verifiedIsrc: 'GB1230000001' };
      const matched = (candidate) => matchCatalogRecording(candidate, [studio], () => undefined);
      if (matched({ title: 'Alias', verifiedIsrc: studio.verifiedIsrc }) !== studio
          || matched({ title: 'Song', artist: 'Singer', duration: 242 }) !== studio
          || matched({ ...studio, title: 'Song (Live)' })
          || matched({ ...studio, album: 'Album (Remix)' })
          || matched({ ...studio, title: 'Song (Cover)' })
          || matched({ ...studio, title: 'Song (Preview)' })
          || matched({ title: 'Song', artist: 'Other singer', duration: 240 })
          || matched({ title: 'Song', artist: 'Singer', duration: 30 })) {
        throw new Error('Recording identity match accepted an incompatible candidate');
      }
    }""")
    await field.fill("Tamally Maak")

    async def wrong_version(route):
        await route.fulfill(json={
            "title": "تملي معاك لايف", "artist": "عمرو دياب", "duration": 270,
            "sources": [{"url": BASE + "wrong-version.mp3", "label": "Albumaty", "duration": 270}],
        })

    pattern = "**/api/recordings?*"
    await page.route(pattern, wrong_version)
    try:
        async with page.expect_response(lambda response: "/api/recordings?" in response.url):
            await recording.get_by_role("button", name="Play تملي معاك").click()
        await expect(page.locator("audio")).not_to_have_attribute("src", BASE + "wrong-version.mp3")
        await page.wait_for_function("!document.querySelector('audio').src")
    finally:
        await page.unroute(pattern, wrong_version)


async def verify_offline(page, context, field, artist, rows, recording):
    await field.fill("Amr Diab")
    await expect(recording).to_have_count(1)
    await recording.click(button="right", position={"x": 100, "y": 14})
    with TemporaryDirectory() as tmp:
        audio = Path(tmp) / "identity-fixture.mp3"
        subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi",
                        "-i", "anullsrc=r=22050:cl=mono", "-t", "270", "-b:a", "16k",
                        "-metadata", "title=Tamally Maak", "-metadata", "artist=Amr Diab",
                        str(audio)], check=True)
        async with page.expect_file_chooser() as chosen:
            await page.get_by_role("menuitem", name="Attach offline audio").click()
        await (await chosen.value).set_files(audio)
        await expect(page.get_by_role("status").filter(has_text="on this device")).to_be_visible()
    await context.set_offline(True)
    await page.reload(wait_until="domcontentloaded")
    await field.fill("3amr diab")
    await artist(AMR).click()
    await expect(rows.get_by_role("heading", name="عمرو دياب")).to_be_visible()
    await rows.get_by_role("button", name="All songs", exact=False).click()
    playback_calls = []
    page.on("request", lambda request: playback_calls.append(request.url)
            if "/api/recordings?" in request.url or request.resource_type == "media"
            and request.url.startswith(("http://", "https://")) else None)
    await recording.get_by_role("button", name="Play تملي معاك").click()
    await page.wait_for_function("""() => {
      const audio = document.querySelector('audio');
      return audio.src.startsWith('blob:') && !audio.paused && audio.currentTime > 0;
    }""")
    assert not playback_calls, playback_calls
    print("Stored offline playback: Worker 0, upstream 0 (playing a device blob).")


if __name__ == "__main__":
    asyncio.run(main())
