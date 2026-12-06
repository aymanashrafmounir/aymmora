export function searchKey(value = '') {
  return value.normalize('NFKD').toLowerCase()
    .replace(/\p{M}|\u0640/gu, '')
    .replace(/[أإآٱ]/g, 'ا').replace(/ى/g, 'ي').replace(/ة/g, 'ه')
    .replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
}

const roman = {
  ا: 'a', ب: 'b', ت: 't', ث: 't', ج: 'g', ح: 'h', خ: 'x', د: 'd', ذ: 'z',
  ر: 'r', ز: 'z', س: 's', ش: 'sh', ص: 's', ض: 'd', ط: 't', ظ: 'z', ع: '',
  غ: 'gh', ف: 'f', ق: 'q', ك: 'k', ل: 'l', م: 'm', ن: 'n', ه: 'h', و: 'w',
  ي: 'y', ء: ''
};

export function phoneticKey(value) {
  if (!/\p{L}/u.test(value)) return value;
  return [...value].map((letter) => roman[letter] ?? letter).join('')
    .replace(/kh|5/g, 'x').replace(/7/g, 'h').replace(/3/g, '')
    .replace(/q/g, 'k').replace(/j/g, 'g')
    .replace(/[aeiouyw]/g, '').replace(/(.)\1+/g, '$1');
}

export function queryTokens(value) {
  return searchKey(value).split(' ').filter(Boolean).slice(0, 12);
}

export function oneEdit(left, right) {
  if (Math.min(left.length, right.length) < 4 || Math.abs(left.length - right.length) > 1) return false;
  const at = [...left].findIndex((letter, index) => letter !== right[index]);
  if (at < 0) return right.length - left.length <= 1;
  if (left.length === right.length) {
    return left.slice(at + 1) === right.slice(at + 1)
      || (left[at] === right[at + 1] && left[at + 1] === right[at] && left.slice(at + 2) === right.slice(at + 2));
  }
  return left.length < right.length ? left.slice(at) === right.slice(at + 1) : left.slice(at + 1) === right.slice(at);
}

export function titleAndArtistMatch(tokens, titles, artists) {
  return artists.some((artist) => {
    const rest = [...tokens];
    if (!queryTokens(artist).every((name) => {
      const index = rest.findIndex((word) => word === name || phoneticKey(word) === phoneticKey(name));
      if (index < 0) return false;
      rest.splice(index, 1);
      return true;
    })) return false;
    return rest.length > 0 && titles.some((title) => {
      const words = queryTokens(title);
      return rest.every((token) => {
        const index = words.findIndex((word) => word.startsWith(token) || oneEdit(token, word));
        if (index < 0) return false;
        words.splice(index, 1);
        return true;
      });
    });
  });
}

const live = /(?:^| )(?:live|لايف|حفله|حفلات)(?= |$)/g;
const remix = /(?:^| )(?:remix|ريمكس)(?= |$)/g;
const cover = /(?:^| )(?:cover|كوفر)(?= |$)/g;

export function versionedQuery(value) {
  const phrase = searchKey(value);
  for (const [variant, pattern] of [['live', live], ['remix', remix], ['cover', cover]]) {
    const title = phrase.replace(pattern, ' ').replace(/\s+/g, ' ').trim();
    if (title !== phrase) return { phrase: title, variant };
  }
  return { phrase, variant: '' };
}
