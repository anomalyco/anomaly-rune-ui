//! The palette's ranker: how well a query names a command's title or one of its aliases, and
//! which of the title's characters it matched.

// Ranking tiers. Within a tier a shorter label (or tighter letters) ranks higher; tiers never
// overlap.
/// The label starts with the query (`dar` → Dark appearance).
const PREFIX: u32 = 1000;
/// The query is one of the command's aliases (`prefs` → General).
pub(super) const ALIAS_EXACT: u32 = 900;
/// A word in the label starts with the query (`mod` → Open form modal).
const WORD: u32 = 800;
/// One of the command's aliases starts with the query.
pub(super) const ALIAS: u32 = 700;
/// The query is somewhere in the label.
const SUBSTRING: u32 = 500;
/// The query's letters are in the label, in order (`opm` → Open permissions).
const SUBSEQUENCE: u32 = 300;

/// How well a query names a label, and which of the label's characters it matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub score: u32,
    /// Character (not byte) positions in the label, ascending.
    pub indices: Vec<usize>,
}

/// How well `query` names `label` (or one of its `aliases`): higher is better, None when it
/// doesn't. Case and runs of space don't matter; a query of several words matches when every
/// word does, ranked just below the whole query matching.
pub fn rank(query: &str, label: &str, aliases: &[String]) -> Option<Match> {
    let query = fold(query);
    if query.is_empty() {
        return Some(Match { score: 0, indices: Vec::new() });
    }
    let label: Vec<char> = label.chars().map(lower).collect();
    let aliases: Vec<String> = aliases.iter().map(|a| fold(a)).collect();
    let whole_match = whole(&query, &label, &aliases);
    let words: Vec<&str> = query.split(' ').collect();
    let apart = if words.len() > 1 { by_words(&words, &label, &aliases) } else { None };
    match (whole_match, apart) {
        (Some(w), Some(a)) => Some(if a.score > w.score { a } else { w }),
        (w, a) => w.or(a),
    }
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Lower case, with runs of space as one.
pub(super) fn fold(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().map(lower).collect()
}

fn by_words(words: &[&str], label: &[char], aliases: &[String]) -> Option<Match> {
    let mut score = u32::MAX;
    let mut indices = Vec::new();
    for word in words {
        let found = whole(word, label, aliases)?;
        score = score.min(found.score);
        indices.extend(found.indices);
    }
    indices.sort_unstable();
    indices.dedup();
    Some(Match { score: score.saturating_sub(1), indices })
}

fn whole(query: &str, label: &[char], aliases: &[String]) -> Option<Match> {
    let alias = aliases
        .iter()
        .filter_map(|a| if a == query { Some(ALIAS_EXACT) } else if a.starts_with(query) { Some(ALIAS) } else { None })
        .max()
        .map(|score| Match { score, indices: Vec::new() });
    let q: Vec<char> = query.chars().collect();
    match (tier(&q, label), alias) {
        (Some(t), Some(a)) => Some(if a.score > t.score { a } else { t }),
        (t, a) => t.or(a),
    }
}

fn occurrences<'a>(label: &'a [char], q: &'a [char]) -> impl Iterator<Item = usize> + 'a {
    let last = if q.is_empty() || q.len() > label.len() { None } else { Some(label.len() - q.len()) };
    last.into_iter().flat_map(move |last| (0..=last).filter(move |&i| label[i..i + q.len()] == *q))
}

fn tier(q: &[char], label: &[char]) -> Option<Match> {
    let shorter = 99 - label.len().min(99) as u32;
    let span = |at: usize| (at..at + q.len()).collect::<Vec<_>>();
    let mut found = occurrences(label, q).peekable();
    if let Some(&first) = found.peek() {
        if first == 0 {
            return Some(Match { score: PREFIX - 99 + shorter, indices: span(0) });
        }
        let mut at_word = None;
        for at in occurrences(label, q) {
            if !label[at - 1].is_alphanumeric() {
                at_word = Some(at);
                break;
            }
        }
        return Some(match at_word {
            Some(at) => Match { score: WORD - 99 + shorter, indices: span(at) },
            None => Match { score: SUBSTRING - 99 + shorter, indices: span(first) },
        });
    }
    // A lone letter anywhere already matched above; one scattered through the label would match
    // nearly everything.
    let letters: Vec<char> = q.iter().copied().filter(|c| !c.is_whitespace()).collect();
    if letters.len() < 2 {
        return None;
    }
    subsequence(&letters, label).map(|(gaps, indices)| Match { score: SUBSEQUENCE - gaps.min(99), indices })
}

/// Whether `letters` appear in `label` in order: how many characters lie between the first of
/// them and the last, and where they are.
fn subsequence(letters: &[char], label: &[char]) -> Option<(u32, Vec<usize>)> {
    let mut want = letters.iter().peekable();
    let mut indices = Vec::with_capacity(letters.len());
    let mut gaps = 0u32;
    for (at, c) in label.iter().enumerate() {
        match want.peek() {
            Some(&&w) if w == *c => {
                want.next();
                indices.push(at);
            }
            Some(_) if !indices.is_empty() => gaps += 1,
            Some(_) => {}
            None => break,
        }
    }
    want.peek().is_none().then_some((gaps, indices))
}
