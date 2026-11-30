//! Search inputs: which scopes may be searched, and what was asked.

use std::collections::BTreeSet;

use crate::DomainError;
use crate::privacy::PrivacyScope;

/// The scopes a search may return. Never empty: "nothing allowed" is not a
/// query, and an empty filter must never be mistaken for "no filter".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeFilter(BTreeSet<PrivacyScope>);

impl ScopeFilter {
    /// Everything: the user browsing their own library.
    pub fn all() -> Self {
        Self(PrivacyScope::ALL.into_iter().collect())
    }

    pub fn only(scopes: impl IntoIterator<Item = PrivacyScope>) -> Result<Self, DomainError> {
        let set: BTreeSet<_> = scopes.into_iter().collect();
        if set.is_empty() {
            return Err(DomainError::EmptyScopeFilter);
        }
        Ok(Self(set))
    }

    pub fn allows(&self, scope: PrivacyScope) -> bool {
        self.0.contains(&scope)
    }

    pub fn scopes(&self) -> impl Iterator<Item = PrivacyScope> + '_ {
        self.0.iter().copied()
    }
}

/// Limits that keep a query cheap and its FTS expression simple.
pub const MAX_TERMS: usize = 16;
pub const MAX_TERM_CHARS: usize = 64;
pub const MAX_QUERY_CHARS: usize = 500;

/// Very common French and English words. They match almost every entry, so
/// they are dropped from keyword search (meaning search still sees the full
/// text). A query made only of such words keeps them.
const STOPWORDS: &[&str] = &[
    // French
    "a", "à", "ai", "au", "aux", "avec", "ce", "ces", "cet", "cette", "dans", "de", "des", "du", "elle", "en",
    "est", "et", "été", "il", "j", "je", "l", "la", "le", "les", "leur", "lui", "m", "ma", "mais", "me",
    "mes", "moi", "mon", "n", "ne", "nous", "on", "ou", "où", "par", "pas", "pour", "qu", "que", "quel",
    "quelle", "quels", "quelles", "qui", "quoi", "s", "sa", "se", "ses", "son", "sur", "t", "ta", "te",
    "tes", "toi", "ton", "tu", "un", "une", "vos", "votre", "vous", "y", "suis", "es", "sont", "était",
    "fait", "comment", "pourquoi", "quand", "combien", // English
    "an", "and", "are", "as", "at", "be", "been", "but", "by", "did", "do", "does", "for", "from", "had",
    "has", "have", "how", "i", "if", "in", "into", "is", "it", "its", "me", "my", "of", "on", "or", "our",
    "so", "than", "that", "the", "their", "them", "then", "there", "this", "to", "was", "we", "were", "what",
    "when", "where", "which", "who", "why", "with", "you", "your",
];

/// A parsed search: the words for keyword search and the full text for
/// meaning-based search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    text: String,
    terms: Vec<String>,
}

impl SearchQuery {
    /// Words are runs of letters and digits; everything else separates them.
    /// That leaves no FTS operator syntax for the adapter to escape.
    pub fn parse(input: &str) -> Result<Self, DomainError> {
        let text: String = input.trim().chars().take(MAX_QUERY_CHARS).collect();
        let mut terms: Vec<String> = Vec::new();
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let word: String = word
                .chars()
                .take(MAX_TERM_CHARS)
                .collect::<String>()
                .to_lowercase();
            if !terms.contains(&word) {
                terms.push(word);
            }
            if terms.len() == MAX_TERMS {
                break;
            }
        }
        if terms.is_empty() {
            return Err(DomainError::EmptyQuery);
        }
        let content: Vec<String> = terms
            .iter()
            .filter(|t| !STOPWORDS.contains(&t.as_str()))
            .cloned()
            .collect();
        if !content.is_empty() {
            terms = content;
        }
        Ok(Self { text, terms })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn terms(&self) -> &[String] {
        &self.terms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_filter_is_never_empty() {
        assert_eq!(ScopeFilter::only([]), Err(DomainError::EmptyScopeFilter));
        let f = ScopeFilter::only([PrivacyScope::Professional]).unwrap();
        assert!(f.allows(PrivacyScope::Professional));
        assert!(!f.allows(PrivacyScope::PrivateOnly));
        assert!(ScopeFilter::all().allows(PrivacyScope::PrivateOnly));
    }

    #[test]
    fn query_terms_strip_operators_and_dedupe() {
        let q = SearchQuery::parse(r#"  Café "NEAR"(x) OR café* -forêt  "#).unwrap();
        assert_eq!(q.terms(), ["café", "near", "x", "forêt"], "'or' is a stopword");
        assert_eq!(q.text(), r#"Café "NEAR"(x) OR café* -forêt"#);
    }

    #[test]
    fn common_words_are_dropped_unless_nothing_else_remains() {
        let q = SearchQuery::parse("Où ai-je bu un pastis avec des panisses ?").unwrap();
        assert_eq!(q.terms(), ["bu", "pastis", "panisses"]);
        let q = SearchQuery::parse("What did I decide about the job?").unwrap();
        assert_eq!(q.terms(), ["decide", "about", "job"]);
        assert_eq!(SearchQuery::parse("the and").unwrap().terms(), ["the", "and"]);
    }

    #[test]
    fn empty_or_symbol_only_queries_are_rejected() {
        for q in ["", "   ", "*** -- \"\""] {
            assert_eq!(SearchQuery::parse(q), Err(DomainError::EmptyQuery));
        }
    }

    #[test]
    fn long_queries_are_bounded() {
        let q = SearchQuery::parse(&"mot ".repeat(1000)).unwrap();
        assert_eq!(q.terms().len(), 1);
        let many: String = (0..100).map(|i| format!("w{i} ")).collect();
        assert_eq!(SearchQuery::parse(&many).unwrap().terms().len(), MAX_TERMS);
    }
}
