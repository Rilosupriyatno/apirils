"""Draws the Apirils app icon (1024x1024 PNG): curly braces around a "send" arrow
on an indigo squircle. Run: python3 packaging/make_icon.py packaging/icon.png"""
import sys
from PIL import Image, ImageDraw, ImageFilter, ImageFont

S = 4  # supersampling for smooth edges
N = 1024 * S


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def main(out):
    img = Image.new("RGBA", (N, N), (0, 0, 0, 0))

    # macOS icon grid: 824px body centred on a 1024 canvas.
    m, r = 100 * S, 185 * S
    box = (m, m, N - m, N - m)

    # Soft drop shadow.
    shadow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle((m, m + 14 * S, N - m, N - m + 14 * S), r, fill=(0, 0, 0, 110))
    img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(18 * S)))

    # Vertical indigo -> deep navy gradient, masked to the squircle.
    top, bottom = (79, 70, 229), (17, 24, 64)
    grad = Image.new("RGBA", (N, N))
    gd = ImageDraw.Draw(grad)
    for y in range(N):
        gd.line([(0, y), (N, y)], fill=lerp(top, bottom, y / N) + (255,))
    # Light glow in the upper-left.
    glow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse((-150 * S, -250 * S, 700 * S, 550 * S), fill=(165, 180, 252, 90))
    grad.alpha_composite(glow.filter(ImageFilter.GaussianBlur(120 * S)))
    mask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(mask).rounded_rectangle(box, r, fill=255)
    img.paste(grad, (0, 0), mask)

    d = ImageDraw.Draw(img)
    # Thin inner highlight on the rim.
    d.rounded_rectangle(box, r, outline=(255, 255, 255, 40), width=3 * S)

    # Braces.
    font = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", 500 * S, index=1)  # Menlo Bold
    white = (248, 250, 252, 255)
    cy = N // 2 - 40 * S
    d.text((318 * S, cy), "{", font=font, fill=white, anchor="mm")
    d.text((N - 318 * S, cy), "}", font=font, fill=white, anchor="mm")

    # "Send" arrow between them, teal.
    teal = (45, 212, 191, 255)
    cx, ay = N // 2, N // 2
    w, h, shaft = 115 * S, 165 * S, 46 * S
    d.rounded_rectangle((cx - w, ay - shaft // 2, cx + 10 * S, ay + shaft // 2), shaft // 2, fill=teal)
    d.polygon([(cx - 20 * S, ay - h // 2 - 10 * S), (cx + w + 10 * S, ay), (cx - 20 * S, ay + h // 2 + 10 * S)], fill=teal)

    final = img.resize((1024, 1024), Image.LANCZOS)
    final.save(out)
    # Windows icon (.exe resource) with the sizes Explorer and the taskbar use.
    final.save(out.rsplit(".", 1)[0] + ".ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "packaging/icon.png")
