# Runner (Alt+F2) i Alt+Tab sa pravim tasterima (xdotool) pod WM-om.
import os, subprocess, sys, time
from Xlib import X, display
d = display.Display(); r = d.screen().root
results = []
def check(name, ok, info=""):
    results.append(ok); print(("PASS " if ok else "FAIL ") + name, info, flush=True)
def key(*k): subprocess.run(["xdotool", "key", "--delay", "40", *k]); time.sleep(0.35)
def typ(t): subprocess.run(["xdotool", "type", "--delay", "35", t]); time.sleep(0.4)
def active():
    p = r.get_full_property(d.intern_atom('_NET_ACTIVE_WINDOW'), X.AnyPropertyType)
    w = p.value[0] if p else 0
    if not w: return ""
    t = d.create_resource_object('window', w).get_full_property(d.intern_atom('_NET_WM_NAME'), 0)
    return t.value.decode() if t else ""
def overlay(name):
    return any(w.get_wm_name() == name for w in r.query_tree().children)
def grabbed():
    g = r.grab_keyboard(False, X.GrabModeAsync, X.GrabModeAsync, X.CurrentTime)
    if g == X.GrabSuccess:
        d.ungrab_keyboard(X.CurrentTime); d.sync(); return False
    return True
def clients():
    p = r.get_full_property(d.intern_atom('_NET_CLIENT_LIST'), X.AnyPropertyType)
    return len(p.value) if p else 0

time.sleep(0.5)
# 1. runner se otvara i drži tastaturu; Esc ga zatvara i pušta tastaturu
key("alt+F2"); time.sleep(0.4)
check("runner otvoren", overlay("wavewm-runner") and grabbed())
key("Escape")
check("Esc zatvara runner i pušta tastaturu", not overlay("wavewm-runner") and not grabbed())

# 2. ime prozora + Enter prebacuje na taj prozor
key("alt+F2"); typ("vijes"); key("Return"); time.sleep(0.3)
check("runner skače na otvoren prozor", active() == "Firefox — Vijesti", active())

# 3. > komanda, Shift+Enter = bez terminala
flag = "/tmp/wavewm_runner_flag_%d" % os.getpid()
key("alt+F2"); typ("> touch " + flag); key("shift+Return"); time.sleep(0.8)
check("> komanda se izvršava", os.path.exists(flag))
if os.path.exists(flag): os.remove(flag)

# 4. račun ne ruši ništa i zatvara runner
key("alt+F2"); typ("= (3+4)*2,5"); key("Return")
check("račun: Enter zatvara runner", not overlay("wavewm-runner"))

# 5. Alt+Tab: prethodni prozor
before = active()
subprocess.run(["xdotool", "keydown", "alt", "key", "Tab"]); time.sleep(0.6)
shown = overlay("wavewm-switcher")
subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.5)
check("Alt+Tab se pojavi i prebaci", shown and active() != before and active() != "", f"{before} -> {active()}")

# 6. Alt+Tab pa Alt+Tab nazad
a1 = active()
subprocess.run(["xdotool", "keydown", "alt", "key", "Tab"]); time.sleep(0.4); subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.5)
check("dvaput Alt+Tab vraća prvi", active() == before, f"{a1} / {active()}")

# 7. Alt+` samo prozori istog programa (dva Firefoxa)
key("alt+F2"); typ("github"); key("Return"); time.sleep(0.3)
subprocess.run(["xdotool", "keydown", "alt", "key", "grave"]); time.sleep(0.5); subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.5)
check("Alt+` prebacuje na drugi prozor istog programa", active() == "Firefox — Vijesti", active())

# 8. Q u switcheru zatvara izabrani prozor, switcher ostaje otvoren
n = clients()
subprocess.run(["xdotool", "keydown", "alt", "key", "Tab"]); time.sleep(0.5)
subprocess.run(["xdotool", "key", "q"]); time.sleep(0.8)
still = overlay("wavewm-switcher")
subprocess.run(["xdotool", "key", "Escape"]); subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.4)
check("Q zatvara prozor iz switchera", clients() == n - 1 and still, f"{n} -> {clients()}")
check("poslije Esc nema switchera ni grab-a", not overlay("wavewm-switcher") and not grabbed())

# 9. držim Alt i pritisnem Tab dvaput: treći prozor po redu (ne samo strelicama)
a0 = active()
subprocess.run(["xdotool", "keydown", "alt", "key", "Tab"]); time.sleep(0.4); subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.5)
a1 = active()
subprocess.run(["xdotool", "keydown", "alt", "key", "Tab"]); time.sleep(0.4); subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.5)
subprocess.run(["xdotool", "keydown", "alt"]); time.sleep(0.1)
subprocess.run(["xdotool", "key", "Tab"]); time.sleep(0.35)
subprocess.run(["xdotool", "key", "Tab"]); time.sleep(0.35)
subprocess.run(["xdotool", "keyup", "alt"]); time.sleep(0.5)
a2 = active()
check("Alt držan + Tab, Tab ide dalje kroz prozore", a2 not in ("", a0, a1), f"{a0} / {a1} / {a2}")

# 10. Win+D sakrije sve prozore, drugi Win+D ih vrati
def showing():
    p = r.get_full_property(d.intern_atom('_NET_SHOWING_DESKTOP'), X.AnyPropertyType)
    return bool(p and p.value[0])
def mapped_clients():
    p = r.get_full_property(d.intern_atom('_NET_CLIENT_LIST'), X.AnyPropertyType)
    n = 0
    for w in (p.value if p else []):
        if d.create_resource_object('window', w).get_attributes().map_state == X.IsViewable: n += 1
    return n
before_n, before_a = mapped_clients(), active()
before_id = r.get_full_property(d.intern_atom('_NET_ACTIVE_WINDOW'), X.AnyPropertyType).value[0]
key("super+d"); time.sleep(0.4)
check("Win+D sakrije sve prozore", showing() and mapped_clients() == 0, f"{before_n} -> {mapped_clients()}")
# program (izvor 1) traži aktivaciju dok je radna površina prikazana (Electron/Claude to radi): ostaje skriveno
from Xlib import protocol as _proto
_w = d.create_resource_object('window', before_id) if before_id else None
if _w is not None:
    _ev = _proto.event.ClientMessage(window=_w, client_type=d.intern_atom('_NET_ACTIVE_WINDOW'), data=(32, [1, 0, 0, 0, 0]))
    r.send_event(_ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask); d.flush(); time.sleep(0.4)
check("aktivacija od programa ne prekida Win+D", showing() and mapped_clients() == 0, f"{mapped_clients()}")
key("super+d"); time.sleep(0.4)
check("drugi Win+D ih vrati", not showing() and mapped_clients() == before_n and active() == before_a, f"{mapped_clients()} {active()}")

# 11. Alt+F4 zatvara aktivni prozor
def client_count():
    p = r.get_full_property(d.intern_atom('_NET_CLIENT_LIST'), X.AnyPropertyType)
    return len(p.value) if p else 0
n0, a0 = client_count(), active()
key("alt+F4"); time.sleep(0.8)
check("Alt+F4 zatvara aktivni prozor", client_count() == n0 - 1, f"{n0} -> {client_count()} ({a0})")

print("REZULTAT:", results.count(False), "neuspjelih")
sys.exit(0 if all(results) else 1)
