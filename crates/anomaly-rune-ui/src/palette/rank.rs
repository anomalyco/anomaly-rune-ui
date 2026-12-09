//! The palette's ranker: how well a query names a command's title, subtitle, or aliases, and
//! which of the title's characters it matched.
//!
//! Uses a tiered matcher topped off by a word-boundary + consecutive-run DP subsequence aligner
//! so queries like `"md"` against `"Open form modal"` highlight `form [m]o[d]al` rather than a
//! greedy mid-word `for[m] mo[d]al`.

// Ranking tiers. Within a tier a shorter label (or tighter/better-aligned letters) ranks higher;
// tiers never overlap.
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
/// Fallback match against an item's subtitle (e.g. `"460"` → Narrow · 460).
pub(super) const SUBTITLE: u32 = 150;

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
    rank_with_subtitle(query, label, None, aliases)
}

/// Like [`rank`], also checking an optional `subtitle` at a lower tier so subtitle hits never
/// crowd out title or alias matches.
pub fn rank_with_subtitle(
    query: &str,
    label: &str,
    subtitle: Option<&str>,
    aliases: &[String],
) -> Option<Match> {
    let query = fold(query);
    if query.is_empty() {
        return Some(Match { score: 0, indices: Vec::new() });
    }
    // Note: `lower` preserves 1:1 char count alignment with `label.char_indices()` in `highlight`.
    let raw: Vec<char> = label.chars().collect();
    let folded: Vec<char> = raw.iter().copied().map(lower).collect();
    let aliases: Vec<String> = aliases.iter().map(|a| fold(a)).collect();
    let sub = subtitle.map(fold);

    let whole_match = whole(&query, &raw, &folded, sub.as_deref(), &aliases);
    let words: Vec<&str> = query.split(' ').collect();
    let apart = if words.len() > 1 { by_words(&words, &raw, &folded, sub.as_deref(), &aliases) } else { None };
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

fn by_words(
    words: &[&str],
    raw: &[char],
    folded: &[char],
    subtitle: Option<&str>,
    aliases: &[String],
) -> Option<Match> {
    let mut score = u32::MAX;
    let mut indices = Vec::new();
    for word in words {
        let found = whole(word, raw, folded, subtitle, aliases)?;
        score = score.min(found.score);
        indices.extend(found.indices);
    }
    indices.sort_unstable();
    indices.dedup();
    Some(Match { score: score.saturating_sub(1), indices })
}

fn whole(
    query: &str,
    raw: &[char],
    folded: &[char],
    subtitle: Option<&str>,
    aliases: &[String],
) -> Option<Match> {
    let alias = aliases
        .iter()
        .filter_map(|a| {
            if a == query {
                Some(ALIAS_EXACT)
            } else if a.starts_with(query) {
                Some(ALIAS)
            } else {
                None
            }
        })
        .max()
        .map(|score| Match { score, indices: Vec::new() });
    let sub = subtitle.and_then(|s| s.contains(query).then_some(Match { score: SUBTITLE, indices: Vec::new() }));
    let q: Vec<char> = query.chars().collect();
    [tier(&q, raw, folded), alias, sub]
        .into_iter()
        .flatten()
        .max_by_key(|m| m.score)
}

fn occurrences<'a>(label: &'a [char], q: &'a [char]) -> impl Iterator<Item = usize> + 'a {
    let last = if q.is_empty() || q.len() > label.len() { None } else { Some(label.len() - q.len()) };
    last.into_iter().flat_map(move |last| (0..=last).filter(move |&i| label[i..i + q.len()] == *q))
}

fn is_word_start(raw: &[char], at: usize) -> bool {
    if at == 0 {
        return true;
    }
    let prev = raw[at - 1];
    !prev.is_alphanumeric() || (prev.is_lowercase() && raw[at].is_uppercase())
}

fn tier(q: &[char], raw: &[char], label: &[char]) -> Option<Match> {
    let shorter = 99 - label.len().min(99) as u32;
    let span = |at: usize| (at..at + q.len()).collect::<Vec<_>>();
    let mut found = occurrences(label, q).peekable();
    if let Some(&first) = found.peek() {
        if first == 0 {
            return Some(Match { score: PREFIX - 99 + shorter, indices: span(0) });
        }
        let at_word = occurrences(label, q).find(|&at| is_word_start(raw, at));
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
    best_subsequence(&letters, raw, label)
}

/// Optimal-alignment subsequence scorer: rewards word boundaries and consecutive runs while
/// penalizing gaps between matched characters so highlights land on intuitive letters.
fn best_subsequence(letters: &[char], raw: &[char], label: &[char]) -> Option<Match> {
    let (m, n) = (letters.len(), label.len());
    if m == 0 || m > n {
        return None;
    }
    const NEG: i32 = i32::MIN / 4;
    // dp[i][j] = best score matching letters[0..=i] ending with letters[i] aligned to label[j].
    let mut dp = vec![vec![NEG; n]; m];
    let mut prev = vec![vec![usize::MAX; n]; m];

    for j in 0..n {
        if label[j] == letters[0] {
            let bonus = if j == 0 { 16 } else if is_word_start(raw, j) { 12 } else { 0 };
            dp[0][j] = bonus - (j as i32);
        }
    }

    for i in 1..m {
        for j in i..n {
            if label[j] != letters[i] {
                continue;
            }
            let boundary = if is_word_start(raw, j) { 12 } else { 0 };
            let mut best = NEG;
            let mut best_k = usize::MAX;
            for (k, &before) in dp[i - 1].iter().enumerate().take(j).skip(i - 1) {
                if before <= NEG / 2 {
                    continue;
                }
                let gap = (j - k - 1) as i32;
                let step = if gap == 0 { 10 } else { -gap * 2 };
                let cand = before + boundary + step;
                if cand > best {
                    best = cand;
                    best_k = k;
                }
            }
            if best_k != usize::MAX {
                dp[i][j] = best;
                prev[i][j] = best_k;
            }
        }
    }

    let (end_j, best_raw) =
        dp[m - 1].iter().enumerate().filter(|(_, s)| **s > NEG / 2).max_by_key(|(_, s)| **s)?;
    let mut indices = vec![0usize; m];
    let mut cur = end_j;
    for i in (0..m).rev() {
        indices[i] = cur;
        cur = prev[i][cur];
    }
    // Map DP score cleanly into the SUBSEQUENCE tier band without exceeding SUBSTRING - 99 (401).
    let span_gaps = (indices[m - 1] - indices[0] + 1 - m) as u32;
    let quality = (*best_raw).clamp(-60, 80) + 60; // 0..=140
    let score = (SUBSEQUENCE - 99) + (quality as u32 / 2) + (29u32.saturating_sub(span_gaps));
    Some(Match { score: score.min(SUBSEQUENCE + 99), indices })
}
