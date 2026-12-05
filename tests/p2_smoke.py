# Smoke test (P2/11): _NET_CLIENT_LIST_STACKING, _NET_DESKTOP_GEOMETRY/VIEWPORT, STICKY, SKIP_TASKBAR,
# _NET_WM_PING (ubijanje zamrznutog programa). Pokreće se kao ostali: WM pod Xvfb-om, pa
# `python3 -I tests/p2_smoke.py` (DISPLAY=:N). Ekran 1280x800.
import sys, time
from Xlib import X, display, Xatom, protocol
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)
def mk(dsp, title, protocols=(), state=()):
    r = dsp.screen().root
    w = r.create_window(100, 100, 300, 200, 0, dsp.screen().root_depth, X.InputOutput, X.CopyFromParent,
                        background_pixel=0xffffff, event_mask=X.PropertyChangeMask)
    w.set_wm_name(title)
    if protocols:
        w.change_property(dsp.intern_atom('WM_PROTOCOLS'), Xatom.ATOM, 32, [dsp.intern_atom(p) for p in protocols])
    if state:
        w.change_property(dsp.intern_atom('_NET_WM_STATE'), Xatom.ATOM, 32, [dsp.intern_atom(s) for s in state])
    w.map(); dsp.sync(); time.sleep(0.5)
    return w
def prop(w, name, typ):
    p = w.get_full_property(A(name), typ); return list(p.value) if p else None
def msg(w, typ, data):
    ev = protocol.event.ClientMessage(window=w, client_type=A(typ), data=(32, data + [0] * (5 - len(data))))
    root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.flush(); time.sleep(0.4)
def frame(w): return w.query_tree().parent
def viewable(w): return w.get_attributes().map_state == X.IsViewable
def state(w): return prop(w, '_NET_WM_STATE', Xatom.ATOM) or []
def desktop(): return prop(root, '_NET_CURRENT_DESKTOP', Xatom.CARDINAL)[0]

# ---- geometrija desktopa
check("_NET_DESKTOP_GEOMETRY = ekran", prop(root, '_NET_DESKTOP_GEOMETRY', Xatom.CARDINAL) == [1280, 800])
check("_NET_DESKTOP_VIEWPORT = 0,0", prop(root, '_NET_DESKTOP_VIEWPORT', Xatom.CARDINAL) == [0, 0])
sup = prop(root, '_NET_SUPPORTED', Xatom.ATOM)
for n in ('_NET_WM_STATE_STICKY', '_NET_WM_STATE_SKIP_TASKBAR', '_NET_WM_STATE_SKIP_PAGER', '_NET_WM_PING'):
    check(n + " u _NET_SUPPORTED", A(n) in sup)

# ---- redoslijed prozora
a, b, c = mk(d, "A"), mk(d, "B"), mk(d, "C")
def stacking(): return prop(root, '_NET_CLIENT_LIST_STACKING', Xatom.WINDOW)
def real_order():
    kids = root.query_tree().children
    fr = {frame(w).id: w.id for w in (a, b, c)}
    return [fr[k.id] for k in kids if k.id in fr]
check("stacking = redoslijed na serveru", stacking() == real_order(), (stacking(), real_order()))
check("zadnje otvoreni je na vrhu", stacking()[-1] == c.id)
msg(a, '_NET_ACTIVE_WINDOW', [2, 0, 0])
check("aktivacija podiže A na vrh liste", stacking()[-1] == a.id and stacking() == real_order(), stacking())
check("sva tri prozora su u listi", sorted(stacking()) == sorted([a.id, b.id, c.id]))

# ---- sticky
msg(b, '_NET_WM_STATE', [1, A('_NET_WM_STATE_STICKY'), 0])
check("STICKY: _NET_WM_STATE ima STICKY", A('_NET_WM_STATE_STICKY') in state(b))
check("STICKY: _NET_WM_DESKTOP = 0xFFFFFFFF", prop(b, '_NET_WM_DESKTOP', Xatom.CARDINAL) == [0xFFFFFFFF])
msg(root, '_NET_CURRENT_DESKTOP', [1])
check("prešli na prostor 2", desktop() == 1)
check("sticky prozor je i dalje vidljiv", viewable(frame(b)))
check("obični prozor je sakriven", not viewable(frame(a)))
msg(root, '_NET_CURRENT_DESKTOP', [0])
check("nazad: sticky i obični vidljivi", viewable(frame(b)) and viewable(frame(a)))
msg(b, '_NET_WM_STATE', [0, A('_NET_WM_STATE_STICKY'), 0])
check("STICKY uklonjen: desktop = trenutni", prop(b, '_NET_WM_DESKTOP', Xatom.CARDINAL) == [0] and A('_NET_WM_STATE_STICKY') not in state(b))
msg(root, '_NET_CURRENT_DESKTOP', [1])
check("bez STICKY b se sakriva na drugom prostoru", not viewable(frame(b)))
msg(root, '_NET_CURRENT_DESKTOP', [0])
# preko _NET_WM_DESKTOP = 0xFFFFFFFF
msg(c, '_NET_WM_DESKTOP', [0xFFFFFFFF])
check("_NET_WM_DESKTOP 0xFFFFFFFF = sticky", A('_NET_WM_STATE_STICKY') in state(c))

# ---- skip taskbar / pager
s = mk(d, "skip", state=('_NET_WM_STATE_SKIP_TASKBAR', '_NET_WM_STATE_SKIP_PAGER'))
check("početni SKIP_* ostaju u _NET_WM_STATE", A('_NET_WM_STATE_SKIP_TASKBAR') in state(s) and A('_NET_WM_STATE_SKIP_PAGER') in state(s), state(s))
msg(s, '_NET_WM_STATE', [0, A('_NET_WM_STATE_SKIP_TASKBAR'), 0])
check("SKIP_TASKBAR se uklanja porukom, PAGER ostaje", A('_NET_WM_STATE_SKIP_TASKBAR') not in state(s) and A('_NET_WM_STATE_SKIP_PAGER') in state(s), state(s))
msg(s, '_NET_WM_STATE', [1, A('_NET_WM_STATE_SKIP_TASKBAR'), 0])
check("SKIP_TASKBAR se dodaje porukom", A('_NET_WM_STATE_SKIP_TASKBAR') in state(s))

# ---- ping: zamrznut program (druga veza, da ubijanje ne obori test)
d2 = display.Display()
hung = mk(d2, "hung", protocols=('WM_DELETE_WINDOW', '_NET_WM_PING'))
msg(hung, '_NET_CLOSE_WINDOW', [0, 1])
got = []
while d2.pending_events():
    e = d2.next_event()
    if e.type == X.ClientMessage: got.append(d2.get_atom_name(e.data[1][0]))
check("zatvaranje šalje WM_DELETE_WINDOW i _NET_WM_PING", 'WM_DELETE_WINDOW' in got and '_NET_WM_PING' in got, got)
time.sleep(6)                                    # rok od 5 s
alive = True
try: hung.get_geometry()
except Exception: alive = False
check("program bez odgovora još živi posle prvog zatvaranja", alive)
msg(hung, '_NET_CLOSE_WINDOW', [0, 1])
time.sleep(0.5)
dead = False
try: d2.sync(); hung.get_geometry()
except Exception: dead = True
check("drugo zatvaranje ubija zamrznut program", dead)

# ---- ping: program koji odgovara se ne ubija
d3 = display.Display()
ok = mk(d3, "ok", protocols=('WM_DELETE_WINDOW', '_NET_WM_PING'))
msg(ok, '_NET_CLOSE_WINDOW', [0, 1])
pong = False
while d3.pending_events():
    e = d3.next_event()
    if e.type == X.ClientMessage and d3.get_atom_name(e.data[1][0]) == '_NET_WM_PING':
        ev = protocol.event.ClientMessage(window=d3.screen().root, client_type=d3.intern_atom('WM_PROTOCOLS'),
                                          data=(32, [e.data[1][0], e.data[1][1], ok.id, 0, 0]))
        d3.screen().root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d3.flush(); pong = True
check("program je dobio ping", pong)
time.sleep(6)
msg(ok, '_NET_CLOSE_WINDOW', [0, 1])
time.sleep(0.5)
alive = True
try: d3.sync(); ok.get_geometry()
except Exception: alive = False
check("program koji odgovara na ping NIJE ubijen", alive)

print("ALL OK" if not fails else "FAILED: %s" % fails)
sys.exit(1 if fails else 0)
