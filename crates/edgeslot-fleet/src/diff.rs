//! Line diff of two configuration texts (faz-33/01): the longest common
//! subsequence of their lines, grouped into hunks with context, and the
//! unified text a terminal shows.
//!
//! Lines are the text split at '\n'; a final newline ends the last line
//! (it makes no empty line of its own), as in `diff -u`.

use serde_json::{json, Value};

/// Most cells of the comparison table (lines of one side times the
/// other's, once the common start and end are set aside): 4 MB of u32.
pub const MAX_CELLS: usize = 1_000_000;

/// Unchanged lines kept around a change.
pub const CONTEXT: usize = 3;

/// One line of a diff: ' ' in both, '-' only in the old text, '+' only in
/// the new one.
pub type Line<'a> = (char, &'a str);

/// The lines of `old` and `new` in order, each marked; `None` when the
/// part that differs is too large to compare (`MAX_CELLS`).
pub fn lines<'a>(old: &'a str, new: &'a str) -> Option<Vec<Line<'a>>> {
    // An empty text has no lines (a set's first revision is compared with it).
    let split = |t: &'a str| -> Vec<&'a str> {
        let t = t.strip_suffix('\n').unwrap_or(t);
        if t.is_empty() {
            Vec::new()
        } else {
            t.split('\n').collect()
        }
    };
    let (x, y) = (split(old), split(new));
    // The common start and end need no table.
    let head = x.iter().zip(&y).take_while(|(a, b)| a == b).count();
    let tail = x[head..]
        .iter()
        .rev()
        .zip(y[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (a, b) = (&x[head..x.len() - tail], &y[head..y.len() - tail]);
    let (n, m) = (a.len(), b.len());
    if n.saturating_mul(m) > MAX_CELLS {
        return None;
    }
    // l[i * (m + 1) + j]: the longest common subsequence of a[i..], b[j..].
    let w = m + 1;
    let mut l = vec![0u32; (n + 1) * w];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            l[i * w + j] = if a[i] == b[j] {
                l[(i + 1) * w + j + 1] + 1
            } else {
                l[(i + 1) * w + j].max(l[i * w + j + 1])
            };
        }
    }
    let mut out: Vec<Line> = x[..head].iter().map(|s| (' ', *s)).collect();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((' ', a[i]));
            i += 1;
            j += 1;
        } else if l[(i + 1) * w + j] >= l[i * w + j + 1] {
            out.push(('-', a[i]));
            i += 1;
        } else {
            out.push(('+', b[j]));
            j += 1;
        }
    }
    out.extend(a[i..].iter().map(|s| ('-', *s)));
    out.extend(b[j..].iter().map(|s| ('+', *s)));
    out.extend(x[x.len() - tail..].iter().map(|s| (' ', *s)));
    Some(out)
}

/// A run of changes with `CONTEXT` lines around it; line numbers count
/// from 1, as in a unified diff.
#[derive(Debug, PartialEq)]
pub struct Hunk<'a> {
    pub old_start: usize,
    pub old_lines: usize,
    pub new_start: usize,
    pub new_lines: usize,
    pub lines: Vec<Line<'a>>,
}

/// The changes of `d` grouped into hunks: changes closer than twice the
/// context share one.
pub fn hunks<'a>(d: &[Line<'a>]) -> Vec<Hunk<'a>> {
    let changed: Vec<usize> = (0..d.len()).filter(|&i| d[i].0 != ' ').collect();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    for &i in &changed {
        let (s, e) = (i.saturating_sub(CONTEXT), (i + CONTEXT + 1).min(d.len()));
        match spans.last_mut() {
            Some(last) if s <= last.1 => last.1 = e,
            _ => spans.push((s, e)),
        }
    }
    // Line numbers before each position of `d`, in the old and new text.
    let (mut old, mut new) = (
        Vec::with_capacity(d.len() + 1),
        Vec::with_capacity(d.len() + 1),
    );
    let (mut o, mut n) = (0, 0);
    for (k, _) in d {
        old.push(o);
        new.push(n);
        if *k != '+' {
            o += 1;
        }
        if *k != '-' {
            n += 1;
        }
    }
    old.push(o);
    new.push(n);
    spans
        .into_iter()
        .map(|(s, e)| {
            let old_lines = old[e] - old[s];
            let new_lines = new[e] - new[s];
            Hunk {
                // An empty side starts at the line before, as diff -u writes it.
                old_start: old[s] + usize::from(old_lines > 0),
                old_lines,
                new_start: new[s] + usize::from(new_lines > 0),
                new_lines,
                lines: d[s..e].to_vec(),
            }
        })
        .collect()
}

/// The unified text of `hunks` under the two file labels.
pub fn unified(old_label: &str, new_label: &str, hunks: &[Hunk]) -> String {
    if hunks.is_empty() {
        return String::new();
    }
    let mut s = format!("--- {old_label}\n+++ {new_label}\n");
    for h in hunks {
        s.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            h.old_start, h.old_lines, h.new_start, h.new_lines
        ));
        for (k, l) in &h.lines {
            s.push(*k);
            s.push_str(l);
            s.push('\n');
        }
    }
    s
}

/// The JSON of a diff: counts, hunks and the unified text; `None` when it
/// is too large (`lines`).
pub fn view(old: &str, new: &str, old_label: &str, new_label: &str) -> Option<Value> {
    let d = lines(old, new)?;
    let added = d.iter().filter(|l| l.0 == '+').count();
    let removed = d.iter().filter(|l| l.0 == '-').count();
    let hs = hunks(&d);
    let text = unified(old_label, new_label, &hs);
    let hunks: Vec<Value> = hs
        .iter()
        .map(|h| {
            json!({"old_start": h.old_start, "old_lines": h.old_lines,
                   "new_start": h.new_start, "new_lines": h.new_lines,
                   "lines": h.lines.iter().map(|(k, l)| json!([k.to_string(), l])).collect::<Vec<_>>()})
        })
        .collect();
    Some(
        json!({"added": added, "removed": removed, "same": old == new,
                "hunks": hunks, "unified": text}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(d: &[Line]) -> String {
        d.iter().map(|l| l.0).collect()
    }

    #[test]
    fn a_changed_line_among_many_is_one_hunk_with_context() {
        let old: String = (1..=20).map(|i| format!("k{i} = {i}\n")).collect();
        let new = old.replace("k10 = 10\n", "k10 = 99\nk10b = 1\n");
        let d = lines(&old, &new).unwrap();
        assert_eq!(d.iter().filter(|l| l.0 == '-').count(), 1);
        assert_eq!(d.iter().filter(|l| l.0 == '+').count(), 2);
        let h = hunks(&d);
        assert_eq!(h.len(), 1);
        assert_eq!(
            (
                h[0].old_start,
                h[0].old_lines,
                h[0].new_start,
                h[0].new_lines
            ),
            (7, 7, 7, 8)
        );
        let u = unified("a", "b", &h);
        assert!(
            u.starts_with("--- a\n+++ b\n@@ -7,7 +7,8 @@\n k7 = 7\n"),
            "{u}"
        );
        assert!(u.contains("-k10 = 10\n+k10 = 99\n+k10b = 1\n"), "{u}");
    }

    #[test]
    fn far_apart_changes_are_two_hunks_and_same_text_none() {
        let old: String = (1..=30).map(|i| format!("{i}\n")).collect();
        let new = old.replace("\n2\n", "\nTWO\n").replace("\n29\n", "\n");
        let d = lines(&old, &new).unwrap();
        assert_eq!(hunks(&d).len(), 2);
        assert!(hunks(&lines(&old, &old).unwrap()).is_empty());
        assert_eq!(view(&old, &old, "a", "b").unwrap()["unified"], "");
        // From nothing: every line added, the empty side at line 0.
        let h = hunks(&lines("", "a\nb").unwrap());
        assert_eq!(kinds(&h[0].lines), "++");
        assert_eq!((h[0].old_start, h[0].old_lines, h[0].new_start), (0, 0, 1));
        let u = unified("a", "b", &hunks(&lines("x", "y").unwrap()));
        assert_eq!(u, "--- a\n+++ b\n@@ -1,1 +1,1 @@\n-x\n+y\n");
    }

    #[test]
    fn a_large_rewrite_is_refused_and_a_large_file_with_a_small_change_is_not() {
        let old: String = (0..2000).map(|i| format!("a{i}\n")).collect();
        let new: String = (0..2000).map(|i| format!("b{i}\n")).collect();
        assert!(lines(&old, &new).is_none());
        let small = old.replace("a1000\n", "z\n");
        let d = lines(&old, &small).unwrap();
        assert_eq!(kinds(&d).matches(['-', '+']).count(), 2);
    }
}
