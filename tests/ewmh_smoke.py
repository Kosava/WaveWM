# Smoke test: pokreni WaveWM pod Xvfb (DISPLAY=:N), pa `python3 -I tests/ewmh_smoke.py` (treba python-xlib i xdotool).
import time, subprocess, sys
from Xlib import X, display, Xatom, protocol
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
def mk(x, y, w, h, title, transient=None, above=False):
    win = root.create_window(x, y, w, h, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                             background_pixel=0xffffff, event_mask=X.PropertyChangeMask)
    win.set_wm_name(title)
    if transient: win.set_wm_transient_for(transient)
    if above: win.change_property(A('_NET_WM_STATE'), Xatom.ATOM, 32, [A('_NET_WM_STATE_ABOVE')])
    return win
def frame_of(win):
    return win.query_tree().parent
def geom_abs(f):
    g = f.get_geometry(); return (g.x, g.y, g.width, g.height)
def stack():
    return [c.id for c in root.query_tree().children]
def send(win, typ, data):
    ev = protocol.event.ClientMessage(window=win, client_type=A(typ), data=(32, data))
    root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
    d.flush()
def state(win):
    p = win.get_full_property(A('_NET_WM_STATE'), Xatom.ATOM)
    return [d.get_atom_name(a) for a in (p.value if p else [])]
ok = True
def check(name, cond, info=''):
    global ok
    print(('PASS ' if cond else 'FAIL ') + name, info); ok &= bool(cond)

# 1) dijalog centriran nad roditeljem
a = mk(100, 100, 400, 300, "parent"); a.map(); d.flush(); time.sleep(0.4)
b = mk(0, 0, 160, 100, "dialog", transient=a); b.map(); d.flush(); time.sleep(0.4)
fa, fb = frame_of(a), frame_of(b)
ga, gb = geom_abs(fa), geom_abs(fb)
ca = (ga[0] + ga[2] / 2, ga[1] + ga[3] / 2); cb = (gb[0] + gb[2] / 2, gb[1] + gb[3] / 2)
check("dialog centriran nad roditeljem", abs(ca[0] - cb[0]) <= 2 and abs(ca[1] - cb[1]) <= 2, f"{ca} {cb}")
check("dialog iznad roditelja", stack().index(fb.id) > stack().index(fa.id))

# 2) podizanje roditelja podiže i dijalog
c = mk(600, 100, 200, 150, "normal"); c.map(); d.flush(); time.sleep(0.3)
send(a, '_NET_ACTIVE_WINDOW', [1, 0, 0, 0, 0]); time.sleep(0.4)
st = stack(); check("roditelj podignut, dijalog iznad njega", st.index(fb.id) > st.index(fa.id) > st.index(frame_of(c).id))

# 3) ABOVE
e = mk(300, 400, 150, 100, "above"); e.map(); d.flush(); time.sleep(0.3)
send(e, '_NET_WM_STATE', [1, A('_NET_WM_STATE_ABOVE'), 0, 1, 0]); time.sleep(0.3)
check("ABOVE u _NET_WM_STATE", '_NET_WM_STATE_ABOVE' in state(e), state(e))
send(c, '_NET_ACTIVE_WINDOW', [1, 0, 0, 0, 0]); time.sleep(0.4)
st = stack(); check("ABOVE ostaje iznad aktiviranog prozora", st.index(frame_of(e).id) > st.index(frame_of(c).id))
send(e, '_NET_WM_STATE', [0, A('_NET_WM_STATE_ABOVE'), 0, 1, 0]); time.sleep(0.3)
check("ABOVE uklonjen", '_NET_WM_STATE_ABOVE' not in state(e))

# 4) DEMANDS_ATTENTION (e nije fokusiran jer je c aktiviran)
send(e, '_NET_WM_STATE', [1, A('_NET_WM_STATE_DEMANDS_ATTENTION'), 0, 1, 0]); time.sleep(0.3)
check("DEMANDS_ATTENTION postavljen", '_NET_WM_STATE_DEMANDS_ATTENTION' in state(e), state(e))
send(e, '_NET_ACTIVE_WINDOW', [1, 0, 0, 0, 0]); time.sleep(0.4)
check("fokus briše attention", '_NET_WM_STATE_DEMANDS_ATTENTION' not in state(e), state(e))
# urgency hint preko WM_HINTS
send(c, '_NET_ACTIVE_WINDOW', [1, 0, 0, 0, 0]); time.sleep(0.3)
e.change_property(A('WM_HINTS'), A('WM_HINTS'), 32, [256, 1, 0, 0, 0, 0, 0, 0, 0]); d.flush(); time.sleep(0.3)
check("urgency hint -> attention", '_NET_WM_STATE_DEMANDS_ATTENTION' in state(e), state(e))

# 5) MOVERESIZE pomjeranje
send(c, '_NET_ACTIVE_WINDOW', [1, 0, 0, 0, 0]); time.sleep(0.3)
fc = frame_of(c); before = geom_abs(fc)
px, py = before[0] + 50, before[1] + 15
send(c, '_NET_WM_MOVERESIZE', [px & 0xffffffff, py & 0xffffffff, 8, 1, 1]); time.sleep(0.2)
subprocess.run(['xdotool', 'mousemove', str(px), str(py)]); time.sleep(0.2)
subprocess.run(['xdotool', 'mousemove', str(px + 60), str(py + 40)]); time.sleep(0.3)
after = geom_abs(fc)
check("MOVERESIZE move", (after[0] - before[0], after[1] - before[1]) == (60, 40), f"{before} -> {after}")
send(c, '_NET_WM_MOVERESIZE', [0, 0, 11, 0, 0]); time.sleep(0.2)
subprocess.run(['xdotool', 'mousemove', str(px + 200), str(py + 100)]); time.sleep(0.3)
check("MOVERESIZE cancel", geom_abs(fc) == after, geom_abs(fc))
# resize desni donji ugao
w0 = geom_abs(fc)
px, py = w0[0] + w0[2], w0[1] + w0[3]
send(c, '_NET_WM_MOVERESIZE', [px, py, 4, 1, 1]); time.sleep(0.2)
subprocess.run(['xdotool', 'mousemove', str(px), str(py)]); time.sleep(0.2)
subprocess.run(['xdotool', 'mousemove', str(px + 50), str(py + 30)]); time.sleep(0.3)
subprocess.run(['xdotool', 'click', '1']); time.sleep(0.3)
w1 = geom_abs(fc)
check("MOVERESIZE resize", (w1[2] - w0[2], w1[3] - w0[3]) == (50, 30), f"{w0} -> {w1}")
print("ALL OK" if ok else "SOME FAILED")
