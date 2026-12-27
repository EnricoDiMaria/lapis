#!/usr/bin/env python3
"""Rebuilds PhosphorIcons-subset.ttf with exactly the icons the sources use.

    pip install fonttools
    python3 assets/fonts/build_icons.py path/to/Phosphor.ttf path/to/Phosphor-Fill.ttf

Both fonts come from the npm package @phosphor-icons/web (src/regular and src/fill).
"""
import re
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
# Filled variants share their codepoint with the regular icon, so they get one of their own.
FILLED = {0xEF00: 0xE0E8, 0xEF01: 0xE45E}  # bookmark, square
# The ends of the private-use range, written in the PDF export's filter.
NOT_ICONS = {0xE000, 0xF8FF}


def icons_in_sources():
    found = set()
    for path in (ROOT / "src").rglob("*.rs"):
        text = path.read_text(encoding="utf-8")
        found.update(ord(c) for c in text)
        found.update(int(h, 16) for h in re.findall(r"\\u\{([0-9a-fA-F]{4})\}", text))
    return {c for c in found if 0xE000 <= c <= 0xF8FF} - NOT_ICONS


def main(regular_path, fill_path):
    font, fill = TTFont(regular_path), TTFont(fill_path)
    for target, source in FILLED.items():
        name = f"filled_{source:04x}"
        glyph_name = fill.getBestCmap()[source]
        glyph = fill["glyf"][glyph_name]
        glyph.expand(fill["glyf"])
        font.setGlyphOrder(font.getGlyphOrder() + [name])
        font["glyf"].glyphOrder = font.getGlyphOrder()
        font["glyf"].glyphs[name] = glyph
        font["hmtx"][name] = fill["hmtx"][glyph_name]
        for table in font["cmap"].tables:
            if table.isUnicode():
                table.cmap[target] = name

    options = subset.Options()
    options.layout_closure = False
    options.drop_tables += ["GSUB", "GPOS"]
    subsetter = subset.Subsetter(options)
    wanted = icons_in_sources()
    missing = wanted - set(font.getBestCmap())
    if missing:
        sys.exit("Not in Phosphor: " + ", ".join(f"U+{c:04X}" for c in sorted(missing)))
    subsetter.populate(unicodes=wanted)
    subsetter.subset(font)
    # Phosphor records a left side bearing of 0 for every glyph, although the ink starts further
    # right. egui's rasterizer trusts the bearing, which pushed each icon to the left of its box.
    glyphs = font["glyf"]
    for name in font.getGlyphOrder():
        glyph = glyphs[name]
        glyph.recalcBounds(glyphs)
        font["hmtx"][name] = (font["hmtx"][name][0], getattr(glyph, "xMin", 0))
    out = Path(__file__).with_name("PhosphorIcons-subset.ttf")
    font.save(out)
    print(f"{out.name}: {len(wanted)} icons")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(*sys.argv[1:])
