// Copyright 2026 the Parley Authors
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tests of text shaped for a vertical column.

use crate::test_name;
use crate::util::{ColorBrush, TestEnv};
use parley::style::FontFamily;
use parley::{Layout, StyleProperty};

/// Builds `text` in Noto Sans CJK SC, shaped for a vertical column if `vertical`.
fn build(env: &mut TestEnv, text: &str, vertical: bool) -> Layout<ColorBrush> {
    let mut builder = env.ranged_builder(text);
    builder.push_default(StyleProperty::FontFamily(FontFamily::named(
        "Noto Sans CJK SC",
    )));
    builder.push_default(StyleProperty::FontSize(20.));
    builder.set_vertical(vertical);
    builder.build(text)
}

/// The glyph of the only character of `text`, as (id, x, y, advance).
fn glyph(env: &mut TestEnv, text: &str, vertical: bool) -> (u32, f32, f32, f32) {
    let mut layout = build(env, text, vertical);
    layout.break_all_lines(None);
    let glyphs: Vec<_> = (layout.lines())
        .flat_map(|line| line.runs())
        .flat_map(|run| run.clusters())
        .flat_map(|cluster| cluster.glyphs())
        .map(|glyph| (glyph.id, glyph.x, glyph.y, glyph.advance))
        .collect();
    assert_eq!(glyphs.len(), 1, "expected the one glyph of {text:?}");
    glyphs[0]
}

/// Asserts that every run of `layout`'s lines is upright, and that every glyph on them is
/// `column_glyph`, and returns the number of lines.
fn assert_column(layout: &Layout<ColorBrush>, column_glyph: (u32, f32, f32, f32)) -> usize {
    for line in layout.lines() {
        for run in line.runs() {
            assert!(run.is_upright(), "line {:?}", line.text_range());
            for cluster in run.clusters() {
                for glyph in cluster.glyphs() {
                    let glyph = (glyph.id, glyph.x, glyph.y, glyph.advance);
                    assert_eq!(glyph, column_glyph, "line {:?}", line.text_range());
                }
            }
        }
    }
    layout.len()
}

/// Lines broken from a vertical column of upright characters keep the glyphs the face has for a
/// column: advanced top to bottom, with their origins moved to the middle of the column.
#[test]
fn vertical_upright_lines_keep_column_glyphs() {
    let mut env = TestEnv::new(test_name!(), None);
    let column_glyph = glyph(&mut env, "骨", true);
    assert_ne!(
        column_glyph,
        glyph(&mut env, "骨", false),
        "the test assumes the face's column glyph differs from its horizontal glyph"
    );

    let mut layout = build(&mut env, "骨骨骨骨骨骨骨", true);
    layout.break_all_lines(Some(3. * column_glyph.3));
    assert_eq!(assert_column(&layout, column_glyph), 3);
}

/// A line of a vertical column that ends inside a grapheme is reshaped on both sides of the break,
/// and the reshaped characters keep their column glyphs.
#[test]
fn vertical_upright_reshaped_lines_keep_column_glyphs() {
    let mut env = TestEnv::new(test_name!(), None);
    let column_glyph = glyph(&mut env, "骨", true);

    // The second grapheme is an ideographic variation sequence, which the face doesn't map, so its
    // selector has no glyph of its own. Lines of two characters end inside that grapheme, between
    // the ideograph and its selector, so the line on either side of the break is reshaped.
    let text = "骨骨\u{E0100}骨骨";
    let mut layout = build(&mut env, text, true);
    let mut breaker = layout.break_lines();
    breaker.break_next_with_length(2);
    breaker.break_next_with_length(2);
    breaker.break_next_with_length(2);
    breaker.finish();

    let text_ranges: Vec<_> = layout.lines().map(|line| line.text_range()).collect();
    assert_eq!(text_ranges, [0..6, 6..13, 13..16]);
    assert_eq!(assert_column(&layout, column_glyph), 3);
}
