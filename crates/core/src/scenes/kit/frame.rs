//! The renderer-agnostic display list one Companion scene frame paints,
//! and the builder the scene layers draw into. `I` is the scene's baked
//! image id ([`Op::Stamp`]).
//!
//! Coordinates are final logical pixels of a `width x height` frame: the
//! scene's zoom about the centre is already applied to positions, radii and
//! stroke widths, and the mini edge fade ([`edge_fade`](super::edge_fade))
//! is already multiplied into every alpha. Colours are 8-bit RGB plus an
//! `f32` alpha. JS `screen` / `lighter` compositing becomes plain
//! alpha-over (see the feature's design table), except where a scene adds
//! layers at the CPU into one image.

use super::edge_fade::{edge_fade, fade_line};

/// An 8-bit sRGB colour (the JS `rgba(r,g,b,…)` triplet).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// A point in final logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// One filled circle of a [`Op::Circles`] batch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub centre: Point,
    pub radius: f32,
    pub alpha: f32,
}

/// One independent line of a [`Op::Segments`] batch. `round_from` /
/// `round_to` ask for a round cap at that end; ends created by cutting a
/// line (edge fade, glare pieces) are butt so the pieces do not overlap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub from: Point,
    pub to: Point,
    pub alpha: f32,
    pub round_from: bool,
    pub round_to: bool,
}

/// The JS `lineCap` of a batch of lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineCap {
    Butt,
    Round,
}

/// One draw call of the display list.
#[derive(Clone, Debug, PartialEq)]
pub enum Op<I> {
    /// Filled circles, one colour, alpha per circle.
    Circles { color: Rgb, circles: Vec<Circle> },
    /// Filled polygons, one colour and alpha for the whole batch, filled
    /// once as one path with the nonzero rule, as the JS `fill()` of one
    /// path does: where polygons of one batch overlap, they fill once.
    /// A polygon may be non-convex or self-intersecting (a folding band's
    /// quad turning edge-on); the app's painter tessellates every batch
    /// with `FillRule::NonZero`.
    Polygons {
        color: Rgb,
        alpha: f32,
        polygons: Vec<Vec<Point>>,
    },
    /// One stroked polyline with round joins and caps.
    Polyline {
        color: Rgb,
        alpha: f32,
        width: f32,
        closed: bool,
        points: Vec<Point>,
    },
    /// Independent stroked lines of one colour and width, alpha per line.
    Segments {
        color: Rgb,
        width: f32,
        segments: Vec<Segment>,
    },
    /// An axis-aligned baked image centred at `centre`, `2 * half_size`
    /// pixels wide and tall.
    Stamp {
        image: I,
        centre: Point,
        half_size: f32,
        alpha: f32,
    },
}

/// One frame's display list, in paint order.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame<I> {
    pub width: f32,
    pub height: f32,
    pub ops: Vec<Op<I>>,
}

/// A point in scene units: the JS coordinates inside the zoom transform.
pub type ScenePoint = (f64, f64);

/// A line in scene units for [`FrameBuilder::segments`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLine {
    pub from: ScenePoint,
    pub to: ScenePoint,
    pub alpha: f64,
}

/// Collects a frame's ops. Every method takes JS scene coordinates (inside
/// the scene's zoom about the centre, as the JS draws them),
/// applies the zoom and the edge fade, and drops what the fade hides.
#[derive(Debug)]
pub struct FrameBuilder<I> {
    width: f64,
    height: f64,
    zoom: f64,
    ops: Vec<Op<I>>,
}

impl<I> FrameBuilder<I> {
    /// A builder for a `width x height` mini frame, magnified by `zoom`
    /// about its centre.
    pub fn new(width: f32, height: f32, zoom: f64) -> Self {
        Self {
            width: f64::from(width.max(0.0)),
            height: f64::from(height.max(0.0)),
            zoom,
            ops: Vec::new(),
        }
    }

    pub fn width(&self) -> f64 {
        self.width
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    /// `(cx, cy)`: the frame centre, which is also the zoom and fade centre.
    pub fn centre(&self) -> ScenePoint {
        (self.width / 2.0, self.height / 2.0)
    }

    /// `minD = min(W, H)`.
    pub fn min_side(&self) -> f64 {
        self.width.min(self.height)
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    /// A scene point in final pixels.
    pub fn to_screen(&self, point: ScenePoint) -> ScenePoint {
        let (cx, cy) = self.centre();
        (
            cx + (point.0 - cx) * self.zoom,
            cy + (point.1 - cy) * self.zoom,
        )
    }

    /// The fade at a final-pixel point.
    fn fade_at(&self, screen: ScenePoint) -> f64 {
        let (cx, cy) = self.centre();
        edge_fade((screen.0 - cx).hypot(screen.1 - cy), self.min_side())
    }

    /// The fade at the farthest of `points` (final pixels).
    fn fade_at_farthest(&self, points: &[ScenePoint]) -> f64 {
        let (cx, cy) = self.centre();
        let farthest = points
            .iter()
            .map(|p| (p.0 - cx).hypot(p.1 - cy))
            .fold(0.0, f64::max);
        edge_fade(farthest, self.min_side())
    }

    /// Filled circles `(centre, radius, alpha)`; each alpha takes the fade
    /// at its centre and circles the fade hides are dropped.
    pub fn circles(&mut self, color: Rgb, circles: &[(ScenePoint, f64, f64)]) {
        let circles: Vec<Circle> = circles
            .iter()
            .filter_map(|&(centre, radius, alpha)| {
                let screen = self.to_screen(centre);
                let alpha = alpha * self.fade_at(screen);
                (alpha > 0.0).then(|| Circle {
                    centre: point(screen),
                    radius: (radius * self.zoom) as f32,
                    alpha: alpha as f32,
                })
            })
            .collect();
        if !circles.is_empty() {
            self.ops.push(Op::Circles { color, circles });
        }
    }

    /// Filled polygons; the batch alpha takes the fade at its farthest vertex.
    pub fn polygons(&mut self, color: Rgb, alpha: f64, polygons: &[Vec<ScenePoint>]) {
        self.polygons_placed(color, alpha, polygons, |p| p);
    }

    /// [`Self::polygons`] of `polygons` each moved by `place` (scene point
    /// to scene point) first, without a placed copy of the batch.
    pub fn polygons_placed(
        &mut self,
        color: Rgb,
        alpha: f64,
        polygons: &[Vec<ScenePoint>],
        place: impl Fn(ScenePoint) -> ScenePoint,
    ) {
        let (cx, cy) = self.centre();
        let mut farthest = None;
        let screen: Vec<Vec<Point>> = polygons
            .iter()
            .map(|polygon| {
                polygon
                    .iter()
                    .map(|p| {
                        let screen = self.to_screen(place(*p));
                        let distance = (screen.0 - cx).hypot(screen.1 - cy);
                        farthest = Some(f64::max(farthest.unwrap_or(0.0), distance));
                        point(screen)
                    })
                    .collect()
            })
            .collect();
        let Some(farthest) = farthest else {
            return;
        };
        let alpha = alpha * edge_fade(farthest, self.min_side());
        if alpha <= 0.0 {
            return;
        }
        self.ops.push(Op::Polygons {
            color,
            alpha: alpha as f32,
            polygons: screen,
        });
    }

    /// A stroked polyline of scene `width`; its alpha takes the fade at its
    /// farthest vertex.
    pub fn polyline(
        &mut self,
        color: Rgb,
        alpha: f64,
        width: f64,
        closed: bool,
        points: &[ScenePoint],
    ) {
        let screen: Vec<ScenePoint> = points.iter().map(|p| self.to_screen(*p)).collect();
        let alpha = alpha * self.fade_at_farthest(&screen);
        if alpha <= 0.0 || screen.is_empty() {
            return;
        }
        self.ops.push(Op::Polyline {
            color,
            alpha: alpha as f32,
            width: (width * self.zoom) as f32,
            closed,
            points: screen.into_iter().map(point).collect(),
        });
    }

    /// Independent lines of scene `width`, cut at the outer fade radius and
    /// split into fading pieces through the fade ring.
    pub fn segments(&mut self, color: Rgb, width: f64, cap: LineCap, lines: &[SceneLine]) {
        self.segments_of(color, width, cap, lines.iter().copied());
    }

    /// [`Self::segments`] of lines made on the way, without a slice of
    /// them.
    pub(crate) fn segments_of(
        &mut self,
        color: Rgb,
        width: f64,
        cap: LineCap,
        lines: impl ExactSizeIterator<Item = SceneLine>,
    ) {
        let (cx, cy) = self.centre();
        let round = cap == LineCap::Round;
        let mut segments = Vec::with_capacity(lines.len());
        for line in lines {
            let a = self.to_screen(line.from);
            let b = self.to_screen(line.to);
            let along = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
            let pieces = fade_line((a.0 - cx, a.1 - cy), (b.0 - cx, b.1 - cy), self.min_side());
            for piece in pieces.iter() {
                let alpha = line.alpha * piece.fade;
                if alpha <= 0.0 {
                    continue;
                }
                segments.push(Segment {
                    from: point(along(piece.t0)),
                    to: point(along(piece.t1)),
                    alpha: alpha as f32,
                    round_from: round && piece.t0 == 0.0,
                    round_to: round && piece.t1 == 1.0,
                });
            }
        }
        if !segments.is_empty() {
            self.ops.push(Op::Segments {
                color,
                width: (width * self.zoom) as f32,
                segments,
            });
        }
    }

    /// A baked image at scene `centre`. `half_size` is in final pixels (glow
    /// images include an unzoomed `shadowBlur`); `alpha` takes the fade at
    /// the centre.
    pub fn stamp(&mut self, image: I, centre: ScenePoint, half_size: f64, alpha: f64) {
        let screen = self.to_screen(centre);
        let alpha = alpha * self.fade_at(screen);
        if alpha <= 0.0 || half_size <= 0.0 {
            return;
        }
        self.ops.push(Op::Stamp {
            image,
            centre: point(screen),
            half_size: half_size as f32,
            alpha: alpha as f32,
        });
    }

    /// A baked image at `centre` in final pixels, outside the zoom and the
    /// edge fade (the JS draws it outside the zoom transform; the image
    /// folds in whatever fade applies to it).
    pub fn stamp_screen(&mut self, image: I, centre: ScenePoint, half_size: f64, alpha: f64) {
        if alpha <= 0.0 || half_size <= 0.0 {
            return;
        }
        self.ops.push(Op::Stamp {
            image,
            centre: point(centre),
            half_size: half_size as f32,
            alpha: alpha as f32,
        });
    }

    pub fn finish(self) -> Frame<I> {
        Frame {
            width: self.width as f32,
            height: self.height as f32,
            ops: self.ops,
        }
    }
}

fn point((x, y): ScenePoint) -> Point {
    Point {
        x: x as f32,
        y: y as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ZOOM: f64 = 1.3507;

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum TestImage {
        Glow,
        Disc,
    }

    type FrameBuilder = super::FrameBuilder<TestImage>;

    fn close(a: f32, b: f64) {
        assert!((f64::from(a) - b).abs() < 1e-4, "{a} != {b}");
    }

    #[test]
    fn circles_are_zoomed_about_the_centre_and_faded() {
        let mut builder = FrameBuilder::new(240.0, 240.0, ZOOM);
        let faded_x = 120.0 + 104.7 / ZOOM;
        builder.circles(
            Rgb::new(1, 2, 3),
            &[
                ((130.0, 120.0), 1.0, 0.5),
                ((faded_x, 120.0), 1.0, 0.5),
                ((120.0, 120.0 + 116.0 / ZOOM), 1.0, 0.5),
            ],
        );
        builder.circles(Rgb::new(9, 9, 9), &[((0.0, 0.0), 2.0, 1.0)]);
        let frame = builder.finish();
        assert_eq!(frame.ops.len(), 1, "the hidden batch is dropped");
        let Op::Circles { color, circles } = &frame.ops[0] else {
            panic!("{:?}", frame.ops[0]);
        };
        assert_eq!(*color, Rgb::new(1, 2, 3));
        assert_eq!(circles.len(), 2);
        close(circles[0].centre.x, 133.507);
        close(circles[0].centre.y, 120.0);
        close(circles[0].radius, ZOOM);
        close(circles[0].alpha, 0.5);
        close(circles[1].centre.x, 224.7);
        close(circles[1].alpha, 0.5 * 0.67);
    }

    #[test]
    fn segments_are_cut_at_the_fade_and_keep_caps_only_at_real_ends() {
        let mut builder = FrameBuilder::new(240.0, 240.0, ZOOM);
        let line = SceneLine {
            from: (120.0, 120.0),
            to: (120.0 + 150.0 / ZOOM, 120.0),
            alpha: 0.5,
        };
        builder.segments(Rgb::new(1, 1, 1), 1.0, LineCap::Round, &[line]);
        let frame = builder.finish();
        let Op::Segments {
            width, segments, ..
        } = &frame.ops[0]
        else {
            panic!("{:?}", frame.ops[0]);
        };
        close(*width, ZOOM);
        let first = segments[0];
        let last = *segments.last().unwrap();
        assert!(first.round_from && !first.round_to);
        assert!(!last.round_to);
        close(first.from.x, 120.0);
        close(first.alpha, 0.5);
        close(last.to.x, 120.0 + 115.2);
        assert!(last.alpha < first.alpha);
        assert_eq!(
            segments.len(),
            1 + super::super::edge_fade::EDGE_FADE_PIECES
        );
    }

    #[test]
    fn polylines_fade_by_their_farthest_vertex() {
        let mut builder = FrameBuilder::new(240.0, 240.0, ZOOM);
        let points = [(120.0, 120.0), (120.0 + 104.7 / ZOOM, 120.0)];
        builder.polyline(Rgb::new(1, 1, 1), 0.8, 2.0, false, &points);
        builder.polygons(Rgb::new(2, 2, 2), 0.6, &[points.to_vec()]);
        let far = [(120.0, 120.0), (300.0, 120.0)];
        builder.polyline(Rgb::new(3, 3, 3), 0.8, 2.0, true, &far);
        let frame = builder.finish();
        assert_eq!(frame.ops.len(), 2);
        let Op::Polyline {
            alpha,
            width,
            points,
            closed,
            ..
        } = &frame.ops[0]
        else {
            panic!("{:?}", frame.ops[0]);
        };
        close(*alpha, 0.8 * 0.67);
        close(*width, 2.0 * ZOOM);
        assert!(!closed);
        close(points[1].x, 224.7);
        let Op::Polygons { alpha, .. } = &frame.ops[1] else {
            panic!("{:?}", frame.ops[1]);
        };
        close(*alpha, 0.6 * 0.67);
    }

    #[test]
    fn stamps_keep_their_pixel_size() {
        let mut builder = FrameBuilder::new(320.0, 200.0, ZOOM);
        let image = TestImage::Glow;
        builder.stamp(image, (160.0, 100.0), 40.0, 0.85);
        let frame = builder.finish();
        assert_eq!(
            frame.ops,
            [Op::Stamp {
                image,
                centre: Point { x: 160.0, y: 100.0 },
                half_size: 40.0,
                alpha: 0.85,
            }]
        );
        assert_eq!((frame.width, frame.height), (320.0, 200.0));
    }

    #[test]
    fn screen_stamps_skip_the_zoom_and_the_fade() {
        let mut builder = FrameBuilder::new(240.0, 240.0, ZOOM);
        builder.stamp_screen(TestImage::Disc, (230.0, 10.0), 50.0, 0.5);
        builder.stamp_screen(TestImage::Disc, (120.0, 120.0), 0.0, 0.5);
        builder.stamp_screen(TestImage::Disc, (120.0, 120.0), 10.0, 0.0);
        assert_eq!(
            builder.finish().ops,
            [Op::Stamp {
                image: TestImage::Disc,
                centre: Point { x: 230.0, y: 10.0 },
                half_size: 50.0,
                alpha: 0.5,
            }]
        );
    }
}
