# Aymmora

An installable music player built around Arabic music. Find a song by its Arabic
title, an English spelling, or a Franco-Arabic query like `3amr diab`. Save
albums as editable playlists, keep a queue, and attach your own audio for
offline listening.

[Open Aymmora in your browser](https://sonora-albumaty.ayman-mogza206.workers.dev/)

![Aymmora desktop home with library navigation, search, and a Now playing panel](docs/aymmora-desktop.png)

## Windows app

Download the ZIP, extract it, and run `Aymmora.exe`. The Windows taskbar preview
offers Previous, Play/Pause, and Next when you have a track in the queue.
[Download Aymmora for Windows x64](https://github.com/aymanashrafmounir/aymmora/releases/download/v0.1.0/Aymmora-Windows-x64-Ayman.zip)

The Windows app opens the same service linked above. Sign in to see the same
synced likes and playlists in both. Guest collections and attached audio stay
in the Windows app's browser profile. If prompted, install WebView2.
[Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download)

## Android app

[Download Aymmora for Android](https://github.com/aymanashrafmounir/aymmora/releases/download/android-v0.1.0/Aymmora.apk)
and open the APK to install it on Android 9 or later. Keep Android System WebView
up to date. Music from Albumaty and attached files can keep playing when you
switch apps. Use Android's media controls to pause, seek, or move through the
queue. YouTube-only recordings open in the official player in Aymmora.

Search the bundled catalog offline and attach a matching file to play it
without a connection. Sign in to sync likes and playlists with your other
Aymmora installs. Guest data and attached files stay on this device.

To build from source, install JDK 17 or later, Android SDK Platform 36, and
Build Tools 36.0.0. Set `ANDROID_HOME` to the SDK path.

```powershell
Set-Location android
.\gradlew.bat :app:assembleDebug
```

For a signed release, set `AYMMORA_KEYSTORE` and `AYMMORA_KEYSTORE_PASSWORD`
in your build environment and run `.\gradlew.bat :app:assembleRelease`. The
keystore uses the alias `aymmora` and the same password for the store and key.
Keep a private backup of the keystore for future updates. Gradle writes APKs
under `android/app/build/outputs/apk/`.

## What you can do

- **Search as you type.** A local SQLite full-text index matches songs and
  artists, and the bundled catalog provides album names. Submit a query with
  no local match to search Albumaty.
- **Browse and listen.** Open an artist's album directory or **All songs**
  collection. Aymmora resolves playable sources when you select a recording.
- **Build your library.** Like tracks, create playlists, or save an album as a
  playlist you can edit. Manage the same queue from the desktop player or the
  mobile mini player.
- **Listen offline.** Choose **Attach offline audio** from a track's context
  menu, then select a matching file. The app caches its shell and search index
  and stores attached audio in the browser's IndexedDB.
- **Use it as a guest.** Guest likes and playlists stay on the device. Sign in
  with a provisioned account to sync likes and playlists across browsers.

## Run locally

You need Git, Node.js 22.12 or newer with npm, and Rust 1.91 or newer with
`rustup` and Cargo. The Worker build uses `worker-build` 0.9.0.

```sh
git clone https://github.com/aymanashrafmounir/aymmora.git
cd aymmora
rustup target add wasm32-unknown-unknown
cargo install --locked worker-build --version 0.9.0
npm ci
npx --yes wrangler@4.171.0 dev --local --live-reload
```

Open [Aymmora locally](http://127.0.0.1:8787/). Wrangler serves the PWA and
API from the same port. Try searching for `Tamally Maak`, `تملي معاك`, or
`3amr diab`.

- **Desktop window.** With the Worker still running, run `python app/main.py`
  in another terminal. The launcher starts a local server, normally on port
  41731, and opens the app in Edge or Chrome when available.
- **Build errors.** If Wrangler cannot find `worker-build`, add Cargo's
  `bin` directory to your PATH. Check that `rustup target list --installed`
  includes `wasm32-unknown-unknown` if the Wasm target is missing.
- **Demo requests.** Guest use needs no account or Google Form setup. For your
  own deployment, configure your form's `DEMO_FORM_ID`, `DEMO_FORM_EMAIL_FIELD`,
  and `DEMO_FORM_NAME_FIELD` in the Worker environment before accepting demo
  requests. Public account registration is closed.

## Project layout

| Path | Responsibility |
| --- | --- |
| [`app/`](app/) | Vanilla JavaScript player, PWA shell, SQLite search, and Python launcher |
| [`desktop/`](desktop/) | Windows WebView2 host, taskbar buttons, and ZIP build script |
| [`worker/src/`](worker/src/) | Rust Worker for catalog requests, recording resolution, and account sync |
| [`ui/`](ui/) | Asset builds, catalog refresh, and browser verification |
| [`wrangler.jsonc`](wrangler.jsonc) | Worker build, local development, assets, and bindings |

The generated UI and search assets are checked in. Use `npm run build:ui`
after changing UI dependencies and `npm run build:search` after changing SQLite
Wasm or the audio tag parser. Run `python ui/refresh-catalog.py` with the local
Worker running to rebuild the bundled catalog from Albumaty.

## Build the Windows download

From PowerShell on Windows with .NET Framework 4.8, run the build with the URL
of the app the EXE should open.

```powershell
.\desktop\build.ps1 -AppUrl https://sonora-albumaty.ayman-mogza206.workers.dev/index.html
```

The script packages the EXE, WebView2 libraries, and license files into
`app/downloads/aymmora-windows-x64.zip`. Generate this Git-ignored ZIP before
deploying it with the Worker. Use `-OutputZip` to build a copy for a GitHub
release or another location.

For a local smoke test, leave Wrangler and the Python server running, extract
the ZIP, and launch `Aymmora.exe --local`. Queue two tracks and check the three
controls in the taskbar preview.

## Deploy an update

Sign in with Wrangler and select the Cloudflare account that owns the existing
`sonora-albumaty` Worker. Its production domain is
`sonora-albumaty.ayman-mogza206.workers.dev`. Keep the Worker name and the
`ACCOUNTS` Durable Object binding so users keep their saved libraries.

```powershell
npx --yes wrangler@4.171.0 whoami
$env:CLOUDFLARE_ACCOUNT_ID = '<account ID from the production Worker dashboard>'
npx --yes wrangler@4.171.0 deployments list --name sonora-albumaty
npx --yes wrangler@4.171.0 deploy --dry-run --install-skills=false
npx --yes wrangler@4.171.0 deploy --install-skills=false
```

Confirm the active Worker in the dashboard before uploading. After deploying,
check the health route and test the feature you changed on the production app.
[Production health check](https://sonora-albumaty.ayman-mogza206.workers.dev/api/health)

## Contributing

Open an issue for a bug or proposal, or send a pull request with the change.
For search and playback bugs, include the query or recording, the browser and
device, and what happened. See [the engineering guide](AGENTS.md) for the code
map and project conventions.

Run the browser checks with Python, Playwright, Microsoft Edge, and FFmpeg
installed. Keep Wrangler running for both checks and start the Python launcher
for the request-count check.

```sh
python -m pip install playwright
python ui/verify-search.py
python ui/verify-request-counts.py
```

The search check covers spelling variants, stale requests, and offline playback
with a generated audio fixture. The request-count check exercises the live
Albumaty integration, including caching and direct playback traffic.

## Data sources and license

Albumaty supplies the Arabic catalog, artwork, and published audio URLs. The
bundled index includes curated aliases and MusicBrainz identifiers for selected
artists and recordings. Some recordings have an Esm3 source or an official
YouTube embed. [Albumaty](https://www.albumaty.com/) · [MusicBrainz](https://musicbrainz.org/) · [Esm3](https://www.esm3.com/)

Aymmora's original code is available under the [MIT License](LICENSE).
Bundled libraries retain their [upstream license terms](THIRD_PARTY_NOTICES.md).
Music, album artwork, and other provider content remain subject to their
respective rights and terms.
