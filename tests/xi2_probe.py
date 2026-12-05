# GTK3 (XInput2) proba za tests/xi2_smoke.sh: selekcija prevlačenjem, skrol, hover — kao Firefox
import gi, sys
gi.require_version('Gtk', '3.0')
from gi.repository import Gtk, GLib
w = Gtk.Window(title="GtkProba"); w.set_default_size(600, 400); w.move(100, 100)
sw = Gtk.ScrolledWindow(); tv = Gtk.TextView(); tv.set_editable(False)
tv.get_buffer().set_text("\n".join(f"red {i}: lorem ipsum dolor sit amet consectetur adipiscing elit" for i in range(300)))
sw.add(tv); w.add(sw)
state = {"motion": 0, "pressed": False, "drag_motion": 0}
def log(*a): print(*a, flush=True)
def on_motion(widget, ev):
    state["motion"] += 1
    if state["pressed"]: state["drag_motion"] += 1
    return False
def on_press(widget, ev): state["pressed"] = True; state["drag_motion"] = 0; log("press", ev.button); return False
def on_release(widget, ev):
    state["pressed"] = False; log("release drag_motion", state["drag_motion"]); return False
def on_cross(widget, ev): log("cross", ev.type.value_nick, ev.mode.value_nick); return False
tv.add_events(0xffffff)
tv.connect("motion-notify-event", on_motion); tv.connect("button-press-event", on_press)
tv.connect("button-release-event", on_release); tv.connect("enter-notify-event", on_cross); tv.connect("leave-notify-event", on_cross)
def on_mark(buf, it, mark):
    if mark.get_name() == "insert" or mark.get_name() == "selection_bound":
        b = buf.get_selection_bounds()
        if b and state["pressed"]: log("select_while_drag", b[1].get_offset() - b[0].get_offset())
tv.get_buffer().connect("mark-set", on_mark)
sw.get_vadjustment().connect("value-changed", lambda a: log("scroll", int(a.get_value())))
def report():
    log("motion_total", state["motion"]); return True
GLib.timeout_add(500, report)
w.connect("destroy", Gtk.main_quit); w.show_all(); Gtk.main()
