use crate::albumaty::{SearchPage, fetch_search_page};

fn spelling_key(text: &str) -> String {
    text.chars()
        .filter_map(|ch| match ch {
            '\u{0610}'..='\u{061a}'
            | '\u{0640}'
            | '\u{064b}'..='\u{065f}'
            | '\u{0670}'
            | '\u{06d6}'..='\u{06ed}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}' => None,
            other if other.is_alphanumeric() => Some(other),
            _ => Some(' '),
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

// Provider audio verification keeps its existing, narrower equivalences.
pub(super) fn match_key(text: &str) -> String {
    spelling_key(text)
        .replace(['أ', 'إ', 'آ', 'ٱ'], "ا")
        .replace('ى', "ي")
        .replace('ة', "ه")
}

fn search_key(spelling: &str) -> String {
    let folded = spelling
        .replace(['أ', 'إ', 'آ', 'ٱ'], "ا")
        .replace(['ة', 'ۀ', 'ہ'], "ه")
        .replace(['ى', 'ی', 'ئ'], "ي")
        .replace('ؤ', "و")
        .replace('ک', "ك");
    folded
        .split_whitespace()
        .map(|word| {
            word.strip_suffix('ء')
                .filter(|rest| {
                    rest.chars()
                        .last()
                        .is_some_and(|ch| matches!(ch, '\u{0620}'..='\u{06ff}'))
                })
                .unwrap_or(word)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn canonical_query(spelling: &str) -> String {
    let mut padded = format!(" {spelling} ");
    for (alias, name) in [
        ("tamally maak", "تملي معاك"),
        ("tamally ma ak", "تملي معاك"),
        ("amr diab", "عمرو دياب"),
        ("3amr diab", "عمرو دياب"),
    ] {
        padded = padded.replace(&format!(" {alias} "), &format!(" {name} "));
    }
    padded.trim().to_owned()
}

fn provider_query(spelling: &str) -> String {
    let spelling = spelling.replace('ک', "ك").replace('ی', "ي");
    let mut start = 0;
    let mut end = 0;
    let mut best = "";
    for word in spelling.split_whitespace() {
        end += word.len();
        if let Some(stem) = word.strip_suffix(['ه', 'ة', 'ى', 'ي', 'ء']) {
            let candidate = &spelling[start..end - (word.len() - stem.len())];
            if candidate.chars().count() >= best.chars().count() {
                best = candidate;
            }
            start = end + 1;
        }
        end += 1;
    }
    if start < spelling.len() {
        let trailing = &spelling[start..];
        if trailing.chars().count() >= best.chars().count() {
            best = trailing;
        }
    }
    if best.chars().count() >= 4 {
        best.to_owned()
    } else {
        spelling
    }
}

pub(super) struct SearchQuery {
    spelling: String,
    folded: String,
}

impl SearchQuery {
    pub(super) fn new(query: &str) -> Self {
        let spelling = canonical_query(&spelling_key(query));
        let folded = search_key(&spelling);
        Self { spelling, folded }
    }

    pub(super) fn key(&self) -> &str {
        &self.spelling
    }

    pub(super) fn rank(&self, title: &str) -> u8 {
        let spelling = spelling_key(title);
        if spelling == self.spelling {
            return 0;
        }
        let folded = search_key(&spelling);
        if folded == self.folded {
            1
        } else if spelling.contains(&self.spelling) {
            2
        } else if folded.contains(&self.folded) {
            3
        } else {
            4
        }
    }
}

pub(super) async fn search_page(query: SearchQuery) -> Result<(SearchPage, SearchQuery), ()> {
    if query.spelling.is_empty() {
        return Ok((SearchPage::default(), query));
    }
    let upstream = provider_query(&query.spelling);
    let mut page = fetch_search_page(&upstream).await?;
    if upstream != query.spelling {
        page.songs.retain(|track| query.rank(&track.title) < 4);
        page.artists.retain(|artist| query.rank(&artist.title) < 4);
        page.albums.retain(|album| query.rank(&album.title) < 4);
    }
    Ok((page, query))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_exact_order_while_matching_arabic_spellings() {
        for (typed, other) in [
            ("حاجه غريبه", "حاجة غريبة"),
            ("على الهوا", "علي الهواء"),
            ("محمد فواد", "محمد فؤاد"),
            ("کلام عینیه", "كلام عينيه"),
            ("ايمان", "إيمان"),
            ("رايس", "رائس"),
        ] {
            let query = SearchQuery::new(typed);
            assert_eq!(query.rank(typed), 0, "{typed}");
            assert_eq!(query.rank(other), 1, "{other}");
        }
        assert_eq!(SearchQuery::new("حاجة غريبة").rank("حبيبي غريب"), 4);
    }

    #[test]
    fn uses_one_search_term_with_a_meaningful_shared_prefix() {
        assert_eq!(provider_query("حاجه غريبه"), "غريب");
        assert_eq!(provider_query("كلام عينيه"), "كلام عيني");
        assert_eq!(provider_query("منة"), "منة");
        assert_eq!(provider_query("تملي معاك"), "معاك");
        assert_eq!(SearchQuery::new("3Amr Diab").spelling, "عمرو دياب");
    }
}
