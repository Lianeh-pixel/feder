# Erzeugt die Feder-Dateisymbole (Dokument-Symbole) unter packaging/dateisymbole/:
# ein weißes DIN-A-Blatt mit Eselsohr in App-Farbe, angedeutetem Inhalt und dem App-Symbol
# über der Ecke unten rechts (Entwurf A3, Dezember 2026). Folie im Querformat.
# Windows: <name>-dokument.ico, Linux: hicolor/<größe>/mimetypes/<name>-dokument.png.
# Für 16/20/24 Pixel gibt es eine vereinfachte Fassung ohne App-Symbol, damit es scharf bleibt.
# Braucht: pip install cairosvg pillow
#   python3 packaging/feder-dateisymbole.py .
import cairosvg, io, os, re, sys
from PIL import Image

R = sys.argv[1] if len(sys.argv) > 1 else '.'
OUT = os.path.join(R, 'packaging', 'dateisymbole')

# name: (Akzent, Verlauf oben, Verlauf unten, helle Fläche, Querformat, Linien des App-Symbols)
APPS = {
    'feder-text': ('#17797e', '#1d8f94', '#146f74', '#dcecec', False,
                   '<path d="M150 150h212M150 214h212M150 278h212M150 342h140"/>'),
    'feder-tabelle': ('#1d7a5f', '#23946f', '#18765a', '#dceee8', False,
                      '<rect x="132" y="132" width="248" height="248" rx="28"/><path d="M132 215h248M132 298h248M215 132v248"/>'),
    'feder-folie': ('#a8324f', '#c2425f', '#9c2f4a', '#f7e3e8', True,
                    '<rect x="116" y="140" width="280" height="190" rx="26"/><path d="M256 330v52M196 382h120"/><path d="M170 280l52-52 36 36 70-70"/>'),
    'feder-leser': ('#94721a', '#a8821f', '#83620f', '#f4ecd6', False,
                    '<path d="M256 172c-38-28-86-36-136-30v214c50-6 98 2 136 30 38-28 86-36 136-30V142c-50-6-98 2-136 30z"/><path d="M256 172v214"/>'),
}

BADGE = 68      # Größe des App-Symbols (im 256er Raster)
OVERHANG = .35  # Anteil, der über die Blattecke ragt


def sheet_box(quer):
    w, h = (236, 167) if quer else (167, 236)  # Verhältnis 1 : 1,414 (DIN A)
    return (256 - w) / 2, (256 - h) / 2, w, h


def sheet_path(x, y, w, h, c):
    return (f'M{x+8} {y}H{x+w-c}L{x+w} {y+c}V{y+h-8}Q{x+w} {y+h} {x+w-8} {y+h}H{x+8}'
            f'Q{x} {y+h} {x} {y+h-8}V{y+8}Q{x} {y} {x+8} {y}Z')


def content(app, x, y, w, h, col, light, top):
    p = []
    L, Rr = x + w * 0.16, x + w * 0.84
    if app == 'feder-text':
        yy = top
        p.append(f'<rect x="{L}" y="{yy}" width="{(Rr-L)*0.62}" height="11" rx="5.5" fill="{col}"/>')
        yy += 26
        for f in [1, 1, 1, .7, None, 1, 1, .85, 1, .55]:
            if f is None:
                yy += 9
                continue
            if yy > y + h - 18:
                break
            p.append(f'<rect x="{L}" y="{yy}" width="{(Rr-L)*f}" height="6" rx="3" fill="{col}" opacity=".42"/>')
            yy += 14
    elif app == 'feder-tabelle':
        gx, gy, gw = L - 4, top, (Rr - L) + 8
        gh = min(y + h - 22 - gy, 150)
        rows = 6
        rh = gh / rows
        cw = [gw * 0.40, gw * 0.30, gw * 0.30]
        p.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{rh}" fill="{col}"/>')
        p.append(f'<rect x="{gx}" y="{gy+rh}" width="{cw[0]}" height="{gh-rh}" fill="{light}"/>')
        p.append(f'<rect x="{gx}" y="{gy}" width="{gw}" height="{gh}" fill="none" stroke="{col}" stroke-width="3" rx="2"/>')
        for r in range(1, rows):
            p.append(f'<path d="M{gx} {gy+r*rh}h{gw}" stroke="{col}" stroke-width="2" opacity=".55"/>')
        cx = gx
        for c in cw[:-1]:
            cx += c
            p.append(f'<path d="M{cx} {gy}v{gh}" stroke="{col}" stroke-width="2" opacity=".55"/>')
    elif app == 'feder-folie':
        yy = top
        p.append(f'<rect x="{L}" y="{yy}" width="{(Rr-L)*0.55}" height="12" rx="6" fill="{col}"/>')
        yy += 28
        for f in [.42, .36, .40]:
            p.append(f'<circle cx="{L+4}" cy="{yy+3}" r="4" fill="{col}" opacity=".6"/>')
            p.append(f'<rect x="{L+14}" y="{yy}" width="{(Rr-L)*f}" height="6" rx="3" fill="{col}" opacity=".42"/>')
            yy += 17
        bx, by = x + w * 0.62, top + 26
        bw, bh = w * 0.24, (y + h - 78) - by
        p.append(f'<rect x="{bx}" y="{by}" width="{bw}" height="{bh}" rx="6" fill="{light}"/>')
        p.append(f'<path d="M{bx+8} {by+bh-12}l{bw*0.25} {-bh*0.3} {bw*0.2} {bh*0.15} {bw*0.3} {-bh*0.45}" fill="none" '
                 f'stroke="{col}" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>')
    elif app == 'feder-leser':
        yy = top
        p.append(f'<rect x="{L}" y="{yy}" width="{(Rr-L)*0.5}" height="11" rx="5.5" fill="{col}"/>')
        yy += 26
        p.append(f'<rect x="{L}" y="{yy}" width="{Rr-L}" height="34" rx="5" fill="{light}"/>')
        yy += 44
        for f in [1, .9, 1, .6]:
            if yy > y + h - 18:
                break
            p.append(f'<rect x="{L}" y="{yy}" width="{(Rr-L)*f}" height="6" rx="3" fill="{col}" opacity=".42"/>')
            yy += 14
    return p


def clip(parts, bx, by):
    """Kürzt Balken, die unter das App-Symbol laufen."""
    out = []
    for s in parts:
        m = re.match(r'<rect x="([\d.]+)" y="([\d.]+)" width="([\d.]+)" height="([\d.]+)"(.*)', s)
        if m:
            x, y, w, h = map(float, m.groups()[:4])
            if y + h > by - 6 and x + w > bx - 8:
                w = bx - 10 - x
                if w < 12:
                    continue
                s = f'<rect x="{x}" y="{y}" width="{w}" height="{h}"{m.group(5)}'
        out.append(s)
    return out


def shadow(d, dy, op):
    return f'<path d="{d}" transform="translate(0 {dy})" fill="#0b2a2c" opacity="{op}"/>'


def svg_full(app):
    a, g1, g2, light, quer, glyph = APPS[app]
    x, y, w, h = sheet_box(quer)
    c = 36 if quer else 40
    o = BADGE * OVERHANG
    bx, by = x + w - BADGE + o, y + h - BADGE + o
    d = sheet_path(x, y, w, h, c)
    ear = f'M{x+w-c} {y}V{y+c-6}Q{x+w-c} {y+c} {x+w-c+6} {y+c}H{x+w}Z'
    hc = h - (BADGE - o) + 8 if app == 'feder-tabelle' else h
    inner = clip(content(app, x, y, w, hc, a, light, y + (30 if quer else 44)), bx, by)
    k = BADGE / 512
    v0, vs = 4, 250 + o
    return '\n'.join([
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{v0} {v0} {vs} {vs}" width="256" height="256">',
        f'<defs><linearGradient id="b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{g1}"/>'
        f'<stop offset="1" stop-color="{g2}"/></linearGradient></defs>',
        shadow(d, 5, .06), shadow(d, 3, .07), shadow(d, 1.5, .08),
        f'<path d="{d}" fill="#fff" stroke="#d5dfdf" stroke-width="1.5"/>',
        f'<path d="{ear}" fill="{g1}"/>', *inner,
        f'<g transform="translate({bx} {by}) scale({k})">',
        '<rect x="0" y="16" width="512" height="512" rx="120" fill="#0b2a2c" opacity=".18"/>',
        f'<rect width="512" height="512" rx="120" fill="url(#b)" stroke="#fff" stroke-width="26"/>',
        f'<g fill="none" stroke="#fff" stroke-width="38" stroke-linecap="round" stroke-linejoin="round">{glyph}</g></g>',
        '</svg>\n'])


def svg_small(app):
    """Für 16–24 px: Blatt, farbiges Eselsohr, wenige kräftige Linien, kein App-Symbol."""
    a, g1, g2, light, quer, _ = APPS[app]
    if quer:
        x, y, w, h, c = 1, 4, 22, 16, 6
    else:
        x, y, w, h, c = 4, 1, 16, 22, 6
    d = (f'M{x+1} {y}H{x+w-c}L{x+w} {y+c}V{y+h-1}Q{x+w} {y+h} {x+w-1} {y+h}H{x+1}'
         f'Q{x} {y+h} {x} {y+h-1}V{y+1}Q{x} {y} {x+1} {y}Z')
    ear = f'M{x+w-c} {y}V{y+c}H{x+w}Z'
    p = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">',
         f'<path d="{d}" fill="#fff" stroke="#8fa3a5" stroke-width="1"/>', f'<path d="{ear}" fill="{g1}"/>']
    L = x + 3
    if app == 'feder-tabelle':
        p.append(f'<rect x="{L}" y="{y+8}" width="{w-6}" height="{h-11}" fill="{light}" stroke="{a}" stroke-width="1.2"/>')
        p.append(f'<path d="M{L} {y+11.5}h{w-6}M{L} {y+15}h{w-6}M{L+4.5} {y+8}v{h-11}" stroke="{a}" stroke-width="1"/>')
    elif app == 'feder-folie':
        p.append(f'<rect x="{L}" y="{y+3}" width="10" height="2" fill="{a}"/>')
        p.append(f'<path d="M{L} {y+8}h7M{L} {y+11}h6" stroke="{a}" stroke-width="1.4" opacity=".6"/>')
        p.append(f'<path d="M{x+13} {y+12}l2.5-2.5 1.5 1.5 3-3.5" fill="none" stroke="{a}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>')
    else:
        p.append(f'<rect x="{L}" y="{y+5}" width="7" height="2" fill="{a}"/>')
        for i in range(4):
            p.append(f'<rect x="{L}" y="{y+9+i*3}" width="{w-6 if i < 3 else 6}" height="1.5" fill="{a}" opacity=".7"/>')
    p.append('</svg>\n')
    return '\n'.join(p)


def png(s, size):
    return Image.open(io.BytesIO(cairosvg.svg2png(bytestring=s.encode(), output_width=size, output_height=size))).convert('RGBA')


os.makedirs(OUT, exist_ok=True)
for app in APPS:
    full, small = svg_full(app), svg_small(app)
    open(os.path.join(OUT, f'{app}-dokument.svg'), 'w').write(full)
    open(os.path.join(OUT, f'{app}-dokument-klein.svg'), 'w').write(small)
    sizes = [256, 128, 64, 48, 40, 32, 24, 20, 16]
    imgs = [png(full if z >= 32 else small, z) for z in sizes]
    imgs[0].save(os.path.join(OUT, f'{app}-dokument.ico'), format='ICO',
                 sizes=[(i.width, i.height) for i in imgs], append_images=imgs[1:])
    imgs[0].save(os.path.join(OUT, f'{app}-dokument-256.png'))
    # Linux: Symbolthema hicolor, Kontext mimetypes (packaging/linux-suite/build.sh kopiert es ins Paket)
    for z, im in zip(sizes, imgs):
        if z in (16, 24, 32, 48, 64, 128, 256):
            d = os.path.join(OUT, 'hicolor', f'{z}x{z}', 'mimetypes')
            os.makedirs(d, exist_ok=True)
            im.save(os.path.join(d, f'{app}-dokument.png'))
    d = os.path.join(OUT, 'hicolor', 'scalable', 'mimetypes')
    os.makedirs(d, exist_ok=True)
    open(os.path.join(d, f'{app}-dokument.svg'), 'w').write(full)
    print(app, 'ok')
