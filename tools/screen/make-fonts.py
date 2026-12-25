"""Makes the small fonts and kerning tables of crates/screen/fonts.

Usage: make-fonts.py FOLDER_OF_THE_NPM_PACKAGE_inter-ui
Needs: pip install fonttools brotli uharfbuzz
"""
import pathlib
import struct
import sys

import uharfbuzz as hb
from fontTools import subset
from fontTools.ttLib import TTFont

package = pathlib.Path(sys.argv[1])
fonts = pathlib.Path(__file__).parents[2] / "crates/screen/fonts"
ascii_ = list(range(0x20, 0x7F))
wide = ascii_ + [*range(0xA0, 0x250), *range(0x370, 0x530)]
wide += [0x2013, 0x2014, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2026, 0x20AC, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212]
few = ascii_ + [0xA0, 0xB7, 0x2026, 0xD7, 0x2019]

for source, letters in [
    ("web/Inter-Regular", wide),
    ("web/Inter-Medium", wide),
    ("web/Inter-SemiBold", wide),
    ("display/InterDisplay-Bold", few),
]:
    font = TTFont(package / f"{source}.woff2")
    font.flavor = None
    whole = pathlib.Path("/tmp") / "whole.ttf"
    font.save(whole)

    # How much closer or further apart two letters stand, in 1/1000 of the
    # size: only what is worth it, between letters that are in every text.
    shaped = hb.Font(hb.Face(hb.Blob.from_file_path(str(whole))))
    units = font["head"].unitsPerEm

    def advance(text, kern):
        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        hb.shape(shaped, buffer, {"kern": kern, "liga": False, "calt": False})
        return buffer.glyph_positions[0].x_advance

    pairs = bytearray()
    for a in ascii_:
        for b in ascii_:
            both = chr(a) + chr(b)
            by = round((advance(both, True) - advance(both, False)) * 1000 / units)
            if abs(by) >= 8:
                pairs += struct.pack("<BBb", a, b, max(-128, min(127, by)))
    name = source.split("/")[1]
    (fonts / f"{name}.kern").write_bytes(pairs)

    options = subset.Options()
    options.layout_features = []
    options.hinting = False
    options.name_IDs = [0, 1, 2, 13, 14]
    options.notdef_outline = True
    subsetter = subset.Subsetter(options)
    subsetter.populate(unicodes=letters)
    subsetter.subset(font)
    font.save(fonts / f"{name}.ttf")
    print(name, (fonts / f"{name}.ttf").stat().st_size, len(pairs) // 3, "pairs")
