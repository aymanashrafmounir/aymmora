"""Measure real search and playback requests against the local Wrangler Worker."""

import asyncio
import os
from uuid import uuid4

from playwright.async_api import async_playwright, expect

APP = os.getenv("AYMMORA_APP_URL", "http://127.0.0.1:41731/index.html")
WORKER = os.getenv("AYMMORA_VERIFY_URL", "http://127.0.0.1:8787/").rstrip("/")
SEARCH = f"{WORKER}/api/albumaty/search"


class Traffic:
    def __init__(self, page):
        self.requests = []
        self.responses = []
        self.media = []
        page.on("request", self.on_request)
        page.on("response", self.on_response)

    def on_request(self, request):
        if request.url.startswith(f"{WORKER}/api/"):
            self.requests.append(request.url)
        elif request.resource_type == "media":
            self.media.append(request.url)

    def on_response(self, response):
        if response.url.startswith(f"{WORKER}/api/"):
            self.responses.append(response)

    def clear(self):
        self.requests.clear()
        self.responses.clear()
        self.media.clear()

    async def counts(self, label):
        upstream = 0
        for response in self.responses:
            count = await response.header_value("x-aymmora-upstream-requests")
            assert count is not None, response.url
            upstream += int(count)
        counts = (len(self.requests), upstream)
        print(f"{label}: Worker {counts[0]}, upstream {counts[1]}, browser media {len(self.media)}")
        return counts


async def verify_search(page, traffic, request):
    field = page.locator("#searchInput")
    for spelling in ["عمرو دياب", "Amr Diab", "3amr diab"]:
        await field.fill(spelling)
        await field.press("Enter")
        await expect(page.locator('[data-artist-id="artist:albumaty:123"]')).to_have_count(1)
    await page.wait_for_timeout(500)
    assert await traffic.counts("Local hit (all three spellings)") == (0, 0)

    traffic.clear()
    await field.fill("Rommel")
    await page.wait_for_timeout(600)
    assert await traffic.counts("Unknown query while typing") == (0, 0)
    async with page.expect_response(lambda response: response.url.startswith(SEARCH)) as pending:
        await field.press("Enter")
    response = await pending.value
    assert response.ok, await response.text()
    await expect(page.locator("#searchStatus")).to_contain_text("No match found in Aymmora")
    assert await traffic.counts("First miss (Rommel)") == (1, 1)

    traffic.clear()
    await field.press("Enter")
    await expect(page.locator("#searchStatus")).to_contain_text("No match found in Aymmora")
    await page.wait_for_timeout(500)
    assert await traffic.counts("Repeat miss (same tab)") == (0, 0)
    warm = await request.get(SEARCH, params={"q": "ROMMEL"})
    assert warm.ok and warm.headers.get("x-aymmora-cache") == "hit", await warm.text()
    assert warm.headers.get("x-aymmora-upstream-requests") == "0"
    print("Repeat miss (independent HTTP client): Worker 1, upstream 0")

    nonce = f"aymmora-{uuid4().hex[:12]}"
    pair = await asyncio.gather(*(request.get(SEARCH, params={"q": nonce}) for _ in range(2)))
    assert all(result.ok for result in pair), [result.status for result in pair]
    assert sorted(int(result.headers["x-aymmora-upstream-requests"]) for result in pair) == [0, 1]
    print("Concurrent cold miss: Worker 2, upstream 1")


async def verify_playback(page, traffic):
    await page.locator("#searchInput").fill("Tamally Maak")
    track = page.locator('[data-track-id="albumaty-4063"]')
    await expect(track).to_have_count(1)
    traffic.clear()
    async with page.expect_response(lambda response: "/api/recordings?" in response.url) as pending:
        await track.get_by_role("button", name="Play تملي معاك").click()
    response = await pending.value
    assert response.ok, await response.text()
    await page.wait_for_function("""
        () => {
          const audio = document.querySelector('audio');
          return audio.src.startsWith('https:') && !audio.paused && audio.currentTime > 0;
        }
    """, timeout=18000)
    source = await page.locator("#deckSourceBadge").text_content()
    assert source in ("Esm3", "Albumaty"), source
    await page.wait_for_timeout(500)
    await traffic.counts(f"Direct playback ({source}, including artwork)")
    assert sum("/api/recordings?" in url for url in traffic.requests) == 1
    assert len(traffic.media) > 0 and all(not url.startswith(WORKER) for url in traffic.media)
    await page.locator("audio").evaluate("(audio) => audio.pause()")


async def verify_playlist(page, traffic):
    await page.locator("#searchInput").fill("Tamally Maak")
    track = page.locator('[data-track-id="albumaty-4063"]')
    await track.get_by_role("button", name="Add تملي معاك to playlist").click()
    await page.locator("#pickerNewNameInput").fill("Local verification playlist")
    await page.locator("#pickerNewPlaylistForm").get_by_role("button", name="Create & Add").click()
    await page.reload(wait_until="domcontentloaded")
    await page.locator("#searchInput").fill("Local verification playlist")
    await page.locator("#searchResultsList").get_by_role("button", name="Local verification playlist Saved Playlist").click()
    await expect(page.locator("#playlistViewTitle")).to_have_text("Local verification playlist")
    await expect(page.locator("#playlistViewSummary")).to_contain_text("1 song")
    await page.wait_for_load_state("networkidle")
    traffic.clear()
    await page.locator("#searchInput").fill("3amr diab")
    await page.locator("#searchInput").press("Enter")
    await expect(page.locator('[data-artist-id="artist:albumaty:123"]')).to_have_count(1)
    assert await traffic.counts("Local hit after leaving a saved playlist") == (0, 0)
    print("Guest playlist and saved track persisted after reload.")


async def verify_rate_cap(page, traffic, request):
    # Run separately from routine checks to avoid filling the provider budget on every run.
    for _ in range(11):
        response = await request.get(SEARCH, params={"q": f"aymmora-{uuid4().hex[:12]}"})
        if response.status == 429:
            assert response.headers.get("x-aymmora-upstream-requests") == "0"
            break
        assert response.ok, await response.text()
    else:
        raise AssertionError("Local Worker did not enforce the catalog request cap")

    traffic.clear()
    field = page.locator("#searchInput")
    await field.fill(f"aymmora-{uuid4().hex[:12]}")
    await field.press("Enter")
    await expect(page.locator("#searchStatus")).to_contain_text("Online search limit reached")
    assert await traffic.counts("Capped miss") == (1, 0)
    traffic.clear()
    await field.fill("3amr diab")
    await field.press("Enter")
    await expect(page.locator('[data-artist-id="artist:albumaty:123"]')).to_have_count(1)
    assert await traffic.counts("Local hit at cap") == (0, 0)


async def main():
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(channel="msedge")
        context = await browser.new_context()
        page = await context.new_page()
        await page.goto(APP, wait_until="networkidle")
        await page.evaluate("async () => (await import('./local-catalog.js')).loadLocalCatalog().then(() => true)")
        traffic = Traffic(page)
        await verify_search(page, traffic, context.request)
        await verify_playback(page, traffic)
        if os.getenv("AYMMORA_VERIFY_RATE_CAP") == "1":
            await verify_rate_cap(page, traffic, context.request)
        await verify_playlist(page, traffic)
        private = await context.request.get(f"{WORKER}/api/account")
        assert private.ok and private.headers.get("cache-control") == "no-store"
        await browser.close()


if __name__ == "__main__":
    asyncio.run(main())
