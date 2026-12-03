const STOP_WORDS: &[&str] = &[
    "and", "the", "with", "for", "of", "or", "a", "an", "to",
];

fn singular(token: &str) -> String {
    if token.len() > 3 && token.ends_with('s') && !token.ends_with("ss") {
        token[..token.len() - 1].to_string()
    } else {
        token.to_string()
    }
}

/// Split text into comparable lowercase word tokens, ignoring case,
/// punctuation, very short fragments and plurals.
pub fn normalize_tokens(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(singular)
        .collect()
}

/// Tokens that a watchlist entry requires the ad item to contain.
pub fn watch_tokens(name: &str) -> Vec<String> {
    normalize_tokens(name)
        .into_iter()
        .filter(|t| !STOP_WORDS.contains(&t.as_str()))
        .collect()
}

/// Every watch token must appear in the ad item's title or brand.
pub fn matches_item(tokens: &[String], title: &str, brand: &str) -> bool {
    if tokens.is_empty() {
        return false;
    }
    let haystack = normalize_tokens(&format!("{title} {brand}"));
    tokens
        .iter()
        .all(|token| haystack.iter().any(|word| word == token))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_drop_stopwords_and_punctuation() {
        assert_eq!(watch_tokens("Ben & Jerry's"), vec!["ben", "jerry"]);
        assert_eq!(watch_tokens("Coca-Cola"), vec!["coca", "cola"]);
    }

    #[test]
    fn matches_requires_all_tokens() {
        let tokens = watch_tokens("Ben & Jerry's");
        assert!(matches_item(
            &tokens,
            "Ben & Jerry's Ice Cream",
            "Ben & Jerry's"
        ));
        assert!(!matches_item(&tokens, "Häagen-Dazs Ice Cream", ""));
        let tokens = watch_tokens("Ben & Jerry's ice cream");
        assert!(!matches_item(&tokens, "Ben & Jerry's Cookies", ""));
    }

    #[test]
    fn plural_is_forgiving() {
        let tokens = watch_tokens("Eggs");
        assert!(matches_item(&tokens, "Large Brown Egg", "Publix"));
    }

    #[test]
    fn empty_tokens_never_match() {
        assert!(!matches_item(&[], "Anything", ""));
    }
}
