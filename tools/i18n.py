#!/usr/bin/env python3
"""Texts of the interface and their translations.

The code carries every text in Spanish and English: t("es", "en"), or a pair of strings that ends up in t().
The other languages are in crates/core/data/lang/<code>.tsv, one line per text: English, tab, translation.
A line break inside a text is written \\n.

  python3 tools/i18n.py            what each language is missing, and what it has that is no longer used
  python3 tools/i18n.py --list     every text: English, tab, Spanish, tab, where it is
"""
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LANG = ROOT / "crates/core/data/lang"
STR = r'"((?:[^"\\]|\\.)*)"'
GAP = r"\s*,\s*"
PAIR = STR + GAP + STR
# calls whose first two strings are the pair, and those where it comes after an identifier
FIRST = r"\b(?:t|row|tr|sk|g|supply|hint)\(\s*" + PAIR
AFTER = r"\b(?:\.num|\.par|[A-Za-z_][\w:]*)\(\s*(?:[A-Za-z_]+\s*,\s*)?" + STR + GAP + PAIR
TUPLE = r"\(\s*" + PAIR + r"\s*,?\s*\)"


# pairs that are data for the code, not texts
CODES = re.compile(
    r"[>~]?[A-Z]{1,3}\d{0,2}( [~A-Z0-9]+)?|~\d+ P\w+|PD\d.*|IO\d+|NQ\d|TIMER\d_|TCCR\w+|STM32F\d|ATmega\d+|stm32f4xx|Servo\.h|CONFIG_\w+|__\w+__|hPa|Componentes|Microcontroladores|tira|DIN|SDA|SCL|VCC|VDD|VSS|GND|COM"
    r"|tau|wn|ki|lo|hi|den|duty|vmax|pw|esr|rad/s| Did"
)


def unescape(s):
    s = re.sub(r"\\\n\s*", "", s)
    s = re.sub(r"\\u\{([0-9a-fA-F]+)\}", lambda m: chr(int(m[1], 16)), s)
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m[1], m[1]), s)


# an example names itself in Spanish and then in English: ("name", "note"), ("name", "note")
EXAMPLE = r"\(\s*" + PAIR + r"\s*,?\s*\)\s*,\s*\(\s*" + PAIR + r"\s*,?\s*\)"
FOUR = r"\(\s*" + GAP.join([STR] * 6) + r"\s*,?\s*\)"


def rust_pairs(name, s):
    # no comments, no tests: neither is shown to anyone
    s = re.sub(r"^\s*//.*$", "", s, flags=re.M)
    s = s.split("#[cfg(test)]")[0]
    for m in re.finditer(FIRST, s):
        yield m[1], m[2]
    if name.startswith("examples"):
        for m in re.finditer(EXAMPLE, s):
            yield m[1], m[3]
            yield m[2], m[4]
        return
    for m in re.finditer(AFTER, s):
        yield m[2], m[3]
    for m in re.finditer(TUPLE, s):
        yield m[1], m[2]
    if name == "tour.rs":
        for m in re.finditer(FOUR, s):
            yield m[3], m[4]
            yield m[5], m[6]


def entries(name):
    for e in (ROOT / "crates/editor/data" / name).read_text().split("@")[1:]:
        head, *lines = e.strip("\n").split("\n")
        yield head.strip(), [x.strip() for x in lines if x.strip()]


def texts():
    """{English: (Spanish, file)} in the order they appear."""
    out = {}

    def add(es, en, where):
        es, en = unescape(es), unescape(en)
        # numbers, symbols and pin names read the same everywhere
        code = es != en and CODES.fullmatch(en) and not re.search(r"[áéíóúñ ]|^[A-Z]{2,5}$|^sí$", es)
        if re.search(r"\bself\.|;\n|mV/°C", en):
            return
        if en and re.search(r"[A-Za-z]{2}", en) and not code and where != "core/src/real.rs":
            out.setdefault(en, (es, where))

    for f in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        for es, en in rust_pairs(f.name, f.read_text()):
            add(es, en, str(f.relative_to(ROOT / "crates")))
    for e in json.loads((ROOT / "crates/core/data/examples.json").read_text()):
        for k in (0, 1):
            add(e["es"][k], e["en"][k], "examples")
    for _, l in entries("parts.txt"):
        add(l[0], l[1], "parts.txt")
    for _, l in entries("examples.txt"):
        add(l[0], l[2], "examples.txt")
        add(l[1], l[3], "examples.txt")
    for head, l in entries("ideas.txt"):
        es, en = head.split(" | ")
        add(es, en, "ideas.txt")
        add(l[0], l[2], "ideas.txt")
        add(l[1], l[3], "ideas.txt")
    return out


def catalog(path):
    out = {}
    for n, l in enumerate(path.read_text().splitlines(), 1):
        if not l or (l.startswith("#") and "\t" not in l):
            continue
        k, tab, v = l.partition("\t")
        if not tab or not v:
            sys.exit(f"{path.name}:{n}: expected English, a tab and the translation")
        out[k.replace("\\n", "\n")] = v.replace("\\n", "\n")
    return out


def main():
    all_ = texts()
    if "--list" in sys.argv:
        for en, (es, where) in all_.items():
            print(en.replace("\n", "\\n"), es.replace("\n", "\\n"), where, sep="\t")
        return
    bad = False
    for f in sorted(LANG.glob("*.tsv")):
        c = catalog(f)
        miss, old = [k for k in all_ if k not in c], [k for k in c if k not in all_]
        print(f"{f.stem}: {len(c)} texts, {len(miss)} missing, {len(old)} not in the code")
        for k in miss[:20]:
            print("  missing:", k)
        for k in old[:20]:
            print("  unused:", k)
        bad |= bool(miss)
    sys.exit(bad)


if __name__ == "__main__":
    main()
