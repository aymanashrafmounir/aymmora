# Aymmora

Aymmora is a music-player PWA with a Rust Cloudflare Worker. It searches Arabic, English, and Franco-Arabic names with a local SQLite index and uses Albumaty to extend catalog results. It supports queues, playlists, liked songs, and audio files attached to recordings for offline playback.

## Development

Install Node.js, Rust with the `wasm32-unknown-unknown` target, and `worker-build`.

```sh
npm ci
npx wrangler@4.171.0 dev --local --live-reload
```

Open [the local app](http://127.0.0.1:8787/). The Worker serves the app and API with live reload. The generated UI and SQLite assets are checked in. Run `npm run build:ui` and `npm run build:search` when their source dependencies change.

See [AGENTS.md](AGENTS.md) for the code map, verification steps, and deployment instructions.
