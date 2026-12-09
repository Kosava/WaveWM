# cursor_probe.py DISPLAY X Y — pomeri miš na (X, Y) i ispiši broj crvenih piksela u trenutnom kursoru (XFixes).
# cursor_probe.py --theme DIR — napravi Xcursor temu „TestRed“ (crveni kvadrat 24×24) u DIR, bez xcursorgen-a.
import struct, sys, time, os

def make_theme(d):
    os.makedirs(f"{d}/cursors", exist_ok=True)
    with open(f"{d}/index.theme", "w") as f:
        f.write("[Icon Theme]\nName=TestRed\n")
    w = h = 24
    pixels = struct.pack("<%dI" % (w * h), *([0xffff0000] * (w * h)))
    image = struct.pack("<9I", 36, 0xfffd0002, 24, 1, w, h, 0, 0, 0) + pixels
    data = struct.pack("<4sIII", b"Xcur", 16, 0x10000, 1) + struct.pack("<III", 0xfffd0002, 24, 28) + image
    for n in ["left_ptr", "default", "arrow", "top_left_arrow", "hand1", "hand2", "pointer", "pointing_hand",
              "fleur", "top_side", "bottom_side", "left_side", "right_side", "top_left_corner",
              "top_right_corner", "bottom_left_corner", "bottom_right_corner", "xterm", "text"]:
        with open(f"{d}/cursors/{n}", "wb") as f:
            f.write(data)

if sys.argv[1] == "--theme":
    make_theme(sys.argv[2]); sys.exit(0)

from Xlib import display
d = display.Display(sys.argv[1]); d.xfixes_query_version()
x, y = int(sys.argv[2]), int(sys.argv[3])
r = d.screen().root
r.warp_pointer(x + 5, y); d.sync(); time.sleep(0.15)
r.warp_pointer(x, y); d.sync(); time.sleep(0.4)
c = d.xfixes_get_cursor_image(r)
print(sum(1 for p in c.cursor_image
          if (p >> 16) & 0xff > 200 and (p >> 8) & 0xff < 50 and p & 0xff < 50 and p >> 24 > 128))
