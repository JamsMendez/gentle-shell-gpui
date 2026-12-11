//! The alert titles' letters ("FAILED", "WARNING") as convex pieces.
//!
//! The JS fills the titles with canvas `fillText` in Archivo Black, the
//! top one mirrored, and masks the see-through layer to them; GPUI cannot
//! mirror text or mask to it, so the outlines of the letters the titles
//! use are extracted once and filled as polygons.
//!
//! Source: Archivo Black (`ArchivoBlack-Regular.ttf`), Version 1.006, the copy
//! bundled at `crates/app/assets/ciel/shared/fonts/ArchivoBlack-Regular.ttf`.
//!
//! Regenerate: save the script at the end of this header as
//! `extract_alert_glyphs.py` outside the repository and run, from the
//! repository root,
//! `python3 -I extract_alert_glyphs.py title crates/app/assets/ciel/shared/fonts/ArchivoBlack-Regular.ttf > crates/core/src/scenes/alert/glyphs/archivo_black.rs`
//! (fontTools 4.63). The output is this file, byte for byte.
//!
//! Licence: this data is derived from the Font Software below and is
//! distributed under the same licence (`crates/app/assets/ciel/shared/fonts/OFL.txt`):
//!
//! ```text
//! Copyright 2017 The Archivo Black Project Authors (https://github.com/Omnibus-Type/ArchivoBlack)
//!
//! This Font Software is licensed under the SIL Open Font License, Version 1.1.
//! This license is copied below, and is also available with a FAQ at:
//! http://scripts.sil.org/OFL
//!
//!
//! -----------------------------------------------------------
//! SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
//! -----------------------------------------------------------
//!
//! PREAMBLE
//! The goals of the Open Font License (OFL) are to stimulate worldwide
//! development of collaborative font projects, to support the font creation
//! efforts of academic and linguistic communities, and to provide a free and
//! open framework in which fonts may be shared and improved in partnership
//! with others.
//!
//! The OFL allows the licensed fonts to be used, studied, modified and
//! redistributed freely as long as they are not sold by themselves. The
//! fonts, including any derivative works, can be bundled, embedded,
//! redistributed and/or sold with any software provided that any reserved
//! names are not used by derivative works. The fonts and derivatives,
//! however, cannot be released under any other type of license. The
//! requirement for fonts to remain under this license does not apply
//! to any document created using the fonts or their derivatives.
//!
//! DEFINITIONS
//! "Font Software" refers to the set of files released by the Copyright
//! Holder(s) under this license and clearly marked as such. This may
//! include source files, build scripts and documentation.
//!
//! "Reserved Font Name" refers to any names specified as such after the
//! copyright statement(s).
//!
//! "Original Version" refers to the collection of Font Software components as
//! distributed by the Copyright Holder(s).
//!
//! "Modified Version" refers to any derivative made by adding to, deleting,
//! or substituting -- in part or in whole -- any of the components of the
//! Original Version, by changing formats or by porting the Font Software to a
//! new environment.
//!
//! "Author" refers to any designer, engineer, programmer, technical
//! writer or other person who contributed to the Font Software.
//!
//! PERMISSION & CONDITIONS
//! Permission is hereby granted, free of charge, to any person obtaining
//! a copy of the Font Software, to use, study, copy, merge, embed, modify,
//! redistribute, and sell modified and unmodified copies of the Font
//! Software, subject to the following conditions:
//!
//! 1) Neither the Font Software nor any of its individual components,
//! in Original or Modified Versions, may be sold by itself.
//!
//! 2) Original or Modified Versions of the Font Software may be bundled,
//! redistributed and/or sold with any software, provided that each copy
//! contains the above copyright notice and this license. These can be
//! included either as stand-alone text files, human-readable headers or
//! in the appropriate machine-readable metadata fields within text or
//! binary files as long as those fields can be easily viewed by the user.
//!
//! 3) No Modified Version of the Font Software may use the Reserved Font
//! Name(s) unless explicit written permission is granted by the corresponding
//! Copyright Holder. This restriction only applies to the primary font name as
//! presented to the users.
//!
//! 4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
//! Software shall not be used to promote, endorse or advertise any
//! Modified Version, except to acknowledge the contribution(s) of the
//! Copyright Holder(s) and the Author(s) or with their explicit written
//! permission.
//!
//! 5) The Font Software, modified or unmodified, in part or in whole,
//! must be distributed entirely under this license, and must not be
//! distributed under any other license. The requirement for fonts to
//! remain under this license does not apply to any document created
//! using the Font Software.
//!
//! TERMINATION
//! This license becomes null and void if any of the above conditions are
//! not met.
//!
//! DISCLAIMER
//! THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
//! EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
//! MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
//! OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
//! COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
//! INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
//! DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
//! FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
//! OTHER DEALINGS IN THE FONT SOFTWARE.
//! ```
//!
//! Extraction script (`extract_alert_glyphs.py`):
//!
//! ```text
//! """Extract the alert overlay's glyphs as convex pieces.
//!
//! Usage:
//!   python3 -I extract_alert_glyphs.py title ArchivoBlack-Regular.ttf > archivo_black.rs
//!   python3 -I extract_alert_glyphs.py module DejaVuSansMono-Bold.ttf > dejavu_sans_mono.rs
//!
//! `title` takes the letters of "FAILED" and "WARNING" and their pair kerning
//! (the GPOS `kern` feature, which canvas applies by default) and reads the
//! licence from `OFL.txt` beside the font. `module` takes the characters the
//! modules draw (`0-9`, `:`, space) and reads the licence from `../LICENSE`
//! beside the font's `ttf/` directory, up to its "TeX Gyre DJV Math" part.
//!
//! Flattens each glyph's quadratic outline (chord error at most
//! FLATTEN_TOLERANCE font units), rounds the points to whole font units, joins
//! every hole to its outer contour, ear-clips the result into triangles and
//! merges neighbouring triangles while the union stays convex
//! (Hertel-Mehlhorn). Checks that the pieces cover exactly the outline's
//! nonzero area and are all convex, then prints the Rust data module, this
//! script included in its header.
//! """
//!
//! import os
//! import site
//! import sys
//!
//! # fontTools may live in the user site, which `-I` leaves out.
//! sys.path.append(site.getusersitepackages())
//!
//! from fontTools.pens.basePen import BasePen  # noqa: E402
//! from fontTools.ttLib import TTFont  # noqa: E402
//!
//! TITLES = ["FAILED", "WARNING"]
//! MODULE_CHARS = "0123456789: "
//! FLATTEN_TOLERANCE = {"title": 1.0, "module": 2.0}
//!
//!
//! class FlatPen(BasePen):
//!     def __init__(self, glyph_set, tolerance):
//!         super().__init__(glyph_set)
//!         self.tolerance = tolerance
//!         self.contours = []
//!
//!     def _moveTo(self, p):
//!         self.contours.append([p])
//!
//!     def _lineTo(self, p):
//!         self.contours[-1].append(p)
//!
//!     def _qCurveToOne(self, p1, p2):
//!         p0 = self._getCurrentPoint()
//!         dx = p0[0] - 2 * p1[0] + p2[0]
//!         dy = p0[1] - 2 * p1[1] + p2[1]
//!         error = (dx * dx + dy * dy) ** 0.5 / 4
//!         steps = max(1, int(-(-((error / self.tolerance) ** 0.5) // 1)))
//!         for i in range(1, steps + 1):
//!             t = i / steps
//!             u = 1 - t
//!             self.contours[-1].append(
//!                 (
//!                     u * u * p0[0] + 2 * u * t * p1[0] + t * t * p2[0],
//!                     u * u * p0[1] + 2 * u * t * p1[1] + t * t * p2[1],
//!                 )
//!             )
//!
//!     def _curveToOne(self, p1, p2, p3):
//!         raise ValueError("cubic curves are not expected in a TrueType font")
//!
//!     def _closePath(self):
//!         pass
//!
//!     _endPath = _closePath
//!
//!
//! def cross(o, a, b):
//!     return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
//!
//!
//! def area2(poly):
//!     return sum(
//!         poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1]
//!         for i in range(len(poly))
//!     )
//!
//!
//! def clean(points):
//!     poly = [(round(x), round(y)) for x, y in points]
//!     changed = True
//!     while changed and len(poly) >= 3:
//!         changed = False
//!         for i in range(len(poly)):
//!             prev, cur, nxt = poly[i - 1], poly[i], poly[(i + 1) % len(poly)]
//!             if cur == prev or cross(prev, cur, nxt) == 0:
//!                 del poly[i]
//!                 changed = True
//!                 break
//!     return poly
//!
//!
//! def inside(point, poly):
//!     """Even-odd point in polygon (the point is never on an edge here)."""
//!     x, y = point
//!     hit = False
//!     for i in range(len(poly)):
//!         (x0, y0), (x1, y1) = poly[i - 1], poly[i]
//!         if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
//!             hit = not hit
//!     return hit
//!
//!
//! def segments_cross(a, b, c, d):
//!     """True when segments ab and cd share a point other than a common end."""
//!     if {a, b} & {c, d}:
//!         return False
//!     d1, d2, d3, d4 = cross(c, d, a), cross(c, d, b), cross(a, b, c), cross(a, b, d)
//!     if ((d1 > 0) != (d2 > 0)) and ((d3 > 0) != (d4 > 0)) and 0 not in (d1, d2, d3, d4):
//!         return True
//!
//!     def on(p, q, r):
//!         return cross(p, q, r) == 0 and min(p[0], q[0]) <= r[0] <= max(p[0], q[0]) and min(
//!             p[1], q[1]
//!         ) <= r[1] <= max(p[1], q[1])
//!
//!     return on(c, d, a) or on(c, d, b) or on(a, b, c) or on(a, b, d)
//!
//!
//! def bridge(poly, hole, outer, holes):
//!     """`poly` with `hole` joined in through a cut from the hole's rightmost point."""
//!     m = max(range(len(hole)), key=lambda i: (hole[i][0], hole[i][1]))
//!     mp = hole[m]
//!     edges = [(p[i - 1], p[i]) for p in [poly] + holes for i in range(len(p))]
//!     for v in sorted(range(len(poly)), key=lambda i: (poly[i][0] - mp[0]) ** 2 + (poly[i][1] - mp[1]) ** 2):
//!         vp = poly[v]
//!         if any(segments_cross(mp, vp, a, b) for a, b in edges):
//!             continue
//!         mid = ((mp[0] + vp[0]) / 2, (mp[1] + vp[1]) / 2)
//!         if not inside(mid, outer) or any(inside(mid, h) for h in holes + [hole]):
//!             continue
//!         return poly[: v + 1] + hole[m:] + hole[: m + 1] + poly[v:]
//!     raise ValueError("no bridge for a hole")
//!
//!
//! def in_triangle(p, a, b, c):
//!     return cross(a, b, p) >= 0 and cross(b, c, p) >= 0 and cross(c, a, p) >= 0
//!
//!
//! def ear_clip(poly):
//!     poly = list(poly)
//!     triangles = []
//!     while len(poly) > 3:
//!         n = len(poly)
//!         for i in range(n):
//!             a, b, c = poly[i - 1], poly[i], poly[(i + 1) % n]
//!             turn = cross(a, b, c)
//!             if turn == 0:
//!                 # A straight vertex or the tip of a bridge spike: no area.
//!                 del poly[i]
//!                 break
//!             if turn < 0:
//!                 continue
//!             if any(in_triangle(p, a, b, c) for p in poly if p not in (a, b, c)):
//!                 continue
//!             triangles.append([a, b, c])
//!             del poly[i]
//!             break
//!         else:
//!             raise ValueError("no ear found")
//!     if len(poly) == 3 and cross(*poly) > 0:
//!         triangles.append(poly)
//!     return triangles
//!
//!
//! def convex(poly):
//!     n = len(poly)
//!     return all(cross(poly[i - 1], poly[i], poly[(i + 1) % n]) > 0 for i in range(n))
//!
//!
//! def merge(pieces):
//!     """Hertel-Mehlhorn: drop shared diagonals while the union stays convex."""
//!     merged = True
//!     while merged:
//!         merged = False
//!         for i in range(len(pieces)):
//!             for j in range(i + 1, len(pieces)):
//!                 p, q = pieces[i], pieces[j]
//!                 for k in range(len(p)):
//!                     a, b = p[k], p[(k + 1) % len(p)]
//!                     if (b, a) not in [(q[t], q[(t + 1) % len(q)]) for t in range(len(q))]:
//!                         continue
//!                     t = q.index(b)
//!                     # p: ... a b ...; q: ... b a ...; union: p up to a, q from a round to b.
//!                     rest = [q[(t + 2 + s) % len(q)] for s in range(len(q) - 2)]
//!                     union = p[: k + 1] + rest + p[k + 1 :]
//!                     if convex(union):
//!                         pieces[i] = union
//!                         del pieces[j]
//!                         merged = True
//!                         break
//!                 if merged:
//!                     break
//!             if merged:
//!                 break
//!     return pieces
//!
//!
//! def glyph_pieces(glyph_set, name, tolerance):
//!     pen = FlatPen(glyph_set, tolerance)
//!     glyph_set[name].draw(pen)
//!     contours = [c for c in (clean(c) for c in pen.contours) if len(c) >= 3]
//!     depth = [
//!         sum(1 for j, other in enumerate(contours) if j != i and inside(c[0], other))
//!         for i, c in enumerate(contours)
//!     ]
//!     expected = 0
//!     pieces = []
//!     for i, outer in enumerate(contours):
//!         if depth[i] % 2:
//!             continue
//!         if area2(outer) < 0:
//!             outer = outer[::-1]
//!         holes = []
//!         for j, hole in enumerate(contours):
//!             if depth[j] == depth[i] + 1 and inside(hole[0], outer):
//!                 holes.append(hole[::-1] if area2(hole) > 0 else hole)
//!         expected += area2(outer) + sum(area2(h) for h in holes)
//!         poly = outer
//!         holes.sort(key=lambda h: -max(p[0] for p in h))
//!         for k, hole in enumerate(holes):
//!             poly = bridge(poly, hole, outer, holes[k + 1 :])
//!         pieces += merge(ear_clip(poly))
//!     covered = sum(area2(p) for p in pieces)
//!     if covered != expected or not all(convex(p) for p in pieces):
//!         raise ValueError(f"{name}: pieces cover {covered}, outline {expected}")
//!     return pieces
//!
//!
//! def kern_lookups(font):
//!     """The lookups of the `kern` feature for the DFLT and latn default languages."""
//!     gpos = font["GPOS"].table
//!     indices = set()
//!     for script in gpos.ScriptList.ScriptRecord:
//!         if script.ScriptTag not in ("DFLT", "latn") or script.Script.DefaultLangSys is None:
//!             continue
//!         for f in script.Script.DefaultLangSys.FeatureIndex:
//!             record = gpos.FeatureList.FeatureRecord[f]
//!             if record.FeatureTag == "kern":
//!                 indices.update(record.Feature.LookupListIndex)
//!     return [gpos.LookupList.Lookup[i] for i in sorted(indices)]
//!
//!
//! def pair_kerning(lookups, left, right):
//!     """Sum of the first-glyph x-advance adjustments every kern lookup applies to the pair."""
//!     total = 0
//!     for lookup in lookups:
//!         for sub in lookup.SubTable:
//!             if lookup.LookupType == 9:
//!                 sub = sub.ExtSubTable
//!             elif lookup.LookupType != 2:
//!                 raise ValueError(f"unexpected kern lookup type {lookup.LookupType}")
//!             if sub.ValueFormat2:
//!                 raise ValueError("second-glyph value records are not handled")
//!             cover = sub.Coverage.glyphs
//!             if left not in cover:
//!                 continue
//!             value = None
//!             if sub.Format == 1:
//!                 for record in sub.PairSet[cover.index(left)].PairValueRecord:
//!                     if record.SecondGlyph == right:
//!                         value = record.Value1
//!                         break
//!             else:
//!                 c1 = sub.ClassDef1.classDefs.get(left, 0)
//!                 c2 = sub.ClassDef2.classDefs.get(right, 0)
//!                 value = sub.Class1Record[c1].Class2Record[c2].Value1
//!             if value is not None:
//!                 total += getattr(value, "XAdvance", 0) or 0
//!                 # The first subtable that matches the pair wins within a lookup.
//!                 break
//!     return total
//!
//!
//! def outlines(font, chars, tolerance):
//!     glyph_set = font.getGlyphSet()
//!     cmap = font.getBestCmap()
//!     rows = []
//!     for ch in chars:
//!         name = cmap[ord(ch)]
//!         pieces = glyph_pieces(glyph_set, name, tolerance)
//!         points = []
//!         index = {}
//!         for piece in pieces:
//!             for p in piece:
//!                 if p not in index:
//!                     index[p] = len(points)
//!                     points.append(p)
//!         if len(points) > 256:
//!             raise ValueError(f"{name}: {len(points)} points do not fit u8 indices")
//!         rows.append((ch, glyph_set[name].width, points, [[index[p] for p in piece] for piece in pieces]))
//!     return rows
//!
//!
//! def rust_char(ch):
//!     return "\\'" if ch == "'" else ch
//!
//!
//! def write_outlines(w, const, rows):
//!     w("#[rustfmt::skip]")
//!     w(f"pub(crate) static {const}: [GlyphOutline; {len(rows)}] = [")
//!     for ch, advance, points, pieces in rows:
//!         w(f"    GlyphOutline {{ ch: '{rust_char(ch)}', advance: {advance},")
//!         w("        points: &[" + ", ".join(f"({x}, {y})" for x, y in points) + "],")
//!         w("        pieces: &[")
//!         for piece in pieces:
//!             w("            &[" + ", ".join(str(i) for i in piece) + "],")
//!         w("        ] },")
//!     w("];")
//!
//!
//! def write_licence(w, text):
//!     w("//! ```text")
//!     for line in text.strip("\n").split("\n"):
//!         w(f"//! {line}".rstrip())
//!     w("//! ```")
//!
//!
//! def write_script(w, source):
//!     w("//! Extraction script (`extract_alert_glyphs.py`):")
//!     w("//!")
//!     w("//! ```text")
//!     for line in source.rstrip("\n").split("\n"):
//!         w(f"//! {line}".rstrip())
//!     w("//! ```")
//!     w("")
//!     w("use super::GlyphOutline;")
//!     w("")
//!
//!
//! def title_module(font, path, source, w):
//!     version = font["name"].getDebugName(5)
//!     with open(os.path.join(os.path.dirname(path), "OFL.txt"), encoding="utf-8") as f:
//!         licence = f.read()
//!     chars = sorted(set("".join(TITLES)))
//!     lookups = kern_lookups(font)
//!     cmap = font.getBestCmap()
//!     pairs = sorted({(a, b) for t in TITLES for a, b in zip(t, t[1:])})
//!     kerning = [(a, b, pair_kerning(lookups, cmap[ord(a)], cmap[ord(b)])) for a, b in pairs]
//!     kerning = [k for k in kerning if k[2]]
//!     w("//! The alert titles' letters (\"FAILED\", \"WARNING\") as convex pieces.")
//!     w("//!")
//!     w("//! The JS fills the titles with canvas `fillText` in Archivo Black, the")
//!     w("//! top one mirrored, and masks the see-through layer to them; GPUI cannot")
//!     w("//! mirror text or mask to it, so the outlines of the letters the titles")
//!     w("//! use are extracted once and filled as polygons.")
//!     w("//!")
//!     w(f"//! Source: Archivo Black (`ArchivoBlack-Regular.ttf`), {version}, the copy")
//!     w("//! bundled at `crates/app/assets/ciel/shared/fonts/ArchivoBlack-Regular.ttf`.")
//!     w("//!")
//!     w("//! Regenerate: save the script at the end of this header as")
//!     w("//! `extract_alert_glyphs.py` outside the repository and run, from the")
//!     w("//! repository root,")
//!     w("//! `python3 -I extract_alert_glyphs.py title crates/app/assets/ciel/shared/fonts/ArchivoBlack-Regular.ttf > crates/core/src/scenes/alert/glyphs/archivo_black.rs`")
//!     w("//! (fontTools 4.63). The output is this file, byte for byte.")
//!     w("//!")
//!     w("//! Licence: this data is derived from the Font Software below and is")
//!     w("//! distributed under the same licence (`crates/app/assets/ciel/shared/fonts/OFL.txt`):")
//!     w("//!")
//!     write_licence(w, licence)
//!     w("//!")
//!     write_script(w, source)
//!     w(f"pub(crate) const TITLE_UNITS_PER_EM: f64 = {float(font['head'].unitsPerEm):.1f};")
//!     w("")
//!     w("/// Pair kerning the GPOS `kern` feature applies inside the titles, font")
//!     w("/// units added to the first letter's advance (pairs not listed: 0).")
//!     w("#[rustfmt::skip]")
//!     w(f"pub(crate) const TITLE_KERNING: [(char, char, i16); {len(kerning)}] = [")
//!     for a, b, k in kerning:
//!         w(f"    ('{a}', '{b}', {k}),")
//!     w("];")
//!     w("")
//!     write_outlines(w, "TITLE_GLYPHS", outlines(font, chars, FLATTEN_TOLERANCE["title"]))
//!
//!
//! def module_module(font, path, source, w):
//!     version = font["name"].getDebugName(5)
//!     with open(os.path.join(os.path.dirname(path), "..", "LICENSE"), encoding="utf-8") as f:
//!         licence = f.read().split("TeX Gyre DJV Math")[0]
//!     units = font["head"].unitsPerEm
//!     ascent, descent = font["OS/2"].sTypoAscender, font["OS/2"].sTypoDescender
//!     if ascent - descent != units:
//!         raise ValueError("the typo metrics do not span the em")
//!     rows = outlines(font, MODULE_CHARS, FLATTEN_TOLERANCE["module"])
//!     advances = {advance for _, advance, _, _ in rows}
//!     if len(advances) != 1:
//!         raise ValueError(f"not monospace: {advances}")
//!     w("//! The modules' monospace characters (`0-9`, `:`, space) as convex pieces.")
//!     w("//!")
//!     w("//! The JS fills rotated module labels with canvas `fillText` in")
//!     w("//! `700 ... monospace`; GPUI cannot rotate text, so the outlines of the")
//!     w("//! characters the labels use are extracted once from a free bold")
//!     w("//! monospace face and filled as polygons (feature log L26, L50).")
//!     w("//!")
//!     w(f"//! Source: DejaVu Sans Mono Bold (`DejaVuSansMono-Bold.ttf`), DejaVu fonts {version},")
//!     w("//! <https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2>")
//!     w("//!")
//!     w("//! Regenerate: download and unpack that archive into an empty scratch")
//!     w("//! directory, save the script at the end of this header as")
//!     w("//! `extract_alert_glyphs.py` in another directory, and run, from the")
//!     w("//! repository root,")
//!     w("//! `python3 -I extract_alert_glyphs.py module <scratch>/dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono-Bold.ttf > crates/core/src/scenes/alert/glyphs/dejavu_sans_mono.rs`")
//!     w("//! (fontTools 4.63). The output is this file, byte for byte.")
//!     w("//!")
//!     w("//! Licence (the archive's `LICENSE`, the part covering these fonts):")
//!     w("//!")
//!     write_licence(w, licence)
//!     w("//!")
//!     write_script(w, source)
//!     w(f"pub(crate) const MODULE_UNITS_PER_EM: f64 = {float(units):.1f};")
//!     w("/// Every character's advance, font units (the face is monospace).")
//!     w(f"pub(crate) const MODULE_ADVANCE: f64 = {float(advances.pop()):.1f};")
//!     w("/// The em box above and below the baseline, font units: the OS/2 typo")
//!     w("/// ascender and descender, which sum to the em. Canvas")
//!     w("/// `textBaseline = 'middle'` puts the middle of this box on the anchor.")
//!     w(f"pub(crate) const MODULE_EM_ASCENT: f64 = {float(ascent):.1f};")
//!     w(f"pub(crate) const MODULE_EM_DESCENT: f64 = {float(-descent):.1f};")
//!     w("")
//!     write_outlines(w, "MODULE_GLYPHS", rows)
//!
//!
//! def main(kind, path):
//!     font = TTFont(path)
//!     with open(__file__, encoding="utf-8") as script:
//!         source = script.read()
//!     out = []
//!     {"title": title_module, "module": module_module}[kind](font, path, source, out.append)
//!     sys.stdout.write("\n".join(out) + "\n")
//!
//!
//! if __name__ == "__main__":
//!     main(sys.argv[1], sys.argv[2])
//! ```

use super::GlyphOutline;

pub(crate) const TITLE_UNITS_PER_EM: f64 = 1000.0;

/// Pair kerning the GPOS `kern` feature applies inside the titles, font
/// units added to the first letter's advance (pairs not listed: 0).
#[rustfmt::skip]
pub(crate) const TITLE_KERNING: [(char, char, i16); 1] = [
    ('F', 'A', -94),
];

#[rustfmt::skip]
pub(crate) static TITLE_GLYPHS: [GlyphOutline; 10] = [
    GlyphOutline { ch: 'A', advance: 778,
        points: &[(535, 0), (769, 0), (518, 688), (388, 496), (460, 251), (506, 97), (261, 688), (10, 0), (384, 496), (236, 0), (265, 97), (311, 251)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5],
            &[2, 6, 7, 8],
            &[7, 9, 10],
            &[10, 5, 4],
            &[7, 10, 4, 11],
            &[7, 11, 8],
            &[2, 8, 3],
        ] },
    GlyphOutline { ch: 'D', advance: 778,
        points: &[(730, 289), (733, 344), (730, 399), (507, 374), (507, 314), (505, 279), (498, 249), (487, 223), (472, 202), (453, 186), (429, 174), (505, 409), (498, 439), (487, 465), (472, 486), (453, 502), (429, 514), (723, 449), (401, 521), (710, 494), (693, 535), (368, 523), (295, 523), (670, 571), (643, 602), (610, 628), (573, 650), (530, 666), (482, 678), (430, 686), (372, 688), (74, 688), (295, 165), (74, 0), (368, 165), (401, 167), (372, 0), (430, 2), (482, 10), (530, 22), (573, 38), (610, 60), (643, 86), (670, 117), (693, 153), (710, 194), (723, 239)],
        pieces: &[
            &[0, 1, 2, 3, 4],
            &[0, 4, 5],
            &[0, 5, 6],
            &[0, 6, 7],
            &[0, 7, 8],
            &[0, 8, 9],
            &[0, 9, 10],
            &[11, 3, 2],
            &[12, 11, 2],
            &[13, 12, 2],
            &[14, 13, 2],
            &[15, 14, 2],
            &[16, 15, 2, 17],
            &[18, 16, 17, 19, 20],
            &[21, 18, 20],
            &[22, 21, 20, 23, 24, 25, 26, 27, 28, 29, 30, 31],
            &[32, 22, 31, 33],
            &[34, 32, 33],
            &[35, 34, 33],
            &[10, 35, 33],
            &[0, 10, 33, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46],
        ] },
    GlyphOutline { ch: 'E', advance: 722,
        points: &[(74, 0), (676, 0), (676, 165), (295, 165), (74, 688), (295, 270), (615, 270), (615, 428), (295, 428), (295, 523), (669, 523), (669, 688)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 0, 3, 5],
            &[5, 6, 7, 8],
            &[4, 5, 8],
            &[4, 8, 9],
            &[4, 9, 10, 11],
        ] },
    GlyphOutline { ch: 'F', advance: 667,
        points: &[(74, 688), (74, 0), (295, 0), (295, 247), (583, 247), (583, 405), (295, 405), (295, 523), (630, 523), (630, 688)],
        pieces: &[
            &[0, 1, 2, 3],
            &[3, 4, 5, 6],
            &[0, 3, 6],
            &[0, 6, 7],
            &[0, 7, 8, 9],
        ] },
    GlyphOutline { ch: 'G', advance: 833,
        points: &[(559, 439), (770, 439), (767, 479), (758, 517), (744, 551), (724, 582), (698, 609), (669, 633), (635, 653), (598, 670), (557, 683), (557, 459), (514, 692), (468, 698), (420, 700), (362, 697), (309, 690), (261, 677), (217, 660), (177, 637), (142, 610), (113, 577), (88, 540), (69, 498), (56, 451), (48, 400), (45, 344), (333, 512), (47, 287), (55, 236), (66, 189), (83, 147), (105, 110), (131, 78), (162, 50), (198, 28), (238, 10), (283, -2), (333, -10), (388, -12), (446, -9), (500, 1), (550, 17), (333, 176), (594, 39), (634, 68), (770, 384), (559, 244), (557, 225), (656, 0), (770, 0), (403, 384), (403, 244), (550, 208), (538, 192), (521, 178), (494, 164), (463, 156), (429, 153), (392, 156), (360, 163), (311, 194), (294, 217), (281, 245), (274, 276), (271, 312), (271, 376), (274, 412), (281, 443), (294, 471), (311, 494), (360, 525), (392, 532), (429, 535), (463, 532), (494, 523), (521, 508), (538, 494), (550, 478)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            &[10, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27],
            &[26, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43],
            &[42, 44, 45, 46, 47, 48],
            &[45, 49, 50, 46],
            &[46, 51, 52, 47],
            &[42, 48, 53],
            &[42, 53, 54],
            &[42, 54, 55],
            &[42, 55, 56],
            &[42, 56, 57],
            &[42, 57, 58],
            &[42, 58, 59],
            &[42, 59, 60],
            &[42, 60, 43],
            &[26, 43, 61],
            &[26, 61, 62],
            &[26, 62, 63],
            &[26, 63, 64],
            &[26, 64, 65],
            &[26, 65, 66],
            &[26, 66, 67],
            &[26, 67, 68],
            &[26, 68, 69],
            &[26, 69, 70],
            &[26, 70, 27],
            &[10, 27, 71],
            &[10, 71, 72],
            &[10, 72, 73],
            &[10, 73, 74],
            &[10, 74, 75],
            &[10, 75, 76],
            &[10, 76, 77],
            &[10, 77, 78],
            &[10, 78, 11],
        ] },
    GlyphOutline { ch: 'I', advance: 389,
        points: &[(84, 0), (305, 0), (305, 688), (84, 688)],
        pieces: &[
            &[0, 1, 2, 3],
        ] },
    GlyphOutline { ch: 'L', advance: 667,
        points: &[(74, 0), (648, 0), (648, 176), (295, 176), (74, 688), (295, 688)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 0, 3, 5],
        ] },
    GlyphOutline { ch: 'N', advance: 833,
        points: &[(566, 0), (759, 0), (759, 688), (556, 688), (556, 349), (267, 688), (74, 688), (277, 334), (74, 0), (277, 0)],
        pieces: &[
            &[0, 1, 2, 3, 4],
            &[0, 4, 5, 6, 7],
            &[6, 8, 9, 7],
        ] },
    GlyphOutline { ch: 'R', advance: 778,
        points: &[(594, 288), (502, 468), (500, 451), (747, 0), (494, 436), (484, 422), (471, 412), (456, 406), (440, 404), (295, 404), (377, 251), (500, 485), (494, 500), (625, 302), (651, 319), (484, 513), (674, 339), (693, 363), (471, 523), (708, 389), (718, 417), (725, 446), (456, 529), (727, 477), (724, 514), (440, 531), (715, 549), (295, 531), (700, 582), (680, 613), (654, 638), (622, 660), (584, 675), (542, 685), (495, 688), (74, 688), (74, 0), (295, 0), (295, 251), (499, 0)],
        pieces: &[
            &[0, 1, 2],
            &[3, 0, 2, 4],
            &[3, 4, 5],
            &[3, 5, 6],
            &[3, 6, 7],
            &[3, 7, 8],
            &[3, 8, 9, 10],
            &[11, 1, 0],
            &[12, 11, 0, 13, 14],
            &[15, 12, 14, 16, 17],
            &[18, 15, 17, 19, 20, 21],
            &[22, 18, 21, 23, 24],
            &[25, 22, 24, 26],
            &[27, 25, 26, 28, 29, 30, 31, 32, 33, 34, 35],
            &[9, 27, 35, 36],
            &[36, 37, 38],
            &[9, 36, 38],
            &[9, 38, 10],
            &[10, 39, 3],
        ] },
    GlyphOutline { ch: 'W', advance: 1000,
        points: &[(591, 0), (834, 0), (995, 688), (701, 298), (775, 688), (697, 298), (614, 688), (502, 419), (396, 688), (318, 298), (314, 298), (235, 688), (5, 688), (166, 0), (498, 419), (409, 0)],
        pieces: &[
            &[0, 1, 2, 3],
            &[2, 4, 3],
            &[0, 3, 5],
            &[0, 5, 6, 7],
            &[6, 8, 9],
            &[10, 11, 12, 13],
            &[9, 10, 13],
            &[6, 9, 13, 14],
            &[13, 15, 14],
            &[6, 14, 7],
        ] },
];
