# Smoke test: promjene iz postavki primijenjene uživo (SIGHUP): broj/imena radnih prostora, visina titlebara,
# debljina ivice, XSETTINGS, qt6ct.conf. Koristi: tests/live_settings_smoke.sh (podiže Xvfb + WM).
import os, signal, struct, subprocess, sys, time
from Xlib import X, display, Xatom
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)
cfg = os.environ["XDG_CONFIG_HOME"]; wm_pid = int(os.environ["WM_PID"])
ap = os.path.join(cfg, "wavewm", "appearance.toml")
def reload():
    os.kill(wm_pid, signal.SIGHUP); time.sleep(1.0); d.sync()
def prop(name, typ):
    p = root.get_full_property(A(name), typ); return p.value if p else None
def mk(title):
    w = root.create_window(100, 100, 300, 200, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                           background_pixel=0xffffff)
    w.set_wm_name(title); w.map(); d.sync(); time.sleep(0.4); return w
def frame(w): return w.query_tree().parent
def names():
    v = prop('_NET_DESKTOP_NAMES', A('UTF8_STRING')); return bytes(v).decode().rstrip('\0').split('\0') if v is not None else None

check("start: 4 radna prostora", prop('_NET_NUMBER_OF_DESKTOPS', Xatom.CARDINAL)[0] == 4)
w = mk("live"); f = frame(w)
g0 = f.get_geometry(); c0 = w.get_geometry()
th0 = c0.y
# premjesti prozor na 4. prostor (_NET_WM_DESKTOP)
from Xlib import protocol
root.send_event(protocol.event.ClientMessage(window=w, client_type=A('_NET_WM_DESKTOP'), data=(32, [3, 1, 0, 0, 0])),
                event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.flush(); time.sleep(0.4)
check("prozor je na 4. prostoru", w.get_full_property(A('_NET_WM_DESKTOP'), Xatom.CARDINAL).value[0] == 3)

open(ap, "w").write('''[workspaces]
count = 2
names = ["Kod", "Web"]
[windows]
titlebar_height = %d
border_width = 3
[font]
family = "Inter"
size = 11.0
[icons]
theme = "Papirus"
[toolkit]
qt_platform_theme = "kvantum"
''' % (th0 + 12))
reload()
check("broj prostora = 2", prop('_NET_NUMBER_OF_DESKTOPS', Xatom.CARDINAL)[0] == 2, prop('_NET_NUMBER_OF_DESKTOPS', Xatom.CARDINAL))
check("imena prostora", names() == ["Kod", "Web"], names())
check("prozor sa ukinutog prostora prešao na zadnji", w.get_full_property(A('_NET_WM_DESKTOP'), Xatom.CARDINAL).value[0] == 1)
check("trenutni prostor je u opsegu", prop('_NET_CURRENT_DESKTOP', Xatom.CARDINAL)[0] < 2)
c1 = w.get_geometry(); g1 = f.get_geometry()
check("klijent je pomjeren za novu visinu titlebara", c1.y == th0 + 12, (c0.y, c1.y))
check("frame je viši za 12 px", g1.height == g0.height + 12, (g0.height, g1.height))
check("ivica 3 px", g1.border_width == 3, g1.border_width)
check("klijent zadržao veličinu", (c1.width, c1.height) == (c0.width, c0.height), (c1.width, c1.height))
ext = prop('_NET_FRAME_EXTENTS', Xatom.CARDINAL) if False else w.get_full_property(A('_NET_FRAME_EXTENTS'), Xatom.CARDINAL)
check("_NET_FRAME_EXTENTS osvježen", ext is not None and ext.value[2] == th0 + 12 + 3, ext.value if ext else None)

# XSETTINGS
sel = A('_XSETTINGS_S0')
owner = d.get_selection_owner(sel)
check("XSETTINGS selekcija ima vlasnika", owner != X.NONE)
if owner != X.NONE:
    p = owner.get_full_property(A('_XSETTINGS_SETTINGS'), A('_XSETTINGS_SETTINGS'))
    data = bytes(p.value) if p else b""
    check("XSETTINGS sadrži font i ikone", b"Gtk/FontName" in data and b"Inter 11" in data and b"Net/IconThemeName" in data and b"Papirus" in data, len(data))
    check("XSETTINGS poravnat na 4", len(data) % 4 == 0, len(data))
# qt
q = os.path.join(cfg, "qt6ct", "qt6ct.conf")
t = open(q).read() if os.path.exists(q) else ""
check("qt6ct.conf: stil, ikone, font", "style=kvantum" in t and "icon_theme=Papirus" in t and '"Inter,11' in t, t)
# nazad na 5 prostora, isključen XSETTINGS
open(ap, "w").write('[workspaces]\ncount = 5\n[toolkit]\nxsettings = false\n')
reload()
check("5 prostora, imena dopunjena", prop('_NET_NUMBER_OF_DESKTOPS', Xatom.CARDINAL)[0] == 5 and len(names()) == 5, names())
check("XSETTINGS otpušten", d.get_selection_owner(sel) == X.NONE)
check("visina titlebara vraćena na temu", w.get_geometry().y == th0, w.get_geometry().y)
print("ALL OK" if not fails else "FAILED: %s" % fails)
sys.exit(1 if fails else 0)
