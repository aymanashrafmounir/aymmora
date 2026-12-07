"""Verify that switching between native audio and an embed leaves one player."""

import asyncio
import os

from playwright.async_api import async_playwright

BASE = os.getenv("AYMMORA_VERIFY_URL", "http://127.0.0.1:41731/index.html")


async def main():
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(channel="msedge")
        page = await browser.new_page()
        await page.route("https://www.youtube.com/embed/**", lambda route: route.fulfill(status=204))
        await page.goto(BASE)
        results = await page.evaluate("""async () => {
          const { Playback } = await import('./playback.js');
          const { showOfficialPlayback, closeOfficialPlayback } = await import('./official-player.js');
          const video = { id: 'musicbrainz-7d95729c-ad51-4371-a90c-dca0dcc88dcb',
            sourceType: 'official', title: 'Video recording' };
          const track = { id: 'albumaty-4063', sourceType: 'albumaty', title: 'Audio recording' };
          const embed = () => document.querySelector('dialog iframe');
          showOfficialPlayback('fHI8X4OXluQ', video);
          const previous = embed();
          closeOfficialPlayback();
          const detachesImmediately = !previous.isConnected;
          await new Promise(resolve => setTimeout(resolve, 50));
          showOfficialPlayback('fHI8X4OXluQ', video);
          const cancelled = embed();
          cancelled.closest('dialog').dispatchEvent(new Event('cancel', {cancelable: true}));
          const cancelsImmediately = !cancelled.isConnected;
          closeOfficialPlayback();
          await new Promise(resolve => setTimeout(resolve, 50));

          const pendingStops = [];
          const played = [];
          const audio = {
            pause() {}, removeAttribute() { this.src = ''; }, load() {},
            clear() { return new Promise(resolve => pendingStops.push(resolve)); },
            async play() { played.push(this.src); }
          };
          const state = { queue: [video, track], repeatMode: 'off', currentIndex: -1 };
          const player = new Playback({
            audio, state, view: new Proxy({}, { get: () => () => {} }),
            persist() {}, onQueueChanged() {}, onPlayed() {},
            loadTrack: async item => item === video ? { youtube: 'fHI8X4OXluQ' } : { url: 'audio.mp3' }
          });
          const selectingVideo = player.loadAndPlayIndex(0);
          await Promise.resolve();
          const waitsForStop = !embed() && pendingStops.length === 1;
          await player.loadAndPlayIndex(1);
          pendingStops.shift()?.(true);
          await selectingVideo;
          const keepsNewSelection = !embed() && played.join() === 'audio.mp3';
          closeOfficialPlayback();
          await new Promise(resolve => setTimeout(resolve, 50));

          const selectingAgain = player.loadAndPlayIndex(0);
          await Promise.resolve();
          pendingStops.shift()?.(true);
          await selectingAgain;
          const opensAfterStopping = Boolean(embed());
          await player.loadAndPlayIndex(1);
          return { detachesImmediately, cancelsImmediately, waitsForStop, keepsNewSelection,
            opensAfterStopping, detachesWhenSwitchingToAudio: !embed() };
        }""")
        await browser.close()
    assert all(results.values()), results
    print("Verified immediate embed shutdown and native playback handoff, including a superseded selection.")


if __name__ == "__main__":
    asyncio.run(main())
