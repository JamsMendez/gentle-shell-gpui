//! The native Raphael scene (mini variant): the frames of
//! [`gentle_core::raphael::Scene`] painted with GPUI, the Companion block's
//! scene while [`gentle_core::ciel::NATIVE_RAPHAEL`] is on. Ordinary GPUI
//! content: tooltips, menus and dialogs draw over it, so it needs no still.
//!
//! A frame's display list maps to GPUI as follows (`frame.rs` documents
//! the ops):
//! - circles: rounded quads;
//! - polygon batches: one filled path per batch, tessellated with the
//!   nonzero rule so overlaps fill once. The glyph rings only turn from
//!   frame to frame, so a batch is tessellated once and its triangles are
//!   turned while it stays the same turned shape ([`rigid_turn`]);
//! - polylines and segments: stroked paths (lines of one 8-bit alpha step
//!   share a path); GPUI's stroker has butt caps and miter joins only, so
//!   round caps are half discs added to the path ([`round_cap`]) and joins
//!   stay mitered (the scene's turns are shallow);
//! - stamps: images baked by [`raster::bake`], cached by id, each painted
//!   in an element of its own at the stamp's alpha (GPUI applies alpha to an
//!   image only as an element's opacity). The nebula changes every 100 ms
//!   and is baked off the UI thread while the last one keeps drawing.
//!
//! It draws at 30 frames per second on the scene's clock while the block
//! is drawn (none with reduced motion); a block that isn't drawn asks for
//! no frames.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gentle_core::ciel::{
    PaintRun, alpha_step, nebula_to_bake, paint_runs, raphael_frame_wait_ms, rigid_turn, round_cap,
};
use gentle_core::raphael::Scene;
use gentle_core::raphael::frame::{Frame, ImageId, Op, Point as At, Rgb, Segment};
use gentle_core::raphael::raster::{self, Bitmap};
use gpui_kit::{
    AnyElement, Bounds, Context, Corners, FillOptions, FillRule, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Path, PathBuilder, PathStyle, Pixels, Point, Render,
    RenderImage, Rgba, Styled as _, Task, Window, canvas, div, fill, point, px, size,
};

/// The debug selector of the native scene, where it draws.
pub const SELECTOR: &str = "ciel-raphael-scene";

/// Baked images kept at most (beside the nebula). One size of the scene
/// stamps about 50 over a minute; a resize brings others, and the least
/// recently drawn go.
const IMAGE_CACHE_MAX: usize = 64;

/// How far, in pixels, a turned glyph ring may stray from its tessellated
/// shape turned: past it, the ring is tessellated again.
const TURN_TOLERANCE: f32 = 0.01;

/// A solid triangle's coverage coordinates in a GPUI path.
const SOLID: (Point<f32>, Point<f32>, Point<f32>) = (point(0., 1.), point(0., 1.), point(0., 1.));

/// A baked image and the frame that last drew it.
struct Cached {
    image: Arc<RenderImage>,
    used: u64,
}

/// A polygon batch as last tessellated: its polygons then and the
/// triangles that fill them once.
struct Fill {
    reference: Vec<Vec<At>>,
    triangles: Vec<[At; 3]>,
}

/// The native scene in the Companion block.
pub struct RaphaelView {
    scene: Scene,
    /// When the scene started: its clock is the milliseconds since.
    started: Instant,
    /// The block's size as last laid out, in logical pixels.
    size: Rc<Cell<Option<(f32, f32)>>>,
    /// Frames drawn, for the image cache's least recently drawn.
    drawn: u64,
    images: HashMap<ImageId, Cached>,
    /// The newest nebula baked, drawn until a newer one is ready.
    nebula: Option<(ImageId, Arc<RenderImage>)>,
    /// The nebula being baked off the UI thread.
    baking: Option<(ImageId, Task<()>)>,
    /// The frame's polygon batches as last tessellated, in frame order.
    fills: Rc<RefCell<Vec<Option<Fill>>>>,
    /// The next frame, on its way.
    next: Option<Task<()>>,
}

impl Default for RaphaelView {
    fn default() -> Self {
        Self::new()
    }
}

impl RaphaelView {
    pub fn new() -> Self {
        Self {
            scene: Scene::new(),
            started: Instant::now(),
            size: Rc::default(),
            drawn: 0,
            images: HashMap::new(),
            nebula: None,
            baking: None,
            fills: Rc::default(),
            next: None,
        }
    }

    /// Drop every image from GPUI's atlas and stop asking for frames: the
    /// block goes.
    pub fn release(&mut self, window: &mut Window) {
        self.next = None;
        self.baking = None;
        for (_, cached) in self.images.drain() {
            let _ = window.drop_image(cached.image);
        }
        if let Some((_, nebula)) = self.nebula.take() {
            let _ = window.drop_image(nebula);
        }
        self.fills.borrow_mut().clear();
    }

    /// The picture a stamp of `id` draws, if there is one yet. A missing
    /// image is baked now (a few milliseconds, once per id) but the nebula,
    /// which is baked off the UI thread.
    fn image(
        &mut self,
        id: ImageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        if matches!(id, ImageId::MiniNebula { .. }) {
            return self.nebula_image(id, window, cx);
        }
        let drawn = self.drawn;
        if let Some(cached) = self.images.get_mut(&id) {
            cached.used = drawn;
            return Some(cached.image.clone());
        }
        let image = Arc::new(render_image(&raster::bake(&id))?);
        self.images.insert(
            id,
            Cached {
                image: image.clone(),
                used: drawn,
            },
        );
        Some(image)
    }

    /// The newest nebula ready (however old), starting the bake of the one
    /// the frame wants when none is on its way.
    fn nebula_image(
        &mut self,
        wanted: ImageId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let ready = self.nebula.as_ref().map(|(id, _)| *id);
        let baking = self.baking.as_ref().map(|(id, _)| *id);
        if let Some(id) = nebula_to_bake(wanted, ready, baking) {
            let making = cx
                .background_executor()
                .spawn(async move { render_image(&raster::bake(&id)) });
            let task = cx.spawn_in(window, async move |this, cx| {
                let image = making.await;
                let _ = this.update_in(cx, |view, window, cx| {
                    view.nebula_baked(id, image, window, cx)
                });
            });
            self.baking = Some((id, task));
        }
        self.nebula.as_ref().map(|(_, image)| image.clone())
    }

    /// A nebula bake came back: it replaces the one drawn.
    fn nebula_baked(
        &mut self,
        id: ImageId,
        image: Option<RenderImage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.baking = None;
        let Some(image) = image else {
            return;
        };
        if let Some((_, old)) = self.nebula.replace((id, Arc::new(image))) {
            let _ = window.drop_image(old);
        }
        cx.notify();
    }

    /// Past [`IMAGE_CACHE_MAX`], the least recently drawn images leave the
    /// atlas (never one this frame draws).
    fn evict(&mut self, window: &mut Window) {
        while self.images.len() > IMAGE_CACHE_MAX {
            let Some(oldest) = self
                .images
                .iter()
                .filter(|(_, cached)| cached.used < self.drawn)
                .min_by_key(|(_, cached)| cached.used)
                .map(|(id, _)| *id)
            else {
                return;
            };
            if let Some(cached) = self.images.remove(&oldest) {
                let _ = window.drop_image(cached.image);
            }
        }
    }

    /// Ask for the next frame on the scene's 30 fps clock; none with
    /// reduced motion. Only a drawn block asks, so a hidden one stops.
    #[track_caller]
    fn schedule(&mut self, elapsed_ms: f64, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.next = None;
            return;
        }
        crate::shared::diagnostics::frame_at(std::panic::Location::caller());
        let wait = Duration::from_secs_f64(raphael_frame_wait_ms(elapsed_ms) / 1000.);
        self.next = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }
}

impl Render for RaphaelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let elapsed_ms = self.started.elapsed().as_secs_f64() * 1000.;
        // Until the block is laid out once, an empty frame (0 x 0).
        let (width, height) = self.size.get().unwrap_or((0., 0.));
        let frame = Rc::new(self.scene.frame(elapsed_ms, width, height));
        self.drawn += 1;

        let measured = self.size.clone();
        let mut scene = div()
            .debug_selector(|| SELECTOR.into())
            .size_full()
            .relative()
            .child(
                canvas(
                    move |bounds, window, _| {
                        let now = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                        // A new size draws again (also with reduced motion).
                        if measured.replace(Some(now)) != Some(now) {
                            window.on_next_frame(|window, _| window.refresh());
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        // The polygon batches before each run, so each run knows its fills.
        let mut fills_before = 0;
        for run in paint_runs(&frame.ops) {
            let element = match run {
                PaintRun::Shapes(range) => {
                    let first_fill = fills_before;
                    fills_before += frame.ops[range.clone()]
                        .iter()
                        .filter(|op| matches!(op, Op::Polygons { .. }))
                        .count();
                    shapes_element(frame.clone(), range, first_fill, self.fills.clone())
                }
                PaintRun::Stamp(at) => {
                    let Op::Stamp {
                        image,
                        centre,
                        half_size,
                        alpha,
                    } = frame.ops[at]
                    else {
                        continue;
                    };
                    let Some(picture) = self.image(image, window, cx) else {
                        continue;
                    };
                    stamp_element(picture, centre, half_size, alpha)
                }
            };
            scene = scene.child(element);
        }
        self.evict(window);
        self.schedule(elapsed_ms, cx);
        scene
    }
}

/// The ops in `range` (shapes only), painted in order.
fn shapes_element(
    frame: Rc<Frame>,
    range: Range<usize>,
    first_fill: usize,
    fills: Rc<RefCell<Vec<Option<Fill>>>>,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            paint_shapes(&frame, range.clone(), first_fill, bounds, &fills, window)
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// A baked image centred at `centre`, `2 * half_size` across, at `alpha`.
fn stamp_element(picture: Arc<RenderImage>, centre: At, half_size: f32, alpha: f32) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .opacity(alpha.clamp(0., 1.))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let at = Bounds::new(
                        point(
                            bounds.origin.x + px(centre.x - half_size),
                            bounds.origin.y + px(centre.y - half_size),
                        ),
                        size(px(2. * half_size), px(2. * half_size)),
                    );
                    let _ = window.paint_image(bounds, at, Corners::default(), picture, 0, false);
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

/// `color` at `alpha`.
fn color(color: Rgb, alpha: f32) -> Hsla {
    Rgba {
        r: f32::from(color.r) / 255.,
        g: f32::from(color.g) / 255.,
        b: f32::from(color.b) / 255.,
        a: alpha.clamp(0., 1.),
    }
    .into()
}

/// Paint the shapes of `frame.ops[range]` in `bounds`. Each op paints in a
/// layer of its own: one draw order for its many primitives (instead of
/// each one placed in GPUI's bounds tree) while the ops keep theirs (GPUI
/// draws a layer's quads before its paths).
fn paint_shapes(
    frame: &Frame,
    range: Range<usize>,
    first_fill: usize,
    bounds: Bounds<Pixels>,
    fills: &RefCell<Vec<Option<Fill>>>,
    window: &mut Window,
) {
    let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let at = |p: At| point(px(ox + p.x), px(oy + p.y));
    let centre = At {
        x: frame.width / 2.,
        y: frame.height / 2.,
    };
    let mut fill_index = first_fill;
    for op in &frame.ops[range] {
        window.paint_layer(bounds, |window| match op {
            Op::Circles {
                color: rgb,
                circles,
            } => {
                for circle in circles {
                    let r = circle.radius;
                    let square = Bounds::new(
                        at(At {
                            x: circle.centre.x - r,
                            y: circle.centre.y - r,
                        }),
                        size(px(2. * r), px(2. * r)),
                    );
                    window.paint_quad(fill(square, color(*rgb, circle.alpha)).corner_radii(px(r)));
                }
            }
            Op::Polygons {
                color: rgb,
                alpha,
                polygons,
            } => {
                let triangles =
                    fill_triangles(&mut fills.borrow_mut(), fill_index, polygons, centre);
                fill_index += 1;
                if let Some(path) = triangle_path(&triangles, at) {
                    window.paint_path(path, color(*rgb, *alpha));
                }
            }
            Op::Polyline {
                color: rgb,
                alpha,
                width,
                closed,
                points,
            } => {
                let [first, rest @ ..] = points.as_slice() else {
                    return;
                };
                let mut builder = PathBuilder::stroke(px(*width));
                builder.move_to(at(*first));
                for p in rest {
                    builder.line_to(at(*p));
                }
                if *closed {
                    builder.close();
                }
                let Ok(mut path) = builder.build() else {
                    return;
                };
                if !*closed && let (Some(second), Some(last)) = (rest.first(), rest.last()) {
                    let before_last = points[points.len() - 2];
                    add_cap(&mut path, *first, *second, *width, at);
                    add_cap(&mut path, *last, before_last, *width, at);
                }
                if !path.vertices.is_empty() {
                    window.paint_path(path, color(*rgb, *alpha));
                }
            }
            Op::Segments {
                color: rgb,
                width,
                segments,
            } => {
                let mut steps: BTreeMap<u8, Vec<&Segment>> = BTreeMap::new();
                for segment in segments {
                    let step = alpha_step(segment.alpha);
                    if step > 0 {
                        steps.entry(step).or_default().push(segment);
                    }
                }
                for (step, lines) in steps {
                    let mut builder = PathBuilder::stroke(px(*width));
                    for line in &lines {
                        builder.move_to(at(line.from));
                        builder.line_to(at(line.to));
                    }
                    let Ok(mut path) = builder.build() else {
                        continue;
                    };
                    for line in &lines {
                        if line.round_from {
                            add_cap(&mut path, line.from, line.to, *width, at);
                        }
                        if line.round_to {
                            add_cap(&mut path, line.to, line.from, *width, at);
                        }
                    }
                    if !path.vertices.is_empty() {
                        window.paint_path(path, color(*rgb, f32::from(step) / 255.));
                    }
                }
            }
            // Painted in elements of their own (`PaintRun::Stamp`).
            Op::Stamp { .. } => {}
        });
    }
}

/// A round cap at `end` of a line of `width` coming from `from`.
fn add_cap(
    path: &mut Path<Pixels>,
    end: At,
    from: At,
    width: f32,
    at: impl Fn(At) -> Point<Pixels>,
) {
    let outward = At {
        x: end.x - from.x,
        y: end.y - from.y,
    };
    for [a, b, c] in round_cap(end, outward, width / 2.) {
        path.push_triangle((at(a), at(b), at(c)), SOLID);
    }
}

/// The triangles that fill batch `index` (`polygons`, nonzero, overlaps
/// once): its last tessellation turned when it is the same shape turned
/// about `centre`, else a new tessellation, kept for the next frames.
fn fill_triangles(
    fills: &mut Vec<Option<Fill>>,
    index: usize,
    polygons: &[Vec<At>],
    centre: At,
) -> Vec<[At; 3]> {
    if fills.len() <= index {
        fills.resize_with(index + 1, || None);
    }
    if let Some(fill) = &fills[index]
        && let Some((sin, cos)) = rigid_turn(&fill.reference, polygons, centre, TURN_TOLERANCE)
    {
        let turn = |q: At| {
            let (dx, dy) = (q.x - centre.x, q.y - centre.y);
            At {
                x: centre.x + dx * cos - dy * sin,
                y: centre.y + dx * sin + dy * cos,
            }
        };
        return fill
            .triangles
            .iter()
            .map(|triangle| triangle.map(turn))
            .collect();
    }
    let triangles = tessellate(polygons);
    fills[index] = Some(Fill {
        reference: polygons.to_vec(),
        triangles: triangles.clone(),
    });
    triangles
}

/// The triangles that fill `polygons` once where they overlap (nonzero, as
/// the JS fills one path), in frame pixels. Should the tessellator fail,
/// each convex polygon as a fan (overlaps then fill twice).
fn tessellate(polygons: &[Vec<At>]) -> Vec<[At; 3]> {
    let to = |p: &At| point(px(p.x), px(p.y));
    let back = |p: Point<Pixels>| At {
        x: f32::from(p.x),
        y: f32::from(p.y),
    };
    let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(
        FillOptions::default().with_fill_rule(FillRule::NonZero),
    ));
    for polygon in polygons {
        let [first, rest @ ..] = polygon.as_slice() else {
            continue;
        };
        if rest.len() < 2 {
            continue;
        }
        builder.move_to(to(first));
        for p in rest {
            builder.line_to(to(p));
        }
        builder.close();
    }
    match builder.build() {
        Ok(path) => path
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[a, b, c]| {
                [
                    back(a.xy_position),
                    back(b.xy_position),
                    back(c.xy_position),
                ]
            })
            .collect(),
        Err(_) => polygons
            .iter()
            .filter(|polygon| polygon.len() >= 3)
            .flat_map(|polygon| {
                (1..polygon.len() - 1).map(|i| [polygon[0], polygon[i], polygon[i + 1]])
            })
            .collect(),
    }
}

/// One GPUI path of solid `triangles`, placed by `at`.
fn triangle_path(triangles: &[[At; 3]], at: impl Fn(At) -> Point<Pixels>) -> Option<Path<Pixels>> {
    let first = triangles.first()?;
    let mut path = Path::new(at(first[0]));
    for [a, b, c] in triangles {
        path.push_triangle((at(*a), at(*b), at(*c)), SOLID);
    }
    Some(path)
}

/// `bitmap` (straight RGBA) as a picture GPUI draws: straight alpha in
/// GPUI's BGRA order, as the theme glows and the web scene's still are.
fn render_image(bitmap: &Bitmap) -> Option<RenderImage> {
    let mut bgra = bitmap.rgba.clone();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bgra)?;
    Some(RenderImage::new(vec![image::Frame::new(buffer)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_baked_image_keeps_straight_alpha_in_gpuis_pixel_order() {
        let bitmap = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![10, 20, 30, 255, 200, 100, 50, 0],
        };
        let image = render_image(&bitmap).expect("a whole bitmap");
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (2, 1));
        assert_eq!(
            image.as_bytes(0).unwrap(),
            &[30, 20, 10, 255, 50, 100, 200, 0]
        );
        let short = Bitmap {
            width: 2,
            height: 2,
            rgba: vec![0; 4],
        };
        assert!(render_image(&short).is_none());
    }

    #[test]
    fn overlapping_polygons_fill_once() {
        let square = |x: f32| {
            vec![
                At { x, y: 0. },
                At { x: x + 10., y: 0. },
                At { x: x + 10., y: 10. },
                At { x, y: 10. },
            ]
        };
        let area = |triangles: &[[At; 3]]| -> f32 {
            triangles
                .iter()
                .map(|[a, b, c]| {
                    0.5 * ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs()
                })
                .sum()
        };
        // Two 10 x 10 squares overlapping by half: 150, not 200.
        let triangles = tessellate(&[square(0.), square(5.)]);
        assert!(
            (area(&triangles) - 150.).abs() < 0.01,
            "{}",
            area(&triangles)
        );
    }

    #[test]
    fn a_turned_batch_reuses_its_tessellation() {
        let centre = At { x: 50., y: 50. };
        let batch = vec![vec![
            At { x: 60., y: 50. },
            At { x: 70., y: 50. },
            At { x: 70., y: 60. },
        ]];
        let mut fills = Vec::new();
        let first = fill_triangles(&mut fills, 1, &batch, centre);
        assert_eq!(fills.len(), 2);
        assert_eq!(first.len(), 1);
        // A quarter turn: the kept triangles, turned.
        let turned: Vec<Vec<At>> = vec![
            batch[0]
                .iter()
                .map(|p| At {
                    x: centre.x - (p.y - centre.y),
                    y: centre.y + (p.x - centre.x),
                })
                .collect(),
        ];
        let again = fill_triangles(&mut fills, 1, &turned, centre);
        let reference = &fills[1].as_ref().unwrap().reference;
        assert_eq!(reference, &batch, "the reference stays the first shape");
        for (p, q) in again[0].iter().zip(&first[0]) {
            let expected = At {
                x: centre.x - (q.y - centre.y),
                y: centre.y + (q.x - centre.x),
            };
            assert!((p.x - expected.x).abs() < 1e-3 && (p.y - expected.y).abs() < 1e-3);
        }
        // Another shape: tessellated anew.
        let other = vec![vec![
            At { x: 0., y: 0. },
            At { x: 5., y: 0. },
            At { x: 0., y: 5. },
        ]];
        fill_triangles(&mut fills, 1, &other, centre);
        assert_eq!(fills[1].as_ref().unwrap().reference, other);
    }
}
