//! Names by their parts: `gfn` finds `GetFileName`.

/// How well `word` names `name`: the more the better, `None` not at all.
///
/// Each letter of the word is the first of a part of the name, or follows the
/// one before it.
pub fn score(word: &str, name: &str) -> Option<i32> {
    if word.is_empty() {
        return Some(0);
    }
    let w: Vec<char> = word.chars().filter(|c| *c != '_' || word.starts_with('_')).collect();
    let n: Vec<char> = name.chars().collect();
    if w.len() > n.len() || w.len() > 64 || n.len() > 256 {
        return None;
    }
    let begins = |i: usize| {
        i == 0
            || n[i - 1] == '_' && n[i] != '_'
            || n[i].is_uppercase() && (!n[i - 1].is_uppercase() || n.get(i + 1).is_some_and(|c| c.is_lowercase()))
            || n[i].is_ascii_digit() && !n[i - 1].is_ascii_digit()
            || n[i].is_lowercase() && !n[i - 1].is_alphabetic()
    };
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    // The best of each letter at each place, from the last letter on.
    let mut after: Vec<Option<i32>> = vec![Some(0); n.len() + 1];
    for (k, c) in w.iter().enumerate().rev() {
        let mut now: Vec<Option<i32>> = vec![None; n.len() + 1];
        for i in 0..n.len() {
            if !same(*c, n[i]) {
                continue;
            }
            let next = if k + 1 == w.len() {
                Some(0)
            } else {
                let on = after[i + 1].map(|s| s + 8);
                let skip = (i + 2..n.len()).filter(|&j| begins(j)).zip(0..).filter_map(|(j, parts)| Some(after[j]? - 3 * parts)).max();
                on.max(skip)
            };
            now[i] = next.map(|s| s + if *c == n[i] { 2 } else { 0 } + if begins(i) { 4 } else { 0 });
        }
        after = now;
    }
    // (A name begins with its first part, or behind the `m` of `mName`.)
    let first = |i: usize| match i {
        0 => 30,
        1 if matches!(n[0], 'm' | 's' | 'c' | '_' | 'I') && n[1].is_uppercase() => 24,
        _ => 0,
    };
    let best = (0..n.len()).filter(|&i| begins(i)).filter_map(|i| after[i].map(|s| s + first(i))).max()?;
    // All of the name is the best there is, and a shorter one is nearer.
    let whole = if w.len() == n.len() { 40 } else { 0 };
    Some(best + whole + 20 - (n.len().saturating_sub(w.len()) as i32).min(20))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_a_name() {
        for (w, n) in [("gfn", "GetFileName"), ("getf", "GetFileName"), ("filen", "GetFileName"), ("n", "GetFileName"), ("GFN", "GetFileName"), ("name", "mName"), ("str", "StringView"), ("io", "IOError"), ("ux", "max_ux"), ("v2", "Vec2"), ("é", "Été")] {
            assert!(score(w, n).is_some(), "{w} {n}");
        }
        for (w, n) in [("ile", "GetFileName"), ("gnf", "GetFileName"), ("getx", "GetFileName"), ("longer", "long"), ("tr", "StringView")] {
            assert!(score(w, n).is_none(), "{w} {n}");
        }
    }

    #[test]
    fn the_best_first() {
        let order = |w: &str, names: &[&str]| {
            let mut all: Vec<_> = names.iter().map(|n| (score(w, n).unwrap_or(-99), *n)).collect();
            all.sort_by_key(|a| -a.0);
            all.into_iter().map(|a| a.1.to_string()).collect::<Vec<_>>()
        };
        assert_eq!(order("add", &["AddRange", "QuickAdd", "Add"]), ["Add", "AddRange", "QuickAdd"]);
        assert_eq!(order("cou", &["GetCount", "mCount", "Count"]), ["Count", "mCount", "GetCount"]);
        assert_eq!(order("gf", &["GetAllFiles", "GetFileName"])[0], "GetFileName");
    }
}
