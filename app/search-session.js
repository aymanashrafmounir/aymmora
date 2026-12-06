import { searchCatalog } from './catalog.js';
import { loadLocalCatalog } from './local-catalog.js';
import { searchKey, versionedQuery } from './search-keys.js';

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
      : category === 'tracks' ? { ...hits, artists: [], bestArtist: null } : { ...blank(), ...hits };
  }

  function combine(request, remote) {
    const hits = local(request.query, request.category);
    if (hits.bestArtist && request.category === 'all') {
      const songs = remote?.songs.tracks.filter((track) =>
        track.artistId === hits.bestArtist.artistId || track.artistId === hits.bestArtist.id) || [];
      return { ...hits, tracks: mergeRows(hits.tracks, songs, 'recordingId'), unavailable: remote?.unavailable };
    }
    const tracks = mergeRows(hits.tracks, remote?.songs.tracks || [], 'recordingId');
    const artists = mergeRows(hits.artists, remote?.artists || [], 'artistId');
    const bestTrack = request.category === 'all' ? hits.bestTrack : null;
    return {
      ...hits, bestTrack, artists, albums: remote?.albums || [], unavailable: remote?.unavailable,
      tracks: tracks.filter((track) => !bestTrack || (track.recordingId || track.id) !== (bestTrack.recordingId || bestTrack.id))
    };
  }

  function hasCoverage(request) {
    const hits = local(request.query, request.category);
    if (request.category === 'artist') return Boolean(hits.bestArtist);
    return Boolean(hits.bestTrack || (hits.bestArtist &&
      (!hits.bestArtist.externalIds.albumaty || hits.tracks.length >= 6)));
  }

  async function fetchMissing(request) {
    await ready;
    if (request !== active) return;
    if (!navigator.onLine || hasCoverage(request)) {
      onResults(combine(request), false);
      return;
    }
    const key = `${request.category}/${searchKey(request.query)}`;
    if (cache.has(key) && Date.now() - cache.get(key).at < CACHE_MS) {
      onResults(combine(request, cache.get(key).result), false);
      return;
    }
    cancel = new AbortController();
    const signal = AbortSignal.any([cancel.signal, AbortSignal.timeout(12000)]);
    const { bestArtist } = local(request.query, request.category);
    const upstreamQuery = bestArtist ? (bestArtist.albumatyName || bestArtist.title) : request.query;
    let result = await searchCatalog(upstreamQuery, request.category, signal);
    if (request !== active) return;
    const { variant } = versionedQuery(request.query);
    if (variant) result.songs.tracks = result.songs.tracks.filter((track) => versionedQuery(track.title).variant === variant);
    if (catalog) result = catalog.merge(result);
    if (!result.unavailable) {
      if (cache.size >= 32) cache.delete(cache.keys().next().value);
      cache.set(key, { at: Date.now(), result });
    }
    onResults(combine(request, result), false);
  }

  function start(query, category, submit) {
    stop();
    if (!query) return;
    const request = { query, category };
    active = request;
    const waiting = navigator.onLine && !hasCoverage(request);
    onResults(combine(request), waiting);
    ready.then(() => {
      if (request === active) onResults(combine(request), navigator.onLine && !hasCoverage(request));
    });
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
