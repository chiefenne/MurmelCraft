//! Search for the palette (the maintainer's cards of 2026-12-01): every
//! word typed must be found in an entry, in any order, but not letter for
//! letter. A word matches a word of the entry whole, at its start, inside
//! it, with one or two letters wrong (a typo: `slcie` finds *slice*), or
//! as its letters in order (`isosf` finds *iso-surface*); the closer
//! match and the weightier field (the name before the group, the group
//! before the tip line) rank higher. Pure functions, so the window, the
//! tests and later the chat rank alike.

/// How well a typed word matches, from 0 (not) to 1 (the whole word).
const WHOLE: f32 = 1.0;
const START: f32 = 0.9;
const INSIDE: f32 = 0.7;
const ONE_WRONG: f32 = 0.6;
const TWO_WRONG: f32 = 0.45;
const IN_ORDER: f32 = 0.4;

/// One field of an entry and its weight (1 for the name).
pub type Field<'a> = (&'a str, f32);

/// Fold a text for matching: lower case, accents and umlauts off, every
/// run of other characters a single break.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'ä' | 'á' | 'à' | 'â' => 'a',
            'ö' | 'ó' | 'ò' | 'ô' => 'o',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ß' => {
                out.push_str("ss");
                continue;
            }
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        out.push(c);
    }
    out
}

/// The words of a text, folded.
pub fn words(text: &str) -> Vec<String> {
    fold(text).split_whitespace().map(str::to_string).collect()
}

/// The edit distance of `a` and `b` with a swap of two letters as one
/// edit, or `None` when it is over `max`.
fn distance(a: &[char], b: &[char], max: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, x) in d[0].iter_mut().enumerate() {
        *x = j;
    }
    for i in 1..=n {
        let mut low = usize::MAX;
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
            low = low.min(v);
        }
        if low > max {
            return None;
        }
    }
    (d[n][m] <= max).then_some(d[n][m])
}

/// Whether the letters of `q` occur in `w` in order.
fn in_order(q: &str, w: &str) -> bool {
    let mut it = w.chars();
    q.chars().all(|c| it.any(|x| x == c))
}

/// How well the typed word `q` matches the word `w` (both folded).
pub fn word_score(q: &str, w: &str) -> f32 {
    if q == w {
        return WHOLE;
    }
    if w.starts_with(q) {
        return START;
    }
    let qc: Vec<char> = q.chars().collect();
    if qc.len() >= 2 && w.contains(q) {
        return INSIDE;
    }
    // A typo: against the whole word, or against its start when the word
    // is still being typed (`slic` for *slices* is a start already).
    let wc: Vec<char> = w.chars().collect();
    let head: Vec<char> = wc.iter().copied().take(qc.len()).collect();
    let typo = |max| {
        distance(&qc, &wc, max).is_some()
            || (wc.len() > qc.len() && distance(&qc, &head, max).is_some())
    };
    if qc.len() >= 4 && typo(1) {
        return ONE_WRONG;
    }
    if qc.len() >= 7 && typo(2) {
        return TWO_WRONG;
    }
    // Letters in order, in a word not much longer than what was typed.
    if qc.len() >= 3 && wc.len() <= 2 * qc.len() + 2 && wc.first() == qc.first() && in_order(q, w) {
        return IN_ORDER;
    }
    0.0
}

/// How well `query` matches an entry of `fields`: every typed word must
/// match a word of some field, else `None`. The score is the mean of each
/// word's best match times its field's weight, so a name that matches
/// whole ranks above a group that matches at its start.
pub fn score(query: &str, fields: &[Field<'_>]) -> Option<f32> {
    let typed = words(query);
    if typed.is_empty() {
        return Some(0.0);
    }
    let fields: Vec<(Vec<String>, f32)> = fields.iter().map(|(t, w)| (words(t), *w)).collect();
    // Besides each word, two and three words run together, so a typed
    // word can span a hyphen or a space (`isosurf`, `zoomtobox`).
    let tails: Vec<(Vec<String>, f32)> = fields
        .iter()
        .map(|(ws, w)| {
            let mut v: Vec<String> = ws.windows(2).map(|p| p.concat()).collect();
            v.extend(ws.windows(3).map(|p| p.concat()));
            (v, *w)
        })
        .collect();
    let mut total = 0.0;
    for q in &typed {
        let best = fields
            .iter()
            .chain(&tails)
            .flat_map(|(ws, weight)| ws.iter().map(move |w| word_score(q, w) * weight))
            .fold(0.0f32, f32::max);
        if best <= 0.0 {
            return None;
        }
        total += best;
    }
    // A whole name typed (all its words, in its order) ranks first.
    let name = fields.first().map(|(w, _)| w.join(" ")).unwrap_or_default();
    let bonus = if name == typed.join(" ") { 0.25 } else { 0.0 };
    Some(total / typed.len() as f32 + bonus)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: typos, word starts, words in any order and letters in
    /// order find the entry; a word found nowhere drops it; the name
    /// outranks the group and the whole word its start. Breaks if the
    /// palette went back to finding only the exact words of a name (what
    /// the maintainer's colleague found missing, 2026-12-01).
    #[test]
    fn finds_typos_starts_and_order() {
        let slice = [("Slice normal to X", 1.0), ("Slices", 0.6)];
        for q in ["slice x", "x slice", "slcie x", "sli", "SLICE", "normal"] {
            assert!(score(q, &slice).is_some(), "{q}");
        }
        assert!(score("clip", &slice).is_none());
        assert!(score("slice q", &slice).is_none());
        let iso = [("New iso-surface", 1.0)];
        assert!(score("isosf", &iso).is_some());
        assert!(score("iso surface", &iso).unwrap() > score("isosf", &iso).unwrap());
        // The name before the group.
        let by_name = score("clip", &[("Clip", 1.0)]).unwrap();
        let by_group = score("clip", &[("Flip", 1.0), ("Clip", 0.6)]).unwrap();
        assert!(by_name > by_group);
        // Accents and umlauts fold.
        assert!(score("grosse", &[("Größe", 1.0)]).is_some());
        assert_eq!(fold("Zoom-to-Box"), "zoom to box");
        // Short words do not take typos: "ax" is not "an".
        assert_eq!(word_score("ax", "an"), 0.0);
        assert_eq!(word_score("thershold", "threshold"), ONE_WRONG);
    }
}
