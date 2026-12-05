# Pokreće ga tests/lock_smoke.sh (DISPLAY, LOCK i WM su već tu).
import os, subprocess, sys, time
from Xlib import X, display

LOCK = os.environ["LOCK"]
d = display.Display()
root = d.screen().root
fails = []

def check(ok, what):
    print(("OK   " if ok else "FAIL ") + what)
    if not ok:
        fails.append(what)

def lock_windows():
    d.sync()
    out = []
    for w in root.query_tree().children:
        try:
            if w.get_wm_name() == "wavewm-lock" and w.get_attributes().map_state == X.IsViewable:
                out.append(w)
        except Exception:
            pass
    return out

def top_is_lock():
    kids = [w for w in root.query_tree().children if w.get_attributes().map_state == X.IsViewable]
    try:
        return kids[-1].get_wm_name() == "wavewm-lock"
    except Exception:
        return False

def key(*k):
    subprocess.run(["xdotool", "key", "--delay", "40", *k], check=False)

def wait(cond, t=4.0):
    end = time.time() + t
    while time.time() < end:
        if cond():
            return True
        time.sleep(0.05)
    return cond()

def start(service):
    return subprocess.Popen([LOCK, "--pam-service", service], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)

# 1) pogrešna lozinka: ostaje zaključano
p = start("wavewm-lock-test-deny")
check(wait(lambda: len(lock_windows()) == 1), "prozor za zaključavanje se pojavio")
time.sleep(0.4)
key("a", "b", "c", "Return")
time.sleep(1.0)
check(p.poll() is None, "pogrešna lozinka ne otključava")

# 2) druga instanca odmah izlazi (0) i ne pravi novi prozor
q = start("wavewm-lock-test-permit")
check(q.wait(timeout=5) == 0, "druga instanca izlazi bez greške")
check(len(lock_windows()) == 1, "i dalje samo jedan prozor")

# 3) novi prozor (npr. obavještenje) ne ostaje iznad zaključanog ekrana
w = root.create_window(10, 10, 200, 100, 0, d.screen().root_depth, override_redirect=1)
w.map()
d.sync()
check(wait(top_is_lock, 2.0), "zaključani ekran ostaje na vrhu")
w.destroy()
d.sync()

# 4) prečice WM-a ne rade dok je zaključano
showing = d.intern_atom("_NET_SHOWING_DESKTOP")
key("super+d")
time.sleep(0.4)
prop = root.get_full_property(showing, X.AnyPropertyType)
check(not prop or prop.value[0] == 0, "Win+D ne radi dok je zaključano")
p.kill()
p.wait()
check(wait(lambda: len(lock_windows()) == 0, 2.0), "prozor nestaje kad proces završi")

# 5) tačna lozinka (pam_permit) otključava
p = start("wavewm-lock-test-permit")
check(wait(lambda: len(lock_windows()) == 1), "ponovo zaključano")
time.sleep(0.4)
key("x", "Return")
try:
    rc = p.wait(timeout=5)
except subprocess.TimeoutExpired:
    rc = None
check(rc == 0, "lozinka otključava (izlaz 0)")
check(wait(lambda: len(lock_windows()) == 0, 2.0), "nema prozora nakon otključavanja")

# 6) Enter na praznom polju ne šalje ništa (i ne otključava čak ni sa pam_permit)
p = start("wavewm-lock-test-permit")
wait(lambda: len(lock_windows()) == 1)
time.sleep(0.4)
key("Return")
time.sleep(0.6)
check(p.poll() is None, "prazna lozinka se ne provjerava")
key("Escape", "y", "BackSpace", "z", "Return")
check(p.wait(timeout=5) == 0, "Esc/Backspace pa lozinka otključava")

# 7) tastaturu drži drugi program: nema zaključavanja, izlaz 1
d2 = display.Display()
r2 = d2.screen().root
holder = r2.create_window(0, 0, 10, 10, 0, d2.screen().root_depth, override_redirect=1)
holder.map()
d2.sync()
g = holder.grab_keyboard(False, X.GrabModeAsync, X.GrabModeAsync, X.CurrentTime)
d2.sync()
t0 = time.time()
p = start("wavewm-lock-test-permit")
rc = p.wait(timeout=10)
err = p.stderr.read().decode()
check(g == 0 and rc == 1 and "NOT locked" in err, "bez tastature: ne zaključava, izlaz 1")
check(time.time() - t0 < 6, "odustaje za par sekundi")
check(len(lock_windows()) == 0, "ne ostaje prozor")
d2.ungrab_keyboard(X.CurrentTime)
d2.close()

# 7b) poruka PAM-a (npr. faillock) se prikazuje umjesto „Pogrešna lozinka“
p = start("wavewm-lock-test-msg")
wait(lambda: len(lock_windows()) == 1)
time.sleep(0.4)
key("q", "Return")
time.sleep(1.2)
p.kill()
err = p.stderr.read().decode()
p.wait()
check("PAM message: Nalog je privremeno zaključan" in err, "poruka PAM-a stiže do ekrana")
wait(lambda: len(lock_windows()) == 0, 2.0)

# 8) Win+L kroz WM pokreće zaključavanje (wavewm-lock pored wavewm)
key("super+l")
check(wait(lambda: len(lock_windows()) == 1, 5.0), "Win+L zaključava ekran")
subprocess.run(["pkill", "-x", "wavewm-lock"])
wait(lambda: len(lock_windows()) == 0, 2.0)

if fails:
    print("NEUSPJELO:", fails)
    sys.exit(1)
