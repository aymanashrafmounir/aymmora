import '@awesome.me/webawesome/dist/styles/themes/default.css';
import '@awesome.me/webawesome/dist/components/button/button.js';
import '@awesome.me/webawesome/dist/components/badge/badge.js';
import {
  ArrowDown, ArrowUp, ChevronDown, ChevronLeft, CircleCheck, Download, FileAudio, FolderOpen,
  Heart, House, LibraryBig, ListEnd, ListMusic, ListPlus, ListX, Maximize, Minimize, Music2,
  Pause, Pencil, Play, Plus, Repeat1, Repeat2, Search, Shuffle, SkipBack, SkipForward,
  Trash2, UserRound, Volume2, VolumeX, X, createElement
} from 'lucide';

const icons = {
  'arrow-down': ArrowDown,
  'arrow-up': ArrowUp,
  back: ChevronLeft,
  'check-circle': CircleCheck,
  'clear-queue': ListX,
  download: Download,
  edit: Pencil,
  'file-audio': FileAudio,
  heart: Heart,
  home: House,
  library: LibraryBig,
  maximize: Maximize,
  minimize: Minimize,
  more: ChevronDown,
  music: Music2,
  open: FolderOpen,
  pause: Pause,
  play: Play,
  'playlist-add': ListPlus,
  plus: Plus,
  queue: ListMusic,
  'queue-add': ListEnd,
  repeat: Repeat2,
  'repeat-one': Repeat1,
  search: Search,
  shuffle: Shuffle,
  'skip-back': SkipBack,
  'skip-forward': SkipForward,
  trash: Trash2,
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
