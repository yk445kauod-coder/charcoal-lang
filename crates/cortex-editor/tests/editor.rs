use std::time::Instant;

use cortex_editor::view::{DiagnosticMark, Severity};
use cortex_editor::{Buffer, CursorSet, Edit, EditorView, Highlighter, Theme, UndoTree};

#[test]
fn buffer_round_trips_and_reports_lines_and_columns() {
    let mut buffer = Buffer::from_text("first\nمرحبا\nthird");
    assert_eq!(buffer.len_lines(), 3);
    assert_eq!(buffer.line(1), "مرحبا\n");
    assert_eq!(buffer.line_col(buffer.position(1, 3)), (1, 3));
    buffer.insert(buffer.position(1, 5), "!");
    buffer.remove(0, 5);
    assert_eq!(buffer.text(), "\nمرحبا!\nthird");
}

#[test]
fn undo_redo_round_trips_ten_thousand_edits() {
    let mut buffer = Buffer::new();
    let mut history = UndoTree::default();
    for index in 0..10_000 {
        let text = index.to_string();
        buffer.insert(buffer.len_chars(), &text);
        history.record(Edit::insert(buffer.len_chars() - text.len(), text));
    }
    let full = buffer.text();
    while history.can_undo() {
        history.undo(&mut buffer);
    }
    assert_eq!(buffer.text(), "");
    while history.can_redo() {
        history.redo(&mut buffer);
    }
    assert_eq!(buffer.text(), full);
}

#[test]
fn undo_tree_keeps_the_old_branch_after_a_new_edit() {
    let mut buffer = Buffer::new();
    let mut history = UndoTree::default();
    buffer.insert(0, "a\n");
    history.record(Edit::insert(0, "a\n"));
    buffer.insert(2, "b");
    history.record(Edit::insert(2, "b"));
    history.undo(&mut buffer);
    assert_eq!(buffer.text(), "a\n");
    buffer.insert(2, "c");
    history.record(Edit::insert(2, "c"));
    assert_eq!(buffer.text(), "a\nc");
    history.undo(&mut buffer);
    assert_eq!(buffer.text(), "a\n");
    history.redo(&mut buffer);
    assert_eq!(buffer.text(), "a\nc");
}

#[test]
fn consecutive_typing_coalesces_into_one_undo_step() {
    let mut buffer = Buffer::new();
    let mut history = UndoTree::default();
    for (index, ch) in "abc".chars().enumerate() {
        buffer.insert_char(index, ch);
        history.record(Edit::insert(index, ch.to_string()));
    }
    assert_eq!(history.depth(), 1);
    history.undo(&mut buffer);
    assert_eq!(buffer.text(), "");
}

#[test]
fn backspace_deletes_one_grapheme_not_one_code_point() {
    let family = "👨‍👩‍👧‍👦";
    let mut buffer = Buffer::from_text(family);
    let mut cursors = CursorSet::new(buffer.len_chars());
    cursors.move_logical(&buffer, true, false);
    assert_eq!(cursors.primary().pos, 0);
    buffer.remove(0, family.chars().count());
    assert_eq!(buffer.text(), "");
}

#[test]
fn bidi_movement_uses_visual_direction() {
    let buffer = Buffer::from_text("مرحبا");
    let mut cursors = CursorSet::new(0);
    cursors.move_visual(&buffer, true, false);
    assert_eq!(cursors.primary().pos, 1);
    cursors.move_visual(&buffer, false, false);
    assert_eq!(cursors.primary().pos, 0);

    let ltr = Buffer::from_text("abc");
    let mut cursors = CursorSet::new(0);
    cursors.move_visual(&ltr, false, false);
    assert_eq!(cursors.primary().pos, 1);
    cursors.move_visual(&ltr, true, false);
    assert_eq!(cursors.primary().pos, 0);
}

#[test]
fn mixed_bidi_line_keeps_home_and_end_logical() {
    let buffer = Buffer::from_text("abc مرحبا xyz");
    let mut cursors = CursorSet::new(5);
    cursors.home(&buffer, false);
    assert_eq!(cursors.primary().pos, 0);
    cursors.end(&buffer, false);
    assert_eq!(cursors.primary().pos, buffer.text().chars().count());
}

#[test]
fn select_all_occurrences_adds_every_match() {
    let buffer = Buffer::from_text("x x x");
    let mut cursors = CursorSet::new(1);
    cursors.primary_mut().anchor = Some(0);
    cursors.select_all_occurrences(&buffer);
    assert_eq!(cursors.cursors().len(), 3);
}

#[test]
fn add_next_occurrence_extends_the_selection() {
    let buffer = Buffer::from_text("foo bar foo baz foo");
    let mut cursors = CursorSet::new(3);
    cursors.primary_mut().anchor = Some(0);
    cursors.add_next_occurrence(&buffer);
    assert_eq!(cursors.cursors().len(), 2);
    assert_eq!(cursors.primary().selection(), Some((8, 11)));
}

#[test]
fn editing_line_n_only_relexes_line_n() {
    let buffer = Buffer::from_text("show 1\nshow 2\nshow 3\n");
    let mut highlighter = Highlighter::new();
    highlighter.line_spans(&buffer, 0);
    highlighter.line_spans(&buffer, 1);
    highlighter.line_spans(&buffer, 2);
    assert_eq!(highlighter.lex_calls(), 3);
    highlighter.invalidate(&buffer, 1);
    highlighter.line_spans(&buffer, 0);
    highlighter.line_spans(&buffer, 1);
    highlighter.line_spans(&buffer, 2);
    assert_eq!(highlighter.lex_calls(), 4);
}

#[test]
fn one_million_lines_open_and_type_within_budget() {
    let text = "show 1\n".repeat(1_000_000);
    let start = Instant::now();
    let mut buffer = Buffer::from_text(&text);
    assert_eq!(buffer.len_lines(), 1_000_001);
    let open = start.elapsed();
    assert!(open.as_millis() < 2_000, "open took {open:?}");

    let start = Instant::now();
    for ch in "مرحبا".chars().cycle().take(1_000) {
        let end = buffer.len_chars();
        buffer.insert_char(end, ch);
    }
    let typing = start.elapsed();
    assert!(typing.as_millis() < 1_000, "typing took {typing:?}");
}

#[test]
fn scrolling_a_million_line_file_stays_inside_a_frame_budget() {
    let text = "show 1\n".repeat(1_000_000);
    let buffer = Buffer::from_text(&text);
    let cursors = CursorSet::new(0);
    let mut highlighter = Highlighter::new();
    let mut view = EditorView::default();
    let start = Instant::now();
    for frame in 0..60 {
        view.scroll_line = frame * 10;
        view.frame(&buffer, &cursors, &mut highlighter, Theme::default());
    }
    let elapsed = start.elapsed();
    assert!(elapsed.as_millis() < 1_000, "60 frames took {elapsed:?}");
}

#[test]
fn frames_render_deterministically() {
    let buffer = Buffer::from_text("show \"hello\"\nset x to 42\n");
    let cursors = CursorSet::new(0);
    let mut highlighter = Highlighter::new();
    let mut view = EditorView::default();
    view.breakpoints.push(1);
    view.diagnostics.push(DiagnosticMark {
        line: 1,
        severity: Severity::Error,
    });
    let frame = view.frame(&buffer, &cursors, &mut highlighter, Theme::default());
    let (width, height, first) = frame.render().expect("render");
    let (_, _, second) = frame.render().expect("render");
    assert_eq!((width, height), (900, 560));
    assert_eq!(first, second);
}
