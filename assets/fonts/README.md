# Bundled fonts

| File | Use | Source | License |
|---|---|---|---|
| `Inter-Variable.ttf` | Interface | google/fonts `ofl/inter` | SIL OFL 1.1 |
| `charter/CharterBT-*.otf` | Notes editor and preview | Bitstream Charter, OpenType conversion of the X.Org 1.0.3 release (github.com/davidseegert/Bitstream-Charter) | Bitstream, see `charter/Copyright` |
| `NotoSansMath-Regular.ttf` | Math fallback | google/fonts `ofl/notosansmath` | SIL OFL 1.1 |
| `NotoSansSymbols2-Regular.ttf` | Symbol fallback | google/fonts `ofl/notosanssymbols2` | SIL OFL 1.1 |
| `PhosphorIcons-subset.ttf` | Icons | `@phosphor-icons/web` 2.1.1, regular (plus two filled) | MIT |

The license texts are next to the fonts.

## Adding an icon

Find its codepoint in `@phosphor-icons/web` (`src/regular/style.css`), use it in the code, then
rebuild the subset (the script lists the codepoints itself):

```sh
pip install fonttools
python3 assets/fonts/build_icons.py Phosphor.ttf Phosphor-Fill.ttf
```

The test `every_icon_and_script_has_a_glyph` fails if an icon used in the sources is missing.
