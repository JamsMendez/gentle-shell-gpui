use super::*;
use crate::scenes::kit::frame::{Frame, Op, Point};
use crate::scenes::kit::script_glyphs::make_script_glyph;
use std::f64::consts::FRAC_PI_2;

/// A 288 px mini, the Companion's usual size.
const SIDE: f64 = 288.0;

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} != {b}");
}

fn near(a: ScenePoint, b: ScenePoint) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

fn layout() -> Arc<RingLayout> {
    Rings::new().layout(SIDE, SIDE)
}

fn ring<'a>(layout: &'a RingLayout, name: &str) -> &'a RotatingRing {
    layout.rings.iter().find(|r| r.name == name).unwrap()
}

fn colors(ring: &RotatingRing) -> Vec<(Rgb, f64)> {
    ring.batches.iter().map(|b| (b.color, b.alpha)).collect()
}

/// The polygon of `batch` that has every point of `points` (in any order).
fn find_polygon<'a>(batch: &'a RingBatch, points: &[ScenePoint]) -> &'a Vec<ScenePoint> {
    batch
        .polygons
        .iter()
        .find(|polygon| points.iter().all(|p| polygon.iter().any(|q| near(*p, *q))))
        .unwrap_or_else(|| panic!("no polygon has {points:?}"))
}

fn frame(rings: &Rings, t: f64, bases: bool) -> Frame<()> {
    let mut builder = FrameBuilder::new(SIDE as f32, SIDE as f32, 1.0);
    if bases {
        rings.draw_bases(&mut builder);
    }
    rings.draw(&mut builder, t);
    builder.finish()
}

#[test]
fn the_bases_match_the_scene_fit() {
    close(scene_basis(SIDE, SIDE), 149.16161616161614);
    close(mini_scene_basis(SIDE, SIDE), 145.45454545454544);
    close(scene_basis(3440.0, 1440.0), 877.5252525252525);
    close(mini_scene_basis(0.0, 0.0), SCENE_BASIS_MIN_PX);
    let layout = layout();
    close(layout.basis, 145.45454545454544);
    close(layout.scene_basis, 149.16161616161614);
}

#[test]
fn the_top_light_matches_vertical_light_brightness() {
    for (angle, expected) in [
        (0.0, 0.225),
        (1.0, 0.3682394487827058),
        (-FRAC_PI_2, 1.0),
        (FRAC_PI_2, 0.45),
        (2.5, 0.3169013780432355),
    ] {
        close(vertical_light_brightness(angle), expected);
    }
    close(
        apply_brightness(0.85, CONSTELLATION_BRUSH_BRISTLE_ALPHA),
        0.297,
    );
}

#[test]
fn the_seeded_pools_match_the_js() {
    let seeded = SeededRings::new();
    assert_eq!(seeded.constellations.len(), CONSTELLATION_COUNT);
    let cygnus = &seeded.constellations[3];
    assert_eq!(cygnus.points[0], (0.0, -0.275));
    let edge = &cygnus.segments[0];
    assert_eq!((edge.from, edge.to), (0, 1));
    close(edge.wobble_amp, 0.014070114623755216);
    close(edge.wobble_phase_weight, 0.07978924131020904);
    close(edge.width_jitter, 0.9931477378122509);
    let bristles: Vec<(f64, f64, f64)> = edge
        .bristles
        .iter()
        .map(|b| (b.sign, b.wobble_phase_weight, b.width_jitter))
        .collect();
    assert_eq!(
        bristles,
        [
            (1.0, 0.10191724540200084, 1.2112941554514691),
            (-1.0, 0.04820061099017039, 1.1196792346891016)
        ]
    );
    let white: String = seeded
        .cell_is_white
        .iter()
        .map(|&w| if w { '1' } else { '0' })
        .collect();
    assert_eq!(white, "111100011011001100111110100010");
    assert_eq!(
        seeded.letters.iter().collect::<String>(),
        "ΑΒγΔΕζΗΘιΚΛμΝΞοΠΡσΤΥφΧΨωΑΒγΔΕζ"
    );
    assert_eq!(seeded.script_text_pool.len(), GLYPH_TEXT_POOL_SIZE);
    assert_eq!(seeded.ruler_numerals.len(), 52);
}

#[test]
fn unit_polygons_match_script_glyph_unit_polygons() {
    let unit = script_glyph_unit_polygons(&make_script_glyph(0, SCRIPT_TEXT_POOL_SEED));
    let expected: [&[ScenePoint]; 2] = [
        &[
            (0.1703927409262252, 0.3852847127297908),
            (0.1159241975665484, 0.30749557110052195),
            (-0.047906211291249966, 0.42221085837073113),
            (-0.027831036018963355, 0.45088117992084586),
            (0.00656233206842681, 0.5),
        ],
        &[
            (0.135999372838835, -0.42221085837073113),
            (0.1159241975665484, -0.45088117992084586),
            (-0.047906211291249966, -0.3361658926506367),
            (-0.047906211291249966, 0.42221085837073113),
            (-0.027831036018963355, 0.45088117992084586),
            (0.135999372838835, 0.3361658926506367),
        ],
    ];
    for (polygon, expected) in unit.iter().zip(expected) {
        assert_eq!(polygon.len(), expected.len());
        assert!(polygon.iter().zip(expected).all(|(a, b)| near(*a, *b)));
    }
}

#[test]
fn the_constellation_ring_matches_its_bake() {
    let layout = layout();
    let ring = ring(&layout, "constellation");
    assert_eq!(ring.speed, 0.080);
    assert_eq!(
        colors(ring),
        [
            (Rgb::new(235, 235, 235), 0.85),
            (Rgb::new(235, 235, 235), 0.297),
            (Rgb::new(255, 255, 255), 0.98),
            (Rgb::new(235, 235, 235), 0.5),
        ]
    );
    // The first brush edge, its first bristle and the first star dot.
    find_polygon(
        &ring.batches[0],
        &[
            (51.72037732248922, -2.9091149552142412),
            (51.58004514551291, -2.803733914492917),
        ],
    );
    find_polygon(
        &ring.batches[1],
        &[
            (51.74188737651539, -2.8897559065906866),
            (51.559761177842695, -2.821989485396113),
        ],
    );
    let dot = &ring.batches[2].polygons[0];
    let n = dot.len() as f64;
    let centre = dot
        .iter()
        .fold((0.0, 0.0), |c, p| (c.0 + p.0 / n, c.1 + p.1 / n));
    assert!(near(centre, (51.75272727272727, -2.8799999999999994)));
    for p in dot {
        close((p.0 - centre.0).hypot(p.1 - centre.1), 0.5);
    }
    // 16 figures; every edge is a main stroke and two bristles of ten quads.
    let edges: usize = SeededRings::new()
        .constellations
        .iter()
        .map(|f| f.segments.len())
        .sum();
    assert_eq!(ring.batches[0].polygons.len(), edges * 10);
    assert_eq!(ring.batches[1].polygons.len(), edges * 20);
    assert_eq!(ring.batches[3].polygons.len(), 2 * 96);
}

#[test]
fn the_script_rings_match_their_bakes() {
    let layout = layout();
    let band = ring(&layout, "hieroglyph");
    assert_eq!(
        colors(band),
        [
            (Rgb::new(232, 232, 232), 0.92),
            (Rgb::new(232, 232, 232), 0.6)
        ]
    );
    find_polygon(
        &band.batches[0],
        &[
            (58.047427495766236, -0.3479729574697019),
            (57.88856792507897, -0.23673828855772203),
            (58.1228373990097, 0.09783319367696723),
            (58.18138740840077, 0.056836035739090296),
        ],
    );
    // The first divider, 1 px wide around its JS line.
    let (from, to) = (
        (54.09985180660299, -0.9998767483340107),
        (63.55278290184276, -1.1745863952203297),
    );
    let mid = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    assert!(band.batches[1].polygons.iter().any(|q| {
        let c = q
            .iter()
            .fold((0.0, 0.0), |c, p| (c.0 + p.0 / 4.0, c.1 + p.1 / 4.0));
        q.len() == 4 && near(c, mid)
    }));

    let ruler = ring(&layout, "ruler");
    assert_eq!(ruler.speed, -0.112);
    assert_eq!(
        colors(ruler),
        [
            (Rgb::new(217, 217, 217), 0.85),
            (Rgb::new(235, 235, 235), 0.95)
        ]
    );
    find_polygon(
        &ruler.batches[0],
        &[
            (83.19999999999999, 0.75),
            (85.28826262626262, 0.75),
            (85.28826262626262, -0.75),
            (83.19999999999999, -0.75),
        ],
    );
    assert_eq!(ruler.batches[0].polygons.len(), RULER_TICK_COUNT);
    find_polygon(
        &ruler.batches[1],
        &[
            (88.51530434384682, -0.20240225967998066),
            (87.9978196964334, 0.10234303881536883),
            (87.92854021016113, 0.15085305734650895),
            (88.17802030546413, 0.5071475581753303),
        ],
    );

    let paragraph = ring(&layout, "paragraph");
    assert_eq!(colors(paragraph), [(Rgb::new(217, 217, 217), 0.55)]);
    let rows: [&[ScenePoint]; 2] = [
        &[
            (96.30979346885916, -0.4039318795306006),
            (96.25968130712221, -0.3688429661264093),
            (96.17382770928823, -0.3087276297406338),
        ],
        &[
            (99.44218740825309, -0.46272449559100876),
            (99.39207524651614, -0.42763558218681746),
        ],
    ];
    for points in rows {
        find_polygon(&paragraph.batches[0], points);
    }
    // The band's inner line at its JS radius.
    find_polygon(
        &paragraph.batches[0],
        &[
            (93.69427939393938 - 0.5, 0.0),
            (93.69427939393938 + 0.5, 0.0),
        ],
    );

    let outer = ring(&layout, "outerGlyph");
    assert_eq!(
        colors(outer),
        [
            (Rgb::new(200, 200, 200), 0.5),
            (Rgb::new(200, 200, 200), 0.4)
        ]
    );
    find_polygon(
        &outer.batches[0],
        &[
            (110.72211624484298, -0.2982684821227053),
            (110.56865638556705, -0.23110988819920236),
            (110.47908290836655, -0.1919098732245437),
        ],
    );
}

#[test]
fn the_alphabet_ring_places_dejavu_letters_as_fill_text_would() {
    let layout = layout();
    let ring = ring(&layout, "alphabet");
    assert_eq!(
        colors(ring),
        [
            (Rgb::new(226, 226, 226), 0.95),
            (Rgb::new(6, 6, 6), 0.95),
            (Rgb::new(10, 10, 10), 0.97),
            (Rgb::new(226, 226, 226), 0.97),
        ]
    );
    // Cell 0 is white: its first arc step, from the JS arc radii.
    find_polygon(
        &ring.batches[0],
        &[
            (
                80.58181818181818 * 0.003_f64.cos(),
                80.58181818181818 * 0.003_f64.sin(),
            ),
            (
                63.563636363636355 * 0.003_f64.cos(),
                63.563636363636355 * 0.003_f64.sin(),
            ),
        ],
    );
    assert_eq!(
        ring.batches[0].polygons.len() + ring.batches[1].polygons.len(),
        120
    );
    // Cell 0's 'Α' in 700 7.147636363636366px, centred on the JS anchor and
    // turned by its matrix: the outline's first point (-16, 0) lies 810.5
    // units left of the advance centre, on the baseline, which sits 532
    // units below the em box's middle.
    let size = 7.147636363636366 / 2048.0;
    let (lx, ly) = ((-16.0 - 794.5) * size, 532.0 * size);
    let (a, b, c, d, e, f) = (
        -0.10452846326765333,
        0.9945218953682734,
        -0.9945218953682734,
        -0.10452846326765333,
        71.67790533163335,
        7.533651425326878,
    );
    find_polygon(
        &ring.batches[2],
        &[(a * lx + c * ly + e, b * lx + d * ly + f)],
    );
}

#[test]
fn every_polygon_is_convex_and_winds_one_way() {
    let layout = layout();
    let batches = layout
        .rings
        .iter()
        .flat_map(|r| &r.batches)
        .chain(&layout.disc_border.rim);
    let polygons = batches.flat_map(|b| &b.polygons).chain(&layout.bases);
    let mut count = 0;
    for polygon in polygons {
        count += 1;
        assert!(polygon.len() >= 3);
        assert!(polygon_area(polygon) > 0.0, "{polygon:?}");
        let n = polygon.len();
        for i in 0..n {
            let (o, a, b) = (polygon[i], polygon[(i + 1) % n], polygon[(i + 2) % n]);
            let cross = (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
            assert!(cross >= -1e-9, "not convex: {polygon:?}");
        }
    }
    assert!(count > 10_000);
}

#[test]
fn the_disc_border_is_top_lit_per_segment() {
    let layout = layout();
    let border = &layout.disc_border;
    assert_eq!(border.edge.len(), 128);
    for (segment, rim, edge) in [(0, 0.114, 0.206), (32, 0.223, 0.402), (64, 0.111, 0.199)] {
        close(border.edge[segment].alpha, edge);
        let line = border.edge[segment];
        let batch = border
            .rim
            .iter()
            .find(|b| {
                b.polygons
                    .iter()
                    .any(|q| q.iter().any(|p| near(*p, line.from)))
                    && b.polygons
                        .iter()
                        .any(|q| q.iter().any(|p| near(*p, line.to)))
            })
            .unwrap();
        close(batch.alpha, rim);
        assert_eq!(batch.color, Rgb::new(120, 120, 120));
    }
    // Left and right of the top share their light, so share a batch.
    assert_eq!(
        border.rim.iter().map(|b| b.polygons.len()).sum::<usize>(),
        128
    );
    assert!(border.rim.len() <= 65);
}

#[test]
fn the_bases_cover_the_ring_bands_and_leave_their_gaps() {
    let layout = layout();
    let b = layout.basis;
    let mut radii: Vec<f64> = layout
        .bases
        .iter()
        .flatten()
        .map(|p| (p.0.hypot(p.1) / b * 1e5).round() / 1e5)
        .collect();
    radii.sort_by(f64::total_cmp);
    radii.dedup();
    assert_eq!(radii, [0.554, 0.572, 0.6103, 0.64448, 0.73352, 0.74, 0.792]);
    let rings = Rings::new();
    let mut builder = FrameBuilder::<()>::new(SIDE as f32, SIDE as f32, 1.0);
    rings.draw_bases(&mut builder);
    let ops = builder.finish().ops;
    assert_eq!(ops.len(), 1);
    let Op::Polygons {
        color,
        alpha,
        polygons,
    } = &ops[0]
    else {
        panic!("{:?}", ops[0]);
    };
    assert_eq!((*color, *alpha), (Rgb::new(1, 4, 10), 0.9));
    assert_eq!(polygons.len(), 1 + 3 * RING_BASE_SEGMENTS);
}

#[test]
fn each_ring_turns_rigidly_at_its_speed() {
    let rings = Rings::new();
    let layout = rings.layout(SIDE, SIDE);
    let t = 12.5;
    let frame = frame(&rings, t, false);
    let rim = layout.disc_border.rim.len();
    // Rim batches, the edge segments, then every ring batch, then the inner ring.
    let ring_ops = &frame.ops[rim + 1..frame.ops.len() - 1];
    let batches: Vec<(&RotatingRing, &RingBatch)> = layout
        .rings
        .iter()
        .flat_map(|r| r.batches.iter().map(move |b| (r, b)))
        .collect();
    assert_eq!(ring_ops.len(), batches.len());
    for (op, (ring, batch)) in ring_ops.iter().zip(batches) {
        let Op::Polygons {
            color,
            alpha,
            polygons,
        } = op
        else {
            panic!("{op:?}");
        };
        assert_eq!(
            (*color, f64::from(*alpha)),
            (batch.color, f64::from(batch.alpha as f32))
        );
        let (sin, cos) = (ring.speed * t).sin_cos();
        let (x, y) = batch.polygons[0][0];
        let expected = Point {
            x: (144.0 + x * cos - y * sin) as f32,
            y: (144.0 + x * sin + y * cos) as f32,
        };
        assert!((polygons[0][0].x - expected.x).abs() < 1e-3);
        assert!((polygons[0][0].y - expected.y).abs() < 1e-3);
    }
    assert!(matches!(frame.ops[rim], Op::Segments { width: 1.5, .. }));
    let Some(Op::Polyline {
        closed: true,
        width,
        points,
        ..
    }) = frame.ops.last()
    else {
        panic!("{:?}", frame.ops.last());
    };
    assert_eq!(*width, 1.0);
    let r = f64::from(points[0].x) - 144.0;
    close(
        (r * 1e4).round() / 1e4,
        (145.45454545454544 * 0.2982 * 1e4_f64).round() / 1e4,
    );
}

#[test]
fn the_layout_is_built_once_per_frame_size() {
    let rings = Rings::new();
    let first = rings.layout(SIDE, SIDE);
    assert!(Arc::ptr_eq(&first, &rings.layout(SIDE, SIDE)));
    assert!(Arc::ptr_eq(&first, &rings.clone().layout(SIDE, SIDE)));
    let wider = rings.layout(320.0, SIDE);
    assert!(!Arc::ptr_eq(&first, &wider));
    // Same mini basis, but the scene basis follows the width.
    close(wider.basis, first.basis);
    assert!(wider.scene_basis > first.scene_basis);
}

#[test]
fn an_empty_frame_paints_nothing() {
    let rings = Rings::new();
    let mut builder = FrameBuilder::<()>::new(0.0, 0.0, 1.0);
    rings.draw_bases(&mut builder);
    rings.draw(&mut builder, 3.0);
    assert!(builder.finish().ops.is_empty());
}

#[test]
fn a_288_px_frame_stays_within_its_geometry_budget() {
    let frame = frame(&Rings::new(), 7.0, true);
    let (mut polygons, mut vertices) = (0, 0);
    for op in &frame.ops {
        match op {
            Op::Polygons { polygons: p, .. } => {
                polygons += p.len();
                vertices += p.iter().map(Vec::len).sum::<usize>();
            }
            Op::Polyline { points, .. } => vertices += points.len(),
            Op::Segments { segments, .. } => vertices += 2 * segments.len(),
            _ => {}
        }
    }
    // Bases, 54 rim alphas, the edge, 15 ring colours, the inner ring.
    assert_eq!((frame.ops.len(), polygons, vertices), (72, 20_841, 111_627));
}
