# Generates assets/orpheus.ico (gold lyre). Run: python assets/icon.py
from PIL import Image, ImageDraw

S = 1024  # supersampled canvas; final sizes are downscaled from this
GOLD, DARK = (240, 190, 70, 255), (70, 45, 5, 255)

def bez(p0, p1, p2, p3, n=64):
    return [tuple((1-t)**3*a + 3*(1-t)**2*t*b + 3*(1-t)*t**2*c + t**3*d for a, b, c, d in zip(p0, p1, p2, p3))
            for t in (i / n for i in range(n + 1))]

def lyre(d, col, grow):
    k = S / 256
    P = lambda pts: [(x * k, y * k) for x, y in pts]
    left = bez((96, 206), (30, 170), (30, 80), (70, 30))
    right = [(256 - x, y) for x, y in left]
    for arm in (left, right):
        d.line(P(arm), fill=col, width=int((22 + grow) * k), joint="curve")
        for x, y in (arm[0], arm[-1]):
            r = (11 + grow / 2) * k
            d.ellipse((x*k - r, y*k - r, x*k + r, y*k + r), fill=col)
    d.line(P([(58, 62), (198, 62)]), fill=col, width=int((18 + grow) * k))            # yoke
    d.rounded_rectangle([(80-grow/2)*k, (190-grow/2)*k, (176+grow/2)*k, (232+grow/2)*k], radius=18*k, fill=col)  # soundbox
    for x in (110, 128, 146):                                                         # strings
        d.line(P([(x, 62), (x, 196)]), fill=col, width=int((7 + grow) * k))

img = Image.new("RGBA", (S, S))
d = ImageDraw.Draw(img)
lyre(d, DARK, 14)   # outline so it reads on light and dark taskbars
lyre(d, GOLD, 0)
sizes = [16, 20, 24, 32, 40, 48, 64, 256]
img.resize((256, 256), Image.LANCZOS).save("assets/orpheus.ico", sizes=[(s, s) for s in sizes])
img.resize((256, 256), Image.LANCZOS).save("assets/preview.png")
