# Prozori za runner_switcher_smoke: zatvaraju se na WM_DELETE_WINDOW (kao pravi programi).
import sys, time
from Xlib import X, display, Xatom
d = display.Display(); s = d.screen(); r = s.root
A = lambda n: d.intern_atom(n)
specs = [("Firefox — Vijesti", "firefox", 0x2b6cb0), ("Firefox — GitHub", "firefox", 0x3a7bd5),
         ("Terminal", "Alacritty", 0x222222), ("Čitač PDF", "evince", 0xb03030)]
wins = {}
for i, (t, c, col) in enumerate(specs):
    w = r.create_window(60 + i * 60, 60 + i * 50, 500, 320, 0, s.root_depth, X.InputOutput,
                        background_pixel=col, event_mask=X.StructureNotifyMask)
    w.change_property(A('_NET_WM_NAME'), A('UTF8_STRING'), 8, t.encode())
    w.set_wm_class(c.lower(), c)
    w.change_property(A('WM_PROTOCOLS'), Xatom.ATOM, 32, [A('WM_DELETE_WINDOW')])
    w.change_property(A('_NET_WM_ICON'), Xatom.CARDINAL, 32, [16, 16] + [0xff000000 | col] * 256)
    w.map(); d.sync(); time.sleep(0.25)
    wins[w.id] = w
print("ready", flush=True)
while True:
    e = d.next_event()
    if e.type == X.ClientMessage and e.client_type == A('WM_PROTOCOLS') and e.data[1][0] == A('WM_DELETE_WINDOW'):
        wins.pop(e.window.id, None)
        e.window.destroy(); d.sync()
