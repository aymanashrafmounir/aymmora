import { els } from './app-dom.js';
import { state } from './app-state.js';
import { updateTransportAvailability } from './player-view.js';
import { el, sourceBadge } from './ui-elements.js';
import { icon } from './vendor-ui.js';

export function renderQueues(player, trackContextMenu) {
  updateTransportAvailability(player);
  const count = state.queue.length;
  els.queueCountLabel.textContent = `(${count})`;
  els.mobQueueCount.textContent = String(count);

  const buildInto = (container) => {
    container.innerHTML = '';
    if (count === 0) {
      container.appendChild(el('div', 'empty-box', 'Your queue is empty. Search Albumaty or open a playlist.'));
      return;
    }

    state.queue.forEach((item, idx) => {
      const isCur = idx === state.currentIndex;
      const card = el('div', `queue-item${isCur ? ' active' : ''}`);
      const currentIndex = () => state.queue.findIndex((entry) => entry.uid === item.uid);
      trackContextMenu.attach(card, () => state.queue[currentIndex()], {
        play: () => player.loadAndPlayIndex(currentIndex(), true),
        remove: () => player.removeQueueItem(currentIndex())
      });

      const top = el('div', 'queue-item-top');
      const idxBtn = el('button', 'queue-idx-btn', isCur ? icon('play', { filled: true }) : String(idx + 1));
      idxBtn.type = 'button';
      idxBtn.title = `Play ${item.title}`;
      idxBtn.addEventListener('click', () => player.loadAndPlayIndex(idx, true));

      const meta = el('div', 'queue-meta');
      meta.appendChild(el('div', 'queue-title', item.title));
      const sub = el('div', 'queue-sub');
      sub.append(
        el('span', '', item.artist),
        sourceBadge(item.sourceLabel)
      );
      meta.appendChild(sub);

      top.append(idxBtn, meta);
      card.appendChild(top);

      const actions = el('div', 'queue-item-actions');
      const moveGrp = el('div', 'queue-head-btns');
      const upBtn = el('button', 'q-btn', icon('arrow-up'));
      upBtn.type = 'button';
      upBtn.setAttribute('aria-label', 'Move up in queue');
      upBtn.disabled = idx === 0;
      upBtn.addEventListener('click', () => player.moveQueueItem(idx, idx - 1));

      const downBtn = el('button', 'q-btn', icon('arrow-down'));
      downBtn.type = 'button';
      downBtn.setAttribute('aria-label', 'Move down in queue');
      downBtn.disabled = idx === state.queue.length - 1;
      downBtn.addEventListener('click', () => player.moveQueueItem(idx, idx + 1));
      moveGrp.append(upBtn, downBtn);

      const remBtn = el('button', 'q-btn', 'Remove');
      remBtn.type = 'button';
      remBtn.addEventListener('click', () => player.removeQueueItem(idx));

      actions.append(moveGrp, remBtn);
      card.appendChild(actions);
      container.appendChild(card);
    });
  };

  buildInto(els.desktopQueueList);
  buildInto(els.mobileQueueList);
}

export function bindQueueControls(player) {
  els.shuffleQueueBtn.addEventListener('click', () => player.shuffleQueue());
  els.mobileShuffleBtn.addEventListener('click', () => player.shuffleQueue());
  els.clearQueueBtn.addEventListener('click', () => player.clearQueue());
  els.mobileClearBtn.addEventListener('click', () => player.clearQueue());
  els.toggleQueueBtn.addEventListener('click', () => {
    const collapsed = els.appShell.classList.toggle('queue-collapsed');
    els.toggleQueueBtn.setAttribute('aria-expanded', String(!collapsed));
  });
}
