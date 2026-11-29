//! The arithmetic of a list of lines that open: which start open, how tall the
//! list is, and whether stacking panels beside it wastes less room. No drawing
//! here, so it is tested natively.

/// A line that opens to show a text beneath it, laid out for a width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// The line itself.
    pub row: f32,
    pub open: bool,
    /// The first paragraph's height; used only when open.
    pub meaning: f32,
    /// The second paragraph's height, `None` when there is none; used only when open.
    pub action: Option<f32>,
}

/// Whether a line is open: what was clicked, else open when `fixable`.
pub fn is_open(stored: Option<bool>, fixable: bool) -> bool {
    stored.unwrap_or(fixable)
}

/// How tall one line is: `gap` between its parts, `pad` under the open text.
pub fn entry_height(entry: &Entry, gap: f32, pad: f32) -> f32 {
    if !entry.open {
        return entry.row;
    }
    let action = entry.action.map_or(0.0, |height| gap + height);
    entry.row + gap + entry.meaning + action + pad
}

/// How tall the whole list is: its lines and a hairline `separator` tall between them.
pub fn list_height(entries: &[Entry], gap: f32, pad: f32, separator: f32) -> f32 {
    let lines: f32 = entries.iter().map(|entry| entry_height(entry, gap, pad)).sum();
    lines + entries.len().saturating_sub(1) as f32 * separator
}

/// Whether to stack the panels (`stacked` tall in all) beside a panel `beside` tall rather
/// than put the one `single` panel there: yes when that leaves less empty room.
pub fn stack_beside(single: f32, stacked: f32, beside: f32) -> bool {
    (stacked - beside).abs() < (single - beside).abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(open: bool) -> Entry {
        Entry { row: 28.0, open, meaning: 45.0, action: Some(30.0) }
    }

    #[test]
    fn only_fixable_lines_start_open() {
        assert!(is_open(None, true));
        assert!(!is_open(None, false));
    }

    #[test]
    fn a_click_wins_over_the_default() {
        assert!(!is_open(Some(false), true));
        assert!(is_open(Some(true), false));
    }

    #[test]
    fn a_closed_line_is_one_row_and_an_open_one_adds_its_text() {
        assert_eq!(entry_height(&entry(false), 3.0, 8.0), 28.0);
        assert_eq!(entry_height(&entry(true), 3.0, 8.0), 28.0 + 3.0 + 45.0 + 3.0 + 30.0 + 8.0);
        let no_action = Entry { action: None, ..entry(true) };
        assert_eq!(entry_height(&no_action, 3.0, 8.0), 28.0 + 3.0 + 45.0 + 8.0);
    }

    #[test]
    fn a_list_is_its_lines_and_the_hairlines_between() {
        let list = [entry(true), entry(false), entry(false)];
        assert_eq!(list_height(&list, 3.0, 8.0, 1.0), 117.0 + 28.0 + 28.0 + 2.0);
        assert_eq!(list_height(&[], 3.0, 8.0, 1.0), 0.0);
        assert_eq!(list_height(&[entry(false)], 3.0, 8.0, 1.0), 28.0);
    }

    #[test]
    fn stacking_is_chosen_only_when_it_fills_the_room_better() {
        // Everything closed: the lone panel (244) is close to the list (300); three stacked (500) are not.
        assert!(!stack_beside(244.0, 500.0, 300.0));
        // Two open: the list (520) is nearer the stack.
        assert!(stack_beside(244.0, 500.0, 520.0));
        // A tie keeps the simple layout.
        assert!(!stack_beside(200.0, 400.0, 300.0));
    }
}
