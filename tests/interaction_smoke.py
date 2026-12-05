# Smoke test: (1) sintetički ConfigureNotify sa root koordinatama (ICCCM 4.1.5; Qt po njemu računa
# globalnu poziciju za startSystemMove), (2) Alt+Tab radi i dok je tipka miša držana (drag&drop),
# (3) FocusOut sa Grab modom (Qt popup meniji) ne gasi "fokusiran" izgled prozora.
# Pokreće se preko tests/interaction_smoke.sh (WM pod Xvfb-om). Treba python-xlib i xdotool.
import subprocess, time
from Xlib import X, display, Xatom
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)
def xdo(*a): subprocess.run(["xdotool", *map(str, a)], check=True)

def mk(title, x=100, y=100):
    w = root.create_window(x, y, 300, 200, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                           background_pixel=0xffffff, event_mask=X.StructureNotifyMask)
    w.set_wm_name(title); w.set_wm_class(title.lower(), title)
    w.map(); d.sync(); time.sleep(0.5)
    return w

def configure_events(win):
    out = []
    while d.pending_events():
        ev = d.next_event()
        if ev.type == X.ConfigureNotify and ev.window.id == win.id:
            out.append((ev.x, ev.y, ev.send_event))
    return out

# ── 1) sintetički ConfigureNotify nakon pomjeranja ──────────────────────────
a = mk("Prvi")
configure_events(a)
fr = a.query_tree().parent
xdo("mousemove", 150, 130)           # unutar prozora; Alt+lijevi klik pomjera
xdo("keydown", "alt"); xdo("mousedown", 1); time.sleep(0.2)
xdo("mousemove", 250, 230); time.sleep(0.2); xdo("mousemove", 300, 260); time.sleep(0.3)
xdo("mouseup", 1); xdo("keyup", "alt"); time.sleep(0.4)
evs = [e for e in configure_events(a) if e[2]]
g = fr.get_geometry()
trans = a.translate_coords(root, 0, 0)       # pozicija klijenta u root koordinatama
want = (-trans.x, -trans.y)
check("sintetički ConfigureNotify je poslan", len(evs) > 0, f"{len(evs)} događaja")
check("sintetički ConfigureNotify nosi root koordinate", bool(evs) and evs[-1][:2] == want,
      f"zadnji={evs[-1][:2] if evs else None} očekivano={want}")

# ── 1b) program sam pomjera prozor (Qt move() iz vlastitog titlebara) ───────
# ICCCM 4.1.2.3: bez win_gravity (NorthWest, kao Qt move()) traženi položaj je položaj OKVIRA;
# sa StaticGravity je to položaj samog prozora (BUG-009: ranije se uvek uzimalo „Static“ → skok)
configure_events(a)
a.configure(x=500, y=400); d.sync(); time.sleep(0.4)
fg = a.query_tree().parent.get_geometry()
check("zahtjev za položajem (NorthWest): okvir je tačno na 500,400", (fg.x, fg.y) == (500, 400), f"okvir na {(fg.x, fg.y)}")
a.set_wm_normal_hints(flags=(1 << 9), win_gravity=X.StaticGravity); d.sync(); time.sleep(0.2)
a.configure(x=520, y=420); d.sync(); time.sleep(0.4)
t = a.translate_coords(root, 0, 0)
check("zahtjev za položajem (StaticGravity): sam prozor je tačno na 520,420",
      (-t.x, -t.y) == (520, 420), f"klijent na {(-t.x, -t.y)}")
evs = [e for e in configure_events(a) if e[2]]
check("… i ConfigureNotify javlja pravi položaj prozora", bool(evs) and evs[-1][:2] == (520, 420), str(evs[-1:] if evs else None))
a.set_wm_normal_hints(flags=0); d.sync(); time.sleep(0.2)

# ── 1c) minimizacija: WM_CHANGE_STATE (GTK/Qt) i _NET_WM_STATE_HIDDEN (Chromium/Electron) ──
from Xlib import protocol
def mapped(w):
    return w.query_tree().parent.get_attributes().map_state == X.IsViewable
def msg(w, typ, data):
    e = protocol.event.ClientMessage(window=w, client_type=A(typ), data=(32, data))
    root.send_event(e, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.sync(); time.sleep(0.4)
m = mk("Mini", 700, 100)
msg(m, 'WM_CHANGE_STATE', [3, 0, 0, 0, 0])
check("WM_CHANGE_STATE (IconicState) minimizuje", not mapped(m))
msg(m, '_NET_ACTIVE_WINDOW', [1, 0, 0, 0, 0])
check("aktivacija od programa (izvor 1) NE vraća minimizovan prozor", not mapped(m))
msg(m, '_NET_ACTIVE_WINDOW', [2, 0, 0, 0, 0])
check("aktivacija iz panela (izvor 2) vraća minimizovan prozor", mapped(m))
msg(m, '_NET_WM_STATE', [1, A('_NET_WM_STATE_HIDDEN'), 0, 1, 0])
check("_NET_WM_STATE_HIDDEN (add) minimizuje", not mapped(m))
msg(m, '_NET_WM_STATE', [0, A('_NET_WM_STATE_HIDDEN'), 0, 1, 0])
check("_NET_WM_STATE_HIDDEN (remove) vraća", mapped(m))

# ── 1d) `wavewm --ctl` (stavke menija desnog klika na titlebar) ──────────────
import os
BIN = os.environ.get("WAVEWM_BIN", "target/debug/wavewm")
def ctl(*args):
    subprocess.run([BIN, "--ctl", *map(str, args)], check=True); d.sync(); time.sleep(0.5)
def state_atoms(w):
    p = w.get_full_property(A('_NET_WM_STATE'), Xatom.ATOM); return list(p.value) if p else []
c = mk("Ctl", 800, 300)
ctl("above", hex(c.id));  check("--ctl above uključuje ABOVE", A('_NET_WM_STATE_ABOVE') in state_atoms(c))
ctl("above", hex(c.id));  check("--ctl above isključuje ABOVE", A('_NET_WM_STATE_ABOVE') not in state_atoms(c))
ctl("sticky", hex(c.id)); check("--ctl sticky uključuje STICKY", A('_NET_WM_STATE_STICKY') in state_atoms(c))
ctl("sticky", hex(c.id))
ctl("maximize", hex(c.id)); check("--ctl maximize maksimizuje", A('_NET_WM_STATE_MAXIMIZED_HORZ') in state_atoms(c))
ctl("maximize", hex(c.id))
ctl("desktop", 2, hex(c.id)); check("--ctl desktop 2 šalje na prostor 2", not mapped(c))
ctl("desktop", 1, hex(c.id)); check("--ctl desktop 1 vraća", mapped(c))
ctl("minimize", hex(c.id)); check("--ctl minimize", not mapped(c))
c.change_property(A('WM_PROTOCOLS'), Xatom.ATOM, 32, [A('WM_DELETE_WINDOW')]); d.sync()
while d.pending_events(): d.next_event()
ctl("close", hex(c.id))
got = False
while d.pending_events():
    ev = d.next_event()
    if ev.type == X.ClientMessage and ev.client_type == A('WM_PROTOCOLS') and ev.data[1][0] == A('WM_DELETE_WINDOW'): got = True
check("--ctl close šalje WM_DELETE_WINDOW", got)

# ── 1e) podizanje prozora (promjena redoslijeda) ne šalje klijentu ConfigureNotify ──
p1 = mk("Gore", 900, 100); p2 = mk("Dolje", 950, 150)
ctl("above", hex(p1.id))
configure_events(p1)
for _ in range(3):
    msg(p2, '_NET_ACTIVE_WINDOW', [2, 0, 0, 0, 0]); msg(p1, '_NET_ACTIVE_WINDOW', [2, 0, 0, 0, 0])
check("podizanje prozora ne šalje ConfigureNotify klijentu (nema petlje uz ABOVE)", len(configure_events(p1)) == 0)

# ── 2) Alt+Tab dok je lijeva tipka miša držana ──────────────────────────────
b = mk("Drugi", 400, 300)
xdo("mousemove", 450, 350); time.sleep(0.2)
xdo("mousedown", 1); time.sleep(0.2)
def kbd_grabbed_by_other():
    st = root.grab_keyboard(True, X.GrabModeAsync, X.GrabModeAsync, X.CurrentTime)
    d.sync()
    if st == X.GrabSuccess: d.ungrab_keyboard(X.CurrentTime); d.sync(); return False
    return True
before = kbd_grabbed_by_other()
xdo("keydown", "alt"); xdo("key", "Tab"); time.sleep(0.5)
after = kbd_grabbed_by_other()      # switcher drži grab tastature dok je Alt pritisnut
xdo("keyup", "alt"); time.sleep(0.4); xdo("mouseup", 1); time.sleep(0.3)
check("Alt+Tab radi uz držanu tipku miša (switcher se pojavi)", (not before) and after,
      f"grab prije={before} tokom={after}")

raise SystemExit(1 if fails else 0)
