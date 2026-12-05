# Multi-monitor test (RandR). Zahteva pravi Xorg sa "dummy" drajverom (Xvfb ne može da postavi monitore):
#
#   Xorg :78 -noreset -config tests/xorg-dummy.conf &
#   export DISPLAY=:78
#   xrandr --fb 2000x800 2>/dev/null          # ova naredba "greši", ali je potrebna da nestane automatski monitor
#   xrandr --setmonitor left  1000/264x800/211+0+0    none
#   xrandr --setmonitor right 1000/264x800/211+1000+0 none
#   wavewm &                                  # WM mora da krene POSLE podešavanja monitora
#   python3 -I tests/multimonitor_smoke.py     # treba python-xlib i xdotool
#
# Na kraju skripta briše monitor "right" (simulira iskopčan ekran) i proverava da su prozori spašeni.
import time, subprocess
from Xlib import X, display, Xatom, protocol
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
def sh(*a): subprocess.run(list(a), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
def mk(title, w=300, h=200):
    win = root.create_window(0, 0, w, h, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent, background_pixel=0xffffff)
    win.set_wm_name(title); return win
def frame(win): return win.query_tree().parent
def gabs(f):
    g = f.get_geometry(); return (g.x, g.y, g.width, g.height)
def send(win, typ, data):
    root.send_event(protocol.event.ClientMessage(window=win, client_type=A(typ), data=(32, data)),
                    event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.flush()
ok = True
def check(n, c, i=''):
    global ok; print(('PASS ' if c else 'FAIL ') + n, i); ok &= bool(c)

# 1) novi prozor na monitoru ispod miša
sh('xdotool', 'mousemove', '300', '300'); time.sleep(0.2)
a = mk('a'); a.map(); d.flush(); time.sleep(0.5)
ga = gabs(frame(a)); check('prozor A na monitoru 0', ga[0] < 1000, ga)
sh('xdotool', 'mousemove', '1500', '300'); time.sleep(0.2)
b = mk('b'); b.map(); d.flush(); time.sleep(0.5)
gb = gabs(frame(b)); check('prozor B na monitoru 1', gb[0] >= 1000 and gb[0] + gb[2] <= 2000, gb)

# 2) maximize po monitoru
send(b, '_NET_WM_STATE', [1, A('_NET_WM_STATE_MAXIMIZED_VERT'), A('_NET_WM_STATE_MAXIMIZED_HORZ'), 1, 0]); time.sleep(0.4)
gm = gabs(frame(b)); check('B maksimiziran na monitoru 1', gm[0] == 1000 and gm[0] + gm[2] + 2 >= 2000 - 2 and gm[0] + gm[2] <= 2000, gm)
send(a, '_NET_WM_STATE', [1, A('_NET_WM_STATE_MAXIMIZED_VERT'), A('_NET_WM_STATE_MAXIMIZED_HORZ'), 1, 0]); time.sleep(0.4)
gm0 = gabs(frame(a)); check('A maksimiziran na monitoru 0', gm0[0] == 0 and gm0[0] + gm0[2] <= 1000, gm0)
send(a, '_NET_WM_STATE', [0, A('_NET_WM_STATE_MAXIMIZED_VERT'), A('_NET_WM_STATE_MAXIMIZED_HORZ'), 1, 0]); time.sleep(0.4)

# 3) fullscreen na monitoru 1
c = mk('c'); c.map(); d.flush(); time.sleep(0.5)
send(b, '_NET_WM_STATE', [0, A('_NET_WM_STATE_MAXIMIZED_VERT'), A('_NET_WM_STATE_MAXIMIZED_HORZ'), 1, 0]); time.sleep(0.3)
send(b, '_NET_WM_STATE', [1, A('_NET_WM_STATE_FULLSCREEN'), 0, 1, 0]); time.sleep(0.4)
cg = b.get_geometry(); fb = gabs(frame(b))
# klijent (unutar frame-a) mora pokriti tačno monitor 1 (1000..2000 x 0..800)
cx = fb[0] + cg.x; cy = fb[1] + cg.y
check('fullscreen = tačno monitor 1', (cx, cy, cg.width, cg.height) == (1000, 0, 1000, 800), (cx, cy, cg.width, cg.height))
send(b, '_NET_WM_STATE', [0, A('_NET_WM_STATE_FULLSCREEN'), 0, 1, 0]); time.sleep(0.3)

# 4) prozor na monitoru 1 pa monitor nestane
sh('xdotool', 'mousemove', '1600', '400'); time.sleep(0.2)
e = mk('e', 200, 150); e.map(); d.flush(); time.sleep(0.5)
ge = gabs(frame(e)); check('E na monitoru 1 prije gašenja', ge[0] >= 1000, ge)
sh('xrandr', '--delmonitor', 'right'); sh('xrandr', '--fb', '1000x800'); time.sleep(1.0)
for w in (b, c, e):
    g = gabs(frame(w)); check(f'prozor {w.get_wm_name()} spašen na vidljivi dio', g[0] < 1000 and g[0] >= 0, g)
print('ALL OK' if ok else 'SOME FAILED')
