use super::common::app_helpers::{draw_app as draw, markdown_app, sync_app_width};
use super::lock_theme_test_state;
use crate::{app::App, runtime::handle_mouse_event_with};
use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::buffer::Buffer;
use std::cell::RefCell;

const WIDTH: u16 = 63;
const HEIGHT: u16 = 12;
// Inner content area: one column of padding on the left, one of padding plus
// the scrollbar on the right.
const INNER_LEFT: u16 = 1;
const INNER_WIDTH: u16 = WIDTH - 3;

fn app_with(source: &str, max_width: Option<usize>, center: bool) -> App {
    let mut app = markdown_app(source, usize::from(INNER_WIDTH), "center.md", None);
    app.set_max_width(max_width);
    app.set_center(center);
    sync_app_width(&mut app, WIDTH);
    app
}

fn row_text(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

fn find(buffer: &Buffer, text: &str) -> (u16, u16) {
    for y in 0..buffer.area.height - 1 {
        let row = row_text(buffer, y);
        if let Some(byte) = row.find(text) {
            return (row[..byte].chars().count() as u16, y);
        }
    }
    panic!("{text:?} not drawn");
}

#[test]
fn centered_text_column_sits_in_the_middle_of_the_content_area() {
    let _guard = lock_theme_test_state();
    let source = "alpha bravo charlie delta echo foxtrot golf hotel india juliet";
    let mut app = app_with(source, Some(20), true);
    let buffer = draw(&mut app, WIDTH, HEIGHT);

    let left = INNER_LEFT + (INNER_WIDTH - 20) / 2;
    assert_eq!(find(&buffer, "alpha").0, left);
    let rows: Vec<String> = (0..HEIGHT - 1)
        .map(|y| row_text(&buffer, y))
        .filter(|row| !row.trim().is_empty())
        .collect();
    assert!(rows.len() > 1, "paragraph wraps at the max width: {rows:?}");
    for row in &rows {
        let start = row.len() - row.trim_start().len();
        assert_eq!(start, usize::from(left), "rows stay left-aligned: {rows:?}");
        assert!(row.trim().chars().count() <= 20, "{row:?}");
    }
}

#[test]
fn text_stays_left_without_center() {
    let _guard = lock_theme_test_state();
    let mut app = app_with("alpha", Some(20), false);
    let buffer = draw(&mut app, WIDTH, HEIGHT);
    assert_eq!(find(&buffer, "alpha").0, INNER_LEFT);
}

#[test]
fn center_has_no_effect_when_the_text_fills_the_content_area() {
    let _guard = lock_theme_test_state();
    for max_width in [None, Some(usize::from(INNER_WIDTH) + 20)] {
        let mut app = app_with("alpha", max_width, true);
        let buffer = draw(&mut app, WIDTH, HEIGHT);
        assert_eq!(find(&buffer, "alpha").0, INNER_LEFT, "{max_width:?}");
    }
}

#[test]
fn line_number_gutter_moves_with_the_centered_column() {
    let _guard = lock_theme_test_state();
    let mut app = app_with("alpha", Some(20), true);
    app.toggle_line_numbers();
    sync_app_width(&mut app, WIDTH);
    let buffer = draw(&mut app, WIDTH, HEIGHT);

    let gutter = app.line_number_gutter_width() as u16;
    let left = INNER_LEFT + (INNER_WIDTH - 20 - gutter) / 2;
    let (x, y) = find(&buffer, "alpha");
    assert_eq!(x, left + gutter);
    assert_eq!(buffer[(left + gutter - 2, y)].symbol(), "│");
}

#[test]
fn ctrl_double_click_copies_the_code_line_under_the_cursor_when_centered() {
    let _guard = lock_theme_test_state();
    // The padding is wider than the code block, so a click column that
    // ignored it would land outside the block.
    let mut app = app_with("```\nanswer = 42\n```\n", Some(20), true);
    let buffer = draw(&mut app, WIDTH, HEIGHT);
    let (column, row) = find(&buffer, "answer");
    assert!(column > INNER_LEFT + 20, "block is centered: {column}");

    let copied = RefCell::new(Vec::new());
    for _ in 0..2 {
        handle_mouse_event_with(
            &mut app,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column,
                row,
                modifiers: KeyModifiers::CONTROL,
            },
            |text| {
                copied.borrow_mut().push(text.to_owned());
                true
            },
            |_| {},
        );
    }
    assert_eq!(copied.into_inner(), vec!["answer = 42".to_owned()]);
}
