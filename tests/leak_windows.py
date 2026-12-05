# leak_windows.py DISPLAY N [ZADRŽI_S] — otvori N prozora sa ikonom i naslovom koji se menja, pa ih zatvori (memory_smoke.sh)
import sys, time, random
from Xlib import display, X, Xatom
d = display.Display(sys.argv[1]); s = d.screen(); n = int(sys.argv[2])
NAME = d.intern_atom("_NET_WM_NAME"); UTF8 = d.intern_atom("UTF8_STRING"); ICON = d.intern_atom("_NET_WM_ICON")
wins = []
for i in range(n):
    w = s.root.create_window(random.randint(0, 600), random.randint(0, 400), 300, 200, 0, s.root_depth,
                             X.InputOutput, X.CopyFromParent, background_pixel=s.white_pixel,
                             event_mask=X.ExposureMask)
    w.set_wm_class("leaktest%d" % (i % 5), "LeakTest")
    w.set_wm_name("prozor %d" % i)
    icon = [32, 32] + [0xff000000 | (i * 9973 + k) & 0xffffff for k in range(32 * 32)]
    w.change_property(ICON, Xatom.CARDINAL, 32, icon)
    w.map(); wins.append(w)
d.sync(); time.sleep(0.5)
for r in range(5):                     # naslovi se menjaju (WM crta naslovnu traku iznova)
    for i, w in enumerate(wins):
        w.change_property(NAME, UTF8, 8, ("naslov %d/%d — ćirilica Ђ" % (i, r)).encode())
    d.sync(); time.sleep(0.1)
time.sleep(float(sys.argv[3]) if len(sys.argv) > 3 else 0.3)
for w in wins: w.destroy()
d.sync(); d.close()
