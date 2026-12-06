import '@awesome.me/webawesome/dist/styles/themes/default.css';
import '@awesome.me/webawesome/dist/components/button/button.js';
import '@awesome.me/webawesome/dist/components/badge/badge.js';
import {
  ArrowDown, ArrowUp, CircleCheck, Download, Heart, House, LibraryBig, ListMusic, ListPlus,
  Maximize, Minimize, Music2, Pause, Play, Plus, Repeat1, Repeat2, Search, Shuffle, SkipBack,
  SkipForward, UserRound, Volume2, VolumeX, X, createElement
} from 'lucide';

const icons = {
  'arrow-down': ArrowDown,
  'arrow-up': ArrowUp,
  'check-circle': CircleCheck,
  download: Download,
  heart: Heart,
  home: House,
  library: LibraryBig,
  maximize: Maximize,
  minimize: Minimize,
  music: Music2,
  pause: Pause,
  play: Play,
  'playlist-add': ListPlus,
  plus: Plus,
  queue: ListMusic,
  repeat: Repeat2,
  'repeat-one': Repeat1,
  search: Search,
  shuffle: Shuffle,
  'skip-back': SkipBack,
  'skip-forward': SkipForward,
  user: UserRound,
  'volume-on': Volume2,
  'volume-off': VolumeX,
  close: X
};

export function icon(name, { filled = false } = {}) {
  return createElement(icons[name], {
    class: 'ui-icon',
    'aria-hidden': 'true',
    focusable: 'false',
    fill: filled ? 'currentColor' : 'none'
  });
}

export function mountIcons(root) {
  root.querySelectorAll('[data-icon]').forEach((node) => {
    node.replaceChildren(icon(node.dataset.icon, { filled: node.hasAttribute('data-filled') }));
  });
}
