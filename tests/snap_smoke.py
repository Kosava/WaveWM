# Smoke test: snap, dvoklik, Alt+prevlačenje, ivice, radni prostori. Pokreni WaveWM pod Xvfb (DISPLAY=:N),
# pa `python3 -I tests/snap_smoke.py` (treba python-xlib i xdotool). Ekran 1280x800, bez panela.
import subprocess, sys, time
from Xlib import X, display, Xatom
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)
def xd(*a): subprocess.run(["xdotool", *a], check=True); time.sleep(0.25)
def mk(x, y, w, h, title):
    win = root.create_window(x, y, w, h, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                             background_pixel=0xffffff, event_mask=X.PropertyChangeMask)
    win.set_wm_name(title); win.map(); d.sync(); time.sleep(0.4)
    return win
def frame(win): return win.query_tree().parent
def outer(win):
    f = frame(win); g = f.get_geometry()
    return (g.x, g.y, g.width + 2 * g.border_width, g.height + 2 * g.border_width)
def hidden(win):
    p = win.get_full_property(A('_NET_WM_STATE'), Xatom.ATOM)
    return A('_NET_WM_STATE_HIDDEN') in (p.value if p else [])
def maximized(win):
    p = win.get_full_property(A('_NET_WM_STATE'), Xatom.ATOM)
    v = list(p.value) if p else []
    return A('_NET_WM_STATE_MAXIMIZED_HORZ') in v and A('_NET_WM_STATE_MAXIMIZED_VERT') in v
def desktop():
    return root.get_full_property(A('_NET_CURRENT_DESKTOP'), Xatom.CARDINAL).value[0]
SW, SH = 1280, 800

w = mk(200, 150, 300, 200, "snap-test")
f = frame(w); orig = outer(w)
xd("mousemove", str(orig[0] + 100), str(orig[1] + 10), "click", "1")      # fokus
xd("key", "super+Left");  check("Super+Left = leva polovina", outer(w) == (0, 0, SW // 2, SH), outer(w))
xd("key", "super+Right"); check("Super+Right = desna polovina", outer(w) == (SW // 2, 0, SW // 2, SH), outer(w))
xd("key", "super+Up");    check("Super+Up = maksimizuj", outer(w) == (0, 0, SW, SH) and maximized(w), outer(w))
xd("key", "super+Down");  check("Super+Down vraća iz maksimizacije", outer(w) == orig, (outer(w), orig))
xd("key", "super+Left"); xd("key", "super+Down")
check("Super+Down vraća iz snap-a", outer(w) == orig, outer(w))
xd("key", "super+Left"); xd("key", "super+Up")
check("Snap pa Super+Up = maksimizuj", outer(w) == (0, 0, SW, SH), outer(w))
xd("key", "super+Down")
check("Povratak posle snap→maksimizuj ide na original", outer(w) == orig, outer(w))
xd("key", "super+Down")
check("Super+Down na običnom prozoru = minimizuj", hidden(w))
# vrati minimizovan: aktiviraj
from Xlib import protocol
ev = protocol.event.ClientMessage(window=w, client_type=A('_NET_ACTIVE_WINDOW'), data=(32, [2, 0, 0, 0, 0]))
root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.flush(); time.sleep(0.4)
check("minimizovan prozor se vraća", not hidden(w) and outer(w) == orig, outer(w))

# dvoklik na titlebar
tx, ty = orig[0] + 120, orig[1] + 8
xd("mousemove", str(tx), str(ty)); subprocess.run(["xdotool", "click", "--repeat", "2", "--delay", "80", "1"], check=True); time.sleep(0.3)
check("Dvoklik na titlebar maksimizuje", outer(w) == (0, 0, SW, SH), outer(w))
xd("mousemove", "400", "8"); subprocess.run(["xdotool", "click", "--repeat", "2", "--delay", "80", "1"], check=True); time.sleep(0.3)
check("Dvoklik vraća", outer(w) == orig, outer(w))

# vučenje do leve ivice lijepi, do vrha maksimizuje
xd("mousemove", str(tx), str(ty), "mousedown", "1")
xd("mousemove", "300", "300"); xd("mousemove", "0", "400"); xd("mouseup", "1")
check("Vučenje do leve ivice lijepi levo", outer(w) == (0, 0, SW // 2, SH), outer(w))
# vučenje zalijepljenog prozora ga vraća i pomera
xd("mousemove", "200", "8", "mousedown", "1"); xd("mousemove", "500", "300"); xd("mousemove", "600", "400"); xd("mouseup", "1")
o = outer(w)
check("Vučenje zalijepljenog vraća veličinu", (o[2], o[3]) == (orig[2], orig[3]), o)
fx, fy = o[0], o[1]
xd("mousemove", str(fx + 100), str(fy + 8), "mousedown", "1")
xd("mousemove", "500", "300"); xd("mousemove", "640", "0"); xd("mouseup", "1")
check("Vučenje do vrha maksimizuje", outer(w) == (0, 0, SW, SH), outer(w))
xd("key", "super+Down")

# Alt + lijevi klik pomjera, Alt + desni mijenja veličinu (iz klijentskog dijela)
o = outer(w); cx, cy = o[0] + o[2] // 2, o[1] + o[3] // 2
xd("keydown", "alt"); xd("mousemove", str(cx), str(cy), "mousedown", "1")
xd("mousemove", str(cx + 40), str(cy + 30)); xd("mousemove", str(cx + 100), str(cy + 60)); xd("mouseup", "1"); xd("keyup", "alt")
n = outer(w)
check("Alt+prevlačenje pomjera", (n[0] - o[0], n[1] - o[1]) == (100, 60) and (n[2], n[3]) == (o[2], o[3]), (o, n))
o = n; px, py = o[0] + o[2] - 20, o[1] + o[3] - 20       # donja desna četvrtina
xd("keydown", "alt"); xd("mousemove", str(px), str(py), "mousedown", "3")
xd("mousemove", str(px + 30), str(py + 20)); xd("mousemove", str(px + 60), str(py + 40)); xd("mouseup", "3"); xd("keyup", "alt")
n = outer(w)
check("Alt+desni klik mijenja veličinu (donji desni ugao)", n[2] > o[2] and n[3] > o[3] and (n[0], n[1]) == (o[0], o[1]), (o, n))

# radni prostori
start = desktop()
xd("key", "ctrl+alt+Right"); a = desktop()
xd("key", "ctrl+alt+Left");  b = desktop()
check("Ctrl+Alt+strelice kruže kroz radne prostore", a == (start + 1) % 4 and b == start, (start, a, b))
xd("key", "ctrl+alt+Left"); c = desktop(); xd("key", "ctrl+alt+Right")
check("prethodni radni prostor je kružan", c == (start + 3) % 4, c)

print("ALL OK" if not fails else "FAILED: " + ", ".join(fails))
sys.exit(1 if fails else 0)
