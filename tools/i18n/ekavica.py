"""Ijekavica (i nekoliko hrvatskih reči) → ekavica, za srpske prevode WaveWM-a.

Pravila su reč po reč (ne slepa zamena slova), da se ne pokvare reči kao „dijalog“ ili „Kijev“.
Koristi ga tools/i18n/extract.py; ručni prevodi iz tabele imaju prednost.
"""
import re

# osnova reči → ekavska osnova (poredi se početak reči, bez obzira na veličinu prvog slova)
STEMS = [
    ("primijen", "primen"), ("promijen", "promen"), ("izmijen", "izmen"), ("zamijen", "zamen"),
    ("podrazumijev", "podrazumev"), ("mijenj", "menj"), ("mijenja", "menja"), ("primjen", "primen"),
    ("promjen", "promen"), ("izmjen", "izmen"), ("zamjen", "zamen"), ("obavješt", "obavešt"),
    ("obavijest", "obavest"), ("obavijes", "obaves"), ("vrijem", "vrem"), ("vremen", "vremen"),
    ("lijev", "lev"), ("ljevor", "levor"), ("ovdje", "ovde"), ("gdje", "gde"), ("mjest", "mest"),
    ("pomjer", "pomer"), ("sljede", "slede"), ("prije", "pre"), ("poslije", "posle"),
    ("svjetl", "svetl"), ("svjet", "svet"), ("vjeruj", "veruj"), ("uopće", "uopšte"), ("uvijek", "uvek"),
    ("cijel", "cel"), ("bijel", "bel"), ("vidje", "vide"), ("željet", "želet"), ("htjet", "htet"),
    ("razumije", "razume"), ("osvježa", "osveža"), ("pjesm", "pesm"), ("dijel", "del"),
    ("snijeg", "sneg"), ("rijeke", "reke"), ("rijeka", "reka"), ("rječ", "reč"), ("riječ", "reč"),
    ("mjesec", "mesec"), ("sjever", "sever"), ("lje", "le"),  # „ljevo“ → „levo“ (samo kao cela osnova, v. ispod)
    ("nedjelj", "nedelj"), ("djec", "dec"), ("vjetar", "vetar"), ("vjetr", "vetr"), ("zamijenj", "zamenj"),
    ("pomiješ", "pomeš"), ("premjest", "premest"), ("premješt", "premešt"), ("osjeć", "oseć"), ("osvjež", "osvež"),
    ("svijetl", "svetl"), ("neprimijen", "neprimen"), ("provjer", "prover"), ("nepovjer", "nepover"), ("povjer", "pover"),
    ("bjež", "bež"), ("primjer", "primer"), ("pobjeg", "pobeg"), ("zahtjev", "zahtev"), ("vrijedn", "vredn"),
    ("korijen", "koren"), ("umjesto", "umesto"), ("sjenk", "senk"), ("sjen", "sen"), ("uspio", "uspeo"),
    ("uspjel", "uspel"), ("uspjeh", "uspeh"), ("neuspjel", "neuspel"), ("htio", "hteo"), ("vidio", "video"),
    ("dvije", "dve"), ("cijen", "cen"), ("smjer", "smer"), ("mjer", "mer"), ("lijep", "lep"), ("tijel", "tel"),
    ("vjerovat", "verovat"), ("djelimič", "delimič"), ("djelov", "delov"), ("bilješ", "beleš"), ("bilježi", "beleži"),
    ("nedjelj", "nedelj"), ("rješ", "reš"), ("riješ", "reš"), ("mjeseč", "meseč"), ("pjesm", "pesm"), ("dijelo", "delo"),
]
# cele reči
WORDS = {
    "obje": "obe", "Obje": "Obe", "ovdje": "ovde", "gdje": "gde", "nigdje": "nigde", "svugdje": "svuda",
    "tipke": "tastere", "tipku": "taster", "tipka": "taster", "tipki": "tastera",
    "dio": "deo", "Dio": "Deo", "lje": None,
    "sljedeće": "sledeće", "sljedećeg": "sledećeg", "sljedeća": "sledeća", "sljedeći": "sledeći",
}
_word = re.compile(r"[A-Za-zČĆŠŽĐčćšžđ]+")
# osnove koje smeju samo kao početak cele reči koja je kratka (da „lje“ ne pokvari „ljeto“… a i ne treba)
_SKIP = {"lje"}


def _case(src: str, repl: str) -> str:
    if src.isupper() and len(src) > 1:
        return repl.upper()
    if src[:1].isupper():
        return repl[:1].upper() + repl[1:]
    return repl


def word(w: str) -> str:
    if w in WORDS:
        return WORDS[w] or w
    low = w.lower()
    for old, new in STEMS:
        if old in _SKIP:
            continue
        if low.startswith(old):
            return _case(w, new + low[len(old):])
    return w


def ekavica(text: str) -> str:
    return _word.sub(lambda m: word(m.group(0)), text)


if __name__ == "__main__":
    for t in ["Primijeni", "Promijenio si postavke", "Izmjene nisu primijenjene", "Gore lijevo", "ovdje",
              "podrazumijevani", "Obavještenja", "Za ljevoruke (zamijeni tipke)", "dijalog", "Kijev",
              "vrijeme Kragujevac", "svjetlinu poslije tastera", "sljedeće prijave", "Mreža, red po red."]:
        print(t, "→", ekavica(t))
