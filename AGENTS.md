# Aymmora engineering guide

Aymmora is a music-player PWA with a vanilla HTML, CSS, and JavaScript frontend, a Python development launcher, a native Windows app, and a Rust Cloudflare Worker. Albumaty supplies the Arabic catalog and artwork. The local index includes verified MusicBrainz references. Preserve the existing visual design and responsive behavior when changing application logic.

## Code map

| Concern | Owner |
| --- | --- |
| Startup and feature wiring | `app/app.js` composes the features, restores saved data, and registers the service worker. |
| HTML and CSS | `app/index.html` owns the global search, main shell, and dialogs. `app/player-shell.js` mounts the player and mobile navigation before `app/app-dom.js` resolves their elements. `app/shell-styles.css` owns the header and Now playing panel. `app/mobile-styles.css` owns responsive layout overrides and loads after the shell stylesheet. |
| UI dependencies | `ui/vendor-entry.js` selects Lucide icons and Web Awesome components. `npm run build:ui` bundles them into `app/vendor-ui.js` and `app/vendor-ui.css` for local and offline use. |
| Playback and queue | `app/playback.js` owns queue transitions, playback, and cancellation. `app/player-view.js` renders the deck, `app/player-controls.js` binds controls and audio events, and `app/queue-view.js` renders desktop and mobile queues. |
| Mobile home and player | `app/mobile-home.js` builds library shortcuts from the current account or guest library. `app/mobile-player.js` moves the existing deck controls between the mini player and the full-screen dialog while sharing the desktop audio element and state. |
| Search and artwork | `app/search-view.js` owns search navigation, `app/search-session.js` debounces and cancels online searches, and `app/local-catalog.js` indexes identities and aliases in SQLite FTS5. `app/catalog.js` adapts Albumaty responses and `app/track-views.js` builds shared track cards and rows. |
| Recording sources | `app/offline-audio.js` validates and reads device audio from IndexedDB. `worker/src/recordings.rs` resolves provider references, `app/recording-audio.js` validates playable audio, and `app/official-player.js` hosts verified YouTube embeds. |
| Library and user data | `app/library-view.js` renders collections and `app/playlist-dialogs.js` handles playlist actions. `app/app-state.js` holds shared state and `app/storage.js` owns its persistence. |
| Accounts and demos | `app/account-dialog.js` owns the sign-in and demo markup, `app/account-view.js` handles interactions and sync, and `app/account-library.js` serializes track metadata. `worker/src/account_api.rs` checks origins and routes requests, `worker/src/account_store.rs` owns per-user SQLite, and `worker/src/demo_requests.rs` submits demo requests to the configured Google Form. |
| API and Albumaty adapter | `worker/src/lib.rs` owns routing, errors, and headers. `worker/src/albumaty.rs` fetches and parses upstream pages. `worker/src/search.rs` ranks song matches, and `worker/src/collections.rs` serves artist and album browsing. |
| PWA and local launcher | `app/sw.js` owns the offline shell. `app/main.py` serves local assets and opens the app window. `wrangler.jsonc` configures Worker builds, static assets, and local development. |
| Windows app | `desktop/Aymmora.cs` hosts the PWA in WebView2 and renders the Windows taskbar controls. `app/windows-transport.js` routes native commands through the player controls. `desktop/build.ps1` packages the branded executable and its dependencies. |

## Engineering rules

- Keep every maintained source file at **300 physical lines or fewer**, including blank lines and comments. Apply the limit to existing and new source files. Generated builds, dependency files, lockfiles, screenshots, and logs are outside this count.
- **Single responsibility.** Give each module one reason to change. When it grows, extract a complete responsibility with its own inputs and outputs. Keep `app.js` focused on application wiring.
- **Open/closed.** Extend behavior at the existing parser, ranking, playback, or rendering boundary. Keep modifications local to the concern being changed.
- **Liskov substitution.** Implementations and test doubles must preserve caller-visible inputs, results, failures, and cancellation behavior. Avoid inheritance unless the subtype can honor the full contract.
- **Interface segregation.** Give consumers the operations they need. Prefer named exports, focused callbacks, and private implementation details.
- **Dependency inversion.** Pass I/O and effects through explicit dependencies at useful boundaries. `Playback` receives audio, track loading, persistence, and view operations through its constructor. Keep the Worker HTTP layer independent of upstream page selectors.
- Use classes for cohesive behavior with lifecycle or private state. Use plain functions for stateless work and closures for feature-local state. Prefer composition, clear names, and existing helpers. Keep imports acyclic and comments focused on constraints or tradeoffs.
- Preserve the Albumaty queue, liked tracks, playlists, artwork, repeat mode, and recent tracks across upgrades. Filter legacy tracks from unsupported sources when reading saved state. Leave retired browser audio storage and device files intact.
- Use provider IDs and corroborated cross-references to identify artists and recordings. Keep display names, aliases, and source identifiers distinct. Merge confirmed identities at the index boundary and retain legacy provider references for saved libraries.
- Return local results while the user types. Only an explicit submit on a local miss can call Albumaty search, with at most one upstream request. Cache public catalog results and short-lived misses separately from account data. Request playback sources after selection and validate identity, version and duration. Keep audio files in browser IndexedDB and store only track references on the Worker.
- Preserve Albumaty search by song or artist, artwork from Albumaty, and direct playback of its published MP3 URLs. Keep an exact spelling key and a separate forgiving key for Arabic search. The search filters share one public search response. Choose one upstream term in `worker/src/search_query.rs`. Keep upstream lookups restricted to supported HTTPS hosts and paths.
- Playlist search matches saved playlist names and Albumaty album names. Artist results open an album playlist directory with an All songs collection. Load an album's songs when its playlist opens. Saved albums are editable playlists of Albumaty track references.
- Account storage is a SQLite-backed Durable Object per normalized username. Persist only Albumaty track metadata, playlist names and validated Albumaty cover URLs, salted Argon2id password hashes, and hashed session tokens. Keep guest collections and playback history on the device. Validate the session and library revision before saving to avoid cross-account writes and stale overwrites.
- Keep the login cookie and server-side session expiry aligned. Active sessions last 90 days and renew after at least seven days have elapsed since the last issue. Logout removes the session and expires the cookie.
- Keep public account access sign-in only. Demo requests submit the contact email and optional name through a separate rate-limited endpoint. The Google Form owner receives response notifications. Confirm the provider recorded each request before returning success, and restrict form responses to the owner.
- Keep newer searches and track loads authoritative when earlier requests complete late. Preserve HTTP status and JSON contracts for `/api/health`, `/api/albumaty/search`, `/api/albumaty/tracks/:id`, and `/api/albumaty/artwork/:id`.
- Keep track context actions in `app/track-context-menu.js` and route them through the same player and library operations as inline controls. Preserve the browser menu outside registered tracks and support the keyboard context-menu command.
- Use the bundled Lucide icons for compact actions. Give icon-only controls accessible names and hover labels. Keep visible text for navigation, form actions, and menu commands.
- When adding, renaming, or removing frontend assets, update `APP_SHELL` in `app/sw.js` and increment `CACHE_NAME`. Verify an offline reload after the updated worker has activated. Keep `/api/` requests network-only.

## Run and verify

- Reuse the running app on `http://127.0.0.1:41731/index.html` and the local Worker on `http://127.0.0.1:8787/`. The installed Python development wrapper watches top-level files in `app/`. Wrangler watches `worker/src`. If new static assets return 404 from Wrangler and exist on disk, restart Wrangler to rebuild its asset list. Keep the Python server running.
- If the local Worker is down, run `npx --yes wrangler@4.171.0 dev --local --live-reload` from the project root. The Worker serves both the API and the app. Its build requires `worker-build` on `PATH` and the `wasm32-unknown-unknown` Rust target.
- To open the local Aymmora window, run `python app/main.py`. It reuses the service on port `41731` when available. For a local screenshot, run `python app/main.py --screenshot PATH`.
- Use the [Windows build command](README.md#build-the-windows-download) to generate the public ZIP before a deployment that serves `/downloads/aymmora-windows-x64.zip`. Keep the generated ZIP out of Git and the offline shell. When changing the Windows app, check the EXE icon and all three thumbnail buttons with `Aymmora.exe --local`.
- Run `npm ci` and `npm run build:ui` when changing the frontend vendor entry or dependency versions. Keep the generated bundles with the app assets.
- Run `npm run build:search` when updating SQLite WASM or the offline audio tag parser. Use `python ui/refresh-catalog.py` with the local Worker to rebuild the initial catalog. Confirm aliases and external identifiers before adding them.
- Check JS with `node --check` on each `app/*.js` file. Check Rust with `cargo fmt --manifest-path worker/Cargo.toml -- --check` and `cargo build --locked --manifest-path worker/Cargo.toml --target wasm32-unknown-unknown --release`.
- Smoke-test desktop and mobile through the normal page. Search for a song and an artist, load artwork and additional rows, and start playback. After player, library, or offline changes, verify the affected controls, persistence on reload, and the offline app shell.
- With Playwright for Python, Microsoft Edge, and FFmpeg available, run `python ui/verify-search.py` to exercise identities, stale responses, offline reload, and playback of a generated audio fixture. Record physical Android timings separately from desktop mobile emulation.
- Run `python ui/verify-request-counts.py` against the local desktop server and Worker to measure search, cache and direct playback traffic. Let the negative cache expire between runs.
- For account changes, sign in to a provisioned local test account, save a like and a playlist, then sign in with a second profile and check the same library. Check guest isolation, logout, origin rejection, and stale-write handling. Verify that the public registration route stays closed. For demo changes, check validation, provider confirmation, and receipt of a labeled test email.
- Publish to the configured Cloudflare Worker only when deployment is in scope. Confirm the account that owns `sonora-albumaty.ayman-mogza206.workers.dev` before running `npx --yes wrangler@4.171.0 deploy --install-skills=false` from the root. Verify `/api/health` and the affected browser flow on that URL. The Worker and account bindings retain their original Sonora identifiers to preserve account storage. Keep credentials out of the project.

Run this from the project root in PowerShell to count physical lines in the maintained source trees.

```powershell
Get-ChildItem app, desktop, ui, worker/src -Recurse -File |
  Where-Object { $_.Extension -in '.js', '.mjs', '.css', '.html', '.py', '.rs', '.cs', '.ps1', '.json', '.webmanifest', '.svg' -and $_.BaseName -notin 'vendor-ui', 'catalog-sqlite', 'catalog-audio-tags' } |
  ForEach-Object {
    $lines = [IO.File]::ReadAllLines($_.FullName).Length
    if ($lines -gt 300) { throw "$($_.FullName) has $lines lines (limit 300)" }
  }
```
