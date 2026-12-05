# Preporuke iz docs/AUDIT.md (R2–R5): vrijeme u WM_TAKE_FOCUS, zaštita od krađe fokusa,
# ReparentNotify (program odnosi prozor iz okvira), podizanje ugniježđenih dijaloga i sticky „iznad“ prozora.
import time
from Xlib import X, display, Xatom
from Xlib.protocol import event

d = display.Display()
s = d.screen(); root = s.root
A = lambda n: d.intern_atom(n)
results = []
def check(name, ok, info=""):
    results.append((name, ok)); print(("PASS " if ok else "FAIL ") + name, info, flush=True)

def mk(name, user_time=None, transient=None, states=(), protocols=()):
    w = root.create_window(40, 40, 300, 200, 0, s.root_depth, X.InputOutput,
                           background_pixel=s.white_pixel,
                           event_mask=X.StructureNotifyMask | X.PropertyChangeMask)
    w.set_wm_name(name); w.set_wm_class(name, name)
    if user_time is not None:
        w.change_property(A("_NET_WM_USER_TIME"), Xatom.CARDINAL, 32, [user_time])
    if transient is not None:
        w.set_wm_transient_for(transient)
    if states:
        w.change_property(A("_NET_WM_STATE"), Xatom.ATOM, 32, [A(x) for x in states])
    if protocols:
        w.change_property(A("WM_PROTOCOLS"), Xatom.ATOM, 32, [A(x) for x in protocols])
    w.map(); d.sync(); time.sleep(0.35)
    return w

def active():
    p = root.get_full_property(A("_NET_ACTIVE_WINDOW"), Xatom.WINDOW)
    return p.value[0] if p and len(p.value) else 0
def clients():
    p = root.get_full_property(A("_NET_CLIENT_LIST"), Xatom.WINDOW)
    return list(p.value) if p else []
def wm_state(w):
    p = w.get_full_property(A("_NET_WM_STATE"), Xatom.ATOM)
    return list(p.value) if p else []
def frame(w):
    return w.query_tree().parent.id
def stack():
    return [c.id for c in root.query_tree().children]
def activate(w, source=2):
    ev = event.ClientMessage(window=w, client_type=A("_NET_ACTIVE_WINDOW"),
                             data=(32, [source, X.CurrentTime, 0, 0, 0]))
    root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.sync()
    time.sleep(0.35)
def desktop(i):
    ev = event.ClientMessage(window=root, client_type=A("_NET_CURRENT_DESKTOP"), data=(32, [i, 0, 0, 0, 0]))
    root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.sync()
    time.sleep(0.35)

# --- R3: zaštita od krađe fokusa -------------------------------------------------------------
a = mk("radim", user_time=1000)
check("R3 prvi prozor dobija fokus", active() == a.id)
b = mk("ne_zeli_fokus", user_time=0)
check("R3 _NET_WM_USER_TIME=0 → ne preuzima fokus", active() == a.id, hex(active()))
check("R3 … nego traži pažnju", A("_NET_WM_STATE_DEMANDS_ATTENTION") in wm_state(b))
st = stack()
check("R3 … i ostaje ispod aktivnog", st.index(frame(b)) < st.index(frame(a)))
c = mk("stari_klik", user_time=500)
check("R3 starije vrijeme od aktivnog → bez fokusa", active() == a.id)
dlg = mk("dijalog", user_time=0, transient=a)
check("R3 dijalog aktivnog prozora dobija fokus uvijek", active() == dlg.id, hex(active()))
e = mk("novi_klik", user_time=5000)
check("R3 novije vrijeme → dobija fokus", active() == e.id)
f = mk("bez_vremena")
check("R3 prozor bez _NET_WM_USER_TIME → dobija fokus (kao ranije)", active() == f.id)
for w in (b, c, dlg, e, f): w.destroy()
d.sync(); time.sleep(0.3)

# --- R2: pravo vrijeme u WM_TAKE_FOCUS --------------------------------------------------------
t = mk("java", protocols=("WM_TAKE_FOCUS", "WM_DELETE_WINDOW"))
t.change_property(A("_ZAGRIJAVANJE"), Xatom.CARDINAL, 32, [1]); d.sync(); time.sleep(0.2)  # PropertyNotify nosi vrijeme
activate(a); activate(t)
times = []
while d.pending_events():
    ev = d.next_event()
    if ev.type == X.ClientMessage and ev.window.id == t.id and ev.client_type == A("WM_PROTOCOLS") \
            and ev.data[1][0] == A("WM_TAKE_FOCUS"):
        times.append(ev.data[1][1])
check("R2 WM_TAKE_FOCUS je stigao", bool(times), str(times))
check("R2 … sa pravim vremenom (ne CurrentTime)", bool(times) and times[-1] != 0, str(times))
t.destroy(); d.sync(); time.sleep(0.3)

# --- R4: program odnosi prozor iz okvira (XEmbed i sl.) ----------------------------------------
g = mk("odlazim")
old_frame = frame(g)
host = root.create_window(600, 400, 200, 200, 0, s.root_depth, X.InputOutput,
                          background_pixel=s.black_pixel, override_redirect=True)
host.map(); d.sync()
g.reparent(host, 0, 0); d.sync(); time.sleep(0.4)
check("R4 prozor više nije u _NET_CLIENT_LIST", g.id not in clients())
check("R4 stari okvir je uništen", old_frame not in stack())
check("R4 prozor ostaje kod programa", g.query_tree().parent.id == host.id)
check("R4 fokus je prešao dalje", active() != g.id)
host.destroy(); d.sync(); time.sleep(0.3)

# --- R5: dijalog dijaloga i sticky „iznad“ prozori -------------------------------------------
m = mk("glavni", user_time=10000)
d1 = mk("dijalog1", user_time=10001, transient=m)
d2 = mk("dijalog2", user_time=10002, transient=d1)
o = mk("drugi", user_time=10003)
activate(o); activate(m)
st = stack()
check("R5 ugniježđeni dijalozi iznad glavnog",
      st.index(frame(m)) < st.index(frame(d1)) < st.index(frame(d2)), "")
check("R5 drugi prozor ispod glavnog", st.index(frame(o)) < st.index(frame(m)))
nd = root.get_full_property(A("_NET_NUMBER_OF_DESKTOPS"), Xatom.CARDINAL)
if nd and nd.value[0] >= 2:
    sticky = mk("svuda_iznad", user_time=10004, states=("_NET_WM_STATE_ABOVE", "_NET_WM_STATE_STICKY"))
    desktop(1)
    w2 = mk("na_drugom", user_time=10005)
    activate(w2)
    st = stack()
    check("R5 sticky ABOVE ostaje iznad na drugom prostoru", st.index(frame(sticky)) > st.index(frame(w2)))
    desktop(0)
else:
    check("R5 (bar 2 radna prostora)", False, str(nd))

# --- R1: providni (ARGB) prozori dobijaju 32-bitni okvir ------------------------------------
vis32 = None
for dep in s.allowed_depths:
    if dep.depth == 32 and dep.visuals:
        vis32 = dep.visuals[0].visual_id
if vis32:
    cmap = root.create_colormap(vis32, X.AllocNone)
    t = root.create_window(60, 60, 320, 200, 0, 32, X.InputOutput, vis32,
                           background_pixel=0x40000000, border_pixel=0, colormap=cmap,
                           event_mask=X.StructureNotifyMask)
    t.set_wm_name("providan"); t.map(); d.sync(); time.sleep(0.4)
    fr = t.query_tree().parent
    check("R1 okvir providnog prozora je 32-bitni", fr.get_geometry().depth == 32)
    img = fr.get_image(16, 0, 200, 4, X.ZPixmap, 0xffffffff).data
    alphas = set(img[3::4])
    check("R1 titlebar okvira je neproziran (alfa 255)", alphas == {255}, str(sorted(alphas)[:5]))
    side = fr.get_image(0, 60, 1, 10, X.ZPixmap, 0xffffffff).data
    check("R1 rub okvira je neproziran", set(side[3::4]) == {255}, str(set(side[3::4])))
    activate(t); activate(a); activate(t)
    img = fr.get_image(16, 0, 200, 4, X.ZPixmap, 0xffffffff).data
    check("R1 titlebar ostaje neproziran poslije promjene fokusa", set(img[3::4]) == {255})
    t.destroy(); d.sync(); time.sleep(0.3)
    plain = mk("obican")
    check("R1 običan prozor zadržava 24-bitni okvir", plain.query_tree().parent.get_geometry().depth == s.root_depth)
    plain.destroy(); d.sync()
else:
    print("SKIP R1: X server nema 32-bitni visual")

# --- Položaj koji traži program (bag: „Svojstva“ sa naslovom iznad ekrana) -------------------
dock = root.create_window(0, 0, s.width_in_pixels, 30, 0, s.root_depth, X.InputOutput, background_pixel=s.black_pixel)
dock.change_property(A("_NET_WM_WINDOW_TYPE"), Xatom.ATOM, 32, [A("_NET_WM_WINDOW_TYPE_DOCK")])
dock.change_property(A("_NET_WM_STRUT_PARTIAL"), Xatom.CARDINAL, 32, [0, 0, 30, 0, 0, 0, 0, 0, 0, s.width_in_pixels - 1, 0, 0])
dock.map(); d.sync(); time.sleep(0.4)
p = mk("svojstva", user_time=20000)
fr = p.query_tree().parent
p.configure(x=0, y=0); d.sync(); time.sleep(0.4)
g = fr.get_geometry()
check("položaj: zahtjev (0,0) ne sakriva naslov iznad ekrana", g.y >= 0, f"okvir ({g.x}, {g.y})")
check("položaj: … ni ispod gornjeg panela", g.y >= 30, f"okvir y={g.y}")
p.configure(x=s.width_in_pixels - 50, y=s.height_in_pixels - 50); d.sync(); time.sleep(0.4)
g = fr.get_geometry()
inside = g.x + g.width <= s.width_in_pixels and g.y + g.height <= s.height_in_pixels
check("položaj: program ne može izgurati prozor van ekrana", inside, f"okvir ({g.x}, {g.y}) {g.width}x{g.height}")
p.configure(x=200, y=150); d.sync(); time.sleep(0.4)
g = fr.get_geometry()
check("položaj: ispravan zahtjev se poštuje tačno (okvir, NorthWest)", (g.x, g.y) == (200, 150), f"okvir na ({g.x}, {g.y})")
p.configure(width=4000, height=3000); d.sync(); time.sleep(0.4)
g = fr.get_geometry()
check("položaj: prevelik prozor i dalje ima naslov na ekranu", g.y >= 30 and g.x + g.width > 0, f"okvir ({g.x}, {g.y})")
p.destroy(); dock.destroy(); d.sync(); time.sleep(0.3)

# --- BUG-001/003/004 (testiranje na pravoj mašini) --------------------------------------------
import subprocess
W, H = s.width_in_pixels, s.height_in_pixels
dock = root.create_window(0, H - 36, W, 36, 0, s.root_depth, X.InputOutput, background_pixel=s.black_pixel)
dock.change_property(A("_NET_WM_WINDOW_TYPE"), Xatom.ATOM, 32, [A("_NET_WM_WINDOW_TYPE_DOCK")])
dock.change_property(A("_NET_WM_STRUT_PARTIAL"), Xatom.CARDINAL, 32, [0, 0, 0, 36, 0, 0, 0, 0, 0, 0, 0, W - 1])
dock.map(); d.sync(); time.sleep(0.4)
# Firefox/LibreOffice: zapamćeno „maksimizovano“ + veličina celog ekrana
mx = root.create_window(0, 0, W, H, 0, s.root_depth, X.InputOutput, background_pixel=s.white_pixel,
                        event_mask=X.StructureNotifyMask)
mx.set_wm_name("bio_maksimizovan")
mx.change_property(A("_NET_WM_STATE"), Xatom.ATOM, 32, [A("_NET_WM_STATE_MAXIMIZED_VERT"), A("_NET_WM_STATE_MAXIMIZED_HORZ")])
mx.map(); d.sync(); time.sleep(0.5)
g = mx.query_tree().parent.get_geometry()
check("BUG-001 prozor koji javlja „maksimizovan“ otvara se maksimizovan",
      A("_NET_WM_STATE_MAXIMIZED_VERT") in wm_state(mx), str(wm_state(mx)))
check("BUG-001 … i ne ide ispod donjeg panela", g.y + g.height + 2 * g.border_width <= H - 36, f"okvir {g.y}+{g.height}")
# odbijen zahtev (maksimizovan prozor traži drugu veličinu) mora dobiti odgovor
while d.pending_events(): d.next_event()
mx.configure(width=300, height=200); d.sync(); time.sleep(0.4)
got = []
while d.pending_events():
    ev = d.next_event()
    if ev.type == X.ConfigureNotify and ev.window.id == mx.id: got.append(ev)
check("BUG-003 odbijen zahtev za veličinu dobija ConfigureNotify (GTK ne „zaledi“)", any(e.send_event for e in got), f"{len(got)} događaja")
mx.destroy(); d.sync(); time.sleep(0.3)
# prevelik prozor (npr. zapamćena veličina sa većeg monitora) staje na radnu površinu
big = root.create_window(0, 0, W + 600, H + 400, 0, s.root_depth, X.InputOutput, background_pixel=s.white_pixel)
big.set_wm_name("prevelik"); big.map(); d.sync(); time.sleep(0.5)
g = big.query_tree().parent.get_geometry()
check("BUG-001 prevelik prozor se smanji da stane iznad panela",
      g.y >= 0 and g.y + g.height + 2 * g.border_width <= H - 36 and g.x + g.width <= W, f"okvir ({g.x},{g.y}) {g.width}x{g.height}")
big.destroy(); dock.destroy(); d.sync(); time.sleep(0.3)
# Java/GTK pre mapiranja pita za debljinu okvira
jw = root.create_window(10, 10, 300, 200, 0, s.root_depth, X.InputOutput)
ev = event.ClientMessage(window=jw, client_type=A("_NET_REQUEST_FRAME_EXTENTS"), data=(32, [0, 0, 0, 0, 0]))
root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.sync(); time.sleep(0.4)
fe = jw.get_full_property(A("_NET_FRAME_EXTENTS"), Xatom.CARDINAL)
check("BUG-004 _NET_REQUEST_FRAME_EXTENTS dobija odgovor (Java/JOSM)", fe is not None and len(fe.value) == 4 and fe.value[2] > 0,
      str(list(fe.value) if fe else None))
jw.destroy()
# klik u neaktivan prozor i dalje ga fokusira (aktivni prozor nema grab, neaktivni ima)
c1 = mk("klik1", user_time=30000); c2 = mk("klik2", user_time=30001)
g1 = c1.query_tree().parent.get_geometry(); g2 = c2.query_tree().parent.get_geometry()
x1, y1 = g1.x + 40, g1.y + 60
subprocess.run(["xdotool", "mousemove", str(x1), str(y1), "click", "1"]); time.sleep(0.5)
covered = active() != c1.id
if covered:      # klik je pao na klik2 koji ga prekriva: pomeri klik1 pa ponovi
    c1.configure(x=700, y=420); d.sync(); time.sleep(0.4); g1 = c1.query_tree().parent.get_geometry()
    subprocess.run(["xdotool", "mousemove", str(g1.x + 60), str(g1.y + 80), "click", "1"]); time.sleep(0.5)
check("klik u neaktivan prozor ga fokusira", active() == c1.id, hex(active()))
c2.configure(x=950, y=60); d.sync(); time.sleep(0.4)        # na slobodno mesto (ranije test-prozore ne prekriva)
g2 = c2.query_tree().parent.get_geometry()
subprocess.run(["xdotool", "mousemove", str(g2.x + 60), str(g2.y + 80), "click", "1"]); time.sleep(0.5)
check("… i obrnuto (bivši aktivni opet hvata klik)", active() == c2.id, hex(active()))
c1.destroy(); c2.destroy(); d.sync()

# --- Početni položaj koji traži program (USPosition/PPosition, kao KWin/Mutter) ---------------
import os, signal
from Xlib import Xutil
def mkpos(name, x, y, flags=0, gravity=None):
    w = root.create_window(x, y, 300, 200, 0, s.root_depth, X.InputOutput, background_pixel=s.white_pixel)
    w.set_wm_name(name); w.set_wm_class(name, name)
    if flags or gravity:
        kw = {"flags": flags | (Xutil.PWinGravity if gravity else 0), "x": x, "y": y}
        if gravity: kw["win_gravity"] = gravity
        w.set_wm_normal_hints(**kw)
    w.map(); d.sync(); time.sleep(0.4)
    return w
def client_pos(w):
    t = w.translate_coords(root, 0, 0)
    return (-t.x, -t.y)
def frame_pos(w):
    g = w.query_tree().parent.get_geometry(); return (g.x, g.y)
u1 = mkpos("us_nw", 300, 250, Xutil.USPosition)
check("položaj: USPosition (Qt setGeometry/move pre prikaza) — okvir na traženom mestu", frame_pos(u1) == (300, 250), str(frame_pos(u1)))
u2 = mkpos("us_static", 420, 330, Xutil.USPosition, gravity=X.StaticGravity)
check("položaj: USPosition + StaticGravity (Qt, sačuvana geometrija) — sam prozor na traženom mestu",
      client_pos(u2) == (420, 330), str(client_pos(u2)))
u3 = mkpos("p_pos", 500, 120, Xutil.PPosition)
check("položaj: PPosition se poštuje", frame_pos(u3) == (500, 120), str(frame_pos(u3)))
u4 = mkpos("p_nula", 0, 0, Xutil.PPosition)
check("položaj: PPosition (0, 0) se zanemaruje (kaskada)", frame_pos(u4) != (0, 0), str(frame_pos(u4)))
u5 = mkpos("van_ekrana", 5000, 5000, Xutil.USPosition)
g = u5.query_tree().parent.get_geometry()
check("položaj: traženo van ekrana — prozor ceo na ekranu",
      0 <= g.x and g.x + g.width <= W and 0 <= g.y and g.y + g.height <= H, f"okvir ({g.x},{g.y})")
u6 = mkpos("bez_zastavica", 700, 500)
check("položaj: bez USPosition/PPosition WM bira (kaskada)", frame_pos(u6) != (700, 500), str(frame_pos(u6)))
# WM se ponovo pokrene (npr. posle pada): prozori ostaju gde su bili na ekranu
before = {w.id: client_pos(w) for w in (u1, u2, u6)}
bin_ = os.environ.get("WAVEWM_BIN_ABS")
if bin_:
    subprocess.run(["pkill", "-TERM", "-x", "wavewm"]); time.sleep(1.0)
    wm = subprocess.Popen([bin_], stdout=open(os.environ.get("WAVEWM_LOG", "/dev/null"), "a"), stderr=subprocess.STDOUT)
    open(os.environ["WAVEWM_PIDFILE"], "w").write(str(wm.pid))
    time.sleep(1.5)
    after = {w.id: client_pos(w) for w in (u1, u2, u6)}
    framed = all(w.query_tree().parent.id != root.id for w in (u1, u2, u6))
    check("restart WM-a: prozori ponovo dobijaju okvir", framed)
    check("restart WM-a: prozori ostaju na istom mestu", after == before, f"{before} → {after}")
else:
    print("SKIP restart: nema WAVEWM_BIN_ABS")
for w in (u1, u2, u3, u4, u5, u6): w.destroy()
d.sync()

bad = [n for n, ok in results if not ok]
print(f"REZULTAT: {len(bad)} neuspjelih od {len(results)}", bad if bad else "")
