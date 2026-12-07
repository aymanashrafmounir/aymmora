import { el } from './ui-elements.js';

let current;

function dismissOfficialPlayback(dialog) {
  if (current === dialog) current = undefined;
  dialog.querySelector('iframe')?.remove();
  dialog.close();
  dialog.remove();
}

export function closeOfficialPlayback() {
  if (current) dismissOfficialPlayback(current);
}

export function showOfficialPlayback(videoId, track) {
  if (!/^[A-Za-z0-9_-]{11}$/.test(videoId)) return false;
  closeOfficialPlayback();
  const dialog = el('dialog', 'modal-dialog');
  const card = el('div', 'modal-card');
  const title = el('h2', '', track.title);
  const close = el('button', 'btn btn-secondary', 'Close');
  const open = el('a', 'btn btn-secondary', 'Open on YouTube');
  const frame = document.createElement('iframe');
  close.type = 'button';
  close.addEventListener('click', () => dismissOfficialPlayback(dialog));
  open.href = `https://www.youtube.com/watch?v=${videoId}`;
  open.target = '_blank';
  open.rel = 'noopener';
  frame.title = `${track.title} · Official YouTube player`;
  frame.src = `https://www.youtube.com/embed/${videoId}`;
  frame.allow = 'encrypted-media; fullscreen; picture-in-picture';
  frame.referrerPolicy = 'strict-origin-when-cross-origin';
  frame.style.cssText = 'width:100%;height:auto;aspect-ratio:16/9;border:0';
  open.addEventListener('click', () => {
    frame.remove();
    dialog.close();
  });
  card.append(title, frame, open, close);
  dialog.append(card);
  document.body.append(dialog);
  current = dialog;
  dialog.addEventListener('cancel', (event) => {
    event.preventDefault();
    dismissOfficialPlayback(dialog);
  });
  dialog.addEventListener('close', () => dismissOfficialPlayback(dialog), { once: true });
  dialog.showModal();
  return true;
}
