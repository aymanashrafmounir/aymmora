import { catalogStore } from './catalog-store.js';
import { albumatyArtworkUrl, restoreAlbumatyTrack } from './catalog.js';
import { officialDirectory } from './official-catalog.js';
import { oneEdit, phoneticKey, queryTokens, searchKey, titleAndArtistMatch, versionedQuery } from './search-keys.js';

const LIMIT = 100;
const artistIdentity = (id) => `artist:albumaty:${id}`;
const recordingIdentity = (id) => `recording:${id}`;
const names = (value) => [value.title, ...(value.aliases || [])].map(searchKey).filter(Boolean);

export class LocalCatalog {
  #db;
  #artists = new Map();
  #artistNames = new Map();
  #tracks = new Map();
  #trackReferences = new Map();
  #directories = new Map();
  #recordings;

  constructor(db, seed) {
    this.#db = db;
    this.#recordings = seed.recordings ?? {};
    db.exec('CREATE VIRTUAL TABLE entries USING fts5(identity UNINDEXED, kind UNINDEXED, title, context, phonetic)');
    this.#transaction(() => {
      for (const artist of seed.artists) this.#addArtist(artist);
      for (const [id, directory] of Object.entries(seed.directories)) this.#addDirectory(id, {
        ...directory,
        tracks: directory.tracks.map(restoreAlbumatyTrack)
      });
      this.#addDirectory(officialDirectory.catalogArtist.id, officialDirectory);
    });
  }

  #transaction(update) {
    this.#db.transaction(update);
  }

  #index(id, kind, value, context = []) {
    const title = names(value);
    const phonetic = [...title, ...context].flatMap(queryTokens).map(phoneticKey).filter(Boolean);
    this.#db.exec('DELETE FROM entries WHERE identity = ?', { bind: [id] });
    this.#db.exec('INSERT INTO entries VALUES (?, ?, ?, ?, ?)', {
      bind: [id, kind, title.join(' '), context.join(' '), phonetic.join(' ')]
    });
  }

  #addArtist(value) {
    const id = value.artistId || artistIdentity(value.id);
    const prior = this.#artists.get(id);
    if (prior) return prior;
    const externalIds = value.externalIds || { albumaty: value.id };
    const title = externalIds.albumaty ? value.title.replace(/^[اأإ]غان[يى]\s+/u, '') : value.title;
    const artist = { ...value, title, artistId: id, externalIds };
    this.#artists.set(id, artist);
    for (const name of new Set(names(artist))) {
      const entries = this.#artistNames.get(name) || [];
      entries.push(artist);
      this.#artistNames.set(name, entries);
    }
    this.#index(id, 'artist', artist);
    return artist;
  }

  #addTrack(value, directoryArtist) {
    const albumatyId = value.id.startsWith('albumaty-') ? value.id.slice(9) : undefined;
    const identity = this.#recordings[albumatyId];
    const id = identity?.musicbrainzId
      ? `recording:musicbrainz:${identity.musicbrainzId}`
      : (value.recordingId || recordingIdentity(value.id));
    const artist = directoryArtist || (value.artistId && this.artist(value.artistId));
    const existing = this.#tracks.get(id);
    this.#trackReferences.set(value.id, id);
    if (existing && (existing.artistId || !artist)) return existing;
    const track = {
      ...existing, ...value, artistId: artist?.artistId || value.artistId,
      artist: artist?.title || value.artist || existing?.artist || '',
      recordingId: id, duration: identity?.duration || value.duration || 0,
      aliases: identity?.aliases || value.aliases || [],
      variant: versionedQuery(value.title).variant,
      externalIds: {
        ...value.externalIds,
        ...(albumatyId ? { albumaty: albumatyId } : {}),
        ...(identity?.musicbrainzId ? { musicbrainz: identity.musicbrainzId } : {})
      },
      artworkUrl: value.artworkUrl || albumatyArtworkUrl(value.id)
    };
    this.#tracks.set(id, track);
    this.#index(id, 'track', track, artist ? names(artist) : [searchKey(track.artist)]);
    return track;
  }

  #addDirectory(id, directory) {
    const artist = directory.catalogArtist ? this.#addArtist(directory.catalogArtist) : this.artist(id);
    if (artist && directory.artworkUrl) artist.artworkUrl ||= directory.artworkUrl;
    const tracks = directory.tracks.map((track) => this.#addTrack(track, artist));
    this.#directories.set(id, { ...directory, tracks });
  }

  artist(id) {
    return this.#artists.get(id) || this.#artists.get(artistIdentity(id));
  }

  directory(id) {
    return this.#directories.get(id);
  }

  recording(id) {
    return this.#tracks.get(id) || this.#tracks.get(this.#trackReferences.get(id));
  }

  rememberDirectory(id, directory, cache = true) {
    const cached = { ...directory, catalogArtist: directory.catalogArtist || this.artist(id) };
    this.#transaction(() => this.#addDirectory(id, cached));
    if (cache) catalogStore.cacheDirectory(id, cached).catch(() => {});
    return this.directory(id);
  }

  merge(result) {
    this.#transaction(() => {
      result.artists = result.artists.map((artist) => this.#addArtist(artist));
      result.songs.tracks = result.songs.tracks.map((track) => this.#addTrack(track));
    });
    return result;
  }

  find(query) {
    const { phrase, variant } = versionedQuery(query);
    const tokens = queryTokens(phrase);
    if (!tokens.length) return { artists: [], tracks: [], bestArtist: null, bestTrack: null };
    const terms = tokens.map((token) => {
      const sound = phoneticKey(token);
      return sound.length >= 2 && sound !== token
        ? `("${token}"* OR phonetic:"${sound}"*)`
        : `"${token}"*`;
    }).join(' AND ');
    const findIds = (kind, limit) => this.#db.selectValues(
      'SELECT identity FROM entries WHERE entries MATCH ? AND kind = ? ORDER BY bm25(entries,0,0,6,2,.25) LIMIT ?',
      [terms, kind, limit]
    );
    const artists = findIds('artist', 80).map((id) => this.#artists.get(id));
    const priority = (artist) => Number(!names(artist).some((name) => name.startsWith(phrase))) * 2
      + Number(!this.directory(artist.id));
    artists.sort((left, right) => priority(left) - priority(right));
    const exactArtist = !variant && this.#artistNames.get(phrase);
    const bestArtist = exactArtist?.length === 1 ? exactArtist[0] : null;
    if (bestArtist) {
      return { artists: [bestArtist], tracks: this.directory(bestArtist.id)?.tracks || [],
        bestArtist, bestTrack: null };
    }
    if (!artists.length && !variant) {
      artists.push(...[...this.#artists.values()].filter((artist) => names(artist).some((name) => oneEdit(phrase, name))).slice(0, 8));
    }
    const tracks = findIds('track', LIMIT).map((id) => this.#tracks.get(id)).filter((track) => !variant || track.variant === variant);
    if (!tracks.length && phrase.length >= 5) {
      for (const track of this.#tracks.values()) {
        if (variant && track.variant !== variant) continue;
        const artist = track.artistId && this.artist(track.artistId);
        const titles = names(track);
        if (titles.some((title) => oneEdit(phrase, title)) ||
            (artist && titleAndArtistMatch(tokens, titles, names(artist)))) tracks.push(track);
        if (tracks.length >= 12) break;
      }
    }
    const qualified = tracks.filter((track) => {
      const artist = track.artistId && this.artist(track.artistId);
      return artist && titleAndArtistMatch(tokens, names(track), names(artist));
    });
    const exact = tracks.filter((track) => names(track).includes(phrase));
    const ordered = [...new Map([...qualified, ...exact, ...tracks].map((track) => [track.recordingId, track])).values()];
    const bestTrack = qualified[0] || (exact.length === 1 ? exact[0] : null);
    return { artists, tracks: ordered, bestArtist: null, bestTrack };
  }
}

let opening;
export function loadLocalCatalog() {
  opening ??= Promise.all([
    import('./catalog-sqlite.js'),
    fetch('./catalog-index.json').then((response) => response.json()),
    catalogStore.directories().catch(() => [])
  ]).then(async ([{ default: init }, seed, cached]) => {
    const sqlite = await init();
    const catalog = new LocalCatalog(new sqlite.oo1.DB(':memory:'), seed);
    for (const { id, directory } of cached) catalog.rememberDirectory(id, directory, false);
    return catalog;
  });
  return opening;
}
