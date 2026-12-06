use crate::albumaty::{SearchPage, fetch_search_page};

pub(super) fn normalize(text: &str) -> String {
    text.chars()
        .filter_map(|ch| match ch {
            '\u{0640}' | '\u{064b}'..='\u{065f}' | '\u{0670}' => None,
            'أ' | 'إ' | 'آ' | 'ٱ' => Some('ا'),
            'ى' => Some('ي'),
            other if other.is_alphanumeric() => Some(other),
            _ => Some(' '),
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub(super) fn match_key(text: &str) -> String {
    normalize(text).replace('ة', "ه")
}

fn canonical_query(query: &str) -> String {
    let normalized = normalize(query);
    let mut padded = format!(" {normalized} ");
    for (alias, name) in [
        ("tamally maak", "تملي معاك"),
        ("tamally ma ak", "تملي معاك"),
        ("amr diab", "عمرو دياب"),
    ] {
        padded = padded.replace(&format!(" {alias} "), &format!(" {name} "));
    }
    let canonical = padded.trim();
    if canonical == normalized {
        query.to_owned()
    } else {
        canonical.to_owned()
    }
}

pub(super) async fn search_pages(
    query: &str,
    has_matches: impl Fn(&SearchPage) -> bool,
) -> Result<(SearchPage, String), ()> {
    let canonical = canonical_query(query);
    let normalized = normalize(&canonical);
    let mut candidates = vec![canonical];
    if !normalized.is_empty() && !candidates.contains(&normalized) {
        candidates.push(normalized.clone());
    }
    let alternate = normalized
        .strip_suffix('ه')
        .map(|stem| format!("{stem}ة"))
        .or_else(|| normalized.strip_suffix('ة').map(|stem| format!("{stem}ه")));
    if let Some(alternate) = alternate {
        candidates.push(alternate);
    }

    let mut page = SearchPage::default();
    for candidate in candidates {
        page = fetch_search_page(&candidate).await?;
        if has_matches(&page) {
            break;
        }
    }
    Ok((page, normalized))
}
