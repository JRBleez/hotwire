"""Rebuild the overlay fonts from Exo 2 (exo-2/, SIL Open Font License), the letters of Hotwire's own
wordmark from the launcher's Archivo, and Hotwire's icon as raw pixels.
Requires fonttools[woff] (tested with 4.67.0) and Pillow."""

from pathlib import Path

from PIL import Image
from fontTools import subset
from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.reorderGlyphs import reorderGlyphs
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0
from fontTools.varLib.instancer import instantiateVariableFont

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "exo-2"
LAUNCHER = HERE.parents[3] / "launcher/src"
FACES = [
    ("Regular", 500),
    ("SemiBold", 600),
    ("Bold", 700),
    ("Heading", 800),
    ("ItalicBold", 800),
    ("ItalicBlack", 900),
]
ICON = 128
CHARS = [*range(32, 127), *range(160, 256), *map(ord, "…‘’“”–−")]


def lookups(font, table, feature):
    layout = font[table].table
    record = next(item for item in layout.FeatureList.FeatureRecord if item.FeatureTag == feature)
    return [layout.LookupList.Lookup[index] for index in record.Feature.LookupListIndex]


def tabular_digits(font):
    # ab_glyph reads the cmap directly, without applying GSUB.
    [lookup] = lookups(font, "GSUB", "tnum")
    [table] = [getattr(t, "ExtSubTable", t) for t in lookup.SubTable]
    digits = {d: table.mapping[font.getBestCmap()[d]] for d in range(ord("0"), ord("9") + 1)}
    for cmap in font["cmap"].tables:
        if cmap.isUnicode():
            cmap.cmap.update(digits)
    # Exo 2's tabular 4 is up to 5 units narrower than the others: give every digit the same room.
    widths = {font["hmtx"][g][0] for g in digits.values()}
    assert max(widths) - min(widths) <= 8
    for g in digits.values():
        font["hmtx"][g] = (max(widths), font["hmtx"][g][1])


def legacy_kern(font):
    # Explicit pairs (even zeroes) take precedence over the class pairs in
    # the following subtables.
    pairs = {}
    tables = [getattr(t, "ExtSubTable", t) for lookup in lookups(font, "GPOS", "kern") for t in lookup.SubTable]
    for table in (t for t in tables if t.LookupType == 2):
        assert table.ValueFormat1 == 4 and table.ValueFormat2 == 0
        for i, left in enumerate(table.Coverage.glyphs):
            if table.Format == 2 and left not in font.getBestCmap().values():
                continue
            if table.Format == 1:
                for pair in table.PairSet[i].PairValueRecord:
                    pairs.setdefault((left, pair.SecondGlyph), pair.Value1.XAdvance)
            else:
                assert table.Format == 2
                row = table.Class1Record[table.ClassDef1.classDefs.get(left, 0)]
                for right in font.getBestCmap().values():
                    value = row.Class2Record[table.ClassDef2.classDefs.get(right, 0)].Value1
                    pairs.setdefault((left, right), value.XAdvance)
    kern = KernTable_format_0()
    kern.version = 0
    kern.coverage = 1
    kern.kernTable = {pair: amount for pair, amount in pairs.items() if amount}
    font["kern"] = newTable("kern")
    font["kern"].version = 0
    font["kern"].kernTables = [kern]


def make_face(face, weight):
    source = f"exo-2-latin-wght-{'italic' if face.startswith('Italic') else 'normal'}.woff2"
    font = TTFont(SOURCE / source, recalcTimestamp=False)
    font.flavor = None
    instantiateVariableFont(font, {"wght": weight}, inplace=True)
    tabular_digits(font)
    options = subset.Options(hinting=False, layout_features=["kern"], name_IDs=[0, 13, 14])
    options.drop_tables += ["STAT", "gasp"]
    keep = subset.Subsetter(options=options)
    keep.populate(unicodes=CHARS)
    keep.subset(font)
    legacy_kern(font)
    for tag in ("GPOS", "GDEF", "GSUB"):
        del font[tag]

    # Give each static instance its own name instead of the variable font's default.
    family = f"Overlay {face}"
    for key, value in [(1, family), (2, "Regular"), (4, family), (6, f"Overlay-{face}")]:
        font["name"].setName(value, key, 3, 1, 0x409)
    # Consecutive glyph IDs let the cmap encode whole ranges at once.
    order = [".notdef", *font.getBestCmap().values(), *font.getGlyphOrder()]
    reorderGlyphs(font, list(dict.fromkeys(order)))
    assert font["head"].unitsPerEm == 1000 and font["OS/2"].sCapHeight == 690
    font.save(HERE / f"{face}.ttf")


def make_wordmark():
    # The launcher's HOTWIRE: Archivo italic, weight 900, normal width.
    font = TTFont(LAUNCHER / "fonts/archivo-italic-latin.woff2", recalcTimestamp=False)
    font.flavor = None
    instantiateVariableFont(font, {"wght": 900, "wdth": 100}, inplace=True)
    options = subset.Options(hinting=False, layout_features=[], name_IDs=[0, 13, 14])
    options.drop_tables += ["STAT", "gasp", "GPOS", "GDEF", "GSUB"]
    keep = subset.Subsetter(options=options)
    keep.populate(text="HOTWIRE?")
    keep.subset(font)
    assert font["head"].unitsPerEm == 1000
    font.save(HERE / "Wordmark.ttf")


def make_icon():
    icon = Image.open(LAUNCHER / "assets/icon.png").convert("RGBA").resize((ICON, ICON), Image.LANCZOS)
    (HERE / "icon-128.rgba").write_bytes(icon.tobytes())


if __name__ == "__main__":
    def licence(path):
        return "".join(line.rstrip() + "\n" for line in path.read_text(encoding="utf-8").splitlines())
    text = licence(SOURCE / "OFL.txt") + "\n\nThe wordmark's letters (Wordmark.ttf):\n\n" + licence(LAUNCHER / "fonts/OFL.txt")
    (HERE / "OFL.txt").write_text(text, encoding="utf-8", newline="\n")
    for face in FACES:
        make_face(*face)
    make_wordmark()
    make_icon()
