# Smoke test: _MOTIF_WM_HINTS (decorations=0) -> frame bez titlebara (Qt frameless, Electron, Steam).
# WM pod Xvfb-om, pa `python3 -I tests/undecorated_smoke.py` (DISPLAY=:N). Ekran 1280x800.
import sys, time
from Xlib import X, display, Xatom
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)
def mk(title, motif=None):
    w = root.create_window(100, 100, 300, 200, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                           background_pixel=0xffffff, event_mask=X.PropertyChangeMask)
    w.set_wm_name(title)
    if motif is not None:
        w.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, motif)
    w.map(); d.sync(); time.sleep(0.5)
    return w
def frame(w): return w.query_tree().parent
def geo(w): return w.get_geometry()
def extents(w):
    p = w.get_full_property(A('_NET_FRAME_EXTENTS'), Xatom.CARDINAL); return list(p.value) if p else None

normal = mk("Obican")
frameless = mk("Bez ukrasa", [0x2, 0x1, 0x0, 0x0, 0x0])
func_only = mk("Samo functions", [0x1, 0x1, 0x0, 0x0, 0x0])

nth = geo(normal).y          # pomak klijenta u frameu = visina titlebara
check("obican prozor ima titlebar", nth > 0, nth)
check("frameless: klijent na vrhu frame-a (y=0)", geo(frameless).y == 0, geo(frameless).y)
check("frameless: frame visina = klijent + donji rub", geo(frame(frameless)).height == geo(frameless).height + 4,
      (geo(frame(frameless)).height, geo(frameless).height))
check("obican: frame visina = klijent + titlebar + rub", geo(frame(normal)).height == geo(normal).height + nth + 4)
check("flags bez DECORATIONS ne skida titlebar", geo(func_only).y == nth, geo(func_only).y)
check("frameless: _NET_FRAME_EXTENTS top bez titlebara", extents(frameless)[2] < extents(normal)[2], (extents(frameless), extents(normal)))

# maximize: klijent popunjava radnu povrsinu bez titlebara
d_msg = lambda w, data: root.send_event(
    __import__('Xlib.protocol.event', fromlist=['x']).ClientMessage(window=w, client_type=A('_NET_WM_STATE'), data=(32, data + [0]*(5-len(data)))),
    event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
d_msg(frameless, [1, A('_NET_WM_STATE_MAXIMIZED_VERT'), A('_NET_WM_STATE_MAXIMIZED_HORZ')]); d.flush(); time.sleep(0.5)
check("maximize: klijent i dalje na y=0", geo(frameless).y == 0)
d_msg(frameless, [0, A('_NET_WM_STATE_MAXIMIZED_VERT'), A('_NET_WM_STATE_MAXIMIZED_HORZ')]); d.flush(); time.sleep(0.5)

# promjena hinta uzivo
frameless.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, [0x2, 0x0, 0x1, 0x0, 0x0]); d.sync(); time.sleep(0.5)
check("hint ALL: titlebar se vraca", geo(frameless).y == nth, geo(frameless).y)
normal.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, [0x2, 0x0, 0x0, 0x0, 0x0]); d.sync(); time.sleep(0.5)
check("obican prozor dobija hint uzivo: titlebar nestaje", geo(normal).y == 0, geo(normal).y)
check("frame se skratio za titlebar", geo(frame(normal)).height == geo(normal).height + 4)

print("\n%d neuspjelih" % len(fails))
sys.exit(1 if fails else 0)
