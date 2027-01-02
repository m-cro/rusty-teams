//! The arrow keys in a grid below a search field, which keeps the keyboard.

use std::rc::Rc;

use gpui_kit::component::input::{MoveDown, MoveLeft, MoveRight, MoveUp};
use gpui_kit::*;

use crate::list_cursor::RING_WIDTH;
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GridKey {
    Up,
    Down,
    /// Against the reading direction.
    Back,
    /// In the reading direction.
    On,
}

/// The cell that the arrow keys chose: its row and its place in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridCursor(Option<(usize, usize)>);

impl GridCursor {
    pub fn cell(self) -> Option<(usize, usize)> {
        self.0
    }

    pub fn reset(&mut self) {
        self.0 = None;
    }

    /// `rows` has the number of cells in each row, none in a heading. Says whether the key was for
    /// the grid: only Down goes into it from the field, and Up from the first row goes back.
    pub fn press(&mut self, key: GridKey, rows: &[usize]) -> bool {
        let first_from = |from: usize| (from..rows.len()).find(|row| rows[*row] > 0);
        let last_before = |to: usize| (0..to.min(rows.len())).rev().find(|row| rows[*row] > 0);
        let Some((row, column)) = self.0 else {
            self.0 = (key == GridKey::Down)
                .then(|| first_from(0))
                .flatten()
                .map(|row| (row, 0));
            return self.0.is_some();
        };
        let in_row = |row: usize| (row, column.min(rows[row] - 1));
        self.0 = match key {
            GridKey::Up => last_before(row).map(in_row),
            GridKey::Down => first_from(row + 1).map(in_row).or(self.0),
            GridKey::Back if column > 0 => Some((row, column - 1)),
            GridKey::Back => last_before(row).map(|row| (row, rows[row] - 1)).or(self.0),
            GridKey::On if rows.get(row).is_some_and(|cells| column + 1 < *cells) => {
                Some((row, column + 1))
            }
            GridKey::On => first_from(row + 1).map(|row| (row, 0)).or(self.0),
        };
        true
    }

    /// The list shows the row after this key. On the way up it shows the one before it too: that
    /// is a heading, or what a heading that stays at the top covers.
    pub fn show_in(self, scroll: &UniformListScrollHandle, key: GridKey) {
        let Some((row, _)) = self.0 else {
            return;
        };
        let goes_up = matches!(key, GridKey::Up | GridKey::Back);
        let shown = match goes_up || row == 1 {
            true => row.saturating_sub(1),
            false => row,
        };
        scroll.scroll_to_item(shown, ScrollStrategy::Nearest);
    }
}

/// Marks the chosen cell, which has to be `relative`.
pub fn cell_ring() -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(6.))
        .border(px(RING_WIDTH))
        .border_color(theme::text())
}

/// `press` gets the arrow keys of the field in `element`, and says whether they were for the grid.
pub fn with_grid_keys<E: InteractiveElement>(
    element: E,
    press: impl Fn(GridKey, &mut Window, &mut App) -> bool + 'static,
) -> E {
    let press = Rc::new(press);
    let (left, right) = match mirrored() {
        true => (GridKey::On, GridKey::Back),
        false => (GridKey::Back, GridKey::On),
    };
    let go = move |key| {
        let press = press.clone();
        move |window: &mut Window, cx: &mut App| {
            if press(key, window, cx) {
                cx.stop_propagation();
            }
        }
    };
    let (up, down) = (go(GridKey::Up), go(GridKey::Down));
    let (left, right) = (go(left), go(right));
    element
        .capture_action(move |_: &MoveUp, window, cx| up(window, cx))
        .capture_action(move |_: &MoveDown, window, cx| down(window, cx))
        .capture_action(move |_: &MoveLeft, window, cx| left(window, cx))
        .capture_action(move |_: &MoveRight, window, cx| right(window, cx))
}

#[cfg(test)]
mod tests {
    use super::{GridCursor, GridKey};

    fn walk(rows: &[usize], keys: &[GridKey]) -> Vec<Option<(usize, usize)>> {
        let mut cursor = GridCursor::default();
        keys.iter()
            .map(|key| {
                cursor.press(*key, rows);
                cursor.cell()
            })
            .collect()
    }

    #[test]
    fn the_arrows_pass_headings_and_short_rows() {
        use GridKey::{Back, Down, On, Up};
        // A heading, a full row, a short one, a heading, a full row.
        let rows = [0, 3, 1, 0, 3];
        let keys = [
            Down, On, On, On, Down, On, On, On, Back, Back, Back, Back, Up,
        ];
        let cells = [
            (1, 0),
            (1, 1),
            (1, 2),
            (2, 0),
            (4, 0),
            (4, 1),
            (4, 2),
            (4, 2),
            (4, 1),
            (4, 0),
            (2, 0),
            (1, 2),
        ];
        let expected: Vec<_> = (cells.into_iter().map(Some)).chain([None]).collect();
        assert_eq!(walk(&rows, &keys), expected);
    }

    #[test]
    fn only_down_goes_from_the_field_into_the_grid() {
        let mut cursor = GridCursor::default();
        for key in [GridKey::Up, GridKey::Back, GridKey::On] {
            assert!(!cursor.press(key, &[2]), "{key:?} moves in the text");
        }
        assert!(!cursor.press(GridKey::Down, &[0]), "nothing was found");
        assert!(cursor.press(GridKey::Down, &[2]));
    }
}
