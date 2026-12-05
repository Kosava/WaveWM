# Smoke test: program koji na X (WM_DELETE_WINDOW) samo sakrije prozor u tray i kasnije ga ponovo prikaže
# (Steam, qBittorrent, DroidDeck…). Pokreće se preko tests/tray_smoke.sh (WM pod Xvfb-om).
import sys, time
from Xlib import X, display, Xatom, protocol
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)

def pump(secs, win, answer_ping, deleted):
    """Obradi događaje kao program: na DELETE sakrij prozor (unmap + sintetički UnmapNotify na root, kao Qt)."""
    end = time.time() + secs
    while time.time() < end:
        while d.pending_events():
            ev = d.next_event()
            if ev.type == X.ClientMessage and ev.window.id == win.id:
                if ev.client_type == A('WM_PROTOCOLS'):
                    proto = ev.data[1][0]
                    if proto == A('WM_DELETE_WINDOW'):
                        deleted.append(time.time())
                        win.unmap(); 
                        e = protocol.event.UnmapNotify(event=root, window=win, from_configure=False)
                        root.send_event(e, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
                        d.sync()
                    elif proto == A('_NET_WM_PING') and answer_ping:
                        data = list(ev.data[1]); 
                        r = protocol.event.ClientMessage(window=root, client_type=A('WM_PROTOCOLS'), data=(32, data))
                        root.send_event(r, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
                        d.sync()
        time.sleep(0.05)

def mk(title, cls):
    w = root.create_window(100, 100, 300, 200, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                           background_pixel=0xffffff, event_mask=X.StructureNotifyMask)
    w.set_wm_name(title); w.set_wm_class(cls, cls.capitalize())
    w.change_property(A('WM_PROTOCOLS'), Xatom.ATOM, 32, [A('WM_DELETE_WINDOW'), A('_NET_WM_PING')])
    w.map(); d.sync(); time.sleep(0.5)
    return w

def close_req(w):
    e = protocol.event.ClientMessage(window=w, client_type=A('_NET_CLOSE_WINDOW'), data=(32, [0, 1, 0, 0, 0]))
    root.send_event(e, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.sync()

def prop(w, name, typ=Xatom.CARDINAL):
    p = w.get_full_property(A(name), typ); return list(p.value) if p else None
def frame(w): return w.query_tree().parent
def alive(w):
    try: w.get_geometry(); return True
    except Exception: return False
def client_list(): return prop(root, '_NET_CLIENT_LIST', Xatom.WINDOW) or []
def active(): 
    p = prop(root, '_NET_ACTIVE_WINDOW', Xatom.WINDOW); return p[0] if p else 0

for answer_ping in (False, True):
    tag = "ping odgovoren" if answer_ping else "ping BEZ odgovora"
    other = mk("Drugi", "other")
    tray = mk("Tray program", "trayapp")
    deleted = []
    check(f"[{tag}] tray prozor je fokusiran", active() == tray.id, hex(active()))
    close_req(tray); pump(1.0, tray, answer_ping, deleted)
    check(f"[{tag}] program je dobio WM_DELETE_WINDOW", len(deleted) == 1, deleted)
    check(f"[{tag}] prozor nije ubijen (sakriven je)", alive(tray))
    check(f"[{tag}] frame sakrivenog prozora nije prikazan", frame(tray).get_attributes().map_state == X.IsUnmapped)
    check(f"[{tag}] fokus je prešao na drugi prozor", active() == other.id, hex(active()))
    check(f"[{tag}] sakriven prozor nije u _NET_CLIENT_LIST (nema ga u panelu)", tray.id not in client_list(), [hex(x) for x in client_list()])
    pump(6.5, tray, answer_ping, deleted)        # duže od PING_TIMEOUT (5 s)
    tray.map(); d.sync(); time.sleep(0.6)          # klik na tray ikonu: program ponovo prikaže prozor
    check(f"[{tag}] prozor se vratio (frame prikazan)", frame(tray).get_attributes().map_state == X.IsViewable)
    check(f"[{tag}] vraćen prozor je u _NET_CLIENT_LIST", tray.id in client_list())
    check(f"[{tag}] vraćen prozor dobija fokus", active() == tray.id, hex(active()))
    close_req(tray); pump(1.0, tray, answer_ping, deleted)
    check(f"[{tag}] drugo X: program opet dobija DELETE, a nije ubijen", len(deleted) == 2 and alive(tray), (len(deleted), alive(tray)))
    tray.map(); d.sync(); time.sleep(0.4)
    for w in (tray, other):
        try: w.destroy()
        except Exception: pass
    d.sync(); time.sleep(0.4)

print("\n%d neuspjelih" % len(fails))
sys.exit(1 if fails else 0)
