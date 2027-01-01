import argparse
import re
import shutil
import struct
from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen


def catalog(source):
    text = source.read_text(encoding="utf-8")
    ids = [int(value, 16) for value in re.findall(
        r"0x[0-9A-Fa-f]+", re.search(r"const ushort IdData\[\] = \{(.*?)\};", text, re.S)[1]
    )]
    data = re.findall(
        r"\{ uint32\((\d+)\), uint32\((\d+)\), uint32\((\d+)\), uint32\((\d+)\) \}",
        re.search(r"const DataStruct Data\[\] = \{(.*?)\};", text, re.S)[1],
    )
    sections = [int(value) for value in re.findall(
        r"\d+", re.search(r"const ushort SectionData\[\] = \{(.*?)\};", text, re.S)[1]
    )]
    counts = [(int(start), int(count)) for start, count in re.findall(r"FillSection\((\d+), (\d+)\)", text)]
    assert len(counts) == 7
    offset = 0
    rows = []
    for index, (original, size, postfix, variants) in enumerate(data):
        size = int(size)
        value = struct.pack("<" + "H" * size, *ids[offset:offset + size]).decode("utf-16-le")
        offset += size
        assert "\t" not in value and "\n" not in value
        rows.append("\t".join([str(index), original, postfix, variants, value]))
    assert offset == len(ids) and 3800 < len(rows) < 4096
    ordered = [",".join(map(str, sections[start:start + size])) for start, size in counts]
    return rows, ordered


def spacing_font(size, output):
    unit = size * 256
    builder = FontBuilder(unit, isTTF=True)
    builder.setupGlyphOrder([".notdef", "slot"])
    builder.setupCharacterMap({0xFFFC: "slot"})
    glyphs = {}
    for name in [".notdef", "slot"]:
        glyphs[name] = TTGlyphPen(None).glyph()
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({".notdef": (5120, 0), "slot": (5120, 0)})
    builder.setupHorizontalHeader(ascent=unit * 4 // 5, descent=-unit // 5)
    family = f"PortalGram Emoji Slots {size}"
    builder.setupNameTable({
        "familyName": family,
        "styleName": "Regular",
        "uniqueFontIdentifier": family,
        "fullName": family,
        "psName": f"PortalGramEmojiSlots{size}",
        "version": "Version 1.0",
    })
    builder.setupOS2(
        sTypoAscender=unit * 4 // 5,
        sTypoDescender=-unit // 5,
        usWinAscent=unit * 4 // 5,
        usWinDescent=unit // 5,
    )
    builder.setupPost()
    builder.setupMaxp()
    builder.font["head"].created = builder.font["head"].modified = 2082844800
    builder.save(output)


def main():
    project = Path(__file__).resolve().parent.parent
    parser = argparse.ArgumentParser(description="Import original TDesktop emoji sprites, Unicode data and layout slots.")
    parser.add_argument("source", nargs="?", type=Path, default=project.parent / "out/tdesktop/out/Telegram/lib_ui/gen/emoji.cpp")
    parser.add_argument("--output", type=Path, default=project / "assets/emoji")
    args = parser.parse_args()
    rows, sections = catalog(args.source)
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "catalog.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8", newline="\r\n")
    (args.output / "sections.tsv").write_text("\n".join(sections) + "\n", encoding="utf-8", newline="\r\n")
    for index in range(1, 9):
        name = f"emoji_{index}.webp"
        shutil.copyfile(project.parent / "Telegram/Resources/emoji" / name, args.output / name)
    for size in range(8, 33):
        spacing_font(size, args.output / f"slots-{size}.ttf")
    print(f"Imported {len(rows)} emoji, {len(sections)} ordered categories, 8 sprites and 25 blank layout fonts.")


if __name__ == "__main__":
    main()
