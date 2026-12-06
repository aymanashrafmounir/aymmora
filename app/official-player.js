import { el } from './ui-elements.js';

let current;

export function closeOfficialPlayback() {
  current?.close();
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
  close.addEventListener('click', () => dialog.close());
  open.href = `https://www.youtube.com/watch?v=${videoId}`;
  open.target = '_blank';
  open.rel = 'noopener';
  frame.title = `${track.title} · Official YouTube player`;
  frame.src = `https://www.youtube.com/embed/${videoId}`;
  frame.allow = 'encrypted-media; fullscreen; picture-in-picture';
  frame.referrerPolicy = 'strict-origin-when-cross-origin';
  frame.style.cssText = 'width:100%;height:auto;aspect-ratio:16/9;border:0';
  card.append(title, frame, open, close);
  dialog.append(card);
  document.body.append(dialog);
  current = dialog;
  dialog.addEventListener('close', () => {
    dialog.remove();
    if (current === dialog) current = undefined;
  }, { once: true });
  dialog.showModal();
  return true;
}
