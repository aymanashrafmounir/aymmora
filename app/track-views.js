import { els } from './app-dom.js';
import { isLiked, state } from './app-state.js';
import { albumatyArtworkUrl } from './catalog.js';
import { appendArtwork, el, formatTime, iconButton, sourceBadge } from './ui-elements.js';
import { icon } from './vendor-ui.js';

function addTrackArtwork(container, track) {
  appendArtwork(container, track.artworkUrl || albumatyArtworkUrl(track.id));
}

export function createTrackViews({ player, toggleLike, openPlaylistPicker, trackContextMenu }) {
  function queueButton(track) {
    return iconButton('queue-add', `Add ${track.title} to queue`, () => player.enqueueTrack(track, true));
  }

  function libraryButtons(track) {
    if (track.sourceType === 'official') return [];
    const liked = isLiked(track.id);
    const like = iconButton('heart', `Like ${track.title}`, () => toggleLike(track), {
      className: `icon-btn icon-action${liked ? ' liked' : ''}`,
      filled: liked
    });
    like.title = liked ? 'Remove from Liked Songs' : 'Save to Liked Songs';
    like.setAttribute('aria-pressed', String(liked));
    const playlist = iconButton('playlist-add', `Add ${track.title} to playlist`, () => openPlaylistPicker(track));
    return [like, playlist];
  }

  function buildTrackCard(track) {
    const card = el('div', 'media-card');
    trackContextMenu.attach(card, () => track);
    const art = el('div', 'card-art');
    art.style.background = track.accent || 'linear-gradient(135deg, #0d9488, #1e293b)';
    addTrackArtwork(art, track);
    art.appendChild(sourceBadge(track.sourceLabel));

    const playFab = iconButton('play', `Play ${track.title}`, () => player.playTrackImmediately(track),
      { className: 'card-play-fab', filled: true });
    art.appendChild(playFab);

    const info = el('div');
    info.append(
      el('div', 'card-title', track.title),
      el('div', 'card-sub', `${track.artist} • ${formatTime(track.duration)}`)
    );

    const footer = el('div', 'card-footer');
    const actions = el('div', 'card-actions');
    actions.append(...libraryButtons(track), queueButton(track));
    footer.append(actions);

    card.append(art, info, footer);
    return card;
  }

  function buildTrackRow(track, { onRemoveFromContext = null } = {}) {
    const row = el('div', 'track-row');
    trackContextMenu.attach(row, () => track);
    row.dataset.trackId = track.id;
    if (track.recordingId) row.dataset.recordingId = track.recordingId;
    if (state.queue[state.currentIndex]?.id === track.id) {
      row.classList.add('playing');
    }

    const playBtn = iconButton('play', `Play ${track.title}`, () => player.playTrackImmediately(track),
      { className: 'row-play-btn', filled: true });

    const art = el('div', 'row-art');
    art.style.background = track.accent || 'linear-gradient(135deg, #1e293b, #0f172a)';
    art.append(icon('music'));
    addTrackArtwork(art, track);

    const meta = el('div', 'row-meta');
    meta.appendChild(el('div', 'row-title', track.title));
    const sub = el('div', 'row-sub');
    sub.append(
      el('span', '', track.artist),
      sourceBadge(track.sourceLabel)
    );
    meta.appendChild(sub);

    const dur = el('span', 'row-duration', track.duration ? formatTime(track.duration) : '');

    const actions = el('div', 'row-actions');
    actions.append(...libraryButtons(track), queueButton(track));

    if (onRemoveFromContext) {
      actions.append(iconButton('close', `Remove ${track.title} from playlist`, onRemoveFromContext));
    }

    row.append(playBtn, art, meta, dur, actions);
    return row;
  }

  function renderRecent() {
    if (state.recentTracks.length === 0) {
      els.recentSection.hidden = true;
      return;
    }
    els.recentSection.hidden = false;
    els.homeRecentGrid.innerHTML = '';
    state.recentTracks.slice(0, 4).forEach((t) => els.homeRecentGrid.appendChild(buildTrackCard(t)));
  }

  return { buildTrackRow, renderRecent };
}
