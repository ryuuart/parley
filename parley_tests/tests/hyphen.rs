// Copyright 2026 the Parley Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tests of words broken at a soft hyphen (U+00AD).
//!
//! A soft hyphen shows nothing where its word stays whole. A line that ends just after one, with
//! more text to come, ends in a hyphen that Parley shapes, measures and draws as part of the line.

use crate::test_name;
use crate::util::{ColorBrush, TestEnv};
use parley::style::FontFamily;
use parley::{Alignment, AlignmentOptions, Layout, Line, PositionedLayoutItem, StyleProperty};

/// Builds `text` in `family` at 20px, with `|` standing for a soft hyphen.
fn build(env: &mut TestEnv, text: &str, family: &str) -> Layout<ColorBrush> {
    let text = text.replace('|', "\u{00AD}");
    let mut builder = env.ranged_builder(&text);
    builder.push_default(StyleProperty::FontFamily(FontFamily::named(family)));
    builder.push_default(StyleProperty::FontSize(20.));
    builder.build(&text)
}

/// The advance of `text` set on one line in Roboto.
fn advance(env: &mut TestEnv, text: &str) -> f32 {
    let mut layout = build(env, text, "Roboto");
    layout.break_all_lines(None);
    layout.width()
}

/// The glyph Roboto has for U+2010 HYPHEN.
fn hyphen_glyph(env: &mut TestEnv) -> u32 {
    let mut layout = build(env, "\u{2010}", "Roboto");
    layout.break_all_lines(None);
    let line = layout.get(0).unwrap();
    let ids = glyph_ids(&line);
    assert_eq!(ids.len(), 1, "U+2010 is one glyph in Roboto");
    ids[0]
}

/// The glyph ids of `line`, in visual order.
fn glyph_ids(line: &Line<'_, ColorBrush>) -> Vec<u32> {
    positioned_glyphs(line)
        .iter()
        .map(|glyph| glyph.0)
        .collect()
}

/// The glyphs of `line` in visual order, as (id, x, advance).
fn positioned_glyphs(line: &Line<'_, ColorBrush>) -> Vec<(u32, f32, f32)> {
    line.items()
        .filter_map(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => Some(run),
            PositionedLayoutItem::InlineBox(_) => None,
        })
        .flat_map(|run| run.positioned_glyphs().collect::<Vec<_>>())
        .map(|glyph| (glyph.id, glyph.x, glyph.advance))
        .collect()
}

fn assert_close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-3,
        "{what}: expected {expected}, got {actual}"
    );
}

/// A word whose soft hyphens all stay inside a line shows no hyphen, and the line is as wide as the
/// word without them.
#[test]
fn hyphen_not_shown_where_word_stays_whole() {
    let mut env = TestEnv::new(test_name!(), None);
    let hyphen = hyphen_glyph(&mut env);
    for text in ["hy|phen", "hy|phen|a|tion", "a hy|phen b"] {
        let mut layout = build(&mut env, text, "Roboto");
        layout.break_all_lines(Some(1000.));
        assert_eq!(layout.len(), 1, "{text}");
        let line = layout.get(0).unwrap();
        assert!(!glyph_ids(&line).contains(&hyphen), "{text}");
        let plain = advance(&mut env, &text.replace('|', ""));
        assert_close(line.metrics().advance, plain, text);
    }
}

/// A line broken at a soft hyphen ends in the face's hyphen, counted in its advance, and the next
/// line starts with the rest of the word.
#[test]
fn hyphen_ends_line_broken_at_soft_hyphen() {
    let mut env = TestEnv::new(test_name!(), None);
    let hyphen = hyphen_glyph(&mut env);
    let width = advance(&mut env, "aaa\u{2010}") + 1.;
    let mut layout = build(&mut env, "aaa|bbb", "Roboto");
    layout.break_all_lines(Some(width));

    assert_eq!(layout.len(), 2);
    let first = layout.get(0).unwrap();
    assert_eq!(
        first.text_range(),
        0..5,
        "the first line ends after the soft hyphen"
    );
    assert_eq!(glyph_ids(&first).last(), Some(&hyphen));
    let expected = advance(&mut env, "aaa\u{2010}");
    assert_close(
        first.metrics().advance,
        expected,
        "the first line's advance",
    );
    assert_eq!(
        first.metrics().hanging_advance,
        0.,
        "the hyphen does not hang"
    );

    // The hyphen is the glyph of the soft hyphen's cluster, the last of the line.
    let run = first.runs().last().unwrap();
    let cluster = run.clusters().last().unwrap();
    assert_eq!(cluster.text_range(), 3..5);
    let glyphs: Vec<_> = cluster.glyphs().map(|glyph| glyph.id).collect();
    assert_eq!(glyphs, [hyphen]);
    assert_close(
        cluster.advance(),
        advance(&mut env, "\u{2010}"),
        "the cluster",
    );

    let second = layout.get(1).unwrap();
    assert_eq!(second.text_range(), 5..8);
    assert!(!glyph_ids(&second).contains(&hyphen));

    env.check_layout_snapshot(&layout);
}

/// A width in which a word's letters fit but its hyphen does not breaks the word one opportunity
/// sooner.
#[test]
fn hyphen_room_counts_when_fitting_line() {
    let mut env = TestEnv::new(test_name!(), None);
    let letters = advance(&mut env, "aaaaaa");
    let hyphenated = advance(&mut env, "aaaaaa\u{2010}");
    let width = (letters + hyphenated) / 2.;

    let mut layout = build(&mut env, "aaa|aaa|aaa", "Roboto");
    layout.break_all_lines(Some(width));
    let ranges: Vec<_> = layout.lines().map(|line| line.text_range()).collect();
    assert_eq!(ranges, [0..5, 5..13]);
    let first = layout.get(0).unwrap();
    let expected = advance(&mut env, "aaa\u{2010}");
    assert_close(
        first.metrics().advance,
        expected,
        "the first line's advance",
    );
    for line in layout.lines() {
        assert!(line.metrics().advance <= width, "{:?}", line.text_range());
    }
}

/// End and centre alignment place a broken line as a line that includes its hyphen, and
/// justification stretches it so that its hyphen ends at the line's edge.
#[test]
fn hyphen_is_aligned_with_its_line() {
    let mut env = TestEnv::new(test_name!(), None);
    let hyphen = hyphen_glyph(&mut env);
    let width = advance(&mut env, "aa aaa\u{2010}") + 10.;

    for (alignment, expected_end) in [
        (Alignment::End, width),
        (Alignment::Center, width - 5.),
        (Alignment::Justify, width),
    ] {
        let mut layout = build(&mut env, "aa aaa|aaaaaa", "Roboto");
        layout.set_alignment(alignment, AlignmentOptions::default());
        layout.break_all_lines(Some(width));
        let line = layout.get(0).unwrap();
        assert_eq!(line.text_range(), 0..8, "{alignment:?}");
        let (id, x, advance) = *positioned_glyphs(&line).last().unwrap();
        assert_eq!(id, hyphen, "{alignment:?}");
        assert_close(x + advance, expected_end, &format!("{alignment:?}"));
    }
}

/// A line ended by `break_next_with_length` just after a soft hyphen shows the hyphen too.
#[test]
fn hyphen_ends_line_broken_by_length() {
    let mut env = TestEnv::new(test_name!(), None);
    let hyphen = hyphen_glyph(&mut env);
    let mut layout = build(&mut env, "aaa|bbb", "Roboto");
    let mut breaker = layout.break_lines();
    breaker.break_next_with_length(4);
    breaker.break_next_with_length(3);
    breaker.finish();

    let first = layout.get(0).unwrap();
    assert_eq!(first.text_range(), 0..5);
    assert_eq!(glyph_ids(&first).last(), Some(&hyphen));
    let expected = advance(&mut env, "aaa\u{2010}");
    assert_close(
        first.metrics().advance,
        expected,
        "the first line's advance",
    );
}

/// A face that maps neither U+2010 nor U+002D gets nothing in place of a hyphen: the broken line
/// keeps the glyphs it had before it was broken.
#[test]
fn hyphen_not_inserted_without_hyphen_in_face() {
    let mut env = TestEnv::new(test_name!(), None);
    // Noto Kufi Arabic maps neither hyphen.
    let text = "بتث|جحخ";
    let mut whole = build(&mut env, text, "Noto Kufi Arabic");
    whole.break_all_lines(None);
    let whole_line = whole.get(0).unwrap();
    let run = whole_line.runs().next().unwrap();
    let before_break: Vec<u32> = run
        .clusters()
        .filter(|cluster| cluster.text_range().end <= 8)
        .flat_map(|cluster| cluster.glyphs().map(|glyph| glyph.id).collect::<Vec<_>>())
        .collect();

    let mut layout = build(&mut env, text, "Noto Kufi Arabic");
    layout.break_all_lines(Some(whole.width() - 1.));
    assert_eq!(layout.len(), 2);
    let first = layout.get(0).unwrap();
    assert_eq!(first.text_range(), 0..8);
    let run = first.runs().next().unwrap();
    let glyphs: Vec<u32> = run
        .clusters()
        .flat_map(|cluster| cluster.glyphs().map(|glyph| glyph.id).collect::<Vec<_>>())
        .collect();
    assert_eq!(glyphs, before_break);
}

/// On a right-to-left line, the hyphen ends the line at its visual left edge.
#[test]
fn hyphen_ends_right_to_left_line_on_left() {
    let mut env = TestEnv::new(test_name!(), None);
    // Arimo maps U+2010, and its Hebrew letters are shaped right to left. The line breaking rules
    // give no opportunity after a soft hyphen between Hebrew letters, so the line is broken by
    // length.
    let mut hyphen_layout = build(&mut env, "\u{2010}", "Arimo");
    hyphen_layout.break_all_lines(None);
    let hyphen = glyph_ids(&hyphen_layout.get(0).unwrap())[0];

    let mut layout = build(&mut env, "אבג|דהו", "Arimo");
    let mut breaker = layout.break_lines();
    breaker.break_next_with_length(4);
    breaker.break_next_with_length(3);
    breaker.finish();

    let first = layout.get(0).unwrap();
    assert_eq!(first.text_range(), 0..8);
    let glyphs = positioned_glyphs(&first);
    assert_eq!(glyphs.len(), 4);
    assert_eq!(glyphs[0].0, hyphen, "the hyphen is the leftmost glyph");
    let (_, x, advance) = glyphs[0];
    assert_close(x + advance, glyphs[1].1, "the letters follow the hyphen");
    let line_advance: f32 = glyphs.iter().map(|glyph| glyph.2).sum();
    assert_close(first.metrics().advance, line_advance, "the line's advance");
}

/// In a vertical column, a line broken at a soft hyphen after upright characters ends in the hyphen
/// lying on its side, as wide as in horizontal text and counted in the line's advance.
#[test]
fn hyphen_lies_on_its_side_in_vertical_column() {
    let mut env = TestEnv::new(test_name!(), None);
    let hyphen = hyphen_glyph(&mut env);
    let hyphen_advance = advance(&mut env, "\u{2010}");

    // § (U+00A7) stands upright in a vertical column; the soft hyphen lies on its side. The line is
    // broken by length, so that it ends just after the soft hyphen.
    let text = "§§§\u{00AD}§§§";
    let mut builder = env.ranged_builder(text);
    builder.push_default(StyleProperty::FontFamily(FontFamily::named("Roboto")));
    builder.push_default(StyleProperty::FontSize(20.));
    builder.set_vertical(true);
    let mut layout = builder.build(text);
    let mut breaker = layout.break_lines();
    breaker.break_next_with_length(4);
    breaker.break_next_with_length(3);
    breaker.finish();

    assert_eq!(layout.len(), 2);
    let first = layout.get(0).unwrap();
    assert_eq!(
        first.text_range(),
        0..8,
        "the first line ends after the soft hyphen"
    );
    let runs: Vec<_> = first.runs().collect();
    let (last, upright) = runs.split_last().unwrap();
    assert!(!upright.is_empty(), "the line starts with upright text");
    assert!(upright.iter().all(|run| run.is_upright()));
    let upright_advance: f32 = upright
        .iter()
        .flat_map(|run| run.clusters())
        .map(|cluster| cluster.advance())
        .sum();

    assert!(!last.is_upright(), "the hyphen lies on its side");
    let glyphs: Vec<_> = last
        .clusters()
        .flat_map(|cluster| cluster.glyphs().collect::<Vec<_>>())
        .collect();
    assert_eq!(glyphs.len(), 1);
    assert_eq!(glyphs[0].id, hyphen);
    assert_close(glyphs[0].advance, hyphen_advance, "the hyphen's advance");
    assert_close(
        first.metrics().advance,
        upright_advance + hyphen_advance,
        "the first line's advance",
    );

    let second = layout.get(1).unwrap();
    assert_eq!(second.text_range(), 8..14);
    let second_glyphs: Vec<_> = second
        .runs()
        .flat_map(|run| run.clusters())
        .flat_map(|cluster| cluster.glyphs().map(|glyph| glyph.id).collect::<Vec<_>>())
        .collect();
    assert!(!second_glyphs.contains(&hyphen));
}
