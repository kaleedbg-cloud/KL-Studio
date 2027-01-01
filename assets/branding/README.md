# Branding

The KL Studio icon is the project's own artwork: a fruit mascot wearing headphones, 512 × 512 with a transparent
background. The Android launcher icon is the source (`android/app/src/main/res/drawable-nodpi/honeydew.png`); every
other file here is derived from it.

- `honeydew.svg`: the icon at 256, its PNG embedded in an SVG (there is no vector source).
- `honeydew-{16,32,256}.png`: its rasterisations. The web page's icons are the 16 and 32 (`index.html`), the window
  icon the 256 (`src/main.rs`).
- `../linux/icons/hicolor/`: the Linux desktop icons (`<n>x<n>/apps/honeydew.png` for n = 16, 32, 48, 64, 128, 256 and
  512, and `scalable/apps/honeydew.svg`), which `tools/install-desktop-entry.sh` installs.
- `honeydew-ios-512.png`: the iOS app icon, the icon on an opaque white square (iOS draws an icon's transparency
  black), which `tools/ios-dist.sh` scales to each icon size.
- `honeydew-mono.svg` and `honeydew-mono-{48,64,128,256}.png`: the white silhouette, the icon's alpha as the mask, the
  in-app logo (`AppLogo`, tinted by the draw: `menuFill` on the main screen's logo button, `text` in the main menu
  header; `src/icons/logo.rs`). The mask is hard-edged, so that a quarter to three quarters of its pixels stay opaque.

## Regenerating from the source icon

```sh
python3 - <<'EOF'
from PIL import Image
import numpy as np

src = Image.open("android/app/src/main/res/drawable-nodpi/honeydew.png").convert("RGBA")


def resized(n):
    """Premultiplied, so transparent pixels do not darken the edge."""
    a = np.asarray(src).astype(np.float32)
    prem = np.concatenate([a[..., :3] * a[..., 3:4] / 255.0, a[..., 3:4]], axis=-1)
    out = np.stack([
        np.asarray(Image.fromarray(prem[..., i], "F").resize((n, n), Image.LANCZOS))
        for i in range(4)
    ], axis=-1)
    alpha = np.clip(out[..., 3:4], 0.0, 255.0)
    rgb = np.where(alpha > 0, out[..., :3] / np.maximum(alpha / 255.0, 1e-6), 0.0)
    return Image.fromarray(
        np.concatenate([np.clip(rgb, 0, 255), alpha], axis=-1).round().astype(np.uint8), "RGBA"
    )


for n in (16, 32, 256):
    resized(n).save(f"assets/branding/honeydew-{n}.png")
for n in (16, 32, 48, 64, 128, 256, 512):
    resized(n).save(f"assets/linux/icons/hicolor/{n}x{n}/apps/honeydew.png")
ios = Image.new("RGBA", src.size, (255, 255, 255, 255))
ios.alpha_composite(src)
ios.convert("RGB").save("assets/branding/honeydew-ios-512.png")
alpha = np.asarray(src.getchannel("A"))
for n in (48, 64, 128, 256):
    a = np.asarray(Image.fromarray(alpha, "L").resize((n, n), Image.LANCZOS))
    mask = Image.fromarray(np.where(a > 127, 255, 0).astype(np.uint8), "L")
    Image.merge("RGBA", [Image.new("L", (n, n), 255)] * 3 + [mask]).save(
        f"assets/branding/honeydew-mono-{n}.png"
    )
EOF
```

`honeydew.svg`, `honeydew-mono.svg` and the Linux `scalable/apps/honeydew.svg` are those PNGs in an SVG `<image>`
(base64 `data:` URL).
