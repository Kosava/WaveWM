# frame_probe.py DISPLAY SEKUNDE IZLAZ — za startup_flicker_smoke.sh: oko svakih 10 ms broji (na mreži tačaka)
# piksele boje prozora radne površine (#1a1b26), crne i ostale u delu sa ikonicama i delu sa widgetom.
# Red izlaza: "vreme tamni crni ostali".
import sys, time
from Xlib import display, X
d = display.Display(sys.argv[1]); root = d.screen().root
W = d.screen().width_in_pixels
regions = [(0, 0, 360, 520), (W - 360, 0, 360, 260)]   # ikonice gore levo, widget sata gore desno
end = time.time() + float(sys.argv[2]); out = open(sys.argv[3], "w"); t0 = time.time()
while time.time() < end:
    dark = black = other = 0
    for (rx, ry, rw, rh) in regions:
        img = root.get_image(rx, ry, rw, rh, X.ZPixmap, 0xffffffff).data
        for y in range(0, rh, 4):
            row = y * rw * 4
            for x in range(0, rw, 4):
                b, g, r = img[row + x*4], img[row + x*4 + 1], img[row + x*4 + 2]
                if (r, g, b) == (0x1a, 0x1b, 0x26): dark += 1
                elif r < 8 and g < 8 and b < 8: black += 1
                else: other += 1
    out.write(f"{time.time()-t0:.3f} {dark} {black} {other}\n"); out.flush()
