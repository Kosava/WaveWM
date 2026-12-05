# Neprijateljski i bagoviti klijenti (ogromni prozori, smeće u svojstvima i porukama, trke): WM mora preživjeti i ne smije curiti frame-ove.
import sys, time, random, struct
from Xlib import X, display, Xatom
from Xlib.protocol import event

d = display.Display()
s = d.screen(); root = s.root
A = lambda n: d.intern_atom(n)
results = []
def alive():
    # živ WM reparentira novi prozor u frame
    try:
        w = root.create_window(0, 0, 50, 50, 0, s.root_depth, X.InputOutput, background_pixel=s.white_pixel)
        w.map(); d.sync()
        for _ in range(20):
            time.sleep(0.05)
            if w.query_tree().parent.id != root.id:
                w.destroy(); d.sync(); return True
        w.destroy(); d.sync(); return False
    except Exception as e:
        return False
def mk(w=200, h=150, x=10, y=10):
    win = root.create_window(x, y, w, h, 0, s.root_depth, X.InputOutput, background_pixel=s.white_pixel,
                             event_mask=X.StructureNotifyMask | X.PropertyChangeMask)
    return win
def check(name, ok, info=""):
    results.append((name, ok)); print(("PASS " if ok else "FAIL ") + name, info, flush=True)
def frames():
    return len(root.query_tree().children)

base = frames()
case = sys.argv[1] if len(sys.argv) > 1 else "all"

def run(name, fn):
    if case not in ("all", name): return
    try:
        fn()
    except Exception as e:
        print("  (izuzetak u klijentu:", e, ")")
    time.sleep(0.4)
    check(name + ": WM živ", alive())

# 1. ogroman prozor (prelivanje u16/i16 pri računanju frame-a)
def huge():
    w = mk(65535, 65535); w.map(); d.sync(); time.sleep(0.3)
    w.configure(width=40000, height=40000); d.sync(); time.sleep(0.2)
    w.destroy(); d.sync()
run("ogroman_prozor", huge)

# 2. WM_NORMAL_HINTS sa nulama, min>max, inc=0, ogromne vrijednosti
def bad_hints():
    for words in ([0x370, 0,0,0,0, 0,0, 0,0, 0,0, 0,0,0,0, 0,0,0],
                  [0xffffffff]*18,
                  [0x30, 0,0,0,0, 500,500, 10,10, 0,0, 0,0,0,0, 0,0,0],
                  [0x50, 0,0,0,0, 0,0, 0,0, 0,0, 0,0,0,0, 0,0,0],
                  [0x1]):
        w = mk(); w.change_property(Xatom.WM_NORMAL_HINTS, Xatom.WM_SIZE_HINTS, 32, words); w.map(); d.sync(); time.sleep(0.15)
        w.configure(width=1, height=1); d.sync(); time.sleep(0.05)
        w.destroy(); d.sync()
run("losi_size_hints", bad_hints)

# 3. uništen odmah nakon map (trka MapRequest ↔ reparent)
def race():
    for i in range(150):
        w = mk(); w.map(); w.destroy()
    d.sync()
run("trka_map_destroy", race)

# 4. map/unmap/map brzo, pa destroy
def flap():
    ws = [mk() for _ in range(20)]
    for _ in range(10):
        for w in ws: w.map()
        for w in ws: w.unmap()
    d.sync(); time.sleep(0.3)
    for w in ws: w.destroy()
    d.sync()
run("map_unmap_flap", flap)

# 5. ClientMessage-i sa smećem / van opsega / na nepostojeće prozore
def garbage_msgs():
    w = mk(); w.map(); d.sync(); time.sleep(0.3)
    names = ['_NET_ACTIVE_WINDOW','_NET_WM_STATE','_NET_WM_DESKTOP','_NET_CURRENT_DESKTOP','_NET_WM_MOVERESIZE',
             'WM_CHANGE_STATE','_NET_SHOWING_DESKTOP','WM_PROTOCOLS']
    rnd = random.Random(1)
    for i in range(400):
        target = rnd.choice([w.id, 0x1fffff, root.id, 0])
        data = [rnd.choice([0, 1, 2, 3, 8, 11, 0xffffffff, 0x7fffffff, rnd.getrandbits(32)]) for _ in range(5)]
        ev = event.ClientMessage(window=d.create_resource_object('window', target) if target else root,
                                 client_type=A(rnd.choice(names)), data=(32, data))
        root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
    d.sync(); time.sleep(0.5)
    # završi eventualni moveresize
    ev = event.ClientMessage(window=w, client_type=A('_NET_WM_MOVERESIZE'), data=(32, [0,0,11,1,0]))
    root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.sync()
    w.destroy(); d.sync()
run("smece_client_message", garbage_msgs)

# 6. smeće u svojstvima (kratka/pogrešna) koja WM čita
def garbage_props():
    w = mk()
    w.change_property(A('_NET_WM_WINDOW_TYPE'), Xatom.ATOM, 32, [0xdeadbeef]*50)
    w.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, [2])
    w.change_property(Xatom.WM_HINTS, Xatom.WM_HINTS, 32, [0xffffffff])
    w.change_property(Xatom.WM_TRANSIENT_FOR, Xatom.WINDOW, 32, [w.id])        # sam sebi roditelj
    w.change_property(A('_NET_WM_NAME'), A('UTF8_STRING'), 8, b'\xff\xfe\xc3(' * 500)
    w.change_property(Xatom.WM_CLASS, Xatom.STRING, 8, b'\x00\x00\x00')
    w.change_property(A('_NET_WM_STATE'), Xatom.ATOM, 32, [A('_NET_WM_STATE_FULLSCREEN'), A('_NET_WM_STATE_HIDDEN'), 0])
    w.map(); d.sync(); time.sleep(0.3)
    for i in range(30):
        w.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, [2, 0, i % 2, 0, 0])
        w.change_property(Xatom.WM_NORMAL_HINTS, Xatom.WM_SIZE_HINTS, 32, [0x30] + [i]*17)
    d.sync(); time.sleep(0.3)
    w.destroy(); d.sync()
run("smece_svojstva", garbage_props)

# 7. dock sa ludim strutom
def bad_dock():
    w = mk(100, 30)
    w.change_property(A('_NET_WM_WINDOW_TYPE'), Xatom.ATOM, 32, [A('_NET_WM_WINDOW_TYPE_DOCK')])
    w.change_property(A('_NET_WM_STRUT_PARTIAL'), Xatom.CARDINAL, 32, [0xffffffff]*12)
    w.map(); d.sync(); time.sleep(0.3)
    w.change_property(A('_NET_WM_STRUT'), Xatom.CARDINAL, 32, [5000, 5000, 5000, 5000]); d.sync(); time.sleep(0.3)
    n = mk(); n.map(); d.sync(); time.sleep(0.3)
    n.destroy(); w.destroy(); d.sync()
run("ludi_strut", bad_dock)

# 8. ConfigureRequest sa ekstremnim koordinatama
def wild_configure():
    w = mk(); w.map(); d.sync(); time.sleep(0.2)
    for (x, y, ww, hh) in [(-32768, -32768, 1, 1), (32767, 32767, 65535, 1), (0, 0, 65535, 65535), (-5, -5, 3, 3)]:
        w.configure(x=x, y=y, width=ww, height=hh); d.sync(); time.sleep(0.05)
    w.destroy(); d.sync()
run("divlji_configure", wild_configure)

# 9. transient lanac i ciklus
def transient_cycle():
    a = mk(); b = mk()
    a.change_property(Xatom.WM_TRANSIENT_FOR, Xatom.WINDOW, 32, [b.id])
    b.change_property(Xatom.WM_TRANSIENT_FOR, Xatom.WINDOW, 32, [a.id])
    a.map(); b.map(); d.sync(); time.sleep(0.3)
    a.destroy(); b.destroy(); d.sync()
run("transient_ciklus", transient_cycle)

# 10. naslov sa NUL bajtom i kontrolnim znakovima (neki programi šalju "\0" na kraju naslova);
#     GLib odbija NUL, pa bi crtanje titlebara/Alt+Tab-a palo pri svakoj promeni naslova
def nul_title():
    w = mk(); w.map(); d.sync(); time.sleep(0.3)
    for i in range(40):
        w.change_property(A('_NET_WM_NAME'), A('UTF8_STRING'), 8, b'Dokument\x00' + str(i).encode() + b'\x1b[31m\x07')
        w.change_property(Xatom.WM_NAME, Xatom.STRING, 8, b'stari\x00naslov')
        d.sync(); time.sleep(0.01)
    time.sleep(0.3)
    w.destroy(); d.sync()
run("nul_u_naslovu", nul_title)

time.sleep(0.5)
leak = frames() - base
check("nema zaostalih frame-ova", leak <= 0, f"(razlika {leak})")
print("REZULTAT:", sum(1 for _, ok in results if not ok), "neuspjelih")
