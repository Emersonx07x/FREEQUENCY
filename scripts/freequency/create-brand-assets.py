#!/usr/bin/env python3
"""Package the supplied FREEQUENCY logo as native application assets. No artwork retouching."""
from pathlib import Path
from PIL import Image, ImageDraw
from io import BytesIO
import base64
ROOT = Path(__file__).resolve().parents[2]
icons = ROOT / "resources/icons/hicolor"
win = ROOT / "packaging/windows/assets"
source = ROOT / "crates/ui/resources/branding/freequency-logo.webp"
brand = Image.open(source).convert("RGBA")
# Resize without changing aspect ratio, cropping or replacing any element.
brand.thumbnail((512,512),Image.Resampling.LANCZOS)
square = Image.new("RGBA",(512,512),(0,0,0,0))
square.alpha_composite(brand,((512-brand.width)//2,(512-brand.height)//2))
buf = BytesIO(); square.save(buf,format="PNG")
raster=base64.b64encode(buf.getvalue()).decode()
stem="local.freequency.player"
for suffix in ("",".Devel",".Nightly"):
    name=stem+suffix
    square.save(icons/"512x512/apps"/(name+".png"))
    (icons/"scalable/apps"/(name+".svg")).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><image width="512" height="512" href="data:image/png;base64,{raster}"/></svg>')
    # Tiny monochrome tray icon; use a recognisable simplified scorpion symbol.
    (icons/"symbolic/apps"/(name+"-symbolic.svg")).write_text('''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path d="M8 6 C9 3 12 4 11 1.8 Q9.5 .2 8.5 2.5" fill="none" stroke="#2e3436" stroke-width="1.5" stroke-linecap="round"/><path d="M8 5 L10.2 7.5 8 11.4 5.8 7.5Z M4.6 6.3 2.7 5.2 1.0 7.2 3.4 9.8 5.3 8.3 M11.4 6.3 13.3 5.2 15 7.2 12.6 9.8 10.7 8.3 M4.8 9.8 2.2 12.2 3.4 13.1 6.3 11 M11.2 9.8 13.8 12.2 12.6 13.1 9.7 11" fill="#2e3436"/></svg>''')
square.save(win/"rufin.ico",sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
wizard=Image.new("RGB",(164,314),(17,19,24)); w=ImageDraw.Draw(wizard)
for y in range(314):
    t=y/313
    w.line((0,y,164,y),fill=(int(25-11*t),int(28-12*t),int(35-14*t)))
small=square.resize((154,154),Image.Resampling.LANCZOS)
wizard.paste(small,(5,69),small)
w.line((24,239,140,239),fill=(126,135,150),width=1)
wizard.save(win/"wizard.bmp")
