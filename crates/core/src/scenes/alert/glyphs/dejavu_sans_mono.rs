//! The modules' monospace characters (`0-9`, `:`, space) as convex pieces.
//!
//! The JS fills rotated module labels with canvas `fillText` in
//! `700 ... monospace`; GPUI cannot rotate text, so the outlines of the
//! characters the labels use are extracted once from a free bold
//! monospace face and filled as polygons (feature log L26, L50).
//!
//! Source: DejaVu Sans Mono Bold (`DejaVuSansMono-Bold.ttf`), DejaVu fonts Version 2.37,
//! <https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2>
//!
//! Regenerate: download and unpack that archive into an empty scratch
//! directory, save the script at the end of this header as
//! `extract_alert_glyphs.py` in another directory, and run, from the
//! repository root,
//! `python3 -I extract_alert_glyphs.py module <scratch>/dejavu-fonts-ttf-2.37/ttf/DejaVuSansMono-Bold.ttf > crates/core/src/scenes/alert/glyphs/dejavu_sans_mono.rs`
//! (fontTools 4.63). The output is this file, byte for byte.
//!
//! Licence (the archive's `LICENSE`, the part covering these fonts):
//!
//! ```text
//! Fonts are (c) Bitstream (see below). DejaVu changes are in public domain.
//! Glyphs imported from Arev fonts are (c) Tavmjong Bah (see below)
//!
//!
//! Bitstream Vera Fonts Copyright
//! ------------------------------
//!
//! Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is
//! a trademark of Bitstream, Inc.
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of the fonts accompanying this license ("Fonts") and associated
//! documentation files (the "Font Software"), to reproduce and distribute the
//! Font Software, including without limitation the rights to use, copy, merge,
//! publish, distribute, and/or sell copies of the Font Software, and to permit
//! persons to whom the Font Software is furnished to do so, subject to the
//! following conditions:
//!
//! The above copyright and trademark notices and this permission notice shall
//! be included in all copies of one or more of the Font Software typefaces.
//!
//! The Font Software may be modified, altered, or added to, and in particular
//! the designs of glyphs or characters in the Fonts may be modified and
//! additional glyphs or characters may be added to the Fonts, only if the fonts
//! are renamed to names not containing either the words "Bitstream" or the word
//! "Vera".
//!
//! This License becomes null and void to the extent applicable to Fonts or Font
//! Software that has been modified and is distributed under the "Bitstream
//! Vera" names.
//!
//! The Font Software may be sold as part of a larger software package but no
//! copy of one or more of the Font Software typefaces may be sold by itself.
//!
//! THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
//! OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT,
//! TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL BITSTREAM OR THE GNOME
//! FOUNDATION BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING
//! ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES,
//! WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF
//! THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE
//! FONT SOFTWARE.
//!
//! Except as contained in this notice, the names of Gnome, the Gnome
//! Foundation, and Bitstream Inc., shall not be used in advertising or
//! otherwise to promote the sale, use or other dealings in this Font Software
//! without prior written authorization from the Gnome Foundation or Bitstream
//! Inc., respectively. For further information, contact: fonts at gnome dot
//! org.
//!
//! Arev Fonts Copyright
//! ------------------------------
//!
//! Copyright (c) 2006 by Tavmjong Bah. All Rights Reserved.
//!
//! Permission is hereby granted, free of charge, to any person obtaining
//! a copy of the fonts accompanying this license ("Fonts") and
//! associated documentation files (the "Font Software"), to reproduce
//! and distribute the modifications to the Bitstream Vera Font Software,
//! including without limitation the rights to use, copy, merge, publish,
//! distribute, and/or sell copies of the Font Software, and to permit
//! persons to whom the Font Software is furnished to do so, subject to
//! the following conditions:
//!
//! The above copyright and trademark notices and this permission notice
//! shall be included in all copies of one or more of the Font Software
//! typefaces.
//!
//! The Font Software may be modified, altered, or added to, and in
//! particular the designs of glyphs or characters in the Fonts may be
//! modified and additional glyphs or characters may be added to the
//! Fonts, only if the fonts are renamed to names not containing either
//! the words "Tavmjong Bah" or the word "Arev".
//!
//! This License becomes null and void to the extent applicable to Fonts
//! or Font Software that has been modified and is distributed under the
//! "Tavmjong Bah Arev" names.
//!
//! The Font Software may be sold as part of a larger software package but
//! no copy of one or more of the Font Software typefaces may be sold by
//! itself.
//!
//! THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
//! EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
//! MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
//! OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL
//! TAVMJONG BAH BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
//! INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
//! DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
//! FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
//! OTHER DEALINGS IN THE FONT SOFTWARE.
//!
//! Except as contained in this notice, the name of Tavmjong Bah shall not
//! be used in advertising or otherwise to promote the sale, use or other
//! dealings in this Font Software without prior written authorization
//! from Tavmjong Bah. For further information, contact: tavmjong @ free
//! . fr.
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

pub(crate) const MODULE_UNITS_PER_EM: f64 = 2048.0;
/// Every character's advance, font units (the face is monospace).
pub(crate) const MODULE_ADVANCE: f64 = 1233.0;
/// The em box above and below the baseline, font units: the OS/2 typo
/// ascender and descender, which sum to the em. Canvas
/// `textBaseline = 'middle'` puts the middle of this box on the anchor.
pub(crate) const MODULE_EM_ASCENT: f64 = 1556.0;
pub(crate) const MODULE_EM_DESCENT: f64 = 492.0;

#[rustfmt::skip]
pub(crate) static MODULE_GLYPHS: [GlyphOutline; 12] = [
    GlyphOutline { ch: '0', advance: 1233,
        points: &[(496, 778), (492, 745), (496, 712), (508, 682), (528, 656), (554, 637), (583, 625), (616, 621), (649, 625), (679, 637), (705, 657), (725, 683), (737, 712), (741, 745), (737, 778), (725, 808), (705, 834), (679, 854), (649, 866), (616, 870), (583, 866), (554, 854), (528, 834), (508, 808), (126, 869), (123, 745), (126, 621), (137, 508), (154, 406), (178, 315), (208, 234), (246, 164), (290, 105), (342, 57), (400, 19), (465, -8), (537, -24), (616, -29), (695, -24), (488, 301), (767, -8), (833, 19), (891, 57), (943, 105), (987, 164), (1025, 234), (1055, 314), (1079, 406), (1096, 508), (1107, 621), (1110, 745), (783, 402), (766, 346), (813, 745), (811, 641), (805, 550), (796, 470), (745, 301), (719, 266), (689, 241), (655, 226), (616, 221), (577, 226), (543, 241), (513, 266), (467, 346), (450, 402), (437, 470), (428, 550), (422, 641), (420, 745), (422, 849), (428, 941), (437, 1021), (450, 1089), (467, 1145), (488, 1190), (513, 1225), (811, 849), (805, 941), (796, 1021), (783, 1089), (766, 1145), (745, 1190), (719, 1225), (1107, 869), (1096, 983), (689, 1250), (1079, 1085), (655, 1265), (1055, 1177), (1025, 1257), (616, 1270), (987, 1327), (577, 1265), (943, 1386), (891, 1434), (543, 1250), (833, 1472), (767, 1499), (695, 1515), (616, 1520), (537, 1515), (465, 1498), (400, 1472), (342, 1434), (290, 1386), (246, 1326), (208, 1257), (178, 1176), (154, 1084), (137, 982)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23],
            &[24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39],
            &[38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52],
            &[50, 53, 54],
            &[50, 54, 55],
            &[50, 55, 56],
            &[50, 56, 51],
            &[38, 52, 57],
            &[38, 57, 58],
            &[38, 58, 59],
            &[38, 59, 60],
            &[38, 60, 61],
            &[38, 61, 62],
            &[38, 62, 63],
            &[38, 63, 64],
            &[38, 64, 39],
            &[24, 39, 65],
            &[24, 65, 66],
            &[24, 66, 67],
            &[24, 67, 68],
            &[24, 68, 69],
            &[24, 69, 70],
            &[24, 70, 71],
            &[24, 71, 72],
            &[24, 72, 73],
            &[24, 73, 74],
            &[24, 74, 75],
            &[24, 75, 76],
            &[24, 76, 77],
            &[78, 53, 50],
            &[79, 78, 50],
            &[80, 79, 50],
            &[81, 80, 50],
            &[82, 81, 50],
            &[83, 82, 50],
            &[84, 83, 50, 85, 86],
            &[87, 84, 86, 88],
            &[89, 87, 88, 90, 91],
            &[92, 89, 91, 93],
            &[94, 92, 93, 95, 96],
            &[97, 94, 96, 98, 99],
            &[77, 97, 99],
            &[24, 77, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111],
        ] },
    GlyphOutline { ch: '1', advance: 1233,
        points: &[(188, 260), (188, 0), (1135, 0), (518, 260), (1135, 260), (805, 260), (805, 1493), (520, 1493), (518, 1229), (211, 1419), (211, 1153)],
        pieces: &[
            &[0, 1, 2, 3],
            &[2, 4, 5],
            &[5, 6, 7, 8, 3],
            &[7, 9, 10, 8],
            &[2, 5, 3],
        ] },
    GlyphOutline { ch: '2', advance: 1233,
        points: &[(475, 302), (639, 466), (713, 541), (777, 606), (831, 662), (874, 708), (907, 745), (434, 260), (930, 772), (973, 833), (1007, 890), (1032, 943), (1054, 1023), (1061, 1108), (1056, 1181), (1039, 1248), (1012, 1308), (974, 1362), (729, 948), (702, 901), (926, 1410), (867, 1449), (801, 1480), (726, 1502), (644, 1516), (553, 1520), (457, 1515), (356, 1500), (253, 1474), (147, 1440), (475, 1285), (530, 1288), (147, 1165), (252, 1218), (352, 1256), (416, 1274), (582, 1285), (628, 1274), (668, 1257), (702, 1234), (728, 1203), (747, 1168), (758, 1126), (762, 1079), (758, 1036), (747, 992), (666, 850), (621, 795), (599, 770), (568, 736), (528, 692), (478, 639), (420, 576), (352, 504), (275, 422), (115, 252), (1063, 260), (115, 0), (1063, 0)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6],
            &[7, 0, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19],
            &[17, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31],
            &[29, 32, 33],
            &[29, 33, 34],
            &[29, 34, 35],
            &[29, 35, 30],
            &[17, 31, 36],
            &[17, 36, 37],
            &[17, 37, 38],
            &[17, 38, 39],
            &[17, 39, 40],
            &[17, 40, 41],
            &[17, 41, 42],
            &[17, 42, 43],
            &[17, 43, 44],
            &[17, 44, 45],
            &[17, 45, 18],
            &[7, 19, 46],
            &[7, 46, 47],
            &[7, 47, 48],
            &[7, 48, 49, 50],
            &[7, 50, 51, 52],
            &[7, 52, 53, 54],
            &[7, 54, 55],
            &[56, 7, 55, 57, 58],
        ] },
    GlyphOutline { ch: '3', advance: 1233,
        points: &[(223, 278), (125, 319), (125, 45), (328, 248), (440, 229), (557, 223), (614, 226), (664, 237), (227, 13), (709, 254), (334, -10), (747, 278), (445, -24), (778, 309), (557, -29), (658, -24), (800, 344), (749, -11), (813, 383), (830, 12), (817, 428), (900, 44), (813, 482), (961, 85), (800, 530), (1011, 135), (1050, 193), (778, 571), (1078, 259), (747, 606), (1094, 333), (1100, 416), (708, 633), (1095, 493), (662, 652), (1079, 562), (609, 664), (1053, 624), (1016, 678), (549, 668), (391, 668), (969, 723), (913, 759), (847, 787), (772, 805), (838, 822), (897, 846), (947, 877), (989, 916), (1022, 961), (1046, 1012), (1060, 1070), (1065, 1133), (1060, 1202), (1044, 1265), (720, 972), (1017, 1322), (981, 1373), (933, 1417), (876, 1454), (811, 1483), (737, 1504), (655, 1516), (565, 1520), (471, 1516), (373, 1504), (272, 1483), (170, 1456), (549, 1270), (617, 1265), (170, 1188), (271, 1223), (369, 1249), (462, 1265), (674, 1249), (720, 1224), (753, 1188), (773, 1145), (780, 1094), (773, 1045), (753, 1004), (674, 947), (617, 933), (549, 928), (391, 928)],
        pieces: &[
            &[0, 1, 2],
            &[3, 0, 2],
            &[4, 3, 2],
            &[5, 4, 2],
            &[6, 5, 2],
            &[7, 6, 2, 8],
            &[9, 7, 8, 10],
            &[11, 9, 10, 12],
            &[13, 12, 14, 15],
            &[16, 13, 15, 17],
            &[18, 16, 17, 19],
            &[20, 18, 19, 21],
            &[22, 20, 21, 23],
            &[24, 22, 23, 25, 26],
            &[27, 24, 26, 28],
            &[29, 27, 28, 30, 31],
            &[32, 29, 31, 33],
            &[34, 32, 33, 35],
            &[36, 34, 35, 37, 38],
            &[39, 36, 38],
            &[40, 39, 38, 41, 42, 43, 44],
            &[44, 45, 46, 47],
            &[40, 44, 47, 48, 49, 50, 51, 52, 53, 54, 55],
            &[54, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69],
            &[67, 70, 71],
            &[67, 71, 72],
            &[67, 72, 73],
            &[67, 73, 68],
            &[54, 69, 74],
            &[54, 74, 75],
            &[54, 75, 76],
            &[54, 76, 77],
            &[54, 77, 78],
            &[54, 78, 79],
            &[54, 79, 80],
            &[54, 80, 55],
            &[40, 55, 81],
            &[40, 81, 82],
            &[40, 82, 83],
            &[83, 84, 40],
        ] },
    GlyphOutline { ch: '4', advance: 1233,
        points: &[(668, 1493), (102, 608), (102, 322), (317, 575), (694, 1165), (694, 322), (694, 0), (977, 0), (977, 322), (1141, 322), (1141, 575), (977, 575), (977, 1493), (694, 575)],
        pieces: &[
            &[0, 1, 2, 3, 4],
            &[5, 6, 7, 8],
            &[2, 9, 10, 11],
            &[11, 12, 0, 4],
            &[11, 4, 13],
            &[2, 11, 13],
            &[2, 13, 3],
        ] },
    GlyphOutline { ch: '5', advance: 1233,
        points: &[(193, 1493), (193, 659), (274, 693), (354, 718), (433, 732), (512, 737), (432, 956), (227, 265), (143, 301), (143, 35), (314, 240), (401, 224), (489, 219), (562, 223), (626, 236), (681, 256), (244, 7), (343, -13), (726, 286), (440, -25), (761, 323), (537, -29), (636, -24), (787, 367), (726, -7), (802, 419), (808, 20), (807, 479), (880, 58), (802, 535), (944, 108), (787, 584), (998, 166), (1040, 232), (762, 628), (1070, 307), (726, 666), (1088, 389), (1094, 479), (683, 697), (1088, 565), (633, 719), (1072, 645), (576, 733), (1044, 718), (1006, 784), (956, 843), (897, 893), (832, 933), (760, 961), (681, 977), (596, 983), (551, 981), (509, 976), (469, 968), (432, 1233), (1004, 1233), (1004, 1493)],
        pieces: &[
            &[0, 1, 2],
            &[0, 2, 3],
            &[0, 3, 4],
            &[0, 4, 5, 6],
            &[7, 8, 9],
            &[10, 7, 9],
            &[11, 10, 9],
            &[12, 11, 9],
            &[13, 12, 9],
            &[14, 13, 9],
            &[15, 14, 9, 16, 17],
            &[18, 15, 17, 19],
            &[20, 18, 19, 21, 22],
            &[23, 20, 22, 24],
            &[25, 23, 24, 26],
            &[27, 25, 26, 28],
            &[29, 27, 28, 30],
            &[31, 29, 30, 32, 33],
            &[34, 31, 33, 35],
            &[36, 34, 35, 37, 38],
            &[39, 36, 38, 40],
            &[41, 39, 40, 42],
            &[43, 41, 42, 44],
            &[5, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 6],
            &[0, 6, 55],
            &[0, 55, 56, 57],
        ] },
    GlyphOutline { ch: '6', advance: 1233,
        points: &[(1030, 1190), (1030, 1458), (954, 1484), (880, 1503), (806, 1514), (735, 1518), (639, 1513), (550, 1496), (953, 1229), (471, 1470), (399, 1432), (337, 1384), (282, 1324), (236, 1255), (198, 1174), (169, 1082), (148, 980), (135, 867), (131, 743), (134, 613), (145, 496), (162, 391), (186, 299), (217, 219), (424, 1007), (254, 152), (300, 96), (353, 50), (415, 15), (486, -11), (564, -26), (651, -31), (737, -25), (814, -9), (884, 19), (945, 57), (998, 107), (1043, 167), (643, 207), (598, 211), (1078, 235), (1102, 313), (1117, 400), (1122, 496), (842, 477), (839, 415), (829, 361), (813, 315), (790, 276), (762, 246), (728, 224), (688, 211), (558, 224), (525, 246), (496, 276), (474, 315), (459, 361), (449, 415), (446, 477), (449, 539), (459, 593), (474, 640), (496, 678), (637, 981), (580, 971), (528, 952), (482, 927), (442, 895), (408, 855), (839, 539), (829, 593), (813, 639), (790, 678), (762, 709), (728, 730), (1118, 585), (1104, 666), (688, 744), (1082, 738), (643, 748), (1052, 802), (598, 744), (1012, 858), (964, 903), (558, 731), (909, 939), (847, 965), (525, 709), (777, 980), (700, 985), (413, 935), (441, 1070), (465, 1125), (496, 1172), (532, 1211), (575, 1241), (623, 1263), (678, 1276), (739, 1280), (807, 1274), (878, 1258)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8],
            &[7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24],
            &[23, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39],
            &[37, 40, 41, 42, 43, 44, 45],
            &[37, 45, 46],
            &[37, 46, 47],
            &[37, 47, 48],
            &[37, 48, 49],
            &[37, 49, 50],
            &[37, 50, 51],
            &[37, 51, 38],
            &[23, 39, 52],
            &[23, 52, 53],
            &[23, 53, 54],
            &[23, 54, 55],
            &[23, 55, 56],
            &[23, 56, 57],
            &[23, 57, 58],
            &[23, 58, 59],
            &[23, 59, 60],
            &[23, 60, 61],
            &[23, 61, 62, 63, 64, 65, 66, 67, 68],
            &[69, 44, 43],
            &[70, 69, 43],
            &[71, 70, 43],
            &[72, 71, 43],
            &[73, 72, 43],
            &[74, 73, 43, 75, 76],
            &[77, 74, 76, 78],
            &[79, 77, 78, 80],
            &[81, 79, 80, 82, 83],
            &[84, 81, 83, 85, 86],
            &[87, 84, 86, 88],
            &[62, 87, 88, 89, 63],
            &[23, 68, 90],
            &[23, 90, 24],
            &[7, 24, 91],
            &[7, 91, 92],
            &[7, 92, 93],
            &[7, 93, 94],
            &[7, 94, 95],
            &[7, 95, 96],
            &[7, 96, 97],
            &[7, 97, 98],
            &[7, 98, 99],
            &[7, 99, 100],
            &[7, 100, 8],
        ] },
    GlyphOutline { ch: '7', advance: 1233,
        points: &[(135, 1493), (135, 1233), (758, 1233), (1079, 1284), (1079, 1493), (272, 0), (573, 0)],
        pieces: &[
            &[0, 1, 2, 3, 4],
            &[2, 5, 6, 3],
        ] },
    GlyphOutline { ch: '8', advance: 1233,
        points: &[(397, 791), (337, 769), (285, 739), (239, 701), (200, 656), (169, 604), (147, 548), (133, 486), (129, 420), (134, 338), (149, 264), (175, 197), (210, 139), (256, 88), (311, 46), (375, 13), (395, 438), (447, -10), (527, -24), (616, -29), (705, -24), (786, -10), (858, 13), (922, 46), (977, 88), (1023, 139), (1058, 197), (1084, 264), (1099, 338), (1104, 420), (743, 245), (706, 225), (1100, 486), (838, 438), (831, 375), (811, 320), (776, 273), (663, 213), (616, 209), (569, 213), (526, 225), (489, 244), (456, 272), (429, 306), (410, 345), (399, 389), (399, 487), (410, 531), (429, 570), (456, 604), (489, 631), (526, 650), (569, 662), (616, 666), (664, 662), (706, 650), (834, 487), (823, 531), (804, 570), (777, 604), (744, 631), (328, 822), (1086, 547), (1065, 604), (1034, 655), (996, 700), (950, 738), (899, 768), (840, 791), (908, 822), (964, 864), (1009, 914), (1041, 974), (671, 909), (1061, 1042), (805, 1094), (799, 1039), (783, 993), (754, 954), (717, 926), (616, 903), (562, 909), (516, 926), (478, 954), (450, 993), (434, 1039), (428, 1094), (434, 1147), (799, 1148), (783, 1194), (754, 1232), (717, 1260), (1067, 1118), (1062, 1189), (670, 1276), (1048, 1254), (616, 1282), (1023, 1313), (990, 1366), (563, 1276), (946, 1412), (894, 1451), (517, 1259), (835, 1481), (769, 1503), (479, 1231), (696, 1516), (616, 1520), (451, 1193), (536, 1516), (464, 1503), (398, 1481), (339, 1451), (287, 1412), (243, 1366), (210, 1313), (185, 1254), (171, 1189), (166, 1118), (173, 1042), (192, 973), (225, 914), (270, 863)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            &[15, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31],
            &[29, 32, 33, 34],
            &[29, 34, 35],
            &[29, 35, 36],
            &[29, 36, 30],
            &[15, 31, 37],
            &[15, 37, 38],
            &[15, 38, 39],
            &[15, 39, 40],
            &[15, 40, 41],
            &[15, 41, 42],
            &[15, 42, 43],
            &[15, 43, 44],
            &[15, 44, 45],
            &[15, 45, 16],
            &[0, 16, 46],
            &[0, 46, 47],
            &[0, 47, 48],
            &[0, 48, 49],
            &[0, 49, 50],
            &[0, 50, 51],
            &[0, 51, 52],
            &[0, 52, 53],
            &[0, 53, 54],
            &[0, 54, 55],
            &[56, 33, 32],
            &[57, 56, 32],
            &[58, 57, 32],
            &[59, 58, 32],
            &[60, 59, 32],
            &[55, 60, 32],
            &[0, 55, 32],
            &[61, 0, 32, 62, 63, 64, 65, 66, 67, 68],
            &[61, 68, 69, 70, 71, 72, 73],
            &[72, 74, 75, 76],
            &[72, 76, 77],
            &[72, 77, 78],
            &[72, 78, 79],
            &[72, 79, 73],
            &[61, 73, 80],
            &[61, 80, 81],
            &[61, 81, 82],
            &[61, 82, 83],
            &[61, 83, 84],
            &[61, 84, 85],
            &[61, 85, 86],
            &[61, 86, 87],
            &[88, 75, 74],
            &[89, 88, 74],
            &[90, 89, 74],
            &[91, 90, 74, 92, 93],
            &[94, 91, 93, 95],
            &[96, 94, 95, 97, 98],
            &[99, 96, 98, 100, 101],
            &[102, 99, 101, 103, 104],
            &[105, 102, 104, 106, 107],
            &[108, 105, 107, 109],
            &[87, 108, 109],
            &[61, 87, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122],
        ] },
    GlyphOutline { ch: '9', advance: 1233,
        points: &[(203, 289), (203, 20), (279, -6), (354, -24), (427, -35), (498, -39), (594, -34), (683, -17), (280, 249), (762, 9), (834, 47), (896, 95), (951, 154), (997, 224), (1035, 305), (1064, 396), (1085, 499), (1098, 611), (1102, 735), (1099, 864), (1088, 981), (1071, 1086), (808, 471), (791, 408), (786, 1012), (783, 950), (773, 896), (758, 849), (736, 810), (707, 780), (455, 499), (532, 494), (596, 498), (653, 508), (705, 526), (751, 552), (791, 584), (825, 624), (783, 1074), (773, 1128), (758, 1174), (736, 1212), (707, 1243), (674, 1265), (1047, 1178), (635, 1278), (1016, 1257), (590, 1282), (978, 1324), (545, 1278), (933, 1380), (880, 1426), (505, 1265), (818, 1461), (747, 1487), (471, 1243), (669, 1502), (442, 1212), (582, 1507), (420, 1174), (496, 1502), (404, 1128), (418, 1485), (394, 1074), (349, 1458), (391, 1012), (394, 950), (287, 1419), (404, 896), (234, 1370), (420, 850), (190, 1311), (155, 1242), (442, 811), (131, 1165), (116, 1078), (471, 780), (111, 983), (505, 758), (115, 894), (129, 813), (545, 745), (151, 741), (590, 741), (181, 677), (635, 745), (221, 622), (269, 576), (674, 758), (324, 540), (386, 514), (820, 543), (767, 352), (736, 306), (700, 267), (658, 237), (609, 216), (555, 203), (494, 199), (426, 204), (354, 221)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8],
            &[7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23],
            &[21, 24, 25],
            &[21, 25, 26],
            &[21, 26, 27],
            &[21, 27, 28],
            &[21, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37],
            &[38, 24, 21],
            &[39, 38, 21],
            &[40, 39, 21],
            &[41, 40, 21],
            &[42, 41, 21],
            &[43, 42, 21, 44],
            &[45, 43, 44, 46],
            &[47, 45, 46, 48],
            &[49, 47, 48, 50, 51],
            &[52, 49, 51, 53, 54],
            &[55, 52, 54, 56],
            &[57, 55, 56, 58],
            &[59, 57, 58, 60],
            &[61, 59, 60, 62],
            &[63, 61, 62, 64],
            &[65, 63, 64],
            &[66, 65, 64, 67],
            &[68, 66, 67, 69],
            &[70, 68, 69, 71, 72],
            &[73, 70, 72, 74, 75],
            &[76, 73, 75, 77],
            &[78, 76, 77, 79, 80],
            &[81, 78, 80, 82],
            &[83, 81, 82, 84],
            &[85, 83, 84, 86, 87],
            &[88, 85, 87, 89, 90],
            &[29, 88, 90, 30],
            &[21, 37, 91],
            &[21, 91, 22],
            &[7, 23, 92],
            &[7, 92, 93],
            &[7, 93, 94],
            &[7, 94, 95],
            &[7, 95, 96],
            &[7, 96, 97],
            &[7, 97, 98],
            &[7, 98, 99],
            &[7, 99, 100],
            &[7, 100, 8],
        ] },
    GlyphOutline { ch: ':', advance: 1233,
        points: &[(449, 1063), (449, 698), (782, 698), (782, 1063), (449, 367), (449, 0), (782, 0), (782, 367)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
        ] },
    GlyphOutline { ch: ' ', advance: 1233,
        points: &[],
        pieces: &[
        ] },
];
