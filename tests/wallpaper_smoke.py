# Pokreće ga tests/wallpaper_smoke.sh (WM već radi, HOME je privremen).
import os, subprocess, tempfile, time
from PIL import Image
from Xlib import X, display, Xatom, error

d = display.Display(); s = d.screen(); root = s.root
A = lambda n: d.intern_atom(n)
W, H = s.width_in_pixels, s.height_in_pixels
TWO = os.environ.get("WP_MONITORS") == "2"
BIN = os.environ["WAVEWM_BIN_ABS"]
CFG = os.path.expanduser("~/.config/wavewm/appearance.toml")
results = []
def check(name, ok, info=""):
    results.append((name, ok)); print(("PASS " if ok else "FAIL ") + name, info, flush=True)

# slike: crvena (velika fotografija), zelena, plava, i jedna pokvarena
wp = tempfile.mkdtemp(prefix="lwm-wp-")
os.makedirs(f"{wp}/Priroda/Planine"); os.makedirs(f"{wp}/Grad"); os.makedirs(f"{wp}/Lose")
RED, GREEN, BLUE = (200, 30, 30), (30, 200, 30), (30, 30, 200)
Image.new("RGB", (4000, 3000), RED).save(f"{wp}/Priroda/crvena.jpg", quality=95)
Image.new("RGB", (1600, 900), GREEN).save(f"{wp}/Priroda/Planine/zelena.png")
Image.new("RGB", (800, 600), BLUE).save(f"{wp}/Grad/plava.webp", lossless=True)
open(f"{wp}/Lose/pokvarena.jpg", "wb").write(b"ovo nije slika")

def pixmap():
    p = root.get_full_property(A("_XROOTPMAP_ID"), Xatom.PIXMAP)
    return p.value[0] if p and len(p.value) else 0
def esetroot():
    p = root.get_full_property(A("ESETROOT_PMAP_ID"), Xatom.PIXMAP)
    return p.value[0] if p and len(p.value) else 0
def color(x, y, pm=None):
    px = d.create_resource_object("pixmap", pm or pixmap())
    b = px.get_image(x, y, 1, 1, X.ZPixmap, 0xffffffff).data
    return (b[2], b[1], b[0])
def near(c, want, tol=12):
    return all(abs(a - b) <= tol for a, b in zip(c, want))
def write(text):
    open(CFG, "w").write(text)
def reload():
    root.change_property(A("_WAVEWM_RELOAD"), Xatom.CARDINAL, 32, [int(time.time() * 1000) & 0xffffffff]); d.sync()
def wait_change(old, timeout=25):
    end = time.time() + timeout
    while time.time() < end:
        if pixmap() not in (0, old): time.sleep(0.2); return True
        time.sleep(0.2)
    return False
def cli(*a):
    return subprocess.run([BIN, "--wallpaper", *a], capture_output=True, text=True)
L, R = (W // 4, H // 2), (3 * W // 4, H // 2)        # sredina levog/desnog monitora (ili ekrana)

# 1) jedna slika, fill
p0 = pixmap()
write(f'[wallpaper]\npath = "{wp}/Priroda/crvena.jpg"\nmode = "fill"\n'); reload()
check("jedna slika: WM postavlja pozadinu (bez feh-a)", wait_change(p0), hex(pixmap()))
check("… _XROOTPMAP_ID = ESETROOT_PMAP_ID (picom, prozirni terminali)", pixmap() == esetroot() != 0)
check("… boja slike na ekranu", near(color(*L), RED) and near(color(*R), RED), f"{color(*L)} {color(*R)}")

# 2) max + boja ispod: trake gore/dole; stari pixmap je oslobođen
p1 = pixmap()
write(f'[wallpaper]\npath = "{wp}/Grad/plava.webp"\nmode = "max"\ncolor = "#102030"\n'); reload()
check("način max: nova slika", wait_change(p1))
check("… slika u sredini", near(color(*L), BLUE), str(color(*L)))
check("… boja ispod iznad slike (trake)", near(color(L[0], 2), (16, 32, 48)), str(color(L[0], 2)))
try:
    d.create_resource_object("pixmap", p1).get_geometry(); freed = False
except error.XError:
    freed = True
check("… stari pixmap je oslobođen (nema curenja memorije X servera)", freed)

# 3) folder, kategorija, redom; next; reload ne menja sliku
p2 = pixmap()
write(f'[wallpaper]\nsource = "folder"\nfolders = ["{wp}"]\ncategory = "{wp}/Priroda"\norder = "sequential"\nmode = "fill"\n'); reload()
check("folder, kategorija Priroda, redom: prva slika (crvena)", wait_change(p2) and near(color(*L), RED), str(color(*L)))
cur = cli("current").stdout.strip()
check("--wallpaper current", cur.endswith("Priroda/crvena.jpg"), cur)
p3 = pixmap(); cli("next")
check("--wallpaper next: sledeća u kategoriji (zelena, iz podfoldera)", wait_change(p3) and near(color(*L), GREEN), str(color(*L)))
p4 = pixmap(); cli("next")
check("… pa ukrug ponovo prva (crvena)", wait_change(p4) and near(color(*L), RED), str(color(*L)))
p5 = pixmap(); reload(); time.sleep(3)
check("reload bez izmena ne menja sliku", pixmap() == p5 and near(color(*L), RED))
# BUG-015: slika izabrana u postavkama (klik u galeriji + Primeni = `--wallpaper set`)
p5b = pixmap(); r = cli("set", f"{wp}/Priroda/Planine/zelena.png")
check("--wallpaper set: izabrana slika odmah (zelena)", r.returncode == 0 and wait_change(p5b) and near(color(*L), GREEN), r.stderr.strip())
p5c = pixmap(); cli("next")
check("… slajd-šou nastavlja od nje (sledeća je opet crvena)", wait_change(p5c) and near(color(*L), RED), str(color(*L)))
r = cli("set", f"{wp}/Grad/plava.webp")
check("--wallpaper set: slika van izabrane kategorije se odbija", r.returncode == 1 and "not in the chosen" in r.stderr, r.stderr.strip())
r = cli("set", "/nema/slike.jpg")
check("--wallpaper set: nepostojeća slika se odbija", r.returncode == 1, r.stderr.strip())
lst = cli("list").stdout
check("--wallpaper list: kategorije sa brojem slika",
      all(x in lst for x in ("Priroda / Planine", "Grad", "Lose")) and "    4  " in lst and "    2  " in lst, lst.replace("\n", " | ")[:200])

# 4) različita slika po monitoru
if TWO:
    p6 = pixmap()
    write(f'[wallpaper]\nsource = "folder"\nfolders = ["{wp}/Grad", "{wp}/Priroda"]\norder = "sequential"\nper_monitor = true\nmode = "fill"\n'); reload()
    ok = wait_change(p6)
    check("po monitoru: levi plava, desni crvena", ok and near(color(*L), BLUE) and near(color(*R), RED), f"{color(*L)} {color(*R)}")
    p7 = pixmap(); cli("next")
    check("… next: oba monitora dalje (zelena, plava)", wait_change(p7) and near(color(*L), GREEN) and near(color(*R), BLUE),
          f"{color(*L)} {color(*R)}")
    # monitor iskopčan (kao u multimonitor testu: monitor nestaje i ekran se smanjuje)
    p8 = pixmap()
    subprocess.run(["xrandr", "--delmonitor", "right"], capture_output=True)
    subprocess.run(["xrandr", "--fb", "1000x800"], capture_output=True)
    check("promena monitora: pozadina se ponovo iscrta", wait_change(p8))
    g = d.create_resource_object("pixmap", pixmap()).get_geometry()
    check("… za novu veličinu ekrana, sa istom slikom na preostalom monitoru",
          (g.width, g.height) == (1000, 800) and near(color(500, 400), GREEN), f"{g.width}x{g.height} {color(500, 400)}")
    subprocess.run(["xrandr", "--fb", "2000x800"], capture_output=True)
    subprocess.run(["xrandr", "--setmonitor", "right", "1000/264x800/211+1000+0", "none"], capture_output=True)
    time.sleep(1)
else:
    print("SKIP po monitoru: treba Xorg dummy (root)")

# 5) slajd-šou: nasumično, na svaki „minut“ (u testu 1 s)
p9 = pixmap()
write(f'[wallpaper]\nsource = "folder"\nfolders = ["{wp}/Grad", "{wp}/Priroda"]\norder = "random"\ninterval = 1\nmode = "fill"\n'); reload()
wait_change(p9)
# boja iz istog pixmapa koji se čeka (nasumični izbor izbegava samo trenutnu sliku, a otkucaj može stići između)
pa = pixmap(); first = color(*L, pa)
changed = wait_change(pa, 30)
check("slajd-šou: slika se sama menja posle intervala", changed)
check("… nasumično, ali ne ista kao prethodna", changed and not near(color(*L), first), f"{first} → {color(*L)}")
# isključi slajd-šou: stara nit staje
write(f'[wallpaper]\npath = "{wp}/Grad/plava.webp"\nmode = "fill"\n'); reload()
wait_change(pixmap()); time.sleep(1); pb = pixmap(); time.sleep(4)
check("posle promene postavki stari slajd-šou staje", pixmap() == pb and near(color(*L), BLUE))

# 5b) isključen folder (folders_off): ostaje na listi, ali se iz njega ne bira — samo plava iz Grad
pd = pixmap()
write(f'[wallpaper]\nsource = "folder"\nfolders = ["{wp}/Grad", "{wp}/Priroda"]\nfolders_off = ["{wp}/Priroda/"]\norder = "sequential"\nmode = "fill"\n'); reload()
wait_change(pd); ok = near(color(*L), BLUE)
for _ in range(2):
    pe = pixmap(); cli("next"); time.sleep(1.5); ok = ok and near(color(*L), BLUE)
check("folders_off: slike iz isključenog foldera se ne biraju", ok, str(color(*L)))

# 6) pokvarena slika / prazan folder: WM ne pada, pozadina ostaje
pc = pixmap()
write(f'[wallpaper]\npath = "{wp}/Lose/pokvarena.jpg"\n'); reload(); time.sleep(3)
check("pokvarena slika: pozadina ostaje kakva je bila", pixmap() == pc)
write(f'[wallpaper]\nsource = "folder"\nfolders = ["{wp}/Lose", "/nema/foldera"]\n'); reload(); time.sleep(3)
check("folder bez ispravnih slika: pozadina ostaje", pixmap() == pc)
write('[wallpaper]\npath = ""\n'); reload(); time.sleep(1)
check("bez pozadine u postavkama WM ne dira root", pixmap() == pc)

bad = [n for n, ok in results if not ok]
print(f"REZULTAT: {len(bad)} neuspelih od {len(results)}", bad if bad else "")
