# Pokreće ga tests/notify_smoke.sh (DISPLAY, D-Bus sesija, WM i NOTIFY su već tu).
import os, re, subprocess, sys, time
from Xlib import X, display

NOTIFY = os.environ["NOTIFY"]
HOME = os.environ["HOME"]
d = display.Display()
root = d.screen().root
SW, SH = d.screen().width_in_pixels, d.screen().height_in_pixels
fails = []

def check(ok, what):
    print(("OK   " if ok else "FAIL ") + what)
    if not ok:
        fails.append(what)

def cards():
    d.sync()
    out = []
    for w in root.query_tree().children:
        try:
            if w.get_wm_name() == "wavewm-notify" and w.get_attributes().map_state == X.IsViewable:
                g = w.get_geometry()
                t = w.translate_coords(root, 0, 0)
                out.append((w, -t.x, -t.y, g.width, g.height))
        except Exception:
            pass
    return sorted(out, key=lambda c: c[2])

def wait(cond, t=4.0):
    end = time.time() + t
    while time.time() < end:
        if cond():
            return True
        time.sleep(0.05)
    return cond()

def send(*args):
    r = subprocess.run([NOTIFY, "--send", *args], capture_output=True, text=True, timeout=10)
    return int(r.stdout.strip() or "0")

def gdbus(method, *args):
    return subprocess.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.Notifications",
                           "--object-path", "/org/freedesktop/Notifications",
                           "--method", "org.freedesktop.Notifications." + method, *args],
                          capture_output=True, text=True, timeout=10).stdout

def signals():
    try:
        return open(os.path.join(HOME, "signals.log")).read()
    except OSError:
        return ""

def closed(id_, reason):
    return re.search(r"NotificationClosed \(uint32 %d, uint32 %d\)" % (id_, reason), signals()) is not None

def click(x, y, button=1):
    subprocess.run(["xdotool", "mousemove", str(x), str(y), "click", str(button)])

# 0) WM je pokrenuo daemon i on drži ime
check(wait(lambda: "true" in subprocess.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.DBus",
      "--object-path", "/org/freedesktop/DBus", "--method", "org.freedesktop.DBus.NameHasOwner",
      "org.freedesktop.Notifications"], capture_output=True, text=True).stdout, 5.0), "WM pokreće wavewm-notify")
info = gdbus("GetServerInformation")
check("WaveWM" in info and "1.2" in info, "GetServerInformation")
check("actions" in gdbus("GetCapabilities") and "body-markup" in gdbus("GetCapabilities"), "GetCapabilities")
r = subprocess.run([NOTIFY], capture_output=True, text=True, timeout=5)
check(r.returncode == 0, "drugi daemon odmah izlazi (ime je zauzeto)")

# panel dole (dock sa strutom 40 px): obavještenja iskaču tik iznad njega
from Xlib import Xatom
PANEL = 40
dock = root.create_window(0, SH - PANEL, SW, PANEL, 0, d.screen().root_depth)
dock.change_property(d.intern_atom("_NET_WM_WINDOW_TYPE"), Xatom.ATOM, 32, [d.intern_atom("_NET_WM_WINDOW_TYPE_DOCK")])
dock.change_property(d.intern_atom("_NET_WM_STRUT_PARTIAL"), Xatom.CARDINAL, 32, [0, 0, 0, PANEL, 0, 0, 0, 0, 0, 0, 0, SW - 1])
dock.change_property(d.intern_atom("_NET_WM_STRUT"), Xatom.CARDINAL, 32, [0, 0, 0, PANEL])
dock.map()
d.sync()
time.sleep(0.6)

# 1) jedno obavještenje: podrazumevano dole desno, tik iznad panela
subprocess.run(["xdotool", "mousemove", "10", "10"])
a = send("Prvo", "Tekst <b>podebljan</b> & ostalo", "--timeout", "0")
check(a > 0, "Notify vraća broj")
check(wait(lambda: len(cards()) == 1), "kartica se pojavila")
c = cards()[0]
check(abs((c[1] + c[3]) - (SW - 12)) <= 1 and c[2] + c[4] == SH - PANEL - 8,
      "dole desno, 8 px iznad panela: %s" % (c[1:],))

# 2) drugo ide najbliže panelu, prvo se pomjera gore
b = send("Drugo", "--timeout", "0")
check(wait(lambda: len(cards()) == 2), "dvije kartice")
cs = cards()
check(cs[1][2] + cs[1][4] == SH - PANEL - 8 and cs[0][2] + cs[0][4] <= cs[1][2] - 8 + 1, "slažu se jedna iznad druge")
check(cs[0][1] == cs[1][1], "poravnate desno")

# 3) zamjena (replaces_id) ne pravi novu karticu
r_id = send("Drugo izmijenjeno", "duži tekst " * 20, "--replace", str(b), "--timeout", "0")
time.sleep(0.4)
check(r_id == b and len(cards()) == 2, "replaces_id mijenja postojeću")

# 4) CloseNotification → razlog 3
gdbus("CloseNotification", str(a))
check(wait(lambda: len(cards()) == 1), "CloseNotification zatvara")
check(wait(lambda: closed(a, 3), 2.0), "signal NotificationClosed razlog 3")

# 5) ističe samo (razlog 1)
e = send("Kratko", "--timeout", "1000")
check(wait(lambda: len(cards()) == 2), "kratko obavještenje prikazano")
check(wait(lambda: closed(e, 1), 3.5) and len(cards()) == 1, "ističe nakon timeout-a (razlog 1)")

# 6) klik na × zatvara (razlog 2)
w, x, y, cw, ch = cards()[0]
click(x + cw - 14 - 8, y + 18)
check(wait(lambda: closed(b, 2), 2.0) and len(cards()) == 0, "× zatvara (razlog 2)")

# 7) klik na karticu pokreće podrazumevanu akciju; dugme svoju
f = send("Sa akcijom", "klikni", "--action", "default=Otvori", "--action", "reply=Odgovori", "--timeout", "0")
wait(lambda: len(cards()) == 1)
w, x, y, cw, ch = cards()[0]
click(x + 60, y + 40)
check(wait(lambda: "ActionInvoked (uint32 %d, 'default')" % f in signals(), 2.0), "klik → ActionInvoked default")
g = send("Dugme", "tekst", "--action", "reply=Odgovori", "--timeout", "0")
wait(lambda: len(cards()) == 1)
w, x, y, cw, ch = cards()[0]
click(x + cw // 2, y + ch - 14 - 10)
check(wait(lambda: "ActionInvoked (uint32 %d, 'reply')" % g in signals(), 2.0), "dugme → ActionInvoked reply")
check(wait(lambda: len(cards()) == 0, 2.0), "kartica zatvorena poslije akcije")

# 8) miš preko kartice pauzira nestajanje
h = send("Pauza", "--timeout", "1200")
wait(lambda: len(cards()) == 1)
w, x, y, cw, ch = cards()[0]
subprocess.run(["xdotool", "mousemove", str(x + 40), str(y + 30)])
time.sleep(2.2)
check(len(cards()) == 1, "dok je miš preko, ne nestaje")
subprocess.run(["xdotool", "mousemove", "10", "10"])
check(wait(lambda: closed(h, 1), 3.5), "poslije odlaska miša ističe")

# 9) najviše 3 na ekranu, ostala čekaju; podrazumevani timeout iz postavki (3 s)
ids = [send("Red %d" % i, "--timeout", "0") for i in range(5)]
check(wait(lambda: len(cards()) == 3), "max_visible = 3")
gdbus("CloseNotification", str(ids[-1]))
check(wait(lambda: len(cards()) == 3) and len(cards()) == 3, "iz reda dolazi sljedeće")
for i in ids:
    gdbus("CloseNotification", str(i))
check(wait(lambda: len(cards()) == 0), "sve zatvoreno")
k = send("Normalno", "podrazumevano trajanje")
check(wait(lambda: len(cards()) == 1), "prikazano")
time.sleep(2.0)
check(len(cards()) == 1, "još traje (3 s)")
check(wait(lambda: closed(k, 1), 3.0), "ističe po [notifications] timeout")

# 10) kritično ostaje
crit = send("Baterija", "skoro prazna", "--urgency", "critical")
time.sleep(4.0)
check(len(cards()) == 1, "kritično ne ističe samo")
gdbus("CloseNotification", str(crit))
wait(lambda: len(cards()) == 0)

# 11) Ne uznemiravaj (prati izmjenu appearance.toml)
with open(os.path.join(HOME, ".config/wavewm/appearance.toml"), "w") as fp:
    fp.write("[notifications]\ntimeout = 3\nmax_visible = 3\ndnd = true\nposition = \"bottom-left\"\n")
time.sleep(3.0)
n1 = send("Tiho", "--timeout", "0")
time.sleep(0.6)
check(len(cards()) == 0, "DND: obično obavještenje se ne prikazuje")
n2 = send("Hitno", "--urgency", "critical")
check(wait(lambda: len(cards()) == 1), "DND: kritično se prikazuje")
w, x, y, cw, ch = cards()[0]
check(x == 12 and y + ch == SH - PANEL - 8, "pozicija dole lijevo iz postavki: %s" % ((x, y, cw, ch),))
gdbus("CloseNotification", str(n2))

if fails:
    print("NEUSPJELO:", fails)
    sys.exit(1)
