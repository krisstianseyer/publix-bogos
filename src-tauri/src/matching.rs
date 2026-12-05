use crate::model::WatchItem;

const STOP_WORDS: &[&str] = &[
    "and", "the", "with", "for", "of", "or", "a", "an", "to",
];

/// A watchlist entry that follows one exact ad product (added from a card).
pub const KIND_PRODUCT: &str = "product";
/// A watchlist entry typed by hand: every word must appear in the ad item.
pub const KIND_KEYWORDS: &str = "keywords";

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

/// A product entry is tied to one card, so only that exact product title counts.
/// Sharing a few words ("Charmin", "bathroom") must not light up other products.
fn matches_product(tokens: &[String], title: &str) -> bool {
    !tokens.is_empty() && watch_tokens(title) == tokens
}

/// Does this watchlist entry cover the ad item?
pub fn matches_watch(watch: &WatchItem, title: &str, brand: &str) -> bool {
    if watch.kind == KIND_PRODUCT {
        matches_product(&watch.tokens, title)
    } else {
        matches_item(&watch.tokens, title, brand)
    }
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

    fn watch(name: &str, kind: &str) -> WatchItem {
        WatchItem {
            id: "w-test".into(),
            name: name.into(),
            kind: kind.into(),
            tokens: watch_tokens(name),
            created_at: String::new(),
        }
    }

    #[test]
    fn a_product_entry_only_matches_its_own_card() {
        let entry = watch("Charmin Bathroom Tissue", KIND_PRODUCT);
        assert!(matches_watch(
            &entry,
            "Charmin Bathroom Tissue",
            "Charmin"
        ));
        // Same words, different product: must stay unmarked.
        assert!(!matches_watch(
            &entry,
            "Charmin Essentials Bathroom Tissue",
            "Charmin"
        ));
        assert!(!matches_watch(&entry, "Charmin Bathroom Tissue, 12 ct", ""));
    }

    #[test]
    fn a_keyword_entry_still_matches_related_products() {
        let entry = watch("Charmin", KIND_KEYWORDS);
        assert!(matches_watch(&entry, "Charmin Bathroom Tissue", ""));
        assert!(matches_watch(&entry, "Charmin Essentials Bathroom Tissue", ""));
        assert!(!matches_watch(&entry, "Bounty Paper Towels", ""));
    }

    #[test]
    fn product_entries_ignore_case_and_plurals() {
        let entry = watch("Bounty Paper Towels", KIND_PRODUCT);
        assert!(matches_watch(&entry, "bounty paper towel", ""));
        assert!(!matches_watch(&entry, "Bounty Paper Towel, 6 roll", ""));
    }
}
