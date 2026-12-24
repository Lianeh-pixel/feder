# Erzeugt die Feder-Linien-Symbole (Text, Tabelle, Folie, Leser) in allen Größen unter <app>/assets/app-icon/.
# Farben aus dem Feder-Design (Farbband-Verlauf). Braucht: pip install cairosvg pillow
#   python3 packaging/feder-icons.py . [pdfcraft …]
import cairosvg, io, os, sys
from PIL import Image
R = sys.argv[1]
APPS = {
 'wordcraft': ('#1d8f94', '#146f74', '<path d="M150 150h212M150 214h212M150 278h212M150 342h140"/>'),
 'gridcraft': ('#23946f', '#18765a', '<rect x="132" y="132" width="248" height="248" rx="28"/><path d="M132 215h248M132 298h248M215 132v248"/>'),
 'pdfcraft': ('#4b5e62', '#2c3b3e', '<path d="M256 172c-38-28-86-36-136-30v214c50-6 98 2 136 30 38-28 86-36 136-30V142c-50-6-98 2-136 30z"/><path d="M256 172v214"/>'),
 'deckcraft': ('#c2425f', '#9c2f4a', '<rect x="116" y="140" width="280" height="190" rx="26"/><path d="M256 330v52M196 382h120"/><path d="M170 280l52-52 36 36 70-70"/>'),
}
def svg(app, vb='0 0 512 512'):
    a, b, g = APPS[app]
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" width="512" height="512">'
            f'<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient></defs>'
            f'<rect width="512" height="512" rx="112" fill="url(#g)"/>'
            f'<g fill="none" stroke="#fff" stroke-width="30" stroke-linecap="round" stroke-linejoin="round">{g}</g></svg>\n')
def png(s, size):
    return cairosvg.svg2png(bytestring=s.encode(), output_width=size, output_height=size)
for app in sys.argv[2:] or APPS:
    d = os.path.join(R, app, 'assets/app-icon'); ID = f'ai.storyteller.{app}'
    s = svg(app); mac = svg(app, '-62.136 -62.136 636.272 636.272')
    open(os.path.join(d, f'{app}.svg'), 'w').write(s)
    open(os.path.join(d, f'hicolor/scalable/apps/{ID}.svg'), 'w').write(s)
    open(os.path.join(d, f'{app}-1024.png'), 'wb').write(png(s, 1024))
    p = os.path.join(d, f'{app}-macos-512.png')
    if os.path.exists(p): open(p, 'wb').write(png(mac, 512))
    for z in (16, 24, 32, 48, 64, 128, 256, 512):
        open(os.path.join(d, f'hicolor/{z}x{z}/apps/{ID}.png'), 'wb').write(png(s, z))
    imgs = [Image.open(io.BytesIO(png(s, z))) for z in (256, 128, 64, 48, 40, 32, 24, 20, 16)]
    imgs[0].save(os.path.join(d, f'{app}.ico'), format='ICO', sizes=[(i.width, i.height) for i in imgs], append_images=imgs[1:])
    # macOS .icns
    icns = Image.open(io.BytesIO(png(mac, 1024)))
    icns.save(os.path.join(d, f'{app}.icns'), format='ICNS')
    print(app, 'ok')
