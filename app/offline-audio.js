import { catalogStore } from './catalog-store.js';
import { apiOrigin, isAlbumatyTrack, loadAlbumatyTrack } from './catalog.js';
import { loadLocalCatalog } from './local-catalog.js';
import { recordingMatchKey } from './search-keys.js';
import { el } from './ui-elements.js';

const supported = 'audio/*,.mp3,.m4a,.aac,.ogg,.opus,.flac,.wav';
const maxBytes = 60 * 1024 * 1024;
let notice;

function show(message) {
  if (!notice) {
    notice = el('p', 'account-sync-notice');
    notice.setAttribute('role', 'status');
    document.body.append(notice);
  }
  notice.textContent = message;
}

export function chooseOfflineAudio(track) {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = supported;
  input.addEventListener('change', async () => {
    const file = input.files?.[0];
    if (!file) return;
    try {
      await saveOfflineAudio(track, file);
      show(`Saved “${track.title}” on this device.`);
    } catch (error) {
      show(error.message || 'Could not attach the audio file.');
    }
  }, { once: true });
  input.click();
}

export async function saveOfflineAudio(track, file) {
  if (!file.size || file.size > maxBytes) throw new Error('Choose an audio file up to 60 MB.');
  const { parseBlob } = await import('./catalog-audio-tags.js');
  const { common, format } = await parseBlob(file, { skipCovers: true, duration: true });
  const catalog = await loadLocalCatalog().catch(() => null);
  const recording = catalog?.recording(track.id) || track;
  const artist = catalog?.artist(recording.artistId);
  const titles = [recording.title, ...(recording.aliases || [])].map(recordingMatchKey);
  const artists = [track.artist, recording.artist, artist?.title, ...(artist?.aliases || [])].map(recordingMatchKey);
  if (!common.title || !common.artist ||
      !titles.includes(recordingMatchKey(common.title)) || !artists.includes(recordingMatchKey(common.artist))) {
    throw new Error('The file tags must match this song and artist.');
  }
  let expectedDuration = recording.duration || track.duration;
  if (!expectedDuration && isAlbumatyTrack(track) && navigator.onLine) {
    const metadata = await loadAlbumatyTrack(track.id, AbortSignal.timeout(8000)).catch(() => null);
    expectedDuration = metadata?.duration;
  }
  if (!expectedDuration) throw new Error('The catalog has no verified duration for this recording.');
  if (!format.duration || !format.codec || Math.abs(format.duration - expectedDuration) > 10) {
    throw new Error('The file duration or audio format does not match.');
  }
  const bytes = await file.arrayBuffer();
  const id = recording.recordingId || `recording:${track.id}`;
  await catalogStore.saveFile(id, { title: track.title, artist: track.artist,
    local: true, blob: new Blob([bytes], { type: file.type }) });
}

export async function resolveRecording(track, signal) {
  const catalog = track.recordingId ? null : await loadLocalCatalog().catch(() => null);
  const id = track.recordingId || catalog?.recording(track.id)?.recordingId || `recording:${track.id}`;
  const stored = await catalogStore.file(id).catch(() => null);
  signal.throwIfAborted();
  if (stored) return stored;
  const params = new URLSearchParams({ id });
  if (isAlbumatyTrack(track)) params.set('albumaty', track.id.slice('albumaty-'.length));
  try {
    const response = await fetch(`${apiOrigin}/api/recordings?${params}`, { signal });
    if (response.ok) return response.json();
    if (response.status !== 404) throw new Error('Recording temporarily unavailable');
  } catch (error) {
    signal.throwIfAborted();
    if (error.name !== 'TypeError') throw error;
  }
  if (isAlbumatyTrack(track)) return loadAlbumatyTrack(track.id, signal);
  throw new Error('Recording temporarily unavailable');
}
