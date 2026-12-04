"""Figures of docs/tutorial-silicon-photonics.md (textbook style, SVG), from analytic formulas.

    .venv/bin/python scripts/make_siph_tutorial_figures.py      # writes docs/img/siph-*.svg

Lightstone does not simulate photonic circuits yet; these plots use the textbook formulas of
the tutorial (directional coupler, Mach-Zehnder interferometer, add-drop ring) with the
tutorial's example values, so the numbers in the text and the figures agree.
"""

from __future__ import annotations

from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt  # noqa: E402
import numpy as np  # noqa: E402

OUT = Path(__file__).resolve().parents[1] / "docs" / "img"
plt.rcParams.update(
    {
        "font.family": "STIXGeneral",
        "mathtext.fontset": "stix",
        "font.size": 11,
        "axes.linewidth": 0.8,
        "xtick.direction": "in",
        "ytick.direction": "in",
        "xtick.top": True,
        "ytick.right": True,
        "svg.fonttype": "path",
        "svg.hashsalt": "lightstone",
        "figure.facecolor": "white",
        "savefig.facecolor": "white",
    }
)
INK, ACCENT, GREY = "black", "#8b1a1a", "#777777"

# Tutorial values: 500 x 220 nm silicon strip waveguide at 1550 nm.
LAM0, NG = 1.55e-6, 4.2


def save(fig, name: str, title: str, desc: str) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    path = OUT / f"{name}.svg"
    fig.savefig(path, bbox_inches="tight", pad_inches=0.08, metadata={"Date": None, "Creator": None})
    svg = path.read_text()
    i = svg.index(">", svg.index("<svg")) + 1
    esc = lambda t: t.replace("&", "&amp;").replace("<", "&lt;")  # noqa: E731
    path.write_text(svg[:i] + f"<title>{esc(title)}</title><desc>{esc(desc)}</desc>" + svg[i:])
    plt.close(fig)
    print("wrote", path)


def coupler() -> None:
    # Directional coupler: P_cross = sin^2(kappa L), P_through = cos^2(kappa L); L_pi/2 = 15 um.
    lc = 15e-6
    kappa = np.pi / (2 * lc)
    L = np.linspace(0, 60e-6, 600)
    fig, ax = plt.subplots(figsize=(5.2, 2.6))
    ax.plot(L * 1e6, np.cos(kappa * L) ** 2, color=INK, lw=1.3, label="through (same waveguide)")
    ax.plot(L * 1e6, np.sin(kappa * L) ** 2, color=ACCENT, lw=1.3, label="cross (other waveguide)")
    ax.plot([lc * 0.5e6] * 2, [0, 1.02], color=GREY, lw=0.7, ls=(0, (3, 2)))
    ax.text(lc * 0.5e6, 1.1, "50 : 50\n7.5 µm", fontsize=9, color=GREY, ha="center", va="center")
    ax.plot([lc * 1e6] * 2, [0, 1.02], color=GREY, lw=0.7, ls=(0, (3, 2)))
    ax.text(lc * 1e6, 1.1, "all crossed\n15 µm", fontsize=9, color=GREY, ha="center", va="center")
    ax.set(xlabel=r"coupling length $L$ [µm]", ylabel="fraction of the power", xlim=(0, 60), ylim=(0, 1.22), yticks=[0, 0.25, 0.5, 0.75, 1])
    ax.legend(frameon=False, fontsize=9, loc="center left", bbox_to_anchor=(1.01, 0.5))
    save(fig, "siph-coupler", "Directional coupler: power exchange vs. coupling length",
         "Through power cos² and cross power sin² of κL; 50:50 at 7.5 µm, full transfer at 15 µm, then back.")


def mzi() -> None:
    fig, (a, b) = plt.subplots(1, 2, figsize=(8.2, 2.7))
    dphi = np.linspace(0, 4 * np.pi, 800)
    for t, ls, lab in [(0.5, "-", "50 : 50 split"), (0.48, (0, (4, 2)), "48 : 52 split")]:
        T = np.abs(t * np.exp(1j * dphi) + (1 - t)) ** 2
        a.plot(dphi / np.pi, 10 * np.log10(np.maximum(T, 1e-6)), color=INK if t == 0.5 else ACCENT, lw=1.2, ls=ls, label=lab)
    a.set(xlabel=r"phase difference $\Delta\varphi$ [$\pi$]", ylabel="transmission [dB]", ylim=(-45, 2), xlim=(0, 4))
    a.legend(frameon=False, fontsize=9, loc="lower left")
    # Wavelength response of an MZI with an arm imbalance dL (FSR 30 nm).
    lam = np.linspace(1.51e-6, 1.59e-6, 8000)
    dL = LAM0**2 / (NG * 30e-9)
    T = np.abs(0.48 * np.exp(1j * 2 * np.pi * NG * dL / lam) + 0.52) ** 2
    b.plot(lam * 1e9, 10 * np.log10(T), color=INK, lw=1.2)
    tdb = 10 * np.log10(T)
    mins = [i for i in range(1, len(T) - 1) if tdb[i] < tdb[i - 1] and tdb[i] < tdb[i + 1] and tdb[i] < -20]
    m0, m1 = lam[mins[0]] * 1e9, lam[mins[1]] * 1e9
    b.annotate("", xy=(m1, -31), xytext=(m0, -31), arrowprops=dict(arrowstyle="<|-|>", color=ACCENT, lw=0.9, mutation_scale=8))
    b.text((m0 + m1) / 2, -29.5, f"FSR = {m1 - m0:.0f} nm", ha="center", fontsize=9, color=ACCENT)
    b.set(xlabel="wavelength [nm]", ylabel="transmission [dB]", ylim=(-35, 2), xlim=(1510, 1590))
    fig.tight_layout()
    save(fig, "siph-mzi", "Mach–Zehnder interferometer: transmission vs. phase and vs. wavelength",
         "Left: cos² transmission vs. phase difference, 50:50 reaches full extinction, 48:52 about 28 dB. Right: an arm imbalance of 19 µm gives a 30 nm free spectral range.")


def ring() -> None:
    R, k2, loss = 10e-6, 0.10, 2.0  # radius, power coupling per coupler, dB/cm
    L = 2 * np.pi * R
    a = np.exp(-loss * 100 * np.log(10) / 10 * L / 2)  # field round-trip transmission
    r = np.sqrt(1 - k2)
    lam = np.linspace(1.540e-6, 1.560e-6, 8000)
    th = 2 * np.pi * NG * L / lam
    den = 1 - 2 * r * r * a * np.cos(th) + r**4 * a**2
    thru = (r * r * a**2 - 2 * r * r * a * np.cos(th) + r * r) / den
    drop = (1 - r * r) ** 2 * a / den
    fig, ax = plt.subplots(figsize=(6.4, 2.8))
    ax.plot(lam * 1e9, 10 * np.log10(thru), color=INK, lw=1.2, label="through")
    ax.plot(lam * 1e9, 10 * np.log10(drop), color=ACCENT, lw=1.2, label="drop")
    pk = [i for i in range(1, len(drop) - 1) if drop[i] > drop[i - 1] and drop[i] > drop[i + 1]]
    p0, p1 = lam[pk[0]] * 1e9, lam[pk[1]] * 1e9
    fsr = LAM0**2 / (NG * L)
    ax.annotate("", xy=(p1, -33), xytext=(p0, -33), arrowprops=dict(arrowstyle="<|-|>", color=GREY, lw=0.9, mutation_scale=8))
    ax.text((p0 + p1) / 2, -31.5, f"FSR = {p1 - p0:.1f} nm", ha="center", fontsize=9, color=GREY)
    ax.set(xlabel="wavelength [nm]", ylabel="transmission [dB]", ylim=(-40, 2), xlim=(1540, 1560), xticks=range(1540, 1561, 5))
    ax.legend(frameon=False, fontsize=9, loc="center right")
    save(fig, "siph-ring", "Add-drop ring resonator: through and drop transmission vs. wavelength",
         f"Ring radius 10 µm, power coupling 0.10, loss 2 dB/cm: resonances every {fsr*1e9:.1f} nm; at resonance the light leaves through the drop port.")
    fwhm = (1 - r * r * a) * LAM0**2 / (np.pi * NG * L * np.sqrt(r * r * a))
    print(f"ring: FSR {fsr*1e9:.2f} nm, FWHM {fwhm*1e12:.0f} pm, Q {LAM0/fwhm:.0f}, through extinction {-10*np.log10(thru.min()):.1f} dB, drop peak {10*np.log10(drop.max()):.2f} dB")


def mesh_fidelity() -> None:
    # Fidelity of Clements meshes with Gaussian phase errors (Monte Carlo, random settings).
    rng = np.random.default_rng(3)
    B = np.array([[1, 1j], [1j, 1]]) / np.sqrt(2)

    def mesh_u(n, th, ph):
        U = np.eye(n, dtype=complex)
        k = 0
        for c in range(n):
            for i in range(c % 2, n - 1, 2):
                T = B @ np.diag([np.exp(1j * th[k]), 1]) @ B @ np.diag([np.exp(1j * ph[k]), 1])
                G = np.eye(n, dtype=complex)
                G[np.ix_([i, i + 1], [i, i + 1])] = T
                U = G @ U
                k += 1
        return U

    sig = np.linspace(0, 0.2, 21)
    fig, ax = plt.subplots(figsize=(5.4, 2.8))
    for n, ls in [(4, "-"), (8, (0, (4, 2))), (16, (0, (1.5, 1.5)))]:
        m = n * (n - 1) // 2
        f_mean = []
        for s_ in sig:
            vals = []
            for _ in range(60):
                th, ph = rng.uniform(0, np.pi, m), rng.uniform(0, 2 * np.pi, m)
                U = mesh_u(n, th, ph)
                Ue = mesh_u(n, th + rng.normal(0, s_, m), ph + rng.normal(0, s_, m))
                vals.append(abs(np.trace(U.conj().T @ Ue)) ** 2 / n**2)
            f_mean.append(np.mean(vals))
        ax.plot(sig, f_mean, color=INK if n != 8 else ACCENT, lw=1.3, ls=ls, label=f"{n} × {n} ({m} MZIs)")
    ax.set(xlabel="phase error per phase shifter (rms) [rad]", ylabel="fidelity", xlim=(0, 0.2), ylim=(0, 1.02), xticks=[0, 0.05, 0.1, 0.15, 0.2], xticklabels=["0", "0.05", "0.10", "0.15", "0.20"])
    ax.legend(frameon=False, fontsize=9, loc="lower left")
    save(fig, "siph-mesh-fidelity", "Fidelity of MZI meshes vs. phase error",
         "Mean fidelity of 4x4, 8x8 and 16x16 Clements meshes with Gaussian errors on every phase shifter: larger meshes lose fidelity faster.")


if __name__ == "__main__":
    coupler()
    mzi()
    ring()
    mesh_fidelity()
