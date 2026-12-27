#!/usr/bin/env python3
"""Build Grove's bundled fonts in assets/fonts/.

Inputs (downloaded once, OFL licensed):
  Inter-Variable.ttf          rsms/inter (Google Fonts copy), axes opsz + wght
  SourceSans3-Regular.ttf     adobe-fonts/source-sans release/TTF
  SourceSans3-Semibold.ttf    adobe-fonts/source-sans release/TTF
  SourceCodePro-Regular.ttf   adobe-fonts/source-code-pro release/TTF

Steps:
  1. Instantiate Inter at wght 400 (Regular), 500 (Medium) and 600 (SemiBold)
     with opsz 14 (the text optical size).
  2. Make Inter's digits tabular: every digit gets the widest digit advance
     (1323/2048 em) and its outline is centred in that cell, so numeric
     columns line up. egui does not apply OpenType `tnum`, so the metrics are
     baked into the bundled font.
  3. Subset every face to the glyphs Grove draws (Latin, punctuation, arrows,
     math, currency and the few symbols the interface uses).
"""
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools import subset
import os
import sys

SRC = sys.argv[1] if len(sys.argv) > 1 else "/tmp/fonts"
OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "fonts")
UNICODES = (
    "U+0020-007E,U+00A0-024F,U+0370-03FF,U+2000-206F,U+20AC,U+2190-21FF,"
    "U+2200-22FF,U+25A0-25FF,U+2713,U+2715,U+2716"
)


def tabular_digits(font: TTFont) -> None:
    cmap = font.getBestCmap()
    hmtx = font["hmtx"]
    glyf = font["glyf"]
    names = [cmap[ord(str(d))] for d in range(10)]
    target = max(hmtx[name][0] for name in names)
    for name in names:
        advance, _ = hmtx[name]
        if advance == target:
            continue
        glyph = glyf[name]
        delta = round((target - advance) / 2)
        if glyph.isComposite():
            for component in glyph.components:
                component.x += delta
        elif glyph.numberOfContours > 0:
            coordinates = glyph.coordinates
            for i in range(len(coordinates)):
                x, y = coordinates[i]
                coordinates[i] = (x + delta, y)
        glyph.recalcBounds(glyf)
        hmtx[name] = (target, glyph.xMin)
    widths = [hmtx[name][0] for name in names]
    assert len(set(widths)) == 1, f"digits are not tabular: {widths}"


def write(font: TTFont, name: str) -> None:
    font["OS/2"].recalcAvgCharWidth(font)
    path = os.path.join(OUT, name)
    font.save(path)
    sub = TTFont(path)
    options = subset.Options()
    options.layout_features = []
    options.drop_tables += ["GSUB", "GPOS", "GDEF", "kern", "DSIG"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    options.glyph_names = False
    subsetter = subset.Subsetter(options=options)
    subsetter.populate(unicodes=subset.parse_unicodes(UNICODES))
    subsetter.subset(sub)
    sub.save(path)
    print(f"{name}: {os.path.getsize(path) // 1024} KB")


def main() -> None:
    os.makedirs(OUT, exist_ok=True)
    # Inter static instances with tabular numerals.
    for weight, name in [(400, "Inter-Regular.ttf"), (500, "Inter-Medium.ttf"), (600, "Inter-SemiBold.ttf")]:
        variable = TTFont(os.path.join(SRC, "Inter-Variable.ttf"))
        static = instantiateVariableFont(
            variable, {"wght": weight, "opsz": 14.0}, updateFontNames=False
        )
        tabular_digits(static)
        write(static, name)
    # Source Sans 3 for interface text.
    write(TTFont(os.path.join(SRC, "SourceSans3-Regular.ttf")), "SourceSans3-Regular.ttf")
    write(TTFont(os.path.join(SRC, "SourceSans3-Semibold.ttf")), "SourceSans3-Semibold.ttf")
    # Source Code Pro for paths and raw code.
    write(TTFont(os.path.join(SRC, "SourceCodePro-Regular.ttf")), "SourceCodePro-Regular.ttf")


if __name__ == "__main__":
    main()
