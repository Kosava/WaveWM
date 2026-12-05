# Smoke test: [[rules]] iz appearance.toml (radni prostor, veličina, above, sticky, titlebar, maximized).
# WM pod Xvfb-om, pa `python3 -I tests/rules_smoke.py` (DISPLAY=:N). Ekran 1280x800.
import sys, time
from Xlib import X, display, Xatom
d = display.Display(); root = d.screen().root
A = lambda n: d.intern_atom(n)
fails = []
def check(name, cond, info=""):
    print(("PASS " if cond else "FAIL ") + name, info)
    if not cond: fails.append(name)
def mk(title, cls=None, motif=None, w=300, h=200):
    win = root.create_window(100, 100, w, h, 0, d.screen().root_depth, X.InputOutput, X.CopyFromParent,
                             background_pixel=0xffffff, event_mask=X.PropertyChangeMask)
    win.set_wm_name(title)
    if cls: win.set_wm_class(cls[0], cls[1])
    if motif is not None:
        win.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, motif)
    win.map(); d.sync(); time.sleep(0.5)
    return win
def prop(w, name, typ=Xatom.CARDINAL):
    p = w.get_full_property(A(name), typ); return list(p.value) if p else None
def geo(w): return w.get_geometry()
def frame(w): return w.query_tree().parent
def states(w): return prop(w, '_NET_WM_STATE', Xatom.ATOM) or []
def cur(): return prop(root, '_NET_CURRENT_DESKTOP')[0]

plain = mk("Obican", ("plain", "Plain"))
check("bez pravila: prozor na trenutnom prostoru", prop(plain, '_NET_WM_DESKTOP') == [0], prop(plain, '_NET_WM_DESKTOP'))
nth = geo(plain).y
check("bez pravila: ima titlebar i svoju veličinu", nth > 0 and geo(plain).width == 300, (nth, geo(plain).width))

r = mk("Pravilo", ("ruleapp", "RuleApp"))
check("pravilo: radni prostor 2 (_NET_WM_DESKTOP=1)", prop(r, '_NET_WM_DESKTOP') == [1], prop(r, '_NET_WM_DESKTOP'))
check("pravilo: veličina 500x350", (geo(r).width, geo(r).height) == (500, 350), (geo(r).width, geo(r).height))
check("pravilo: titlebar=false", geo(r).y == 0, geo(r).y)
check("pravilo: above", A('_NET_WM_STATE_ABOVE') in states(r), states(r))
check("prozor sa drugog prostora ne menja trenutni prostor", cur() == 0, cur())
check("prozor na drugom prostoru nije mapiran", frame(r).get_attributes().map_state == X.IsUnmapped)

f = mk("Plutajuci prozor", ("fl", "Fl"))
check("sticky po naslovu", prop(f, '_NET_WM_DESKTOP') == [0xFFFFFFFF], prop(f, '_NET_WM_DESKTOP'))
check("skip_taskbar", A('_NET_WM_STATE_SKIP_TASKBAR') in states(f), states(f))
check("sticky prozor vidljiv na trenutnom", frame(f).get_attributes().map_state == X.IsViewable)

b = mk("Veliki", ("bigapp", "BigApp"))
check("maximized: veći od početnog", geo(b).width > 600 and geo(b).height > 400, (geo(b).width, geo(b).height))

# titlebar=true nadjačava hint programa; prvo pravilo bez titlebara nema veze
fo = mk("Forsiran", ("forced", "Forced"), motif=[0x2, 0x0, 0x0, 0x0, 0x0])
check("titlebar=true nadjačava _MOTIF_WM_HINTS", geo(fo).y == nth, (geo(fo).y, nth))
fo.change_property(A('_MOTIF_WM_HINTS'), A('_MOTIF_WM_HINTS'), 32, [0x2, 0x0, 0x0, 0x0, 0x0]); d.sync(); time.sleep(0.5)
check("hint uživo ne ruši pravilo", geo(fo).y == nth, geo(fo).y)

# klasa se poredi i sa instancom i sa klasom, bez obzira na veličinu slova
r2 = mk("Druga", ("neka-instanca", "RULEAPP"))
check("klasa se poredi bez obzira na veličinu slova", prop(r2, '_NET_WM_DESKTOP') == [1], prop(r2, '_NET_WM_DESKTOP'))

# prečica Super+S (akcija "sticky") uključuje/isključuje „na svim prostorima“ na fokusiranom prozoru
import subprocess
sk = mk("Taster", ("sk", "Sk"))
subprocess.run(["xdotool", "mousemove", "300", "300"]); d.sync(); time.sleep(0.4)   # fokus prati miš
subprocess.run(["xdotool", "key", "super+s"]); d.sync(); time.sleep(0.5)
check("Super+S: prozor na svim prostorima", prop(sk, '_NET_WM_DESKTOP') == [0xFFFFFFFF], prop(sk, '_NET_WM_DESKTOP'))
subprocess.run(["xdotool", "key", "super+s"]); d.sync(); time.sleep(0.5)
check("Super+S ponovo: samo na jednom prostoru", prop(sk, '_NET_WM_DESKTOP') == [0], prop(sk, '_NET_WM_DESKTOP'))

print("\n%d neuspjelih" % len(fails))
sys.exit(1 if fails else 0)
