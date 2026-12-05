#!/usr/bin/env python3
"""Izvlači tekst za prevod iz koda i održava po/ kataloge.

    tools/i18n/extract.py                    # po/wavewm.pot + dopuna svih jezika iz po/LINGUAS + nov po/sr.po
    tools/i18n/extract.py --check            # izlaz 1: fali srpski prevod, višak, pogrešne %1/%n/tagovi, zastarelo
    tools/i18n/extract.py --stats            # koliko je prevedeno po jeziku
    tools/i18n/extract.py --init it "Italiano" "nplurals=2; plural=(n != 1);"   # nov jezik (pa dodati u LINGUAS)

Šta se traži (izvorni tekst je engleski):
  QML     qsTr("…")                 qsTr("…", "", n)   → množina (%n)
  C++     tr("…")  wtr("…")  N_("…")  wtrn("…", n)  → množina
          NC_("ctx", "…")  wtrc("ctx", "…")          → sa kontekstom (msgctxt), za kratke oznake
  Rust    tr!("…")  n_!("…")  trn!("…", n)          → množina
  Slint   @tr("…")

Množina: ista engleska rečenica stoji i u msgid i u msgid_plural (engleski tekst se piše tako da važi za
svaki broj, npr. "Open: %n"); jezik ima onoliko oblika koliko kaže `nplurals` u svom zaglavlju.
Zaglavlje svakog kataloga (Language, Plural-Forms, X-Language-Name) se čuva kakvo jeste.
sr@latin.po se piše ručno (ekavica) i mora biti potpun; sr.po se uvek pravi iz njega (tools/i18n/translit.py).
Ostali jezici smeju da kasne: neprevedeno se prikazuje na engleskom, a --check samo javlja procenat.
"""
import os
import re
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.dirname(__file__))
from translit import to_cyrillic  # noqa: E402

PO = os.path.join(ROOT, "po")
LIT = r'"((?:[^"\\]|\\.)*)"'
PATTERNS = {
    ".qml": [(re.compile(r"\bqsTr\(\s*" + LIT + r"\s*(,\s*(?:\"[^\"]*\"|''))?\s*(,)?"), "qml")],
    ".cpp": [(re.compile(r"(?<![\w:])(?:tr|wtr|N_)\(\s*" + LIT), "s"), (re.compile(r"\bwtrn\(\s*" + LIT), "p"),
             (re.compile(r"\b(?:NC_|wtrc)\(\s*" + LIT + r"\s*,\s*" + LIT), "c")],
    ".h": [(re.compile(r"(?<![\w:])(?:tr|wtr|N_)\(\s*" + LIT), "s"), (re.compile(r"\bwtrn\(\s*" + LIT), "p"),
           (re.compile(r"\b(?:NC_|wtrc)\(\s*" + LIT + r"\s*,\s*" + LIT), "c")],
    ".rs": [(re.compile(r"\b(?:tr|n_)!\(\s*" + LIT), "s"), (re.compile(r"\btrn!\(\s*" + LIT), "p")],
    ".slint": [(re.compile(r"@tr\(\s*" + LIT), "s")],
}
CTX = "\x04"                 # ključ unosa sa kontekstom: "ctx\x04msgid" (kao gettext)
SKIP_DIRS = {"target", "build", ".git", "tests", "tools", "po", "wm-i18n"}
HEADER = ('msgid ""\nmsgstr ""\n"Project-Id-Version: WaveWM\\n"\n"Language: {lang}\\n"\n'
          '"MIME-Version: 1.0\\n"\n"Content-Type: text/plain; charset=UTF-8\\n"\n'
          '"Content-Transfer-Encoding: 8bit\\n"\n"Plural-Forms: {plural}\\n"\n{extra}')
POT_PLURAL = "nplurals=2; plural=(n != 1);"
# jezici koji se ne prevode ručno: oznaka → (izvor, pretvaranje)
GENERATED = {"sr": ("sr@latin", to_cyrillic)}
MASTER = "sr@latin"          # mora biti potpun (proverava CI)


def unescape(s):
    return re.sub(r"\\(.)", lambda m: {"n": "\n", "t": "\t"}.get(m.group(1), m.group(1)), s)


def escape(s):
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t")


def linguas():
    out = []
    for line in open(os.path.join(PO, "LINGUAS"), encoding="utf-8"):
        out += line.split("#")[0].split()
    return out


def scan():
    """→ {msgid: {"plural": bool, "refs": [file:line]}} redom pojavljivanja"""
    found = {}
    for top in ("settings", "desktop", "common", "crates"):
        for dirpath, dirs, files in os.walk(os.path.join(ROOT, top)):
            dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
            for name in sorted(files):
                ext = os.path.splitext(name)[1]
                if ext not in PATTERNS:
                    continue
                path = os.path.join(dirpath, name)
                rel = os.path.relpath(path, ROOT)
                text = open(path, encoding="utf-8").read()
                if ext == ".rs" and "#[cfg(test)]" in text:
                    text = text[:text.index("#[cfg(test)]")]
                for rx, kind in PATTERNS[ext]:
                    for m in rx.finditer(text):
                        msg = unescape(m.group(1))
                        if kind == "c":
                            msg = msg + CTX + unescape(m.group(2))
                        if not msg:
                            continue
                        plural = kind == "p" or (kind == "qml" and m.group(3) is not None)
                        line = text.count("\n", 0, m.start()) + 1
                        e = found.setdefault(msg, {"plural": False, "refs": []})
                        e["plural"] |= plural
                        e["refs"].append(f"{rel}:{line}")
    return found


def read_header(path):
    """zaglavlje (prvi unos, do prazne linije) kakvo je u fajlu"""
    head = []
    for raw in open(path, encoding="utf-8"):
        if not raw.strip():
            break
        head.append(raw)
    return "".join(head)


def header_field(header, key):
    m = re.search(r'^"' + re.escape(key) + r':\s*(.*?)\\n"$', header, re.M)
    return m.group(1).strip() if m else None


def nplurals(header):
    m = re.search(r"nplurals\s*=\s*(\d+)", header_field(header, "Plural-Forms") or POT_PLURAL)
    return int(m.group(1))


def parse_po(path):
    """→ {msgid: [msgstr forms]} (bez zaglavlja)"""
    out = {}
    if not os.path.exists(path):
        return out
    cur, field = {}, None

    def flush():
        if "msgid" in cur and cur["msgid"]:
            forms = [cur[k] for k in sorted(k for k in cur if k.startswith("msgstr"))]
            key = cur["msgctxt"] + CTX + cur["msgid"] if cur.get("msgctxt") else cur["msgid"]
            out[key] = forms
        cur.clear()

    for raw in open(path, encoding="utf-8"):
        line = raw.strip()
        if not line or line.startswith("#"):
            if not line:
                flush()
            continue
        m = re.match(r'^(msgctxt|msgid_plural|msgid|msgstr(?:\[\d\])?)\s+"(.*)"$', line)
        if m:
            key = m.group(1)
            if key in ("msgid", "msgctxt") and "msgid" in cur:
                flush()
            key = "msgstr[0]" if key == "msgstr" else key
            cur[key] = unescape(m.group(2))
            field = key
        elif line.startswith('"') and field:
            cur[field] += unescape(line[1:-1])
    flush()
    return out


def render_po(header, entries, found, transform=None):
    n = nplurals(header)
    out = [header]
    for msg, info in found.items():
        out.append("\n")
        for ref in info["refs"][:3]:
            out.append(f"#: {ref}\n")
        ctx, _, text = msg.rpartition(CTX)
        if "%" in text and re.search(r"%[0-9n]", text):
            out.append("#, qt-format\n")
        if ctx:
            out.append(f'msgctxt "{escape(ctx)}"\n')
        out.append(f'msgid "{escape(text)}"\n')
        forms = entries.get(msg, [])
        if transform:
            forms = [transform(x) for x in forms]
        if info["plural"]:
            out.append(f'msgid_plural "{escape(text)}"\n')
            forms = (forms + [""] * n)[:n] if forms else [""] * n
            if forms[0] and not all(forms):
                forms = [x or forms[0] for x in forms]
            for i, s in enumerate(forms):
                out.append(f'msgstr[{i}] "{escape(s)}"\n')
        else:
            out.append(f'msgstr "{escape(forms[0] if forms else "")}"\n')
    return "".join(out)


def pot_header():
    return HEADER.format(lang="", plural=POT_PLURAL, extra="")


def build_all(found):
    """→ {putanja: sadržaj} za .pot i sve kataloge iz LINGUAS"""
    files = {os.path.join(PO, "wavewm.pot"): render_po(pot_header(), {}, found)}
    for lang in linguas():
        path = os.path.join(PO, f"{lang}.po")
        if not os.path.exists(path):
            sys.exit(f"po/{lang}.po ne postoji (napravi ga sa --init {lang} …)")
        if lang in GENERATED:
            src, transform = GENERATED[lang]
            entries = parse_po(os.path.join(PO, f"{src}.po"))
        else:
            entries, transform = parse_po(path), None
        files[path] = render_po(read_header(path), entries, found, transform)
    return files


PLACEHOLDER = re.compile(r"%(\d+|n)")
TAG = re.compile(r"</?([a-zA-Z]+)[^>]*>")


def problems(msg, forms, plural):
    """oznake %1…/%n i HTML tagovi moraju da se slažu sa izvorom (pogrešno poravnat prevod se odmah vidi)"""
    out = []
    msg = msg.rpartition(CTX)[2]
    want = sorted(set(PLACEHOLDER.findall(msg)) - {"n"})
    tags = sorted(TAG.findall(msg))
    for i, f in enumerate(forms):
        if not f:
            continue
        have = sorted(set(PLACEHOLDER.findall(f)) - {"n"})
        if have != want:
            out.append(f"oznake {have} ≠ {want}")
        if plural and "%n" in msg and "%n" not in f and i == len(forms) - 1:
            out.append("poslednji oblik množine nema %n")
        if sorted(TAG.findall(f)) != tags:
            out.append(f"tagovi {sorted(TAG.findall(f))} ≠ {tags}")
    return out


def stats(found):
    rows = []
    for lang in linguas():
        entries = parse_po(os.path.join(PO, f"{lang}.po"))
        done = sum(1 for m in found if any(entries.get(m, [])))
        rows.append((lang, done))
    return rows


def main():
    args = sys.argv[1:]
    os.makedirs(PO, exist_ok=True)
    if args[:1] == ["--init"]:
        if len(args) != 4:
            sys.exit('--init <kod> "<naziv na tom jeziku>" "<Plural-Forms>"')
        code, name, plural = args[1:]
        path = os.path.join(PO, f"{code}.po")
        if os.path.exists(path):
            sys.exit(f"po/{code}.po već postoji")
        header = HEADER.format(lang=code, plural=plural, extra=f'"X-Language-Name: {name}\\n"\n')
        open(path, "w", encoding="utf-8").write(render_po(header, {}, scan()))
        print(f"napravljen po/{code}.po — dodaj '{code}' u po/LINGUAS")
        return

    found = scan()
    files = build_all(found)
    if "--stats" in args:
        for lang, done in stats(found):
            print(f"{lang:10} {done:4}/{len(found)}  {100 * done // max(1, len(found)):3}%")
        return
    if "--check" in args:
        bad = 0
        for path, content in files.items():
            old = open(path, encoding="utf-8").read() if os.path.exists(path) else ""
            if old != content:
                print(f"ZASTARELO: {os.path.relpath(path, ROOT)} (pokreni tools/i18n/extract.py)")
                bad += 1
        for lang in linguas():
            entries = parse_po(os.path.join(PO, f"{lang}.po"))
            for m in entries:
                if m not in found:
                    print(f"VIŠAK [{lang}]:", m)
                    bad += 1
            for m, info in found.items():
                for p in problems(m, entries.get(m, []), info["plural"]):
                    print(f"GREŠKA [{lang}] {m!r}: {p}")
                    bad += 1
        master = parse_po(os.path.join(PO, f"{MASTER}.po"))
        missing = [m for m in found if not any(master.get(m, []))]
        for m in missing:
            print(f"NEMA PREVODA [{MASTER}]:", m)
        partial = [f"{lang} {100 * done // max(1, len(found))}%" for lang, done in stats(found) if done < len(found)]
        print(f"{len(found)} tekstova, {len(missing)} bez srpskog prevoda, {bad} grešaka"
              + (f"; nepotpuno: {', '.join(partial)}" if partial else ""))
        sys.exit(1 if missing or bad else 0)
    for path, content in files.items():
        open(path, "w", encoding="utf-8").write(content)
    for lang, done in stats(found):
        if done < len(found):
            print(f"  {lang}: {len(found) - done} bez prevoda")
    print(f"{len(found)} tekstova u {len(files) - 1} kataloga")


if __name__ == "__main__":
    main()
