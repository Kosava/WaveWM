# Pokreće ga tests/screen_smoke.sh (WM radi, „minut“ = 1 s, lažni wavewm-lock u $T).
import os, subprocess, time
from Xlib import X, display, Xatom
from Xlib.ext import screensaver

T = os.environ["T"]
CFG = os.path.expanduser("~/.config/wavewm/appearance.toml")
SAVER_LOG = f"{T}/saver.log"
LOCK_LOG = f"{T}/lock.log"
d = display.Display(); s = d.screen(); root = s.root
A = lambda n: d.intern_atom(n)
results = []
def check(name, ok, info=""):
    results.append((name, ok)); print(("PASS " if ok else "FAIL ") + name, info, flush=True)

# lažni čuvar ekrana: upiše svoj PID i čeka da ga WM ugasi
saver = f"{T}/cuvar.sh"
open(saver, "w").write(f'#!/bin/sh\necho $$ >> "{SAVER_LOG}"\nexec sleep 600\n')
os.chmod(saver, 0o755)

def write(text):
    open(CFG, "w").write(text)
    root.change_property(A("_WAVEWM_RELOAD"), Xatom.CARDINAL, 32, [int(time.time() * 1000) & 0xffffffff]); d.sync()
    time.sleep(0.8)
def xset_timeout():
    out = subprocess.run(["xset", "q"], capture_output=True, text=True).stdout
    for l in out.splitlines():
        if "timeout:" in l: return int(l.split("timeout:")[1].split()[0])
    return None
def lines(p):
    try: return [l for l in open(p).read().split() if l]
    except FileNotFoundError: return []
def alive(pid):
    try:
        os.kill(int(pid), 0)
        st = open(f"/proc/{pid}/stat").read().split()[2]
        return st != "Z"
    except (OSError, ValueError): return False
def saver_running():
    return any(alive(p) for p in lines(SAVER_LOG))
def move():
    subprocess.run(["xdotool", "mousemove_relative", "--", "7", "3"]); time.sleep(0.6)
def wait(cond, timeout):
    end = time.time() + timeout
    while time.time() < end:
        if cond(): return True
        time.sleep(0.1)
    return cond()

# 1) tajmeri X servera
write('[screen]\nblank_after = 3\n')
check("gašenje ekrana: X tajmer = blank_after (3 „minuta“ = 3 s)", wait(lambda: xset_timeout() == 3, 3), str(xset_timeout()))
write('[screen]\nblank_after = 0\n')
check("blank_after = 0: ekran se ne gasi", wait(lambda: xset_timeout() == 0, 3), str(xset_timeout()))

# 2) čuvar ekrana posle neaktivnosti, gasi se na pokret
write(f'[screen]\nblank_after = 0\nsaver_command = "{saver}"\nsaver_after = 1\n')
move()
check("čuvar ekrana se pokreće posle saver_after", wait(saver_running, 4), str(lines(SAVER_LOG)))
move()
check("… i gasi na prvi pokret miša", wait(lambda: not saver_running(), 3))
n = len(lines(SAVER_LOG)); time.sleep(0.4); move()
check("… i ponovo posle nove neaktivnosti", wait(lambda: len(lines(SAVER_LOG)) > n and saver_running(), 4))
move()

# 3) zaključavanje posle neaktivnosti (jednom po periodu)
write(f'[screen]\nblank_after = 0\nlock_after = 2\n')
move(); before = len(lines(LOCK_LOG))
check("zaključavanje posle lock_after", wait(lambda: len(lines(LOCK_LOG)) > before, 5), str(lines(LOCK_LOG)))
time.sleep(4)        # lažni lock radi 3 s; brojač i dalje raste, ali u istom periodu nema drugog zaključavanja
check("… samo jednom dok nema pokreta", len(lines(LOCK_LOG)) == before + 1, str(lines(LOCK_LOG)))

# 4) prozor preko celog ekrana (video, igra): ništa se ne dešava
write(f'[screen]\nblank_after = 0\nlock_after = 2\nsaver_command = "{saver}"\nsaver_after = 1\n')
w = root.create_window(0, 0, 400, 300, 0, s.root_depth, X.InputOutput, background_pixel=s.black_pixel)
w.set_wm_name("video"); w.change_property(A("_NET_WM_STATE"), Xatom.ATOM, 32, [A("_NET_WM_STATE_FULLSCREEN")])
w.map(); d.sync(); time.sleep(0.8); move()
l0, s0 = len(lines(LOCK_LOG)), len(lines(SAVER_LOG))
time.sleep(4)
check("fullscreen prozor: nema čuvara ni zaključavanja", len(lines(LOCK_LOG)) == l0 and len(lines(SAVER_LOG)) == s0,
      f"lock {lines(LOCK_LOG)} saver {lines(SAVER_LOG)}")
idle = screensaver.query_info(root).idle
check("… brojač neaktivnosti se resetuje (i DPMS/X tajmer)", idle < 1500, f"{idle} ms")
w.destroy(); d.sync(); time.sleep(0.5)
# isključeno: video ne sprečava
write(f'[screen]\nblank_after = 0\nsaver_command = "{saver}"\nsaver_after = 1\ninhibit_fullscreen = false\n')
w = root.create_window(0, 0, 400, 300, 0, s.root_depth, X.InputOutput, background_pixel=s.black_pixel)
w.change_property(A("_NET_WM_STATE"), Xatom.ATOM, 32, [A("_NET_WM_STATE_FULLSCREEN")]); w.map(); d.sync(); move()
s1 = len(lines(SAVER_LOG))
check("inhibit_fullscreen = false: čuvar radi i preko videa", wait(lambda: len(lines(SAVER_LOG)) > s1, 4))
w.destroy(); d.sync(); move()

# 5) org.freedesktop.ScreenSaver Inhibit (Firefox, VLC…) preko wavewm-notify
write(f'[screen]\nblank_after = 0\nsaver_command = "{saver}"\nsaver_after = 1\n')
GI = os.environ["GIPY"]
client = subprocess.Popen([GI, "-c", """
import sys, time
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
for _ in range(50):
    try:
        r = bus.call_sync("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver",
                          "Inhibit", GLib.Variant("(ss)", ("firefox", "video")), GLib.VariantType("(u)"), 0, 2000, None)
        break
    except Exception:
        time.sleep(0.2)
print(r.unpack()[0], flush=True)
sys.stdin.readline()                       # čeka komandu „pusti“
bus.call_sync("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver", "org.freedesktop.ScreenSaver",
              "UnInhibit", GLib.Variant("(u)", (r.unpack()[0],)), None, 0, 2000, None)
print("ok", flush=True)
time.sleep(30)
"""], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
cookie = client.stdout.readline().strip()
check("D-Bus Inhibit: program dobija kolačić", cookie.isdigit() and int(cookie) > 0, cookie)
move(); s2 = len(lines(SAVER_LOG)); time.sleep(3.5)
check("… dok važi Inhibit, čuvar se ne pokreće", len(lines(SAVER_LOG)) == s2, str(lines(SAVER_LOG)))
client.stdin.write("pusti\n"); client.stdin.flush(); client.stdout.readline()
check("… posle UnInhibit opet normalno", wait(lambda: len(lines(SAVER_LOG)) > s2, 4))
client.kill(); move()
# program koji padne usred Inhibit-a: zahtev nestaje sam
crash = subprocess.Popen([GI, "-c", """
import time
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
bus.call_sync("org.freedesktop.ScreenSaver", "/ScreenSaver", "org.freedesktop.ScreenSaver",
              "Inhibit", GLib.Variant("(ss)", ("vlc", "video")), GLib.VariantType("(u)"), 0, 2000, None)
print("ok", flush=True)
time.sleep(60)
"""], stdout=subprocess.PIPE, text=True)
crash.stdout.readline(); move(); s3 = len(lines(SAVER_LOG)); time.sleep(2.5)
check("Inhibit i na putanji /ScreenSaver", len(lines(SAVER_LOG)) == s3)
crash.kill(); crash.wait()
check("program pao bez UnInhibit: zahtev se briše sam", wait(lambda: len(lines(SAVER_LOG)) > s3, 5))
move()

# 6) „Probaj“ iz postavki: odmah, i gasi se na pokret
write(f'[screen]\nblank_after = 0\nsaver_command = "{saver}"\nsaver_after = 0\n')
s4 = len(lines(SAVER_LOG))
subprocess.run([f"{T}/wavewm", "--screen", "saver"])
check("wavewm --screen saver: čuvar odmah (i bez saver_after)", wait(lambda: len(lines(SAVER_LOG)) > s4 and saver_running(), 3))
move()
check("… gasi se na pokret", wait(lambda: not saver_running(), 3))

# 7) Win+L sa blank_on_lock: zaključaj pa ugasi ekran
write('[screen]\nblank_after = 0\nblank_on_lock = true\n')
l1 = len(lines(LOCK_LOG))
subprocess.run(["xdotool", "key", "super+l"])
check("Win+L pokreće zaključavanje", wait(lambda: len(lines(LOCK_LOG)) > l1, 3))
def saver_on():
    return screensaver.query_info(root).state == screensaver.StateOn
check("… i gasi ekran (bez DPMS-a: X screensaver)", wait(saver_on, 4))
move()
out = subprocess.run([f"{T}/wavewm", "--screen", "status"], capture_output=True, text=True).stdout
check("wavewm --screen status", "blank:" in out and "idle:" in out, out.replace("\n", " | "))

bad = [n for n, ok in results if not ok]
print(f"REZULTAT: {len(bad)} neuspelih od {len(results)}", bad if bad else "")
raise SystemExit(1 if bad else 0)
