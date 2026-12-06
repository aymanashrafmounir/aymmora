import { loadAlbumatyCollection, searchCatalog } from './catalog.js';
import { loadLocalCatalog } from './local-catalog.js';
import { spellingKey, versionedQuery } from './search-keys.js';

const DEBOUNCE_MS = 400;
const CACHE_MS = 180_000;
const blank = () => ({ artists: [], albums: [], tracks: [], bestArtist: null, bestTrack: null });

export function createSearchSession(onResults) {
  const cache = new Map();
  let catalog;
  let active;
  let timer;
  let cancel;
  const ready = loadLocalCatalog().then((value) => { catalog = value; }).catch(() => {});

  function stop() {
    active = undefined;
    clearTimeout(timer);
    cancel?.abort();
  }

  function local(query, category) {
    if (!catalog || category === 'album' || category === 'playlist') return blank();
    const hits = catalog.find(query);
    return category === 'artist' ? { ...hits, tracks: [], bestTrack: null }
      : category === 'tracks' ? { ...hits, artists: [], bestArtist: null, directoryArtist: hits.bestArtist }
      : { ...blank(), ...hits };
  }

  function combine(hits, category, remote) {
    if (hits.bestArtist && category === 'all') {
      const songs = remote?.songs.tracks.filter((track) =>
        track.artistId === hits.bestArtist.artistId || track.artistId === hits.bestArtist.id) || [];
      return { ...hits, tracks: mergeRows(hits.tracks, songs, 'recordingId'), unavailable: remote?.unavailable };
    }
    const tracks = mergeRows(hits.tracks, remote?.songs.tracks || [], 'recordingId');
    const artists = mergeRows(hits.artists, remote?.artists || [], 'artistId');
    const bestTrack = category === 'all' ? hits.bestTrack : null;
    return {
      ...hits, bestTrack, artists, albums: remote?.albums || [], unavailable: remote?.unavailable,
      tracks: tracks.filter((track) => !bestTrack || (track.recordingId || track.id) !== (bestTrack.recordingId || bestTrack.id))
    };
  }

  function hasCoverage(hits, category) {
    if (category === 'artist') return hits.matchedArtist;
    if (category === 'all' && hits.matchedArtist && !hits.bestArtist) return true;
    const artist = hits.bestArtist ?? hits.directoryArtist;
    return Boolean(hits.matchedTrack || (artist && (!artist.externalIds.albumaty || hits.tracks.length >= 6)));
  }

  function showLocal(request) {
    const hits = local(request.query, request.category);
    const waiting = navigator.onLine && !hasCoverage(hits, request.category);
    onResults(combine(hits, request.category), waiting);
  }

  async function fetchArtist(request, artist, signal) {
    if (!catalog.hasFreshDirectory(artist.id)) {
      try {
        const directory = await loadAlbumatyCollection('artist', artist, signal);
        if (request !== active) return;
        catalog.rememberDirectory(artist.id, directory);
      } catch {
        if (request !== active) return;
        const hits = local(request.query, request.category);
        onResults({ ...combine(hits, request.category), unavailable: true }, false);
        return;
      }
    }
    onResults(combine(local(request.query, request.category), request.category), false);
  }

  async function fetchMissing(request) {
    await ready;
    if (request !== active) return;
    const { query, category } = request;
    const hits = local(query, category);
    if (!navigator.onLine || hasCoverage(hits, category)) {
      onResults(combine(hits, category), false);
      return;
    }
    const key = `${category}/${spellingKey(query)}`;
    if (cache.has(key) && Date.now() - cache.get(key).at < CACHE_MS) {
      onResults(combine(hits, category, cache.get(key).result), false);
      return;
    }
    cancel = new AbortController();
    const signal = AbortSignal.any([cancel.signal, AbortSignal.timeout(12000)]);
    if (category === 'all' || category === 'tracks') {
      const artist = hits.bestArtist ?? hits.directoryArtist ?? catalog?.artistInQuery(query);
      if (artist?.externalIds.albumaty) return fetchArtist(request, artist, signal);
    }
    let result = await searchCatalog(query, category, signal);
    if (request !== active) return;
    const { variant } = versionedQuery(query);
    if (variant) result.songs.tracks = result.songs.tracks.filter((track) => versionedQuery(track.title).variant === variant);
    if (catalog) result = catalog.merge(result);
    if (!result.unavailable) {
      if (cache.size >= 32) cache.delete(cache.keys().next().value);
      cache.set(key, { at: Date.now(), result });
    }
    onResults(combine(local(query, category), category, result), false);
  }

  function start(query, category, submit) {
    stop();
    if (!query) return;
    const request = { query, category };
    active = request;
    showLocal(request);
    if (!catalog) ready.then(() => { if (request === active) showLocal(request); });
    timer = setTimeout(() => fetchMissing(request), submit ? 0 : DEBOUNCE_MS);
  }

  return { start, stop, catalog: () => catalog };
}

function mergeRows(first, second, identity) {
  const rows = new Map();
  for (const row of [...first, ...second]) {
    const id = row[identity] || row.id;
    if (!rows.has(id)) rows.set(id, row);
  }
  return [...rows.values()];
}
