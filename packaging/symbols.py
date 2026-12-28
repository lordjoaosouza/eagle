#!/usr/bin/env python3
import json
import pathlib
import plistlib
import re
import shutil

LABELS = {
    "apple": "Mac",
    "ubuntu": "Ubuntu",
    "arch": "Arch Linux",
    "debian": "Debian",
    "fedora": "Fedora",
    "linux": "Linux",
    "mint": "Linux Mint",
    "manjaro": "Manjaro",
    "opensuse": "openSUSE",
    "popos": "Pop!_OS",
    "nixos": "NixOS",
}
LOGOS = pathlib.Path("assets/os")
CATALOG = pathlib.Path("packaging/Symbols.xcassets")
INFO_PLIST = pathlib.Path("packaging/Info.plist")
CATALOG_INFO = {"info": {"author": "xcode", "version": 1}}

LOGO_SIDE = 24
SIZES = {"S": (696, 82), "M": (1126, 104), "L": (1556, 132)}
CAP_HEIGHT = 70.459
LEFT = 1400
MARGIN = 8
GUIDE_ABOVE, GUIDE_BELOW = 95.28, 24.12

COMMAND = re.compile(r"([MmLlHhVvCcSsQqTtAaZz])([^MmLlHhVvCcSsQqTtAaZz]*)")
NUMBER = re.compile(r"[\s,]*([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)")
ARC_FLAG = re.compile(r"[\s,]*([01])")
ARGUMENTS = {"m": 2, "l": 2, "h": 1, "v": 1, "c": 6, "s": 4, "q": 4, "t": 2, "a": 7, "z": 0}


def numbers(kind, text):
    values, at = [], 0
    while text[at:].strip(" ,\n"):
        is_flag = kind == "a" and len(values) % 7 in (3, 4)
        match = (ARC_FLAG if is_flag else NUMBER).match(text, at)
        values.append(float(match.group(1)))
        at = match.end()
    return values


def scaled(kind, values, scale):
    if kind != "a":
        return [value * scale for value in values]
    rx, ry, rotation, large, sweep, x, y = values
    return [rx * scale, ry * scale, rotation, large, sweep, x * scale, y * scale]


def moved(kind, values, dx, dy):
    if kind == "a":
        return [*values[:5], values[5] + dx, values[6] + dy]
    if kind == "v":
        return [values[0] + dy]
    return [value + (dy if i % 2 else dx) for i, value in enumerate(values)]


def text_of(value):
    return f"{value:.4f}".rstrip("0").rstrip(".")


def placed(path, scale, dx, dy):
    out = []
    for command, text in COMMAND.findall(path):
        kind = command.lower()
        values = numbers(kind, text)
        count = ARGUMENTS[kind]
        for start in range(0, max(len(values), 1), count or 1):
            part = scaled(kind, values[start : start + count], scale) if count else []
            if command.isupper() or not out:
                part = moved(kind, part, dx, dy) if part else []
            is_line_after_move = kind == "m" and start > 0
            name = {"M": "L", "m": "l"}[command] if is_line_after_move else command
            out.append(name + " ".join(map(text_of, part)))
    return "".join(out)


def guide(name, color, x, y):
    return (
        f'<line id="{name}" style="fill:none;stroke:{color};stroke-width:0.5"'
        f' x1="{x[0]}" x2="{x[1]}" y1="{y[0]:.3f}" y2="{y[1]:.3f}"/>'
    )


def guides(size, baseline, side):
    for name, y in (("Baseline", baseline), ("Capline", baseline - CAP_HEIGHT)):
        yield guide(f"{name}-{size}", "#27AAE1", (263, 3036), (y, y))
    for name, x in (("left", LEFT - MARGIN), ("right", LEFT + side + MARGIN)):
        yield guide(
            f"{name}-margin-Regular-{size}",
            "#00AEEF",
            (f"{x:.3f}", f"{x:.3f}"),
            (baseline - GUIDE_ABOVE, baseline + GUIDE_BELOW),
        )


def symbol(size, baseline, side, path):
    top = baseline - CAP_HEIGHT / 2 - side / 2
    return (
        f'<g id="Regular-{size}">'
        '<path class="monochrome-0 multicolor-0:tintColor hierarchical-0:primary"'
        f' d="{placed(path, side / LOGO_SIDE, LEFT, top)}"/></g>'
    )


def template(path):
    return "\n".join([
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<svg version="1.1" xmlns="http://www.w3.org/2000/svg" width="3300" height="2200">',
        '<g id="Notes">',
        '<rect height="2200" id="artboard" style="fill:white;opacity:1" width="3300" x="0" y="0"/>',
        '<text id="template-version" style="stroke:none;fill:black;font-family:sans-serif;'
        'font-size:13;text-anchor:end;" transform="matrix(1 0 0 1 3036 1933)">Template v.3.0</text>',
        "</g>",
        '<g id="Guides">',
        *(line for size, place in SIZES.items() for line in guides(size, *place)),
        "</g>",
        '<g id="Symbols">',
        *(symbol(size, *place, path) for size, place in SIZES.items()),
        "</g>",
        "</svg>",
        "",
    ])


def write_json(path, content):
    path.write_text(json.dumps(content, indent=2) + "\n")


def write_symbol(key):
    logo = (LOGOS / f"{key}.svg").read_text()
    path = re.search(r'<path[^>]* d="([^"]+)"', logo).group(1)
    folder = CATALOG / f"os.{key}.symbolset"
    folder.mkdir(parents=True)
    (folder / f"{key}.svg").write_text(template(path))
    symbols = [{"filename": f"{key}.svg", "idiom": "universal"}]
    write_json(folder / "Contents.json", CATALOG_INFO | {"symbols": symbols})


def exported_type(key, label):
    return {
        "UTTypeIdentifier": f"dev.eagle.computer.{key}",
        "UTTypeDescription": label,
        "UTTypeConformsTo": ["public.computer"],
        "UTTypeIcons": {"UTTypeIconFile": f"{key}.icns", "UTTypeSymbolName": f"os.{key}"},
        "UTTypeTagSpecification": {"com.apple.device-model-code": [f"Eagle-{key}"]},
    }


def main():
    shutil.rmtree(CATALOG, ignore_errors=True)
    for key in LABELS:
        write_symbol(key)
    write_json(CATALOG / "Contents.json", CATALOG_INFO)
    info = plistlib.loads(INFO_PLIST.read_bytes())
    info["UTExportedTypeDeclarations"] = [exported_type(*item) for item in LABELS.items()]
    INFO_PLIST.write_bytes(plistlib.dumps(info, sort_keys=False))


if __name__ == "__main__":
    main()
