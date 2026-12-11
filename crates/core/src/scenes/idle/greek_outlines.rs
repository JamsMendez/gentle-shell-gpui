//! The Greek letters of the Idle scene's alphabet ring, as convex pieces.
//!
//! The JS draws them with `fillText` in `700 serif`; GPUI cannot rotate
//! text, so the outlines of the letters the ring uses are extracted once
//! from DejaVu Serif Bold and filled as polygons (feature log L26).
//!
//! Source: DejaVu Serif Bold (`DejaVuSerif-Bold.ttf`), DejaVu fonts Version 2.37,
//! <https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2>
//!
//! Regenerate: download and unpack that archive into an empty scratch
//! directory, save the script at the end of this header as
//! `extract_greek.py` in another directory, and run
//! `python3 -I extract_greek.py <scratch>/dejavu-fonts-ttf-2.37/ttf/DejaVuSerif-Bold.ttf > greek_outlines.rs`
//! (fontTools 4.63). The output is this file, byte for byte.
//!
//! Licence. Fonts are (c) Bitstream (see below). DejaVu changes are in
//! public domain. Glyphs imported from Arev fonts are (c) Tavmjong Bah
//! (see below).
//!
//! Bitstream Vera Fonts Copyright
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
//!
//! Extraction script (`extract_greek.py`):
//!
//! ```text
//! """Extract the Idle scene's Greek letters from DejaVu Serif Bold as convex pieces.
//!
//! Usage: python3 -I extract_greek.py DejaVuSerif-Bold.ttf > greek_outlines.rs
//!
//! Flattens each letter's quadratic outline (chord error at most FLATTEN_TOLERANCE
//! font units), rounds the points to whole font units, joins every hole to its
//! outer contour, ear-clips the result into triangles and merges neighbouring
//! triangles while the union stays convex (Hertel-Mehlhorn). Checks that the
//! pieces cover exactly the outline's nonzero area and are all convex, then
//! prints the Rust data module, this script included in its header.
//! """
//!
//! import site
//! import sys
//!
//! # fontTools may live in the user site, which `-I` leaves out.
//! sys.path.append(site.getusersitepackages())
//!
//! from fontTools.pens.basePen import BasePen  # noqa: E402
//! from fontTools.ttLib import TTFont  # noqa: E402
//!
//! # Every letter the alphabet ring draws (`ALPHABET_LETTER_POOL`): cell `i`
//! # shows letter `i % 24`, lowercase where `i % 3 == 2`, for 30 cells.
//! UPPER = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ"
//! LOWER = "αβγδεζηθικλμνξοπρστυφχψω"
//! LETTERS = sorted(
//!     {(LOWER if i % 3 == 2 else UPPER)[i % 24] for i in range(30)},
//!     key=lambda c: (UPPER + LOWER).index(c),
//! )
//! FLATTEN_TOLERANCE = 2.0
//!
//!
//! class FlatPen(BasePen):
//!     def __init__(self, glyph_set):
//!         super().__init__(glyph_set)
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
//!         steps = max(1, int(-(-((error / FLATTEN_TOLERANCE) ** 0.5) // 1)))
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
//! def letter_pieces(glyph_set, name):
//!     pen = FlatPen(glyph_set)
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
//! def main(path):
//!     font = TTFont(path)
//!     glyph_set = font.getGlyphSet()
//!     cmap = font.getBestCmap()
//!     units = font["head"].unitsPerEm
//!     ascent, descent = font["OS/2"].sTypoAscender, font["OS/2"].sTypoDescender
//!     if ascent - descent != units:
//!         raise ValueError("the typo metrics do not span the em")
//!     version = font["name"].getDebugName(5)
//!     with open(__file__, encoding="utf-8") as script:
//!         source = script.read()
//!     out = []
//!     w = out.append
//!     w("//! The Greek letters of the Idle scene's alphabet ring, as convex pieces.")
//!     w("//!")
//!     w("//! The JS draws them with `fillText` in `700 serif`; GPUI cannot rotate")
//!     w("//! text, so the outlines of the letters the ring uses are extracted once")
//!     w("//! from DejaVu Serif Bold and filled as polygons (feature log L26).")
//!     w("//!")
//!     w(f"//! Source: DejaVu Serif Bold (`DejaVuSerif-Bold.ttf`), DejaVu fonts {version},")
//!     w("//! <https://github.com/dejavu-fonts/dejavu-fonts/releases/download/version_2_37/dejavu-fonts-ttf-2.37.tar.bz2>")
//!     w("//!")
//!     w("//! Regenerate: download and unpack that archive into an empty scratch")
//!     w("//! directory, save the script at the end of this header as")
//!     w("//! `extract_greek.py` in another directory, and run")
//!     w("//! `python3 -I extract_greek.py <scratch>/dejavu-fonts-ttf-2.37/ttf/DejaVuSerif-Bold.ttf > greek_outlines.rs`")
//!     w("//! (fontTools 4.63). The output is this file, byte for byte.")
//!     w("//!")
//!     w("//! Licence. Fonts are (c) Bitstream (see below). DejaVu changes are in")
//!     w("//! public domain. Glyphs imported from Arev fonts are (c) Tavmjong Bah")
//!     w("//! (see below).")
//!     w("//!")
//!     w("//! Bitstream Vera Fonts Copyright")
//!     w("//!")
//!     w("//! Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is")
//!     w("//! a trademark of Bitstream, Inc.")
//!     w("//!")
//!     for line in LICENCE_VERA.strip("\n").split("\n"):
//!         w(f"//! {line}".rstrip())
//!     w("//!")
//!     w("//! Arev Fonts Copyright")
//!     w("//!")
//!     w("//! Copyright (c) 2006 by Tavmjong Bah. All Rights Reserved.")
//!     w("//!")
//!     for line in LICENCE_AREV.strip("\n").split("\n"):
//!         w(f"//! {line}".rstrip())
//!     w("//!")
//!     w("//! Extraction script (`extract_greek.py`):")
//!     w("//!")
//!     w("//! ```text")
//!     for line in source.rstrip("\n").split("\n"):
//!         w(f"//! {line}".rstrip())
//!     w("//! ```")
//!     w("")
//!     w("/// One letter: its advance and its convex pieces, in font units (y up,")
//!     w("/// origin on the baseline at the pen position). Every piece turns")
//!     w("/// counter-clockwise (y up) and indexes `points`.")
//!     w("pub(crate) struct GreekOutline {")
//!     w("    pub letter: char,")
//!     w("    pub advance: u16,")
//!     w("    pub points: &'static [(i16, i16)],")
//!     w("    pub pieces: &'static [&'static [u8]],")
//!     w("}")
//!     w("")
//!     w(f"pub(crate) const GREEK_UNITS_PER_EM: f64 = {float(units):.1f};")
//!     w("/// The em box above and below the baseline, font units: the OS/2 typo")
//!     w("/// ascender and descender, which sum to the em. Canvas")
//!     w("/// `textBaseline = 'middle'` puts the middle of this box on the anchor.")
//!     w(f"pub(crate) const GREEK_EM_ASCENT: f64 = {float(ascent):.1f};")
//!     w(f"pub(crate) const GREEK_EM_DESCENT: f64 = {float(-descent):.1f};")
//!     w("")
//!     w("#[rustfmt::skip]")
//!     w(f"pub(crate) static GREEK_OUTLINES: [GreekOutline; {len(LETTERS)}] = [")
//!     for letter in LETTERS:
//!         name = cmap[ord(letter)]
//!         pieces = letter_pieces(glyph_set, name)
//!         points = []
//!         index = {}
//!         for piece in pieces:
//!             for p in piece:
//!                 if p not in index:
//!                     index[p] = len(points)
//!                     points.append(p)
//!         if len(points) > 256:
//!             raise ValueError(f"{name}: {len(points)} points do not fit u8 indices")
//!         advance = glyph_set[name].width
//!         w(f"    GreekOutline {{ letter: '{letter}', advance: {advance},")
//!         w("        points: &[" + ", ".join(f"({x}, {y})" for x, y in points) + "],")
//!         w("        pieces: &[")
//!         for piece in pieces:
//!             w("            &[" + ", ".join(str(index[p]) for p in piece) + "],")
//!         w("        ] },")
//!     w("];")
//!     sys.stdout.write("\n".join(out) + "\n")
//!
//!
//! LICENCE_VERA = """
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
//! """
//!
//! LICENCE_AREV = """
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
//! """
//!
//! if __name__ == "__main__":
//!     main(sys.argv[1])
//! ```

/// One letter: its advance and its convex pieces, in font units (y up,
/// origin on the baseline at the pen position). Every piece turns
/// counter-clockwise (y up) and indexes `points`.
pub(crate) struct GreekOutline {
    pub letter: char,
    pub advance: u16,
    pub points: &'static [(i16, i16)],
    pub pieces: &'static [&'static [u8]],
}

pub(crate) const GREEK_UNITS_PER_EM: f64 = 2048.0;
/// The em box above and below the baseline, font units: the OS/2 typo
/// ascender and descender, which sum to the em. Canvas
/// `textBaseline = 'middle'` puts the middle of this box on the anchor.
pub(crate) const GREEK_EM_ASCENT: f64 = 1556.0;
pub(crate) const GREEK_EM_DESCENT: f64 = 492.0;

#[rustfmt::skip]
pub(crate) static GREEK_OUTLINES: [GreekOutline; 24] = [
    GreekOutline { letter: 'Α', advance: 1589,
        points: &[(-16, 0), (428, 0), (428, 121), (250, 121), (375, 426), (936, 426), (887, 547), (424, 547), (657, 1118), (668, 1493), (106, 121), (1059, 121), (1470, 121), (907, 1493), (913, 121), (913, 0), (1612, 0), (1612, 121), (-16, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[3, 4, 7],
            &[3, 7, 8, 9, 10],
            &[8, 6, 5],
            &[8, 5, 11, 12, 13, 9],
            &[11, 14, 15, 16],
            &[16, 17, 12],
            &[11, 16, 12],
            &[0, 3, 10],
            &[10, 18, 0],
        ] },
    GreekOutline { letter: 'Β', advance: 1731,
        points: &[(96, 0), (926, 0), (1040, 3), (1143, 12), (1236, 26), (1318, 47), (1389, 73), (1450, 105), (1502, 143), (1544, 188), (904, 126), (1576, 239), (1599, 297), (1613, 361), (1618, 432), (1613, 495), (1599, 553), (1575, 605), (1541, 653), (1498, 695), (1446, 731), (1385, 762), (1316, 786), (1239, 803), (1190, 432), (1184, 358), (1167, 294), (1138, 240), (1098, 197), (1046, 164), (981, 140), (815, 121), (672, 121), (1184, 507), (1167, 572), (1138, 626), (1097, 671), (1044, 706), (980, 730), (904, 745), (815, 750), (672, 750), (1153, 815), (1240, 829), (1141, 1124), (1136, 1064), (1120, 1012), (1094, 968), (1058, 932), (1011, 905), (953, 886), (883, 874), (803, 870), (672, 870), (1136, 1185), (1316, 850), (1121, 1236), (1381, 878), (1096, 1279), (1434, 913), (1475, 955), (1060, 1313), (1504, 1005), (1522, 1061), (1014, 1339), (1528, 1124), (1523, 1194), (956, 1357), (1506, 1257), (1479, 1313), (885, 1368), (1440, 1360), (803, 1372), (1391, 1401), (672, 1372), (1331, 1434), (1260, 1460), (1178, 1478), (1085, 1489), (981, 1493), (96, 1493), (96, 1372), (287, 1372), (287, 121), (96, 121)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            &[9, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25],
            &[9, 25, 26],
            &[9, 26, 27],
            &[9, 27, 28],
            &[9, 28, 29],
            &[9, 29, 30],
            &[9, 30, 10],
            &[0, 10, 31],
            &[0, 31, 32],
            &[33, 24, 23],
            &[34, 33, 23],
            &[35, 34, 23],
            &[36, 35, 23],
            &[37, 36, 23],
            &[38, 37, 23],
            &[39, 38, 23],
            &[40, 39, 23],
            &[41, 40, 23, 42],
            &[42, 43, 44, 45],
            &[42, 45, 46],
            &[42, 46, 47],
            &[42, 47, 48],
            &[42, 48, 49],
            &[41, 42, 49, 50],
            &[41, 50, 51],
            &[41, 51, 52],
            &[41, 52, 53],
            &[54, 44, 43, 55],
            &[56, 54, 55, 57],
            &[58, 56, 57, 59, 60],
            &[61, 58, 60, 62, 63],
            &[64, 61, 63, 65, 66],
            &[67, 64, 66, 68, 69],
            &[70, 67, 69, 71],
            &[72, 70, 71, 73],
            &[74, 72, 73, 75, 76, 77, 78, 79, 80],
            &[80, 81, 82],
            &[74, 80, 82],
            &[32, 74, 82, 83],
            &[0, 32, 83],
            &[83, 84, 0],
        ] },
    GreekOutline { letter: 'Δ', advance: 1589,
        points: &[(1518, 0), (907, 1493), (668, 1493), (657, 1118), (1059, 121), (60, 0), (250, 121)],
        pieces: &[
            &[0, 1, 2, 3, 4],
            &[5, 0, 4, 6],
            &[2, 5, 6, 3],
        ] },
    GreekOutline { letter: 'Ε', advance: 1561,
        points: &[(1456, 0), (1456, 352), (1319, 352), (1319, 137), (96, 0), (672, 137), (287, 121), (1063, 741), (1063, 551), (1200, 551), (1200, 1067), (1063, 1067), (1063, 877), (672, 741), (672, 877), (1300, 1356), (1300, 1141), (1438, 1141), (1438, 1493), (672, 1356), (96, 1493), (287, 1372), (96, 1372), (96, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 0, 3, 5, 6],
            &[7, 8, 9, 10],
            &[10, 11, 12],
            &[7, 10, 12],
            &[13, 7, 12, 14],
            &[15, 16, 17, 18],
            &[19, 15, 18, 20, 21],
            &[20, 22, 21],
            &[5, 19, 21, 6],
            &[6, 23, 4],
        ] },
    GreekOutline { letter: 'Η', advance: 1935,
        points: &[(96, 0), (864, 0), (864, 121), (672, 121), (1266, 121), (1075, 121), (1075, 0), (1843, 0), (1843, 121), (1651, 121), (1266, 733), (1651, 1372), (1843, 1372), (1843, 1493), (1075, 1493), (1075, 1372), (1266, 1372), (1266, 870), (672, 733), (672, 870), (672, 1372), (864, 1372), (864, 1493), (96, 1493), (96, 1372), (287, 1372), (287, 121), (96, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[7, 8, 9],
            &[4, 7, 9],
            &[10, 4, 9, 11],
            &[11, 12, 13, 14],
            &[14, 15, 16],
            &[11, 14, 16],
            &[11, 16, 17],
            &[10, 11, 17],
            &[18, 10, 17, 19],
            &[20, 21, 22, 23],
            &[23, 24, 25],
            &[20, 23, 25],
            &[3, 20, 25, 26],
            &[0, 3, 26],
            &[26, 27, 0],
        ] },
    GreekOutline { letter: 'Θ', advance: 1784,
        points: &[(1035, 741), (1035, 551), (1172, 551), (1172, 1067), (1035, 1067), (1035, 877), (747, 877), (747, 741), (747, 1067), (610, 1067), (610, 551), (747, 551), (770, -23), (891, -29), (1012, -23), (1124, -6), (1227, 22), (1321, 63), (1406, 114), (1482, 177), (1547, 250), (1601, 332), (1642, 422), (1028, 118), (1672, 521), (1690, 629), (1696, 745), (1268, 745), (1264, 619), (1253, 507), (1235, 409), (1208, 324), (1175, 253), (1134, 195), (1085, 150), (963, 98), (891, 92), (819, 98), (754, 118), (698, 150), (649, 196), (608, 254), (1264, 871), (1253, 983), (1235, 1082), (1208, 1167), (1175, 1238), (1134, 1296), (1690, 862), (1085, 1341), (1672, 970), (1642, 1069), (1028, 1373), (1601, 1159), (1547, 1241), (963, 1393), (1482, 1314), (1406, 1377), (891, 1399), (1321, 1428), (1227, 1468), (819, 1393), (1124, 1497), (754, 1373), (1012, 1514), (891, 1520), (698, 1340), (649, 1295), (770, 1514), (608, 1236), (658, 1497), (574, 1165), (548, 1080), (555, 1468), (529, 982), (518, 870), (461, 1428), (514, 745), (518, 620), (376, 1377), (529, 509), (300, 1314), (548, 411), (235, 1240), (574, 326), (181, 1159), (140, 1068), (110, 969), (92, 861), (86, 745), (92, 629), (110, 521), (140, 422), (181, 332), (235, 250), (300, 177), (376, 114), (461, 63), (555, 22), (658, -6)],
        pieces: &[
            &[0, 1, 2, 3],
            &[3, 4, 5],
            &[0, 3, 5],
            &[0, 5, 6, 7],
            &[6, 8, 9, 10],
            &[10, 11, 7],
            &[6, 10, 7],
            &[12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23],
            &[22, 24, 25, 26, 27, 28],
            &[22, 28, 29],
            &[22, 29, 30],
            &[22, 30, 31],
            &[22, 31, 32],
            &[22, 32, 33],
            &[22, 33, 34],
            &[22, 34, 23],
            &[12, 23, 35],
            &[12, 35, 36],
            &[12, 36, 37],
            &[12, 37, 38],
            &[12, 38, 39],
            &[12, 39, 40],
            &[12, 40, 41],
            &[42, 27, 26],
            &[43, 42, 26],
            &[44, 43, 26],
            &[45, 44, 26],
            &[46, 45, 26],
            &[47, 46, 26, 48],
            &[49, 47, 48, 50, 51],
            &[52, 49, 51, 53, 54],
            &[55, 52, 54, 56, 57],
            &[58, 55, 57, 59, 60],
            &[61, 58, 60, 62],
            &[63, 61, 62, 64, 65],
            &[66, 63, 65],
            &[67, 66, 65, 68],
            &[69, 67, 68, 70],
            &[71, 69, 70],
            &[72, 71, 70, 73],
            &[74, 72, 73],
            &[75, 74, 73, 76],
            &[77, 75, 76],
            &[78, 77, 76, 79],
            &[80, 78, 79, 81],
            &[82, 80, 81, 83],
            &[84, 82, 83, 85, 86],
            &[41, 84, 86, 87],
            &[12, 41, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99],
        ] },
    GreekOutline { letter: 'Κ', advance: 1780,
        points: &[(96, 0), (864, 0), (864, 121), (672, 121), (672, 725), (1337, 0), (1843, 0), (1696, 121), (1843, 121), (967, 911), (1503, 1372), (1305, 1372), (672, 827), (1702, 1372), (1702, 1493), (1145, 1493), (1145, 1372), (672, 1372), (864, 1372), (864, 1493), (96, 1493), (96, 1372), (287, 1372), (287, 121), (96, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[6, 8, 7],
            &[4, 7, 9],
            &[4, 9, 10, 11, 12],
            &[10, 13, 14, 15],
            &[15, 16, 11],
            &[10, 15, 11],
            &[17, 18, 19, 20],
            &[20, 21, 22],
            &[17, 20, 22],
            &[3, 17, 22, 23],
            &[0, 3, 23],
            &[23, 24, 0],
        ] },
    GreekOutline { letter: 'Λ', advance: 1589,
        points: &[(1059, 121), (913, 121), (913, 0), (1612, 0), (1612, 121), (1470, 121), (657, 1118), (907, 1493), (668, 1493), (250, 121), (106, 121), (-16, 121), (-16, 0), (428, 0), (428, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[3, 4, 5],
            &[0, 3, 5],
            &[6, 0, 5, 7, 8],
            &[9, 6, 8, 10],
            &[9, 11, 12, 13],
            &[13, 14, 9],
        ] },
    GreekOutline { letter: 'Ν', advance: 1872,
        points: &[(90, 0), (612, 0), (612, 121), (422, 121), (422, 1079), (1337, 0), (1599, 0), (1458, 436), (557, 1493), (281, 1372), (1599, 1372), (1790, 1372), (1790, 1493), (1268, 1493), (1268, 1372), (1458, 1372), (90, 1493), (90, 1372), (281, 121), (90, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7, 8, 9],
            &[10, 11, 12, 13],
            &[13, 14, 15],
            &[10, 13, 15],
            &[6, 10, 15, 7],
            &[8, 16, 17, 9],
            &[3, 4, 9, 18],
            &[0, 3, 18],
            &[18, 19, 0],
        ] },
    GreekOutline { letter: 'Ξ', advance: 1441,
        points: &[(236, 278), (236, 422), (113, 422), (113, 0), (1192, 278), (1315, 0), (1315, 422), (1192, 422), (1192, 1215), (1192, 1071), (1315, 1071), (1315, 1493), (113, 1493), (236, 1215), (113, 1071), (236, 1071), (949, 741), (949, 551), (1072, 551), (1072, 1067), (949, 1067), (949, 877), (479, 741), (479, 877), (479, 1067), (356, 1067), (356, 551), (479, 551)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 0, 3, 5],
            &[4, 5, 6, 7],
            &[8, 9, 10, 11],
            &[8, 11, 12, 13],
            &[12, 14, 15, 13],
            &[16, 17, 18, 19],
            &[19, 20, 21],
            &[16, 19, 21],
            &[22, 16, 21, 23],
            &[22, 24, 25, 26],
            &[26, 27, 22],
        ] },
    GreekOutline { letter: 'Π', advance: 1934,
        points: &[(1842, 1493), (96, 1493), (96, 1372), (287, 1372), (287, 121), (96, 121), (96, 0), (863, 0), (863, 121), (672, 121), (672, 1356), (1266, 1356), (1651, 1372), (1266, 121), (1075, 121), (1075, 0), (1842, 0), (1842, 121), (1651, 121), (1842, 1372)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[7, 8, 9],
            &[4, 7, 9],
            &[3, 4, 9, 10],
            &[0, 3, 10, 11, 12],
            &[13, 14, 15, 16],
            &[16, 17, 18],
            &[13, 16, 18],
            &[11, 13, 18, 12],
            &[12, 19, 0],
        ] },
    GreekOutline { letter: 'Ρ', advance: 1540,
        points: &[(96, 0), (913, 0), (913, 121), (672, 121), (672, 618), (946, 618), (1041, 623), (1128, 637), (1207, 661), (1278, 694), (1342, 738), (1395, 789), (1436, 846), (1465, 910), (1483, 980), (1489, 1057), (949, 788), (901, 761), (1483, 1133), (1465, 1203), (1436, 1267), (1395, 1324), (1342, 1374), (1279, 1417), (1069, 1057), (1064, 988), (1050, 927), (1025, 872), (992, 826), (846, 744), (784, 739), (672, 739), (1064, 1125), (1050, 1186), (1026, 1240), (992, 1286), (950, 1324), (902, 1351), (846, 1367), (784, 1372), (672, 1372), (1208, 1450), (1129, 1474), (1042, 1488), (946, 1493), (96, 1493), (96, 1372), (287, 1372), (287, 121), (96, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17],
            &[15, 18, 19, 20, 21, 22, 23, 24, 25],
            &[15, 25, 26],
            &[15, 26, 27],
            &[15, 27, 28],
            &[15, 28, 16],
            &[4, 17, 29],
            &[4, 29, 30],
            &[4, 30, 31],
            &[32, 24, 23],
            &[33, 32, 23],
            &[34, 33, 23],
            &[35, 34, 23],
            &[36, 35, 23],
            &[37, 36, 23],
            &[38, 37, 23],
            &[39, 38, 23],
            &[40, 39, 23, 41, 42, 43, 44, 45],
            &[45, 46, 47],
            &[40, 45, 47],
            &[3, 40, 47, 48],
            &[0, 3, 48],
            &[48, 49, 0],
        ] },
    GreekOutline { letter: 'Τ', advance: 1524,
        points: &[(371, 0), (1155, 0), (1155, 121), (956, 121), (1368, 1356), (1368, 1120), (1503, 1120), (1503, 1493), (956, 1356), (23, 1493), (23, 1120), (160, 1120), (160, 1356), (569, 1356), (569, 121), (371, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[8, 4, 7, 9],
            &[9, 10, 11, 12],
            &[9, 12, 13],
            &[8, 9, 13],
            &[3, 8, 13, 14],
            &[0, 3, 14],
            &[14, 15, 0],
        ] },
    GreekOutline { letter: 'Υ', advance: 1462,
        points: &[(352, 0), (1141, 0), (1141, 121), (940, 121), (1354, 1372), (1481, 1372), (1481, 1493), (1053, 1493), (1053, 1372), (1202, 1372), (940, 670), (868, 803), (532, 1372), (109, 1372), (553, 618), (698, 1372), (698, 1493), (-18, 1493), (-18, 1372), (553, 121), (352, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 5, 6, 7],
            &[7, 8, 9],
            &[4, 7, 9],
            &[10, 4, 9, 11],
            &[3, 10, 11, 12, 13, 14],
            &[12, 15, 16, 17],
            &[17, 18, 13],
            &[12, 17, 13],
            &[3, 14, 19],
            &[0, 3, 19],
            &[19, 20, 0],
        ] },
    GreekOutline { letter: 'Χ', advance: 1589,
        points: &[(1008, 121), (842, 121), (842, 0), (1587, 0), (694, 575), (1446, 121), (1587, 121), (956, 836), (1325, 1372), (1163, 1372), (877, 952), (1509, 1372), (1509, 1493), (989, 1493), (989, 1372), (588, 1372), (614, 692), (752, 1372), (752, 1493), (10, 1493), (10, 1372), (147, 1372), (221, 121), (383, 121), (37, 121), (37, 0), (567, 0), (567, 121)],
        pieces: &[
            &[0, 1, 2, 3],
            &[4, 0, 3, 5],
            &[3, 6, 5],
            &[4, 5, 7],
            &[4, 7, 8, 9, 10],
            &[8, 11, 12, 13],
            &[13, 14, 9],
            &[8, 13, 9],
            &[4, 10, 15, 16],
            &[15, 17, 18, 19],
            &[19, 20, 21],
            &[15, 19, 21],
            &[15, 21, 16],
            &[4, 16, 22, 23],
            &[22, 24, 25, 26],
            &[26, 27, 23],
            &[22, 26, 23],
        ] },
    GreekOutline { letter: 'Ψ', advance: 1870,
        points: &[(1128, 1372), (1320, 1372), (1320, 1493), (552, 1493), (552, 1372), (743, 1372), (1128, 503), (743, 503), (498, 912), (498, 1188), (494, 1269), (483, 1337), (463, 1393), (502, 822), (436, 1437), (400, 1468), (513, 743), (357, 1487), (306, 1493), (184, 1326), (14, 1493), (14, 1372), (116, 1372), (144, 1367), (166, 1352), (532, 676), (558, 621), (196, 1290), (203, 1244), (205, 1188), (205, 895), (592, 577), (208, 807), (629, 549), (219, 727), (679, 524), (238, 655), (264, 592), (297, 537), (338, 491), (380, 459), (432, 431), (494, 408), (567, 391), (650, 379), (1180, 515), (743, 371), (743, 121), (1223, 531), (1256, 552), (1128, 371), (552, 121), (552, 0), (1320, 0), (1320, 121), (1128, 121), (1280, 577), (1236, 381), (1321, 649), (1350, 729), (1330, 397), (1368, 817), (1411, 421), (1373, 912), (1373, 1188), (1478, 453), (1532, 491), (1573, 535), (1606, 589), (1632, 652), (1651, 723), (1662, 805), (1666, 895), (1666, 1188), (1668, 1244), (1675, 1290), (1687, 1326), (1705, 1352), (1727, 1367), (1857, 1493), (1565, 1493), (1514, 1487), (1470, 1468), (1435, 1437), (1407, 1393), (1388, 1337), (1376, 1269), (1755, 1372), (1857, 1372)],
        pieces: &[
            &[0, 1, 2, 3],
            &[3, 4, 5],
            &[0, 3, 5],
            &[6, 0, 5, 7],
            &[8, 9, 10, 11, 12],
            &[13, 8, 12, 14, 15],
            &[16, 13, 15, 17, 18, 19],
            &[18, 20, 21, 22],
            &[18, 22, 23],
            &[18, 23, 24],
            &[18, 24, 19],
            &[25, 16, 19],
            &[26, 25, 19, 27],
            &[26, 27, 28],
            &[26, 28, 29],
            &[26, 29, 30],
            &[31, 26, 30, 32],
            &[33, 31, 32, 34],
            &[35, 33, 34, 36],
            &[7, 35, 36, 37, 38, 39],
            &[6, 7, 39, 40, 41, 42, 43, 44],
            &[45, 6, 44, 46],
            &[45, 46, 47],
            &[48, 45, 47],
            &[49, 48, 47, 50],
            &[47, 51, 52, 53],
            &[53, 54, 55],
            &[47, 53, 55],
            &[47, 55, 50],
            &[56, 49, 50, 57],
            &[58, 56, 57],
            &[59, 58, 57, 60],
            &[61, 59, 60, 62],
            &[63, 61, 62],
            &[64, 63, 62, 65, 66, 67, 68, 69, 70, 71, 72, 73],
            &[64, 73, 74],
            &[64, 74, 75],
            &[64, 75, 76],
            &[64, 76, 77],
            &[64, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86],
            &[87, 88, 79],
            &[78, 87, 79],
        ] },
    GreekOutline { letter: 'γ', advance: 1352,
        points: &[(997, 290), (1123, 424), (1185, 495), (1232, 563), (1266, 628), (1285, 692), (1290, 752), (1282, 811), (1259, 867), (1224, 919), (1178, 965), (1123, 1004), (1056, 1037), (980, 1063), (958, 754), (851, 1063), (851, 1019), (888, 969), (916, 919), (936, 868), (951, 806), (955, 714), (932, 629), (897, 537), (851, 438), (794, 332), (725, 220), (475, 1063), (50, 1063), (50, 956), (167, 956), (457, -16), (421, -81), (394, -140), (378, -195), (371, -244), (374, -289), (387, -328), (880, 161), (411, -365), (443, -393), (483, -413), (530, -425), (585, -428), (638, -420), (688, -397), (737, -359), (784, -307), (799, -278), (807, -237), (808, -186), (803, -123), (791, -49), (773, 36)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            &[13, 15, 16, 17],
            &[13, 17, 18],
            &[13, 18, 19],
            &[13, 19, 20],
            &[13, 20, 14],
            &[0, 14, 21],
            &[0, 21, 22],
            &[0, 22, 23],
            &[0, 23, 24],
            &[0, 24, 25],
            &[0, 25, 26],
            &[27, 28, 29, 30],
            &[26, 27, 30, 31],
            &[0, 26, 31, 32, 33, 34, 35, 36, 37, 38],
            &[37, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53],
            &[37, 53, 38],
        ] },
    GreekOutline { letter: 'ζ', advance: 1213,
        points: &[(836, 1435), (707, 1365), (589, 1291), (484, 1212), (390, 1131), (308, 1045), (238, 955), (183, 869), (139, 783), (109, 699), (90, 615), (84, 532), (90, 430), (109, 338), (140, 255), (583, 970), (184, 182), (240, 118), (308, 65), (385, 24), (473, -5), (572, -23), (680, -29), (740, -33), (789, -44), (735, -315), (675, -319), (675, -427), (785, -302), (824, -280), (760, -424), (851, -249), (835, -415), (869, -210), (900, -400), (875, -162), (957, -378), (870, -121), (1004, -351), (854, -88), (1050, -313), (1083, -274), (827, -62), (1104, -233), (1114, -191), (1111, -147), (1092, -86), (1062, -34), (641, 101), (1021, 9), (967, 42), (903, 65), (827, 79), (739, 84), (687, 88), (601, 121), (567, 150), (540, 188), (518, 234), (501, 292), (489, 361), (481, 441), (479, 532), (483, 634), (495, 727), (514, 812), (542, 890), (637, 1049), (705, 1127), (786, 1205), (880, 1282), (988, 1359), (1110, 1435), (191, 1435), (1110, 1556), (70, 1556), (70, 1267), (191, 1267)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
            &[14, 16, 17, 18, 19, 20, 21, 22],
            &[14, 22, 23],
            &[14, 23, 24],
            &[25, 26, 27],
            &[28, 25, 27],
            &[29, 28, 27, 30],
            &[31, 29, 30, 32],
            &[33, 31, 32, 34],
            &[35, 33, 34, 36],
            &[37, 35, 36, 38],
            &[39, 37, 38, 40, 41],
            &[42, 39, 41, 43, 44],
            &[24, 42, 44],
            &[14, 24, 44, 45, 46, 47, 48],
            &[47, 49, 50, 51, 52, 53],
            &[47, 53, 54],
            &[47, 54, 48],
            &[14, 48, 55],
            &[14, 55, 56],
            &[14, 56, 57],
            &[14, 57, 58],
            &[14, 58, 59],
            &[14, 59, 60],
            &[14, 60, 61],
            &[14, 61, 62],
            &[14, 62, 63],
            &[14, 63, 64],
            &[14, 64, 65],
            &[14, 65, 66],
            &[14, 66, 15],
            &[0, 15, 67],
            &[0, 67, 68],
            &[0, 68, 69],
            &[0, 69, 70],
            &[0, 70, 71],
            &[0, 71, 72],
            &[73, 72, 74, 75],
            &[73, 75, 76, 77],
        ] },
    GreekOutline { letter: 'ι', advance: 991,
        points: &[(909, 33), (909, 188), (862, 157), (812, 136), (757, 124), (698, 121), (660, 128), (575, 1063), (70, 1063), (70, 942), (221, 942), (575, 346), (578, 278), (589, 223), (606, 179), (221, 348), (630, 148), (228, 275), (250, 208), (285, 148), (336, 93), (400, 45), (469, 10), (544, -11), (626, -20), (714, -15), (808, 2)],
        pieces: &[
            &[0, 1, 2],
            &[0, 2, 3],
            &[0, 3, 4],
            &[0, 4, 5],
            &[0, 5, 6],
            &[7, 8, 9, 10],
            &[11, 7, 10],
            &[12, 11, 10],
            &[13, 12, 10],
            &[14, 13, 10, 15],
            &[16, 14, 15],
            &[6, 16, 15, 17],
            &[0, 6, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26],
        ] },
    GreekOutline { letter: 'μ', advance: 1499,
        points: &[(563, 12), (595, -6), (626, -19), (655, -26), (686, -29), (733, -25), (776, -13), (814, 6), (851, 35), (887, 75), (924, 125), (811, 157), (768, 142), (924, 0), (1430, 0), (1278, 121), (1430, 121), (1278, 1063), (924, 467), (921, 387), (793, 1063), (793, 942), (924, 942), (912, 319), (896, 262), (874, 216), (846, 182), (719, 137), (678, 140), (644, 151), (617, 168), (597, 192), (585, 221), (575, 262), (568, 317), (564, 386), (563, 467), (563, 1063), (57, 1063), (57, 942), (209, 942), (563, -426), (209, -426)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
            &[10, 13, 14, 15],
            &[14, 16, 15],
            &[10, 15, 17, 18, 19],
            &[17, 20, 21, 22],
            &[17, 22, 18],
            &[10, 19, 23],
            &[10, 23, 24],
            &[10, 24, 25],
            &[10, 25, 26],
            &[10, 26, 11],
            &[0, 12, 27],
            &[0, 27, 28],
            &[0, 28, 29],
            &[0, 29, 30],
            &[0, 30, 31],
            &[0, 31, 32],
            &[0, 32, 33],
            &[0, 33, 34],
            &[0, 34, 35],
            &[0, 35, 36],
            &[37, 38, 39, 40],
            &[41, 37, 40, 42],
        ] },
    GreekOutline { letter: 'ο', advance: 1366,
        points: &[(576, -23), (684, -29), (792, -23), (889, -5), (977, 25), (1056, 67), (1124, 120), (1182, 185), (1227, 258), (1258, 340), (779, 108), (1278, 432), (1284, 532), (887, 532), (885, 436), (880, 353), (871, 282), (858, 225), (842, 180), (815, 138), (736, 90), (684, 84), (632, 90), (588, 108), (552, 139), (525, 181), (508, 226), (885, 628), (880, 711), (871, 781), (858, 839), (842, 884), (815, 925), (780, 955), (1278, 633), (1259, 724), (1227, 806), (736, 973), (1182, 880), (1125, 944), (684, 979), (1056, 997), (978, 1039), (632, 973), (890, 1068), (792, 1086), (588, 955), (684, 1092), (552, 925), (576, 1086), (525, 882), (508, 838), (479, 1068), (496, 780), (486, 710), (481, 627), (479, 532), (391, 1039), (481, 437), (486, 354), (312, 997), (496, 284), (244, 944), (186, 880), (141, 806), (110, 724), (90, 633), (84, 532), (90, 432), (110, 340), (141, 258), (186, 185), (244, 120), (312, 67), (391, 25), (479, -5)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            &[9, 11, 12, 13, 14],
            &[9, 14, 15],
            &[9, 15, 16],
            &[9, 16, 17],
            &[9, 17, 18],
            &[9, 18, 19],
            &[9, 19, 10],
            &[0, 10, 20],
            &[0, 20, 21],
            &[0, 21, 22],
            &[0, 22, 23],
            &[0, 23, 24],
            &[0, 24, 25],
            &[0, 25, 26],
            &[27, 13, 12],
            &[28, 27, 12],
            &[29, 28, 12],
            &[30, 29, 12],
            &[31, 30, 12],
            &[32, 31, 12],
            &[33, 32, 12, 34, 35, 36],
            &[37, 33, 36, 38, 39],
            &[40, 37, 39, 41, 42],
            &[43, 40, 42, 44, 45],
            &[46, 43, 45, 47],
            &[48, 46, 47, 49],
            &[50, 48, 49],
            &[51, 50, 49, 52],
            &[53, 51, 52],
            &[54, 53, 52],
            &[55, 54, 52],
            &[56, 55, 52, 57],
            &[58, 56, 57],
            &[59, 58, 57, 60],
            &[61, 59, 60],
            &[26, 61, 60, 62],
            &[0, 26, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75],
        ] },
    GreekOutline { letter: 'σ', advance: 1510,
        points: &[(1102, 942), (1404, 942), (1404, 1063), (684, 1063), (588, 1059), (501, 1048), (424, 1028), (355, 1001), (684, 961), (736, 955), (295, 966), (244, 924), (186, 858), (142, 785), (110, 707), (90, 623), (84, 532), (90, 432), (110, 340), (141, 258), (186, 185), (244, 120), (312, 67), (391, 25), (479, -5), (496, 284), (486, 354), (576, -23), (684, -29), (792, -23), (889, -5), (977, 25), (1056, 67), (1124, 120), (1182, 185), (1227, 258), (736, 90), (1258, 340), (1278, 432), (1284, 532), (1279, 616), (1264, 694), (1238, 766), (1203, 831), (1158, 890), (887, 532), (885, 436), (880, 353), (871, 282), (858, 225), (842, 180), (815, 138), (779, 108), (684, 84), (632, 90), (588, 108), (552, 139), (525, 181), (508, 226), (481, 437), (479, 532), (481, 621), (486, 698), (496, 765), (508, 820), (525, 864), (552, 907), (588, 937), (632, 955), (780, 937), (815, 907), (842, 866), (858, 822), (871, 766), (880, 700), (885, 622)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
            &[7, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26],
            &[24, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36],
            &[35, 37, 38, 39, 40, 41, 42, 43, 44, 0, 45, 46],
            &[35, 46, 47],
            &[35, 47, 48],
            &[35, 48, 49],
            &[35, 49, 50],
            &[35, 50, 51],
            &[35, 51, 52],
            &[35, 52, 36],
            &[24, 36, 53],
            &[24, 53, 54],
            &[24, 54, 55],
            &[24, 55, 56],
            &[24, 56, 57],
            &[24, 57, 58],
            &[24, 58, 25],
            &[7, 26, 59],
            &[7, 59, 60],
            &[7, 60, 61],
            &[7, 61, 62],
            &[7, 62, 63],
            &[7, 63, 64],
            &[7, 64, 65],
            &[7, 65, 66],
            &[7, 66, 67],
            &[7, 67, 68],
            &[7, 68, 8],
            &[0, 9, 69],
            &[0, 69, 70],
            &[0, 70, 71],
            &[0, 71, 72],
            &[0, 72, 73],
            &[0, 73, 74],
            &[0, 74, 75],
            &[0, 75, 45],
        ] },
    GreekOutline { letter: 'φ', advance: 1853,
        points: &[(1103, -3), (1181, 2), (1247, 8), (1301, 15), (1343, 23), (1374, 33), (1435, 60), (1488, 86), (1531, 111), (1565, 135), (1599, 167), (1634, 208), (1669, 258), (1706, 317), (1728, 365), (1744, 422), (1753, 487), (1756, 561), (1750, 637), (1307, 238), (1265, 193), (1369, 577), (1367, 481), (1359, 399), (1347, 331), (1329, 277), (1214, 154), (1153, 121), (1132, 114), (1103, 107), (1366, 669), (1358, 749), (1345, 815), (1327, 868), (1301, 917), (1273, 951), (1243, 972), (1730, 713), (1698, 790), (1652, 867), (1605, 924), (1211, 979), (1543, 975), (1465, 1022), (1373, 1063), (1178, 972), (1291, 1084), (1151, 952), (1203, 1092), (1130, 918), (1108, 1084), (1115, 871), (1106, 810), (1103, 735), (1008, 1063), (1103, -426), (939, 1039), (881, 1007), (834, 968), (797, 921), (770, 867), (754, 805), (749, 735), (749, 113), (728, 116), (692, 121), (649, 134), (748, -3), (591, 1000), (608, 1019), (608, 1063), (572, 969), (550, 925), (525, 868), (479, 1063), (507, 812), (494, 744), (486, 666), (483, 577), (396, 1026), (485, 491), (493, 414), (322, 982), (505, 346), (256, 928), (523, 287), (200, 867), (545, 238), (154, 799), (576, 192), (122, 726), (102, 646), (611, 157), (96, 561), (99, 487), (108, 422), (124, 365), (146, 317), (183, 258), (218, 208), (253, 167), (287, 135), (338, 100), (402, 66), (478, 33), (507, 25), (549, 17), (603, 9), (669, 3), (749, -426)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20],
            &[18, 21, 22],
            &[18, 22, 23],
            &[18, 23, 24],
            &[18, 24, 25],
            &[18, 25, 19],
            &[0, 20, 26],
            &[0, 26, 27],
            &[0, 27, 28],
            &[0, 28, 29],
            &[30, 21, 18],
            &[31, 30, 18],
            &[32, 31, 18],
            &[33, 32, 18],
            &[34, 33, 18],
            &[35, 34, 18],
            &[36, 35, 18, 37, 38, 39, 40],
            &[41, 36, 40, 42, 43, 44],
            &[45, 41, 44, 46],
            &[47, 45, 46, 48],
            &[49, 47, 48, 50],
            &[51, 49, 50],
            &[52, 51, 50],
            &[53, 52, 50, 54],
            &[55, 53, 54, 56, 57, 58, 59, 60, 61, 62, 63],
            &[55, 63, 64, 65],
            &[55, 65, 66, 67],
            &[68, 69, 70],
            &[71, 68, 70],
            &[72, 71, 70],
            &[73, 72, 70, 74],
            &[75, 73, 74],
            &[76, 75, 74],
            &[77, 76, 74],
            &[78, 77, 74, 79],
            &[80, 78, 79],
            &[81, 80, 79, 82],
            &[83, 81, 82, 84],
            &[85, 83, 84, 86],
            &[87, 85, 86, 88],
            &[89, 87, 88, 90, 91],
            &[92, 89, 91, 93, 94, 95],
            &[66, 92, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 67],
            &[67, 109, 55],
        ] },
    GreekOutline { letter: 'ω', advance: 1950,
        points: &[(238, 167), (272, 135), (306, 111), (349, 86), (402, 60), (463, 33), (515, 16), (577, 4), (647, -2), (726, -3), (783, 4), (836, 22), (885, 51), (931, 91), (677, 121), (973, 143), (1016, 90), (1062, 49), (1111, 19), (1164, 2), (1220, -3), (1305, 0), (1377, 8), (1437, 18), (1483, 33), (1544, 60), (1597, 86), (1269, 121), (1640, 111), (1674, 135), (1708, 167), (1743, 208), (1778, 258), (1815, 317), (1837, 365), (1852, 422), (1862, 487), (1865, 561), (1858, 646), (1839, 726), (1806, 799), (1761, 867), (1705, 928), (1639, 982), (1565, 1026), (1482, 1063), (1468, 744), (1475, 666), (1353, 1063), (1353, 1019), (1370, 1000), (1389, 969), (1411, 925), (1436, 868), (1454, 812), (1478, 577), (1476, 491), (1468, 414), (1456, 346), (1438, 287), (1416, 238), (1382, 187), (1346, 150), (1309, 128), (1237, 126), (1211, 143), (1189, 170), (1172, 208), (1160, 257), (1152, 316), (1150, 387), (1150, 735), (796, 735), (796, 387), (794, 316), (786, 257), (774, 208), (757, 170), (735, 143), (709, 126), (637, 128), (600, 150), (564, 187), (530, 238), (508, 287), (490, 346), (478, 414), (470, 491), (468, 577), (471, 666), (478, 744), (492, 812), (510, 868), (464, 1063), (381, 1026), (307, 982), (241, 928), (185, 867), (140, 799), (107, 726), (88, 646), (81, 561), (84, 487), (94, 422), (109, 365), (131, 317), (168, 258), (203, 208), (576, 1000), (593, 1019), (593, 1063), (557, 969), (535, 925)],
        pieces: &[
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27],
            &[26, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47],
            &[45, 48, 49, 50],
            &[45, 50, 51],
            &[45, 51, 52],
            &[45, 52, 53],
            &[45, 53, 54],
            &[45, 54, 46],
            &[26, 47, 55],
            &[26, 55, 56],
            &[26, 56, 57],
            &[26, 57, 58],
            &[26, 58, 59],
            &[26, 59, 60],
            &[26, 60, 61],
            &[26, 61, 62],
            &[26, 62, 63],
            &[26, 63, 27],
            &[15, 27, 64],
            &[15, 64, 65],
            &[15, 65, 66],
            &[15, 66, 67],
            &[15, 67, 68],
            &[15, 68, 69],
            &[15, 69, 70],
            &[13, 15, 70, 71, 72, 73],
            &[13, 73, 74],
            &[13, 74, 75],
            &[13, 75, 76],
            &[13, 76, 77],
            &[13, 77, 78],
            &[13, 78, 79],
            &[13, 79, 14],
            &[0, 14, 80],
            &[0, 80, 81],
            &[0, 81, 82],
            &[0, 82, 83],
            &[0, 83, 84],
            &[0, 84, 85],
            &[0, 85, 86],
            &[0, 86, 87],
            &[0, 87, 88],
            &[0, 88, 89],
            &[0, 89, 90],
            &[0, 90, 91],
            &[0, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107],
            &[108, 109, 110],
            &[111, 108, 110],
            &[112, 111, 110],
            &[92, 112, 110, 93],
        ] },
];
