import { albumatyArtworkUrl } from './catalog.js';
import { closeOfficialPlayback } from './official-player.js';

const CHUNK_SIZE = 192 * 1024;

function encodeChunk(blob) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.split(',')[1]);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

class AndroidAudio extends EventTarget {
  #port;
  #pending = new Map();
  #sequence = 0;
  #source = '';
  #sourceId = '';
  #metadata;
  #position = 0;
  #paused = true;
  #ready = false;
  #duration = NaN;
  #terminal;
  #volume = 1;
  #muted = false;
  #prepared = Promise.resolve();

  constructor(port) {
    super();
    this.#port = port;
    port.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      if (message.id) {
        const pending = this.#pending.get(message.id);
        if (!pending) return;
        this.#pending.delete(message.id);
        pending(message);
      }
      if (message.state) this.#update(message.state);
      if (message.transport) this.dispatchEvent(new CustomEvent('transport', { detail: message.transport }));
    };
  }

  #request(command, payload = {}) {
    const id = ++this.#sequence;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.#pending.delete(id);
        reject(new Error('Android player did not respond'));
      }, 10000);
      this.#pending.set(id, (message) => {
        clearTimeout(timer);
        if (message.error) reject(new Error(message.error));
        else resolve(message.result);
      });
      this.#port.postMessage(JSON.stringify({ id, command, ...payload }));
    });
  }

  #event(name) {
    this.dispatchEvent(new Event(name));
  }

  #update(state) {
    if (state.sourceId !== this.#sourceId) return;
    this.#position = state.position;
    if (this.#paused !== !state.playing) {
      this.#paused = !state.playing;
      this.#event(this.#paused ? 'pause' : 'play');
    }
    if (!this.#ready && state.duration > 0) {
      this.#ready = true;
      this.#duration = state.duration;
      this.#event('durationchange');
      this.#event('loadedmetadata');
    }
    this.#event('timeupdate');
    if (state.terminal !== this.#terminal) {
      this.#terminal = state.terminal;
      if (state.terminal) this.#event(state.terminal);
    }
  }

  bindTransport(player) {
    this.addEventListener('transport', ({ detail }) => {
      if (detail === 'next') player.playNext();
      if (detail === 'previous') player.playPrev();
    });
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) closeOfficialPlayback();
    });
  }

  setTrackMetadata(item) {
    const artwork = item.artworkUrl || albumatyArtworkUrl(item.id);
    this.#metadata = {
      title: item.title, artist: item.artist, album: item.album,
      artwork: artwork && new URL(artwork, location.href).href
    };
  }

  async prepareBlob(blob, signal) {
    const token = await this.#request('beginFile');
    try {
      for (let offset = 0; offset < blob.size; offset += CHUNK_SIZE) {
        signal.throwIfAborted();
        const data = await encodeChunk(blob.slice(offset, offset + CHUNK_SIZE));
        await this.#request('writeFile', { token, data });
      }
      signal.throwIfAborted();
      return 'aymmora-file:' + token;
    } catch (error) {
      this.#request('discardFile', { token }).catch(() => {});
      throw error;
    }
  }

  get src() { return this.#source; }

  set src(url) {
    this.#source = url;
    this.#sourceId = crypto.randomUUID();
    this.#ready = false;
    this.#duration = NaN;
    this.#position = 0;
    this.#terminal = undefined;
    this.#prepared = this.#request('source', {
      url, sourceId: this.#sourceId, ...this.#metadata
    });
    const sourceId = this.#sourceId;
    this.#prepared.catch(() => {
      if (sourceId === this.#sourceId) this.#event('error');
    });
  }

  removeAttribute(name) {
    if (name !== 'src') return;
    this.#source = '';
    this.#sourceId = '';
    this.#ready = false;
    this.#paused = true;
    this.#duration = NaN;
    this.#position = 0;
    this.#event('emptied');
  }

  load() {}

  clear() {
    return this.#request('clear').then(() => true, () => false);
  }

  play() {
    const sourceId = this.#sourceId;
    return this.#prepared.then(() => {
      if (sourceId === this.#sourceId) return this.#request('play', { sourceId });
    });
  }

  pause() {
    this.#request('pause').catch(() => {});
  }

  get paused() { return this.#paused; }
  get ended() { return this.#terminal === 'ended'; }
  get duration() { return this.#duration; }
  get readyState() { return this.#ready ? HTMLMediaElement.HAVE_METADATA : HTMLMediaElement.HAVE_NOTHING; }
  get currentTime() { return this.#position; }

  set currentTime(position) {
    this.#position = position;
    this.#request('seek', { position, sourceId: this.#sourceId }).catch(() => {});
  }

  get volume() { return this.#volume; }

  set volume(value) {
    this.#volume = value;
    this.#setVolume();
  }

  get muted() { return this.#muted; }

  set muted(value) {
    this.#muted = value;
    this.#setVolume();
  }

  #setVolume() {
    this.#request('volume', { volume: this.#muted ? 0 : this.#volume }).catch(() => {});
  }
}

export function createAndroidAudio() {
  return window.AymmoraAndroid ? new AndroidAudio(window.AymmoraAndroid) : null;
}
