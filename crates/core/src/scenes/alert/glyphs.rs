//! Glyph outlines the overlay fills as polygons: the titles "FAILED" and
//! "WARNING" in Archivo Black and the modules' monospace text.
//!
//! The outlines are data extracted once with fontTools (each data file's
//! header names the font, its licence and the exact script):
//! `glyphs/archivo_black.rs` (the bundled Archivo Black, OFL) and
//! `glyphs/dejavu_sans_mono.rs` (DejaVu Sans Mono Bold, standing in for the
//! JS's `700 ui-monospace, SFMono-Regular, Consolas, monospace`, feature
//! log L26).
//!
//! Runs are laid out the way canvas `measureText`/`fillText` lays them out
//! (`alert-overlay.js:140-160`, `:237-267`): no letter spacing, each glyph's
//! advance plus the font's GPOS pair kerning (canvas `fontKerning` is
//! `"auto"`, which kerns).

mod archivo_black;
mod dejavu_sans_mono;

use super::AlertKind;
use crate::scenes::kit::frame::ScenePoint;
use archivo_black::{TITLE_GLYPHS, TITLE_KERNING, TITLE_UNITS_PER_EM};
use dejavu_sans_mono::{
    MODULE_ADVANCE, MODULE_EM_ASCENT, MODULE_EM_DESCENT, MODULE_GLYPHS, MODULE_UNITS_PER_EM,
};

/// One glyph run laid out in em units (1.0 = the font size), y down from
/// the alphabetic baseline, x from the run's left edge, as convex pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlyphRun {
    /// Advance width of the whole run, in em.
    pub advance: f64,
    /// Convex pieces (triangles are fine), in em.
    pub pieces: Vec<Vec<ScenePoint>>,
}

impl GlyphRun {
    /// Height of the ink above the baseline, in em (canvas
    /// `measureText(..).actualBoundingBoxAscent / fontSize`); 0 for no ink.
    pub fn ink_ascent(&self) -> f64 {
        self.points().fold(0.0, |top, &(_, y)| top.max(-y))
    }

    /// Depth of the ink below the baseline, in em (canvas
    /// `actualBoundingBoxDescent / fontSize`); 0 when nothing descends.
    pub fn ink_descent(&self) -> f64 {
        self.points().fold(0.0, |bottom, &(_, y)| bottom.max(y))
    }

    fn points(&self) -> impl Iterator<Item = &ScenePoint> {
        self.pieces.iter().flatten()
    }
}

/// One glyph's advance and convex pieces, in font units (y up, origin on
/// the baseline at the pen position). Every piece turns counter-clockwise
/// (y up) and indexes `points`. The data files hold these.
pub(crate) struct GlyphOutline {
    pub ch: char,
    pub advance: u16,
    pub points: &'static [(i16, i16)],
    pub pieces: &'static [&'static [u8]],
}

/// The text the title shows for `kind` (`THEMES[..].title`,
/// `alert-overlay.js:67, :76`).
pub fn title_text(kind: AlertKind) -> &'static str {
    match kind {
        AlertKind::Failed => "FAILED",
        AlertKind::Warning => "WARNING",
    }
}

/// The title run for `kind`, in Archivo Black.
pub fn title(kind: AlertKind) -> GlyphRun {
    let text = title_text(kind);
    let mut pen = 0.0;
    let mut pieces = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let glyph =
            outline(&TITLE_GLYPHS, ch).expect("the title data holds every letter of the titles");
        push_pieces(&mut pieces, glyph, pen, TITLE_UNITS_PER_EM);
        pen += f64::from(glyph.advance);
        if let Some(&next) = chars.peek() {
            pen += f64::from(title_kerning(ch, next));
        }
    }
    GlyphRun {
        advance: pen / TITLE_UNITS_PER_EM,
        pieces,
    }
}

/// Every module character's advance, in em (the face is monospace).
pub const MODULE_ADVANCE_EM: f64 = MODULE_ADVANCE / MODULE_UNITS_PER_EM;

/// Where canvas `textBaseline = 'middle'` puts the anchor for module text:
/// the y of the em box's middle in a [`module_text`] run, in em (negative,
/// above the alphabetic baseline). A run drawn "middle" at an anchor is the
/// run shifted by `-MODULE_MIDDLE_Y * size`.
pub const MODULE_MIDDLE_Y: f64 =
    -(MODULE_EM_ASCENT - MODULE_EM_DESCENT) * 0.5 / MODULE_UNITS_PER_EM;

/// `text` in the modules' monospace face (characters `0-9`, `:`, space).
/// Any other character advances like the rest but draws nothing.
pub fn module_text(text: &str) -> GlyphRun {
    let mut pen = 0.0;
    let mut pieces = Vec::new();
    for ch in text.chars() {
        if let Some(glyph) = outline(&MODULE_GLYPHS, ch) {
            push_pieces(&mut pieces, glyph, pen, MODULE_UNITS_PER_EM);
        }
        pen += MODULE_ADVANCE;
    }
    GlyphRun {
        advance: pen / MODULE_UNITS_PER_EM,
        pieces,
    }
}

fn outline(glyphs: &'static [GlyphOutline], ch: char) -> Option<&'static GlyphOutline> {
    glyphs.iter().find(|glyph| glyph.ch == ch)
}

fn title_kerning(left: char, right: char) -> i16 {
    TITLE_KERNING
        .iter()
        .find(|&&(a, b, _)| a == left && b == right)
        .map_or(0, |&(_, _, kern)| kern)
}

/// Appends `glyph`'s pieces at pen position `pen` (font units), converted
/// to em with y down.
fn push_pieces(pieces: &mut Vec<Vec<ScenePoint>>, glyph: &GlyphOutline, pen: f64, units: f64) {
    for piece in glyph.pieces {
        pieces.push(
            piece
                .iter()
                .map(|&i| {
                    let (x, y) = glyph.points[usize::from(i)];
                    ((pen + f64::from(x)) / units, -f64::from(y) / units)
                })
                .collect(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    fn has_point(run: &GlyphRun, point: ScenePoint) -> bool {
        run.pieces
            .iter()
            .flatten()
            .any(|&(x, y)| close(x, point.0, 1e-12) && close(y, point.1, 1e-12))
    }

    /// Twice the signed area (y down: clockwise on screen is negative).
    fn area2(piece: &[ScenePoint]) -> f64 {
        (0..piece.len())
            .map(|i| {
                let (x0, y0) = piece[i];
                let (x1, y1) = piece[(i + 1) % piece.len()];
                x0 * y1 - x1 * y0
            })
            .sum()
    }

    fn strictly_convex_same_turn(piece: &[ScenePoint]) -> bool {
        let n = piece.len();
        n >= 3
            && (0..n).all(|i| {
                let (ax, ay) = piece[(i + n - 1) % n];
                let (bx, by) = piece[i];
                let (cx, cy) = piece[(i + 1) % n];
                // y-up counter-clockwise becomes y-down negative turns.
                (bx - ax) * (cy - ay) - (by - ay) * (cx - ax) < 0.0
            })
    }

    // Widths: Edge (Chromium) canvas `measureText` at 100px with the
    // bundled Archivo Black: FAILED 390.70001220703125 (400.0999755859375
    // with `fontKerning = "none"`), WARNING 544.4000244140625.
    #[test]
    fn title_advances_match_canvas_measure_text_with_kerning() {
        assert!(close(title(AlertKind::Failed).advance, 3.907, 1e-12));
        assert!(close(title(AlertKind::Warning).advance, 5.444, 1e-12));
        let unkerned: f64 = "FAILED"
            .chars()
            .map(|ch| f64::from(outline(&TITLE_GLYPHS, ch).unwrap().advance))
            .sum();
        assert!(close(unkerned / TITLE_UNITS_PER_EM, 4.001, 1e-12));
        assert_eq!(title_kerning('F', 'A'), -94);
        assert_eq!(title_kerning('W', 'A'), 0);
    }

    // fontTools: hmtx advances A 778, F 667, I 389, W 1000; `I` is the
    // rectangle (84,0)-(305,688); `L` starts at (74,688) (unitsPerEm 1000).
    #[test]
    fn title_vertices_match_font_tools_outlines() {
        let advances: Vec<u16> = "AFIW"
            .chars()
            .map(|ch| outline(&TITLE_GLYPHS, ch).unwrap().advance)
            .collect();
        assert_eq!(advances, [778, 667, 389, 1000]);
        let failed = title(AlertKind::Failed);
        // `I` sits after F (667), the F-A kern (-94) and A (778).
        let pen = 667.0 - 94.0 + 778.0;
        for (x, y) in [(84.0, 0.0), (305.0, 0.0), (305.0, 688.0), (84.0, 688.0)] {
            assert!(has_point(&failed, ((pen + x) / 1000.0, -y / 1000.0)));
        }
        assert!(has_point(&failed, ((pen + 389.0 + 74.0) / 1000.0, -0.688)));
        // W's first point is its left foot at the run's start.
        let warning = title(AlertKind::Warning);
        let left = warning.points().fold(f64::MAX, |m, &(x, _)| m.min(x));
        assert!(close(left, 0.005, 1e-12));
    }

    // Canvas `actualBoundingBoxAscent`/`Descent` at 100px: FAILED 69/0,
    // WARNING 70/1 (fontTools glyf bounds: cap 688, G -12..700).
    #[test]
    fn title_ink_extents_match_the_font_bounds() {
        let failed = title(AlertKind::Failed);
        assert!(close(failed.ink_ascent(), 0.688, 1e-12));
        assert_eq!(failed.ink_descent(), 0.0);
        let warning = title(AlertKind::Warning);
        assert!(close(warning.ink_ascent(), 0.700, 0.002));
        assert!(close(warning.ink_descent(), 0.012, 0.002));
    }

    // Edge canvas `measureText("00:99 01000101")` in 700 DejaVu Sans Mono
    // at 100px: 842.87109375 = 14 * 1233 / 2048 * 100.
    #[test]
    fn module_text_is_monospace_and_matches_canvas_width() {
        assert!(close(
            module_text("00:99 01000101").advance,
            8.428_710_937_5,
            1e-12
        ));
        assert!(close(MODULE_ADVANCE_EM, 1233.0 / 2048.0, 1e-15));
        assert!(
            MODULE_GLYPHS
                .iter()
                .all(|g| f64::from(g.advance) == MODULE_ADVANCE)
        );
        let chars: String = MODULE_GLYPHS.iter().map(|g| g.ch).collect();
        assert_eq!(chars, "0123456789: ");
        let space = module_text(" ");
        assert!(space.pieces.is_empty());
        assert!(close(space.advance, MODULE_ADVANCE_EM, 1e-15));
        assert_eq!(module_text("").advance, 0.0);
    }

    // fontTools: `:` is two squares, (449,0)-(782,367) and
    // (449,698)-(782,1063); `1` has its foot at (188,0)-(1135,260).
    #[test]
    fn module_vertices_match_font_tools_outlines() {
        let run = module_text("00:1");
        let colon = 2.0 * 1233.0;
        for (x, y) in [
            (449.0, 1063.0),
            (782.0, 698.0),
            (449.0, 0.0),
            (782.0, 367.0),
        ] {
            assert!(has_point(&run, ((colon + x) / 2048.0, -y / 2048.0)));
        }
        let one = 3.0 * 1233.0;
        for (x, y) in [
            (188.0, 0.0),
            (1135.0, 0.0),
            (1135.0, 260.0),
            (805.0, 1493.0),
        ] {
            assert!(has_point(&run, ((one + x) / 2048.0, -y / 2048.0)));
        }
    }

    // Edge canvas with `textBaseline = 'middle'` reports
    // `fontBoundingBoxAscent` 67.015625 for a 93 alphabetic ascent at
    // 100px: the middle sits 25.98 px above the baseline, the OS/2 typo em
    // box's middle ((1556 - 492) / 2 / 2048).
    #[test]
    fn module_middle_baseline_is_the_em_box_middle() {
        assert!(close(MODULE_MIDDLE_Y, -532.0 / 2048.0, 1e-15));
        assert!(close(-MODULE_MIDDLE_Y * 100.0, 93.0 - 67.015_625, 0.01));
    }

    #[test]
    fn every_piece_is_convex_with_area() {
        let runs = [
            title(AlertKind::Failed),
            title(AlertKind::Warning),
            module_text("0123456789: "),
        ];
        for run in &runs {
            assert!(!run.pieces.is_empty());
            for piece in &run.pieces {
                assert!(strictly_convex_same_turn(piece), "{piece:?}");
                assert!(area2(piece) < 0.0);
            }
        }
        // `I` (221 x 688) is a single rectangle piece.
        let i = outline(&TITLE_GLYPHS, 'I').unwrap();
        assert_eq!(i.pieces.len(), 1);
    }

    #[test]
    fn pieces_cover_the_letter_areas() {
        // fontTools (RecordingPen) outlines of straight-sided letters:
        // I = 221 * 688, L = 221 * 688 + 353 * 176.
        let area = |ch: char| -> f64 {
            let glyph = outline(&TITLE_GLYPHS, ch).unwrap();
            let mut pieces = Vec::new();
            push_pieces(&mut pieces, glyph, 0.0, 1.0);
            -pieces.iter().map(|p| area2(p)).sum::<f64>() / 2.0
        };
        assert_eq!(area('I'), 221.0 * 688.0);
        assert_eq!(area('L'), 221.0 * 688.0 + 353.0 * 176.0);
    }
}
