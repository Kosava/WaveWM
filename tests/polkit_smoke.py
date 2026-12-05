# wavewm-polkit protiv pravog polkitd-a (pokreće ga tests/polkit_smoke.sh).
import os
import subprocess
import sys
import time

P, SH, AGENT = os.environ["P"], os.environ["SH"], os.environ["AGENT"]
TUSER, TPASS = os.environ["TUSER"], os.environ["TPASS"]
DISPLAY = os.environ["DISPLAY"]
TITLE = "Authentication required"
results = []


def check(name, ok, info=""):
    results.append((name, ok))
    print(("PASS " if ok else "FAIL ") + name, info, flush=True)


def as_user(cmd, **kw):
    # exec: agent zamenjuje ljusku, pa SIGTERM preko su stiže baš njemu
    return subprocess.Popen(["su", TUSER, "-s", "/bin/sh", "-c", f"DISPLAY={DISPLAY} exec {cmd}"],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, **kw)


def xdo(*args):
    return subprocess.run(["xdotool", *args], capture_output=True, text=True).stdout.strip()


def dialog_visible():
    return bool(xdo("search", "--onlyvisible", "--name", TITLE))


def wait_for(pred, timeout=6.0):
    end = time.time() + timeout
    while time.time() < end:
        if pred():
            return True
        time.sleep(0.1)
    return pred()


def request(n):
    open(f"{P}/req.{n}", "w").close()


def rc(n):
    try:
        return int(open(f"{P}/rc.{n}").read().strip())
    except (OSError, ValueError):
        return None


def type_password(text):
    xdo("type", "--delay", "20", text)
    xdo("key", "Return")


# --- kao root ne radi
r = subprocess.run([AGENT], capture_output=True, text=True)
check("kao root odbija da radi (kod 2)", r.returncode == 2, r.stderr.strip())

# --- prijava kod polkitd-a
agent = as_user(f"{AGENT} --subject-pid {SH}")
time.sleep(2)
check("agent se prijavio kod polkitd-a i radi", agent.poll() is None)

second = as_user(f"{AGENT} --subject-pid {SH}")
try:
    out, _ = second.communicate(timeout=8)
except subprocess.TimeoutExpired:
    second.kill(); out = "(visi)"
check("drugi agent za isti subjekt: polkitd ga odbija, izlaz 1", second.returncode == 1, out.strip().splitlines()[-1:] )

# --- 1: pogrešna pa tačna lozinka
request(1)
check("pkexec → naš prozor se pojavi", wait_for(dialog_visible))
title_win = xdo("search", "--onlyvisible", "--name", TITLE).split("\n")[0]
time.sleep(0.5)
type_password("pogresna-lozinka")
time.sleep(3.5)
check("pogrešna lozinka: pkexec i dalje čeka, prozor ostaje", rc(1) is None and dialog_visible())
type_password(TPASS)
check("tačna lozinka: pkexec uspe (kod 0)", wait_for(lambda: rc(1) is not None, 8) and rc(1) == 0, str(rc(1)))
check("… komanda se izvršila kao root", os.path.exists(f"{P}/out.1") and os.stat(f"{P}/out.1").st_uid == 0)
check("… prozor se zatvorio", wait_for(lambda: not dialog_visible(), 3))

# --- 2: Esc = odustajanje
request(2)
check("drugi zahtev: prozor ponovo", wait_for(dialog_visible))
time.sleep(0.4)
xdo("key", "Escape")
check("Esc: pkexec odbijen (kod 126)", wait_for(lambda: rc(2) is not None, 6) and rc(2) == 126, str(rc(2)))
check("… ništa nije izvršeno", not os.path.exists(f"{P}/out.2"))
check("… prozor zatvoren", wait_for(lambda: not dialog_visible(), 3))

# --- 3: polkitd otkaže (program koji je tražio nestane)
request(3)
check("treći zahtev: prozor", wait_for(dialog_visible))
pid = open(f"{P}/pid.3").read().strip() if os.path.exists(f"{P}/pid.3") else ""
subprocess.run(["kill", "-TERM", pid])
check("pkexec ubijen → polkitd otkaže → prozor nestane", wait_for(lambda: not dialog_visible(), 6))

# --- 4: dva zahteva odjednom idu jedan za drugim
request(4); request(5)
check("dva zahteva: prvi prozor", wait_for(dialog_visible))
time.sleep(0.6)
type_password(TPASS)
check("… prvi potvrđen", wait_for(lambda: rc(4) == 0 or rc(5) == 0, 8))
time.sleep(1.0)
check("… drugi se pojavi posle prvog", wait_for(dialog_visible, 4))
time.sleep(0.5)
type_password(TPASS)
check("… i drugi potvrđen", wait_for(lambda: rc(4) == 0 and rc(5) == 0, 8), f"{rc(4)} {rc(5)}")

# --- agent i dalje radi, lozinka nigde u izlazu
check("agent i dalje radi posle svega", agent.poll() is None)
subprocess.run(["pkill", "-TERM", "-u", TUSER, "-x", "wavewm-polkit"])
try:
    out, _ = agent.communicate(timeout=8)
except subprocess.TimeoutExpired:
    subprocess.run(["pkill", "-KILL", "-u", TUSER, "-x", "wavewm-polkit"])
    out, _ = agent.communicate(timeout=5)
check("lozinka se ne pojavljuje u izlazu agenta", TPASS not in out and "pogresna-lozinka" not in out)

bad = [n for n, ok in results if not ok]
print(f"REZULTAT: {len(bad)} neuspjelih od {len(results)}", bad if bad else "")
sys.exit(1 if bad else 0)
