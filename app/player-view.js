import { els } from './app-dom.js';
import { isLiked, state } from './app-state.js';
import { albumatyArtworkUrl } from './catalog.js';
import { appendArtwork, el, formatTime, updateRangeFill } from './ui-elements.js';
import { icon } from './vendor-ui.js';

export function showTrackLoading() {
  els.deckSourceBadge.textContent = 'Loading recording…';
}

export function showPlaybackSource(label) {
  els.deckSourceBadge.textContent = label;
}

export function showAlbumatyPlaybackError(item) {
  if (!item.sourceUrl) {
    showPlaybackSource('Recording temporarily unavailable');
    updatePlayPauseUI(false);
    return;
  }
  const link = el('a', '', 'Open in Albumaty');
  link.href = item.sourceUrl;
  link.target = '_blank';
  link.rel = 'noopener noreferrer';
  els.deckSourceBadge.replaceChildren(link);
  updatePlayPauseUI(false);
}

export function updateDeckUI(item) {
  els.nowPlayingArt.replaceChildren();
  els.nowPlayingTitle.textContent = item?.title || 'Nothing playing';
  els.nowPlayingArtist.textContent = item?.artist || '';
  els.nowPlayingArtist.hidden = !item?.artist;
  if (item) appendArtwork(els.nowPlayingArt, item.artworkUrl || albumatyArtworkUrl(item.id));
  if (!item) {
    els.deckTitle.textContent = 'Choose a track to play';
    els.deckArtist.textContent = 'Search for music on Albumaty';
    els.deckSourceBadge.textContent = 'Idle';
    els.deckArt.style.backgroundImage = '';
    els.deckEq.style.display = 'flex';
    els.currentTimeLabel.textContent = '0:00';
    els.durationLabel.textContent = '0:00';
    els.seekSlider.value = 0;
    els.seekSlider.max = 100;
    updateRangeFill(els.seekSlider);
    updateDeckLikeButton();
    return;
  }

  els.deckTitle.textContent = item.title;
  els.deckArtist.textContent = item.artist;
  els.deckSourceBadge.textContent = item.sourceLabel;
  els.durationLabel.textContent = item.duration ? formatTime(item.duration) : '0:00';

  const artworkUrl = item.artworkUrl || albumatyArtworkUrl(item.id);
  if (artworkUrl) {
    els.deckArt.style.backgroundImage = `url("${artworkUrl}")`;
    els.deckEq.style.display = 'none';
  } else {
    els.deckArt.style.backgroundImage = '';
    els.deckEq.style.display = 'flex';
  }

  updateDeckLikeButton();

  if ('mediaSession' in navigator) {
    try {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: item.title,
        artist: item.artist,
        album: item.sourceLabel
      });
    } catch {
      // Ignore MediaSession errors
    }
  }
}

export function updateDeckLikeButton() {
  const cur = state.queue[state.currentIndex];
  const liked = cur ? isLiked(cur.id) : false;
  els.deckLikeBtn.disabled = els.deckAddPlaylistBtn.disabled = !cur || cur.sourceType === 'official';
  els.deckLikeBtn.replaceChildren(icon(liked ? 'check-circle' : 'heart'));
  els.deckLikeBtn.setAttribute('aria-pressed', String(liked));
  els.deckLikeBtn.classList.toggle('liked', liked);
}

export function updatePlayPauseUI(isPlaying) {
  els.playIcon.hidden = isPlaying;
  els.pauseIcon.hidden = !isPlaying;
  const label = isPlaying ? 'Pause' : 'Play';
  els.playPauseBtn.title = label;
  els.playPauseBtn.setAttribute('aria-label', label);
  els.deckEq.classList.toggle('playing', isPlaying);
  renderTrackListsPlayingState();
}

export function updateTransportAvailability(player) {
  const hasTracks = state.queue.length > 0;
  els.playerShuffleBtn.disabled = state.queue.length < 2;
  els.prevBtn.disabled = !hasTracks;
  els.playPauseBtn.disabled = !hasTracks || player.isLoading;
  els.nextBtn.disabled = player.nextTrackIndex() === -1;
}

export function updateRepeatUI(player) {
  const modes = { off: 'Off', all: 'All tracks', one: 'Current track' };
  const label = `Repeat: ${modes[state.repeatMode]}`;
  els.repeatBtn.replaceChildren(icon(state.repeatMode === 'one' ? 'repeat-one' : 'repeat'));
  els.repeatBtn.title = label;
  els.repeatBtn.setAttribute('aria-label', label);
  els.repeatBtn.classList.toggle('active', state.repeatMode !== 'off');
  updateTransportAvailability(player);
}

function renderTrackListsPlayingState() {
  const curId = state.queue[state.currentIndex]?.id || null;
  document.querySelectorAll('.track-row[data-track-id]').forEach((row) => {
    row.classList.toggle('playing', Boolean(curId && row.dataset.trackId === curId));
  });
}
