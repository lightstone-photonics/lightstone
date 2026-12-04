"""Illustrative 3D figures of docs/tutorial-silicon-photonics.md (isometric SVG).

    python3 scripts/make_siph_3d_figures.py          # writes docs/img/siph3d-*.svg

Not to scale (heights exaggerated), not chip layouts, not simulated in 3D: each figure shows
how a building block looks and where the light goes. Light intensities follow the formulas of
the tutorial (coupler cos²/sin², MZI arms, ring on resonance). Only the standard library and
NumPy are used; the output is deterministic.
"""

from __future__ import annotations

import math
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parents[1] / "docs" / "img"
BG, TXT, DIM, ACC = "#0a0c12", "#e6ebf5", "#8a93a8", "#f6a03a"
SI_TOP, SI_SIDE = "#d8dee9", "#7c8597"
GLOW = "#f08a5d"
C30, S30 = math.cos(math.pi / 6), math.sin(math.pi / 6)


class Fig:
    """One isometric figure: projection P(x, y, z), drawing helpers, SVG output."""

    def __init__(self, name: str, title: str, subtitle: str, w: int = 1180, h: int = 600, scale: float = 1.0, origin=(430, 150)):
        self.name, self.w, self.h, self.s, self.o = name, w, h, scale, origin
        self.out: list[str] = []
        self.title, self.subtitle = title, subtitle

    # -- projection --------------------------------------------------------------------------
    def P(self, x, y, z=0.0):
        return (self.o[0] + (x - y) * C30 * self.s, self.o[1] + (x + y) * S30 * self.s - z * self.s)

    def face_x(self, x):
        """SVG transform drawing in (y, z) coordinates onto the plane x = const."""
        s = self.s
        e, f = self.o[0] + x * C30 * s, self.o[1] + x * S30 * s
        return f'matrix({-C30 * s:.4f} {S30 * s:.4f} 0 {-s:.4f} {e:.2f} {f:.2f})'

    # -- primitives --------------------------------------------------------------------------
    def raw(self, s: str):
        self.out.append(s)

    def poly(self, pts, fill, stroke="none", sw=1.0, op=1.0):
        d = " ".join(f"{p[0]:.1f},{p[1]:.1f}" for p in pts)
        self.raw(f'<polygon points="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}" opacity="{op}"/>')

    def line(self, pts, stroke, sw, op=1.0, dash=None):
        d = " ".join(f"{p[0]:.1f},{p[1]:.1f}" for p in pts)
        da = f' stroke-dasharray="{dash}"' if dash else ""
        self.raw(f'<polyline points="{d}" fill="none" stroke="{stroke}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round" opacity="{op}"{da}/>')

    def text(self, x, y, s, size=13, fill=TXT, anchor="start", weight=400):
        self.raw(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" font-weight="{weight}" font-family="system-ui, -apple-system, Segoe UI, sans-serif">{s}</text>')

    def box(self, x0, y0, x1, y1, z0, z1, top, left, right, op=1.0, stroke="none"):
        P = self.P
        self.poly([P(x0, y1, z0), P(x1, y1, z0), P(x1, y1, z1), P(x0, y1, z1)], left, stroke, 1, op)
        self.poly([P(x1, y0, z0), P(x1, y1, z0), P(x1, y1, z1), P(x1, y0, z1)], right, stroke, 1, op)
        self.poly([P(x0, y0, z1), P(x1, y0, z1), P(x1, y1, z1), P(x0, y1, z1)], top, stroke, 1, op)

    def ridge(self, path, z0, z1, w, intensity=None, glow=GLOW):
        """Silicon ridge along `path` [(x, y)]; `intensity` per point (0…1) adds the light glow."""
        pts = np.asarray(path, float)
        P = self.P
        for z in (z0, (z0 + z1) / 2):
            self.line([P(x, y, z) for x, y in pts], SI_SIDE, w)
        self.line([P(x, y, z1) for x, y in pts], SI_TOP, w * 0.8)
        if intensity is None:
            return
        inten = np.broadcast_to(np.asarray(intensity, float), (len(pts),))
        for i in range(len(pts) - 1):
            a = 0.5 * (inten[i] + inten[i + 1])
            if a < 0.02:
                continue
            seg = [P(*pts[i], z1 + 0.5), P(*pts[i + 1], z1 + 0.5)]
            self.line(seg, glow, w + 7, 0.28 * a)
            self.line(seg, "#ffd27a", w * 0.45, 0.95 * a)

    def arrow(self, a, b, color=GLOW, sw=2.2):
        (x0, y0), (x1, y1) = a, b
        ang = math.atan2(y1 - y0, x1 - x0)
        h = 9
        self.line([a, b], color, sw)
        self.poly([b, (x1 - h * math.cos(ang - 0.4), y1 - h * math.sin(ang - 0.4)), (x1 - h * math.cos(ang + 0.4), y1 - h * math.sin(ang + 0.4))], color)

    def label(self, pt, tx, ty, title, sub="", color=TXT):
        x0, y0 = pt
        self.raw(f'<path d="M{x0:.1f} {y0:.1f} L{tx:.1f} {ty:.1f}" stroke="#8a93a8" stroke-width="1" fill="none"/>')
        self.raw(f'<circle cx="{x0:.1f}" cy="{y0:.1f}" r="2.8" fill="#8a93a8"/>')
        anc = "end" if tx < x0 else "start"
        dx = -5 if anc == "end" else 5
        self.text(tx + dx, ty - 2, title, 13, color, anc, 600)
        if sub:
            self.text(tx + dx, ty + 14, sub, 11.5, DIM, anc)

    def wafer(self, x0, y0, x1, y1, z_sub=-26, z_box=0, z_dev=12):
        """Substrate and buried oxide; returns the device-layer bottom height."""
        self.box(x0, y0, x1, y1, z_sub, z_box, "#2b3140", "#1c212c", "#232937")
        self.box(x0, y0, x1, y1, z_box, z_dev, "#33506e", "#223447", "#2a4058", 0.97)
        return z_dev

    def cladding(self, x0, y0, x1, y1, z0, z1):
        self.box(x0, y0, x1, y1, z0, z1, "#6c8fb3", "#4c6a8a", "#577aa0", 0.16, "#7fa3c8")

    # -- output ------------------------------------------------------------------------------
    def save(self, desc: str):
        head = [
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}" role="img" aria-labelledby="t-{self.name}">',
            f'<title id="t-{self.name}">{self.title}</title><desc>{desc}</desc>',
            '<defs><radialGradient id="mode"><stop offset="0" stop-color="#ffe3a0"/><stop offset="0.4" stop-color="#f6a03a" stop-opacity="0.85"/>'
            '<stop offset="1" stop-color="#f08a5d" stop-opacity="0"/></radialGradient>'
            '<linearGradient id="fib" x1="0" x2="1"><stop offset="0" stop-color="#4a6a8a"/><stop offset="0.5" stop-color="#bcd7f0"/><stop offset="1" stop-color="#4a6a8a"/></linearGradient>'
            '<linearGradient id="cone" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="#f6a03a" stop-opacity="0.55"/><stop offset="1" stop-color="#f6a03a" stop-opacity="0.12"/></linearGradient></defs>',
            f'<rect width="{self.w}" height="{self.h}" fill="{BG}"/>',
        ]
        tail = [
            f'<text x="24" y="36" font-size="19" fill="{TXT}" font-weight="700" font-family="system-ui, sans-serif">{self.title}</text>',
            f'<text x="24" y="58" font-size="12.5" fill="#aab3c5" font-family="system-ui, sans-serif">{self.subtitle}</text>',
            f'<rect x="{self.w - 254}" y="16" width="234" height="26" rx="5" fill="#3a2a10" stroke="{ACC}"/>',
            f'<text x="{self.w - 137}" y="33.5" font-size="11.5" fill="{ACC}" text-anchor="middle" font-weight="700" font-family="system-ui, sans-serif">ILLUSTRATIVE 3D · NOT TO SCALE</text>',
            "</svg>",
        ]
        OUT.mkdir(parents=True, exist_ok=True)
        p = OUT / f"{self.name}.svg"
        p.write_text("\n".join(head + self.out + tail))
        print("wrote", p)


def bez(p0, p1, p2, p3, n=40):
    t = np.linspace(0, 1, n)[:, None]
    p0, p1, p2, p3 = map(np.asarray, (p0, p1, p2, p3))
    return list((1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t**2 * p2 + t**3 * p3)


def straight(a, b, n=40):
    return [tuple(v) for v in np.linspace(a, b, n)]


# ---------------------------------------------------------------------------------------------
def waveguide():
    f = Fig("siph3d-waveguide", "A silicon strip waveguide, cut open", "Light travels in the 500 × 220 nm silicon core; part of its field reaches into the glass around it.",
            scale=1.0, origin=(560, 150))
    X1, Y1 = 420, 260
    zd = f.wafer(0, 0, X1, Y1, -40, 0, 40)
    yc, wc, zc = 130, 44, 26  # core centre, width, height (exaggerated)
    f.box(0, yc - wc / 2, X1, yc + wc / 2, zd, zd + zc, SI_TOP, SI_SIDE, "#98a1b3")
    f.ridge(straight((0, yc), (X1 - 2, yc), 60), zd + zc, zd + zc + 0.5, 4, intensity=1.0)
    f.cladding(0, 0, X1, Y1, zd, zd + 70)
    # cross-section on the cut face x = X1
    tr = f.face_x(X1)
    f.raw(f'<g transform="{tr}">')
    f.raw(f'<rect x="0" y="{zd}" width="{Y1}" height="70" fill="#6c8fb3" opacity="0.25"/>')
    f.raw(f'<rect x="{yc - wc / 2}" y="{zd}" width="{wc}" height="{zc}" fill="#c9d1e0"/>')
    f.raw(f'<ellipse cx="{yc}" cy="{zd + zc / 2}" rx="{wc * 1.1}" ry="{zc * 1.2}" fill="url(#mode)"/>')
    f.raw('</g>')
    P = f.P
    f.label(P(X1, yc, zd + zc), 900, 150, "Silicon core 500 × 220 nm", "n ≈ 3.48: the light is guided here")
    f.label(P(X1, yc - wc * 1.2, zd + zc * 0.9), 900, 225, "Guided mode (TE₀)", "intensity of the light in the cross-section", "#ffd27a")
    f.label(P(X1, yc + wc * 1.1, zd + zc * 1.6), 900, 300, "Evanescent field", "the tail of the mode in the glass", DIM)
    f.label(P(X1, 30, zd + 40), 900, 375, "SiO₂ cladding", "n ≈ 1.44")
    f.label(P(X1, 40, 15), 900, 450, "Buried oxide (BOX) 2 µm", "keeps the mode away from the substrate")
    f.label(P(X1, 60, -25), 900, 525, "Silicon substrate", "mechanical carrier")
    f.label(P(160, yc, zd + zc), 300, 470, "Light along the waveguide", "n_eff ≈ 2.44, n_g ≈ 4.2, 1–3 dB/cm loss", GLOW)
    f.save("Isometric cut-away of a silicon strip waveguide on buried oxide with the guided mode on the cut face.")


def coupler():
    f = Fig("siph3d-coupler", "Directional coupler: light moves to the neighbour", "Two waveguides run close together; through the evanescent field the light crosses over (here: completely, after one coupling length).",
            scale=0.95, origin=(520, 170))
    X1, Y1 = 560, 260
    zd = f.wafer(0, 0, X1, Y1, -30, 0, 22)
    c0, c1 = 180, 380  # coupling region
    ya_far, ya_near, yb_near = 60, 116, 144
    A = straight((0, ya_far), (90, ya_far), 15) + bez((90, ya_far), (135, ya_far), (135, ya_near), (c0, ya_near), 25)[1:] + straight((c0, ya_near), (c1, ya_near), 60)[1:] \
        + bez((c1, ya_near), (425, ya_near), (425, ya_far), (470, ya_far), 25)[1:] + straight((470, ya_far), (X1, ya_far), 15)[1:]
    B = [(x, Y1 - y) for x, y in A]
    def inten(path, start_full):
        out = []
        for x, _ in path:
            u = min(1, max(0, (x - c0) / (c1 - c0)))
            p = math.cos(u * math.pi / 2) ** 2
            out.append(p if start_full else 1 - p)
        return out
    f.ridge(A, zd, zd + 10, 8, inten(A, True))
    f.ridge(B, zd, zd + 10, 8, inten(B, False))
    f.cladding(0, 0, X1, Y1, zd, zd + 30)
    P = f.P
    f.arrow(P(-60, ya_far, zd + 12), P(-5, ya_far, zd + 12))
    f.label(P(20, ya_far, zd + 10), 300, 150, "Input: all light in waveguide 1", "", GLOW)
    f.label(P((c0 + c1) / 2, ya_near, zd + 10), 300, 470, "Coupling region, length L", "power exchange cos²(κL) / sin²(κL)")
    f.label(P(c0 + 40, Y1 - yb_near + 0, zd + 10), 360, 545, "Gap ≈ 200 nm", "smaller gap → larger κ → shorter L")
    f.label(P(X1 - 30, Y1 - ya_far, zd + 10), 1000, 470, "Cross port: all the light", "after L = π/(2κ)", GLOW)
    f.label(P(X1 - 30, ya_far, zd + 10), 1000, 230, "Through port: dark", "at half: 50 : 50")
    f.save("Isometric view of a directional coupler: the glow of the light fades in the first waveguide and grows in the second along the coupling region.")


def mzi():
    f = Fig("siph3d-mzi", "Mach–Zehnder interferometer with a heater", "Split, give one arm a different phase, recombine: the output power follows cos²(Δφ/2). Shown at Δφ = π/2, half the light comes out.",
            scale=0.78, origin=(520, 175))
    X1, Y1 = 760, 330
    zd = f.wafer(0, 0, X1, Y1, -30, 0, 22)
    yc, up, lo = 165, 70, 260
    f.ridge(straight((0, yc), (130, yc), 20), zd, zd + 10, 8, 1.0)
    f.box(130, yc - 22, 190, yc + 22, zd, zd + 10, "#c9d1e0", "#7c8597", "#98a1b3")
    armU = bez((190, yc - 12), (230, yc - 12), (230, up), (280, up), 30) + straight((280, up), (480, up), 30)[1:] + bez((480, up), (530, up), (530, yc - 12), (570, yc - 12), 30)[1:]
    armL = [(x, 2 * yc - y) for x, y in armU]
    f.ridge(armU, zd, zd + 10, 8, 0.5)
    f.ridge(armL, zd, zd + 10, 8, 0.5)
    f.box(570, yc - 22, 630, yc + 22, zd, zd + 10, "#c9d1e0", "#7c8597", "#98a1b3")
    f.ridge(straight((630, yc), (X1, yc), 20), zd, zd + 10, 8, 0.5)
    # heater with glow
    f.box(300, up - 9, 460, up + 9, zd + 18, zd + 21, "#e3953a", "#8a5a20", "#a8702a")
    f.raw(f'<ellipse cx="{f.P(380, up, zd + 21)[0]:.1f}" cy="{f.P(380, up, zd + 21)[1]:.1f}" rx="70" ry="26" fill="#ff6a2a" opacity="0.18"/>')
    for x in (300, 460):
        f.line([f.P(x, up, zd + 21), f.P(x, 15, zd + 21)], "#c8963f", 5)
        f.box(x - 18, 5, x + 18, 30, zd + 18, zd + 22, "#e0b25a", "#8a6526", "#a97d32")
    f.cladding(0, 0, X1, Y1, zd, zd + 26)
    P = f.P
    f.arrow(P(-70, yc, zd + 12), P(-5, yc, zd + 12))
    f.label(P(160, yc, zd + 10), 300, 400, "Splitter (MMI 1×2)", "50 : 50 into the two arms")
    f.label(P(380, up, zd + 21), 900, 120, "Heater: phase shift Δφ", "≈ 14 K for π over 300 µm; 20–30 mW", "#e3953a")
    f.label(P(380, lo, zd + 10), 360, 545, "Lower arm: reference", "")
    f.label(P(600, yc, zd + 10), 900, 400, "Combiner (MMI 2×1)", "the two waves interfere")
    f.label(P(X1 - 20, yc, zd + 10), 1000, 500, "Output: cos²(Δφ/2)", "here 50 %; 0 % at Δφ = π", GLOW)
    f.save("Isometric view of a Mach-Zehnder interferometer: a splitter, two arms with a heater on the upper arm, a combiner; light shown in both arms and at half power at the output.")


def ring():
    f = Fig("siph3d-ring", "Ring resonator on resonance", "At a resonance wavelength the light couples into the ring, builds up over many round trips, and leaves at the drop port; the through port goes dark.",
            scale=0.9, origin=(540, 150))
    X1, Y1 = 560, 330
    zd = f.wafer(0, 0, X1, Y1, -30, 0, 22)
    yb1, yb2 = 70, 260
    rc, R = (280, 165), 85
    gap = yb1 + 10
    bus1x = np.linspace(0, X1, 80)
    i1 = [1.0 if x < rc[0] else 0.04 for x in bus1x]  # through port dark on resonance
    f.ridge([(x, yb1) for x in bus1x], zd, zd + 10, 8, i1)
    th = np.linspace(0, 2 * np.pi, 160)
    f.ridge([(rc[0] + R * np.cos(t), rc[1] + R * np.sin(t)) for t in th], zd, zd + 10, 8, 1.0)
    bus2x = np.linspace(X1, 0, 80)
    i2 = [0.0 if x > rc[0] else 0.95 for x in bus2x]
    f.ridge([(x, yb2) for x in bus2x], zd, zd + 10, 8, i2)
    f.cladding(0, 0, X1, Y1, zd, zd + 26)
    P = f.P
    # circulation arrows on the ring
    for t in (0.6, 2.2, 3.8, 5.4):
        a = P(rc[0] + (R + 16) * math.cos(t), rc[1] + (R + 16) * math.sin(t), zd + 12)
        b = P(rc[0] + (R + 16) * math.cos(t + 0.35), rc[1] + (R + 16) * math.sin(t + 0.35), zd + 12)
        f.arrow(a, b, "#ffd27a", 1.8)
    f.arrow(P(-70, yb1, zd + 12), P(-5, yb1, zd + 12))
    f.label(P(40, yb1, zd + 10), 300, 130, "Input bus", "light at a resonance wavelength", GLOW)
    f.label(P(X1 - 40, yb1, zd + 10), 900, 330, "Through port: dark", "37 dB extinction (R 10 µm, κ² 0.1)")
    f.label(P(rc[0] + R * math.cos(1.0), rc[1] + R * math.sin(1.0), zd + 10), 900, 430, "Ring R = 10 µm", "light circulates; FSR 9.1 nm, Q ≈ 5000", "#ffd27a")
    f.label(P(40, yb2, zd + 10), 300, 480, "Drop port: the resonant light", "0.12 dB loss at resonance", GLOW)
    f.label(P(rc[0], yb1 + 2, zd + 10), 900, 150, "Coupling gap", "sets κ² and the resonance width")
    f.save("Isometric view of an add-drop ring resonator on resonance: the input bus feeds the ring, the light circulates and leaves through the second bus, the through port is dark.")


def grating():
    f = Fig("siph3d-grating", "Grating coupler: from the fiber into the chip", "A periodic pattern of grooves diffracts the light from a slightly tilted fiber into a wide waveguide, which then tapers down to the 500 nm waveguide.",
            scale=1.0, origin=(560, 290))
    X1, Y1 = 440, 300
    zd = f.wafer(0, 0, X1, Y1, -30, 0, 22)
    yc = 150
    # wide grating region with teeth, taper, waveguide
    gx0, gx1, gw = 40, 150, 70
    f.box(gx0, yc - gw / 2, gx1, yc + gw / 2, zd, zd + 6, "#9aa6bb", "#5d677b", "#7c8597")
    for k in range(12):
        x = gx0 + 5 + k * 9
        f.box(x, yc - gw / 2, x + 4.5, yc + gw / 2, zd + 6, zd + 10, "#d8dee9", "#7c8597", "#98a1b3")
    taper = [(gx1, yc - gw / 2), (300, yc - 5), (300, yc + 5), (gx1, yc + gw / 2)]
    f.poly([f.P(x, y, zd + 10) for x, y in taper], "#c9d1e0", "#7c8597")
    f.ridge(straight((300, yc), (X1, yc), 20), zd, zd + 10, 8, 0.75)
    f.raw(f'<polygon points="{" ".join(f"{p[0]:.1f},{p[1]:.1f}" for p in [f.P(x, y, zd + 10.5) for x, y in taper])}" fill="{GLOW}" opacity="0.22"/>')
    f.cladding(0, 0, X1, Y1, zd, zd + 24)
    # fiber tilted ~10° towards the taper, with light cone
    P = f.P
    base = P(95, yc, zd + 60)
    top = P(68, yc, zd + 250)
    core_base, core_top = base, top
    f.raw(f'<polygon points="{P(60,yc-gw/2,zd+11)[0]:.1f},{P(60,yc-gw/2,zd+11)[1]:.1f} {P(140,yc-gw/2,zd+11)[0]:.1f},{P(140,yc-gw/2,zd+11)[1]:.1f} {P(140,yc+gw/2,zd+11)[0]:.1f},{P(140,yc+gw/2,zd+11)[1]:.1f} {P(60,yc+gw/2,zd+11)[0]:.1f},{P(60,yc+gw/2,zd+11)[1]:.1f}" fill="{GLOW}" opacity="0.25"/>')
    cone = [P(85, yc - 8, zd + 60), P(105, yc + 8, zd + 60), P(140, yc + gw / 2, zd + 11), P(50, yc - gw / 2, zd + 11)]
    f.poly(cone, "url(#cone)")
    f.raw(f'<line x1="{base[0]:.1f}" y1="{base[1]:.1f}" x2="{top[0]:.1f}" y2="{top[1]:.1f}" stroke="url(#fib)" stroke-width="64" opacity="0.92"/>')
    f.raw(f'<line x1="{core_base[0]:.1f}" y1="{core_base[1]:.1f}" x2="{core_top[0]:.1f}" y2="{core_top[1]:.1f}" stroke="#ffd27a" stroke-width="7" opacity="0.6"/>')
    f.raw(f'<ellipse cx="{base[0]:.1f}" cy="{base[1]:.1f}" rx="32" ry="15" fill="#9cc3e6" stroke="#dcefff"/>')
    f.raw(f'<ellipse cx="{base[0]:.1f}" cy="{base[1]:.1f}" rx="8" ry="4" fill="#ffd27a"/>')
    f.label(P(75, yc, zd + 200), 300, 150, "Single-mode fiber, tilted ≈ 10°", "core ≈ 9 µm, mode ≈ 10 µm wide", "#bcd7f0")
    f.label(P(95, yc - gw / 2, zd + 10), 300, 470, "Grating: period ≈ 0.6 µm", "diffracts the light into the chip plane")
    f.label(P(230, yc, zd + 10), 420, 560, "Taper", "from ≈ 12 µm down to 0.5 µm")
    f.label(P(X1 - 30, yc, zd + 10), 900, 470, "Waveguide 500 nm", "on to the circuit", GLOW)
    f.label(P(110, yc + 10, zd + 35), 900, 250, "Coupling loss 2–5 dB", "1 dB bandwidth ≈ 30–40 nm", DIM)
    f.save("Isometric view of a grating coupler: a tilted fiber above a grooved grating region that tapers into a narrow waveguide, with the light cone between fiber and grating.")


def modulator():
    f = Fig("siph3d-modulator", "Carrier-depletion modulator (PN junction)", "A reverse voltage widens the depletion zone in the rib waveguide; fewer free carriers raise the index: a fast phase shift (tens of GHz).",
            scale=1.0, origin=(540, 150))
    X1, Y1 = 420, 300
    zd = f.wafer(0, 0, X1, Y1, -40, 0, 26)
    yc, rib_w, slab_h, rib_h = 150, 40, 8, 28
    # slab (doped p left, n right) and rib
    f.box(0, 40, X1, yc, zd, zd + slab_h, "#7aa6e0", "#3d5f8f", "#4f78b0")      # p side
    f.box(0, yc, X1, 260, zd, zd + slab_h, "#e07a7a", "#8f3d3d", "#b04f4f")      # n side
    f.box(0, yc - rib_w / 2, X1, yc, zd + slab_h, zd + rib_h, "#a9c4ec", "#5a7bab", "#6f92c6")
    f.box(0, yc, X1, yc + rib_w / 2, zd + slab_h, zd + rib_h, "#ecaaa9", "#ab5a5a", "#c66f6f")
    f.ridge(straight((0, yc), (X1, yc), 50), zd + rib_h - 1, zd + rib_h, 2, 0.9)
    # electrodes
    for y0, y1 in ((44, 70), (230, 256)):
        f.box(0, y0, X1, y1, zd + slab_h, zd + slab_h + 7, "#d9b066", "#8a6526", "#a97d32")
    f.cladding(0, 0, X1, Y1, zd, zd + 44)
    tr = f.face_x(X1)
    f.raw(f'<g transform="{tr}">')
    f.raw(f'<rect x="{yc - 8}" y="{zd}" width="16" height="{rib_h}" fill="#f2f2f2" opacity="0.6"/>')
    f.raw(f'<ellipse cx="{yc}" cy="{zd + rib_h * 0.6}" rx="{rib_w * 0.9}" ry="{rib_h * 0.75}" fill="url(#mode)"/>')
    f.raw('</g>')
    P = f.P
    f.label(P(X1, yc - 20, zd + rib_h - 2), 900, 140, "Rib waveguide", "a thin slab on both sides carries the current")
    f.label(P(X1, yc, zd + rib_h * 0.5), 900, 220, "Depletion zone", "grows with the reverse voltage", "#f2f2f2")
    f.label(P(200, 90, zd + slab_h), 300, 400, "p-doped silicon", "holes", "#7aa6e0")
    f.label(P(300, 200, zd + slab_h), 900, 300, "n-doped silicon", "electrons", "#e07a7a")
    f.label(P(120, 57, zd + slab_h + 7), 300, 150, "Electrodes: RF drive", "V<tspan font-size='9' dy='3'>π</tspan><tspan dy='-3'>·L ≈ 1.5–3 V·cm</tspan>", "#d9b066")
    f.label(P(X1, yc, zd + rib_h + 2), 900, 390, "Guided mode overlaps the junction", "index change Δn ≈ 10⁻⁴ … 10⁻³", "#ffd27a")
    f.save("Isometric cut-away of a carrier-depletion phase shifter: a rib waveguide with p and n doped halves, metal electrodes on both sides and the optical mode at the junction.")


def mesh():
    """4 × 4 Clements mesh; light powers along the waveguides from the mesh's transfer
    matrices (random phases, input on waveguide 1)."""
    f = Fig("siph3d-mesh", "A programmable 4 × 4 MZI mesh computing with light", "Six MZIs with heaters form a 4 × 4 matrix; light entering at one input is spread over all outputs as the programmed matrix says.",
            scale=0.58, origin=(430, 150))
    N, X1, Y1 = 4, 900, 330
    zd = f.wafer(0, 0, X1, Y1, -30, 0, 22)
    ys = [70 + i * 64 for i in range(N)]
    cols = [[(0, 1), (2, 3)], [(1, 2)], [(0, 1), (2, 3)], [(1, 2)]]
    x0, dx = 110, 180
    rng = np.random.default_rng(7)
    B = np.array([[1, 1j], [1j, 1]]) / np.sqrt(2)
    field = np.zeros(N, complex)
    field[0] = 1.0
    powers = [np.abs(field) ** 2]
    mzis = []
    for c, pairs in enumerate(cols):
        for (i, j) in pairs:
            th, ph = rng.uniform(0, np.pi), rng.uniform(0, 2 * np.pi)
            T = B @ np.diag([np.exp(1j * th), 1]) @ B @ np.diag([np.exp(1j * ph), 1])
            field[[i, j]] = T @ field[[i, j]]
            mzis.append((c, i, j))
        powers.append(np.abs(field) ** 2)
    # waveguides: straight between MZIs, jogging together inside each MZI's couplers
    for w in range(N):
        pts, inten = [], []
        for c in range(len(cols) + 1):
            xa = 0 if c == 0 else x0 + (c - 1) * dx + 140
            xb = X1 if c == len(cols) else x0 + c * dx
            seg = straight((xa, ys[w]), (xb, ys[w]), 12)
            pts += seg
            inten += [float(powers[c][w])] * len(seg)
            if c < len(cols):
                partner = next(((i, j) for (i, j) in cols[c] if w in (i, j)), None)
                if partner:
                    yin = ys[w] + (14 if w == partner[0] else -14)
                    mid = bez((xb, ys[w]), (xb + 25, ys[w]), (xb + 25, yin), (xb + 50, yin), 14)[1:] + straight((xb + 50, yin), (xb + 90, yin), 6)[1:] \
                        + bez((xb + 90, yin), (xb + 115, yin), (xb + 115, ys[w]), (xb + 140, ys[w]), 14)[1:]
                    pts += [tuple(p) for p in mid]
                    inten += [float(0.5 * (powers[c][w] + powers[c + 1][w]))] * len(mid)
                else:
                    seg = straight((xb, ys[w]), (xb + 140, ys[w]), 10)[1:]
                    pts += seg
                    inten += [float(powers[c][w])] * len(seg)
        f.ridge(pts, zd, zd + 10, 7, inten)
    for c, i, j in mzis:
        xb = x0 + c * dx
        yh = ys[i] - 2
        f.box(xb + 52, yh - 7, xb + 88, yh + 7, zd + 16, zd + 19, "#e3953a", "#8a5a20", "#a8702a")
    f.cladding(0, 0, X1, Y1, zd, zd + 24)
    P = f.P
    for w in range(N):
        f.arrow(P(-60, ys[w], zd + 12), P(-5, ys[w], zd + 12), GLOW if w == 0 else "#5b6378")
    out = powers[-1]
    for w in range(N):
        x, y = P(X1 + 10, ys[w], zd + 12)
        f.text(x + 8, y + 4, f"{100 * out[w]:.0f} %", 12.5, GLOW if out[w] > 0.05 else DIM, weight=600)
    f.label(P(20, ys[0], zd + 10), 300, 140, "Input: light on waveguide 1", "the vector x = (1, 0, 0, 0)", GLOW)
    c, i, j = mzis[0]
    f.label(P(x0 + 70, ys[i] + 32, zd + 10), 300, 500, "One MZI = a programmable 2×2 block", "two couplers + heater: split θ, phase φ")
    f.label(P(x0 + dx + 70, ys[1] - 2, zd + 19), 920, 110, "Heaters set the matrix", "6 MZIs = 4·3/2 for any 4 × 4", "#e3953a")
    f.label(P(X1 - 30, ys[3], zd + 10), 920, 560, "Outputs: y = U x", "detected powers |y|² at each port", GLOW)
    f.save("Isometric view of a 4 by 4 Clements mesh of six Mach-Zehnder interferometers with heaters; light entering waveguide 1 spreads over the four outputs, with the output percentages shown.")


if __name__ == "__main__":
    waveguide()
    coupler()
    mzi()
    ring()
    grating()
    modulator()
    mesh()
