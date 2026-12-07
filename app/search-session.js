import { searchCatalog } from './catalog.js';
import { loadLocalCatalog } from './local-catalog.js';
import { recordingVersion } from './recording-match.js';
import { searchKey, spellingKey, versionedQuery } from './search-keys.js';

const FOUND_MS = 300_000;
const MISS_MS = 30_000;
const blank = () => ({ artists: [], albums: [], tracks: [], bestArtist: null, bestTrack: null });

export function createSearchSession(onResults, countSavedPlaylists) {
  const cache = new Map();
  const inFlight = new Map();
  let catalog;
  let active;
  const ready = loadLocalCatalog().then((value) => { catalog = value; }).catch(() => {});

  function local(query, category) {
    const phrase = searchKey(query);
    const hits = catalog?.find(query) || blank();
    const result = project({ ...blank(), ...hits, albums: category !== 'tracks' && category !== 'artist'
      && phrase ? catalog?.albumsMatching(phrase) || [] : [] }, category);
    const artist = result.artists.some((item) => searchKey(item.title).startsWith(phrase));
    const song = result.tracks.some((item) => searchKey(item.title).startsWith(phrase));
    const savedCount = category === 'all' || category === 'playlist' ? countSavedPlaylists(phrase) : 0;
    const coverage = Boolean(savedCount || result.bestArtist || result.bestTrack || result.albums.length
      || (category !== 'tracks' && (hits.matchedArtist && result.artists.length || artist))
      || (category !== 'artist' && result.tracks.length && (hits.matchedTrack || song
        || (category === 'tracks' && hits.matchedArtist))));
    return { ...result, coverage, savedCount };
  }

  function remember(query, key, raw) {
    const { phrase, variant } = versionedQuery(query);
    const relevant = (item) => searchKey(item.title.replace(/^[اأإ]غان[يى]\s+/u, '')).includes(phrase);
    const tracks = raw.songs.tracks.filter((track) => recordingVersion(track) === variant
      && versionedQuery(track.title).phrase.includes(phrase));
    const filtered = {
      ...raw, songs: { tracks }, artists: variant ? [] : raw.artists.filter(relevant),
      albums: variant ? [] : raw.albums.filter(relevant)
    };
    const result = catalog?.merge(filtered) || filtered;
    const ttl = result.songs.tracks.length || result.artists.length || result.albums.length ? FOUND_MS : MISS_MS;
    if (cache.size === 64) cache.delete(cache.keys().next().value);
    cache.set(key, { result, expires: Date.now() + ttl });
    return result;
  }

  function request(query, key) {
    if (!inFlight.has(key)) {
      const pending = searchCatalog(query, AbortSignal.timeout(10_000))
        .then((data) => remember(query, key, data)).finally(() => inFlight.delete(key));
      inFlight.set(key, pending);
    }
    return inFlight.get(key);
  }

  function show(requestState, hits, remote, status, pending = false) {
    if (active !== requestState) return;
    const result = project({
      ...hits,
      tracks: mergeRows(hits.tracks, remote?.songs.tracks, 'recordingId'),
      artists: mergeRows(hits.artists, remote?.artists, 'artistId'),
      albums: mergeRows(hits.albums, remote?.albums, 'id')
    }, requestState.category);
    const visibleRemote = remote && project({
      ...blank(), ...remote, tracks: remote.songs.tracks
    }, requestState.category);
    onResults({
      ...result, status, pending, submitted: requestState.submit,
      verified: hits.coverage || Boolean(visibleRemote && (visibleRemote.tracks.length
        || visibleRemote.artists.length || visibleRemote.albums.length)),
      tracks: result.tracks.filter((track) => !result.bestTrack || track.id !== result.bestTrack.id)
    }, pending);
  }

  async function update(state) {
    if (!catalog) await ready;
    if (active !== state) return;
    const { query, category, submit } = state;
    const hits = local(query, category);
    const key = spellingKey(query);
    const cached = cache.get(key);
    if (cached?.expires > Date.now()) return show(state, hits, cached.result);
    if (!key || !submit || hits.coverage || !navigator.onLine) return show(state, hits);
    show(state, hits, undefined, undefined, true);
    try {
      const remote = await request(query, key);
      show(state, local(query, category), remote);
    } catch (error) {
      show(state, hits, undefined, error.status === 429 ? 'limited' : 'unavailable');
    }
  }

  return {
    start(query, category, submit) {
      active = query ? { query, category, submit } : undefined;
      if (active) update(active);
    },
    stop() { active = undefined; },
    catalog: () => catalog
  };
}

function project(result, category) {
  if (category === 'all') return result;
  return {
    ...result, bestArtist: null, bestTrack: null,
    tracks: category === 'tracks' ? result.tracks : [],
    artists: category === 'artist' ? result.artists : [],
    albums: category === 'album' || category === 'playlist' ? result.albums : []
  };
}

function mergeRows(first, second = [], identity) {
  const rows = new Map();
  for (const row of [...first, ...second]) {
    const id = row[identity] || row.id;
    if (!rows.has(id)) rows.set(id, row);
  }
  return [...rows.values()];
}
