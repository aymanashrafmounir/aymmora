import { els } from './app-dom.js';
import { isLiked, state } from './app-state.js';
import { albumatyArtworkUrl } from './catalog.js';
import { appendArtwork, el, formatTime, sourceBadge } from './ui-elements.js';
import { icon } from './vendor-ui.js';

function addTrackArtwork(container, track) {
  appendArtwork(container, track.artworkUrl || albumatyArtworkUrl(track.id));
}

export function createTrackViews({ player, toggleLike, openPlaylistPicker, trackContextMenu }) {
  function buildTrackCard(track) {
    const card = el('div', 'media-card');
    trackContextMenu.attach(card, () => track);
    const art = el('div', 'card-art');
    art.style.background = track.accent || 'linear-gradient(135deg, #0d9488, #1e293b)';
    addTrackArtwork(art, track);
    art.appendChild(sourceBadge(track.sourceLabel));

    const playFab = el('button', 'card-play-fab', icon('play', { filled: true }));
    playFab.type = 'button';
    playFab.title = `Play ${track.title}`;
    playFab.setAttribute('aria-label', `Play ${track.title}`);
    playFab.addEventListener('click', () => player.playTrackImmediately(track));
    art.appendChild(playFab);

    const info = el('div');
    info.append(
      el('div', 'card-title', track.title),
      el('div', 'card-sub', `${track.artist} • ${formatTime(track.duration)}`)
    );

    const footer = el('div', 'card-footer');
    const qBtn = el('button', 'btn btn-secondary btn-xs', '+ Queue');
    qBtn.type = 'button';
    qBtn.addEventListener('click', () => player.enqueueTrack(track, true));

    const actions = el('div', 'card-actions');
    const liked = isLiked(track.id);
    const likeBtn = el('button', `icon-btn${liked ? ' liked' : ''}`, icon('heart', { filled: liked }));
    likeBtn.type = 'button';
    likeBtn.title = liked ? 'Unlike' : 'Like';
    likeBtn.setAttribute('aria-label', `Like ${track.title}`);
    likeBtn.setAttribute('aria-pressed', String(liked));
    likeBtn.addEventListener('click', () => toggleLike(track));

    const plBtn = el('button', 'icon-btn', icon('playlist-add'));
    plBtn.type = 'button';
    plBtn.title = 'Add to playlist';
    plBtn.setAttribute('aria-label', `Add ${track.title} to playlist`);
    plBtn.addEventListener('click', () => openPlaylistPicker(track));

    actions.append(likeBtn, plBtn);
    footer.append(qBtn, actions);

    card.append(art, info, footer);
    return card;
  }

  function buildTrackRow(track, { onRemoveFromContext = null, removeLabel = 'Remove' } = {}) {
    const row = el('div', 'track-row');
    trackContextMenu.attach(row, () => track);
    row.dataset.trackId = track.id;
    if (track.recordingId) row.dataset.recordingId = track.recordingId;
    if (state.queue[state.currentIndex]?.id === track.id) {
      row.classList.add('playing');
    }

    const playBtn = el('button', 'row-play-btn', icon('play', { filled: true }));
    playBtn.type = 'button';
    playBtn.title = `Play ${track.title}`;
    playBtn.setAttribute('aria-label', `Play ${track.title}`);
    playBtn.addEventListener('click', () => player.playTrackImmediately(track));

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
    const liked = isLiked(track.id);
    const likeBtn = el('button', `icon-btn${liked ? ' liked' : ''}`, icon('heart', { filled: liked }));
    likeBtn.type = 'button';
    likeBtn.title = liked ? 'Remove from Liked Songs' : 'Save to Liked Songs';
    likeBtn.setAttribute('aria-label', `Like ${track.title}`);
    likeBtn.setAttribute('aria-pressed', String(liked));
    likeBtn.addEventListener('click', () => toggleLike(track));

    const plBtn = el('button', 'btn btn-ghost btn-xs', '+ Playlist');
    plBtn.type = 'button';
    plBtn.addEventListener('click', () => openPlaylistPicker(track));

    const qBtn = el('button', 'btn btn-secondary btn-xs', '+ Queue');
    qBtn.type = 'button';
    qBtn.addEventListener('click', () => player.enqueueTrack(track, true));

    if (track.sourceType !== 'official') actions.append(likeBtn, plBtn);
    actions.append(qBtn);

    if (onRemoveFromContext) {
      const remBtn = el('button', 'btn btn-ghost btn-xs', removeLabel);
      remBtn.type = 'button';
      remBtn.addEventListener('click', onRemoveFromContext);
      actions.appendChild(remBtn);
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
