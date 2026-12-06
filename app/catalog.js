export const apiOrigin = ['http://127.0.0.1:41731', 'http://localhost:41731'].includes(location.origin)
  ? location.origin.replace(/:41731$/, ':8787')
  : '';

const ALBUMATY_TRACK_ID = /^albumaty-(\d{1,10})$/;

export function isAlbumatyTrack(track) {
  return track?.sourceType === 'albumaty' && ALBUMATY_TRACK_ID.test(track.id);
}

export function isCatalogTrack(track) {
  return isAlbumatyTrack(track) || (track?.sourceType === 'official' &&
    /^musicbrainz-[a-f0-9-]{36}$/.test(track.id));
}

async function requestAlbumaty(path, signal) {
  const response = await fetch(`${apiOrigin}/api/albumaty/${path}`, { signal });
  const data = await response.json();
  if (!response.ok) throw new Error(data.error || 'Albumaty is temporarily unavailable');
  return data;
}

function albumatyTrack({ id, title, artist, artistId, album, duration, sourceUrl, artworkUrl }) {
  return {
    id: `albumaty-${id}`,
    title,
    artist,
    artistId: artistId ? `artist:albumaty:${artistId}` : undefined,
    album,
    duration,
    sourceUrl,
    artworkUrl,
    sourceType: 'albumaty',
    sourceLabel: 'Albumaty',
    format: 'MP3'
  };
}

export async function searchAlbumaty(query, signal, includeCollections = false) {
  const params = new URLSearchParams({ q: query });
  if (includeCollections) params.set('include', 'collections');
  const { tracks, total = tracks.length, collections } = await requestAlbumaty(`search?${params}`, signal);
  return { tracks: tracks.map(albumatyTrack), total, collections };
}

export async function searchAlbumatyCollections(kind, query, signal) {
  const data = await requestAlbumaty(`collections?${new URLSearchParams({ kind, q: query })}`, signal);
  return data.items;
}

export async function searchCatalog(query, category, signal) {
  const result = { songs: { tracks: [], total: 0 }, artists: [], albums: [], unavailable: false };
  try {
    if (category === 'all' || category === 'tracks') {
      const { tracks, total, collections } = await searchAlbumaty(query, signal, category === 'all');
      result.songs = { tracks, total };
      if (collections) Object.assign(result, collections);
    } else if (category === 'artist') {
      result.artists = await searchAlbumatyCollections('artist', query, signal);
    } else if (category === 'album' || category === 'playlist') {
      result.albums = await searchAlbumatyCollections('album', query, signal);
    }
  } catch {
    result.unavailable = true;
  }
  return result;
}

export async function loadAlbumatyCollection(kind, item, signal) {
  const { tracks, albums = [], artworkUrl } = await requestAlbumaty(
    `collections/${kind}/${encodeURIComponent(item.id)}`, signal
  );
  return {
    tracks: tracks.map((track) => albumatyTrack({
      ...track,
      artist: track.artist || (kind === 'artist' ? item.title : ''),
      artworkUrl: track.artworkUrl || item.artworkUrl
    })),
    albums,
    artworkUrl
  };
}

export function restoreAlbumatyTrack(track) {
  return albumatyTrack({
    ...track,
    sourceUrl: `https://www.albumaty.com/song/${track.id}.html`
  });
}

export function loadAlbumatyTrack(trackId, signal) {
  const id = encodeURIComponent(trackId.slice('albumaty-'.length));
  return requestAlbumaty(`tracks/${id}`, signal);
}

export function albumatyArtworkUrl(trackId) {
  const match = ALBUMATY_TRACK_ID.exec(trackId);
  return match ? `${apiOrigin}/api/albumaty/artwork/${match[1]}` : '';
}

export function albumatyCollectionArtworkUrl(kind, id) {
  if ((kind !== 'artist' && kind !== 'album') || !/^\d{1,10}$/.test(id)) return '';
  return `${apiOrigin}/api/albumaty/artwork/${kind}/${id}`;
}

