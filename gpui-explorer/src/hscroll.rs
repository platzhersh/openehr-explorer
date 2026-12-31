//! Horizontal scrolling for the line viewers (composition JSON/FLAT, OPT, example, inspector bodies). A GPUI `uniform_list` can
//! scroll sideways (`ListHorizontalSizingBehavior::Unconstrained`), but it sizes the content from ONE item, so it has to be told
//! which: the widest line. This module finds it.

/// Index of the widest line, by character count plus a per-line indent (in the same unit, e.g. characters); the first one wins a tie.
/// `None` for no lines. Monospace text, so character count is the width.
pub fn widest(widths: impl IntoIterator<Item = usize>) -> Option<usize> {
    let mut best: Option<(usize, usize)> = None;
    for (i, w) in widths.into_iter().enumerate() {
        if best.is_none_or(|(_, bw)| w > bw) {
            best = Some((i, w));
        }
    }
    best.map(|(i, _)| i)
}

/// Width of a line in characters (NBSP indentation counts like a space).
pub fn width(line: &str) -> usize {
    line.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_widest_line() {
        assert_eq!(widest([3, 9, 4]), Some(1));
        assert_eq!(widest([1]), Some(0));
    }

    #[test]
    fn first_wins_a_tie_and_empty_is_none() {
        assert_eq!(widest([5, 5, 2]), Some(0));
        assert_eq!(widest(std::iter::empty()), None);
    }

    #[test]
    fn counts_chars_not_bytes() {
        assert_eq!(width("häß"), 3);
        assert_eq!(widest(["ab", "äöü"].map(width)), Some(1));
    }
}
