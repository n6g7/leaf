use super::common::app_helpers::{draw_app as draw, markdown_app, sync_app_width};
use super::{lock_theme_test_state, test_assets, test_md_theme, test_syntax_set, test_theme_set};
use crate::{
    app::App,
    markdown::{parse_markdown_with_widths, ParseResult},
};
use ratatui::buffer::Buffer;

const WIDE_TABLE: &str =
    "Intro paragraph with enough words to wrap well past forty columns of text.

| Name | Description |
|---|---|
| alpha | a long description that fits neither in forty columns nor in seventy-seven columns |
";

const NARROW_TABLE: &str =
    "Intro paragraph with enough words to wrap well past forty columns of text.

| a | b |
|---|---|
| 1 | 2 |
";

const WIDE_MERMAID: &str = "```mermaid
graph LR
  A[Alpha service] --> B[Bravo service] --> C[Charlie service]
```
";

fn parse(source: &str, text_width: usize, figure_width: usize) -> ParseResult {
    let (ss, theme) = test_assets();
    parse_markdown_with_widths(
        source,
        &ss,
        &theme,
        text_width,
        figure_width,
        &test_md_theme(),
        false,
        true,
        true,
    )
}

fn app(source: &str, width: u16, figure_width: Option<usize>, center: bool) -> App {
    let mut app = markdown_app(source, 40, "figures.md", None);
    app.set_max_width(Some(40));
    app.set_figure_width(figure_width);
    app.set_center(center);
    sync_app_width(&mut app, width);
    app
}

/// Leftmost column and width of the drawn row starting with `first`.
fn drawn_row(buffer: &Buffer, first: &str) -> (u16, usize) {
    for y in 0..buffer.area.height - 1 {
        let cells: Vec<&str> = (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect();
        let Some(left) = cells.iter().position(|cell| cell.trim() != "") else {
            continue;
        };
        if cells[left] == first {
            let right = cells.iter().rposition(|cell| cell.trim() != "").unwrap();
            return (left as u16, right - left + 1);
        }
    }
    panic!("no row starting with {first:?}");
}

#[test]
fn top_level_tables_use_the_figure_width_and_text_keeps_the_text_width() {
    let _guard = lock_theme_test_state();
    let narrow = parse(WIDE_TABLE, 40, 40);
    assert_eq!(narrow.figures.len(), 1);
    assert!(narrow.figures[0].width <= 40);

    let wide = parse(WIDE_TABLE, 40, 100);
    assert_eq!(wide.figures.len(), 1);
    let figure = &wide.figures[0];
    assert!(figure.width > 40 && figure.width <= 100, "{figure:?}");
    assert!(wide.lines[figure.lines.start].spans[0]
        .content
        .starts_with('┌'));
    assert!(wide.lines[figure.lines.end - 1].spans[0]
        .content
        .starts_with('└'));
    for (idx, line) in wide.lines.iter().enumerate() {
        if !figure.lines.contains(&idx) {
            assert!(line.width() <= 40, "line {idx}: {line:?}");
        }
    }
}

#[test]
fn frontmatter_is_not_a_figure() {
    let _guard = lock_theme_test_state();
    let parsed = parse("---\ntitle: Demo\nauthor: Nathan\n---\n\nText\n", 40, 100);
    assert!(parsed.figures.is_empty());
    assert!(parsed.lines.iter().all(|line| line.width() <= 40));
}

#[test]
fn indented_tables_and_diagrams_are_not_figures() {
    let _guard = lock_theme_test_state();
    for source in [
        "> | Name | Description |\n> |---|---|\n> | alpha | a fairly long description that does not fit in forty columns |\n",
        "- item\n\n  ```mermaid\n  graph LR\n    A[Alpha service] --> B[Bravo service] --> C[Charlie service]\n  ```\n",
    ] {
        let parsed = parse(source, 40, 100);
        assert!(parsed.figures.is_empty(), "{source}");
        assert!(parsed.lines.iter().all(|line| line.width() <= 40), "{source}");
    }
}

#[test]
fn top_level_mermaid_diagrams_use_the_figure_width() {
    let _guard = lock_theme_test_state();
    let narrow = parse(WIDE_MERMAID, 40, 40);
    assert_eq!(narrow.figures.len(), 1);
    assert!(narrow.figures[0].width <= 40);

    let wide = parse(WIDE_MERMAID, 40, 120);
    assert_eq!(wide.figures.len(), 1);
    assert!(wide.figures[0].width > 40, "{:?}", wide.figures[0]);
    assert_eq!(
        wide.figures[0].lines,
        wide.code_blocks[0].rendered_start..wide.code_blocks[0].rendered_end + 1
    );
}

#[test]
fn centered_figures_are_centered_on_their_own_width() {
    let _guard = lock_theme_test_state();
    // Inner content area: 117 columns starting at x = 1.
    for (source, figure_width) in [(WIDE_TABLE, Some(100)), (NARROW_TABLE, None)] {
        let mut app = app(source, 120, figure_width, true);
        let buffer = draw(&mut app, 120, 30);
        assert_eq!(drawn_row(&buffer, "I").0, 1 + (117 - 40) / 2);
        let (left, width) = drawn_row(&buffer, "┌");
        assert_eq!(left, 1 + (117 - width as u16) / 2, "{source}");
        assert_eq!(width > 40, figure_width.is_some(), "{source}");
    }
}

#[test]
fn uncentered_figures_start_at_the_text_column() {
    let _guard = lock_theme_test_state();
    let mut app = app(WIDE_TABLE, 120, Some(100), false);
    let buffer = draw(&mut app, 120, 30);
    let (left, width) = drawn_row(&buffer, "┌");
    assert_eq!(left, 1);
    assert!(width > 40);
}

#[test]
fn centered_mermaid_box_is_drawn_at_its_line_padding() {
    let _guard = lock_theme_test_state();
    let mut app = app(WIDE_MERMAID, 120, Some(100), true);
    let buffer = draw(&mut app, 120, 30);
    let (left, width) = drawn_row(&buffer, "┌");
    assert!(width > 40);
    let start = app.code_blocks[0].rendered_start;
    assert_eq!(left, 1 + app.line_left_padding(start, 117));

    // The box starts left of the text column, and clicks map onto it.
    let (_, row) = (0..30)
        .map(|y| (left, y))
        .find(|&(x, y)| buffer[(x, y)].symbol() == "│")
        .expect("a framed diagram row");
    assert!(left < 1 + (117 - 40) / 2);
    assert_eq!(app.code_block_at_cell(left, row), Some(0));
    assert_eq!(app.code_block_at_cell(left - 1, row), None);
}

#[test]
fn resizing_relays_figures_even_when_the_text_width_is_capped() {
    let _guard = lock_theme_test_state();
    let mut app = app(WIDE_TABLE, 120, Some(100), false);
    let wide = drawn_row(&draw(&mut app, 120, 30), "┌").1;

    assert!(crate::runtime::sync_render_width_for_app(
        80,
        &mut app,
        &test_syntax_set(),
        test_theme_set(),
    ));
    let buffer = draw(&mut app, 80, 30);
    let narrow = drawn_row(&buffer, "┌").1;
    assert!(narrow < wide && narrow <= 77, "{wide} -> {narrow}");
    assert!(drawn_row(&buffer, "I").1 <= 40);
}

#[test]
fn links_in_centered_figures_are_clickable_where_drawn() {
    let _guard = lock_theme_test_state();
    let source = "Intro paragraph with enough words to wrap well past forty columns of text.

| Name | Link |
|---|---|
| alpha | [destination](https://dest.test) and a long tail that makes this table wide |
";
    let mut app = app(source, 120, Some(100), true);
    let buffer = draw(&mut app, 120, 30);
    let (x, y) = (0..29)
        .find_map(|y| {
            let row: String = (0..120).map(|x| buffer[(x, y)].symbol()).collect();
            let byte = row.find("destination")?;
            Some((row[..byte].chars().count() as u16, y))
        })
        .expect("link drawn");
    let url_at = |x| {
        app.link_at_position(x, y)
            .and_then(|span| app.link_url(span.link_id))
    };
    assert_eq!(url_at(x), Some("https://dest.test"));
    assert_eq!(url_at(x + 10), Some("https://dest.test"));
    assert_eq!(url_at(x + 11), None);
}
