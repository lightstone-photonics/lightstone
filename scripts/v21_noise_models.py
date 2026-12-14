"""V21 noise-model study (docs/validation.md, Section 5): does another noise model explain the
pessimistic narrow-filter predictions or the large benefit of threshold adjustment?

    python scripts/v21_noise_models.py        # about 2 min

Noiseless reference-receiver waveform of the calibrated V21 transmitter from Lightstone; noise
added in NumPy with a chosen spectrum and level dependence; TDECQ with ls.tdecq. For each model
the noise level is calibrated on F1 = 2.12 dB, then F2–F4 are predicted.
"""
import json, sys
import numpy as np
from scipy import signal
from scipy.optimize import brentq
import lightstone as ls

from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ex = json.load(open(f"{ROOT}/examples/graphs/validation/v21-marvell.json"))
D = json.load(open(f"{ROOT}/tests/python/data/marvell_ghiasi_tdecq.json"))
m, s9, s10 = D["screenshot"], D["slide9_tdecq_vs_taps_22pct_overshoot"], D["slide10_tdecq_vs_overshoot_3e-3"]
PUB = {k: np.mean([m[k], s9[k][s9["taps"].index(9)], s10[k + "_th2"][s10["overshoot_pct"].index(22.0)]]) for k in ("F2", "F3", "F4")}
FA = {"F1": None, "F2": 33.6e9, "F3": 20.7e9, "F4": 18.0e9}
BAUD, SPS = 53.125e9, 8

# Noiseless detected power through the 26.56 GHz BT4: vcsel → pin (R = 1, no shot) → BT4 → rx.
g = ls.Graph(json.loads(json.dumps(ex)))
for k in FA:
    g.remove(k)
g.set("vcsel", rin_enabled=False)
g.add("pin", "pin", responsivity=1.0, shot_noise=False).add("bt", "bessel_thomson", f3db_rel=0.5).add("rx", "receiver_output")
g.chain("vcsel", "pin", "bt", "rx")
g.run()
r = g.receiver("rx")
# Detected power before the reference receiver (for σ ∝ P(t), as RIN), same graph without BT4.
g0 = ls.Graph(json.loads(json.dumps(ex)))
for k in FA:
    g0.remove(k)
g0.set("vcsel", rin_enabled=False)
g0.add("pin", "pin", responsivity=1.0, shot_noise=False).add("rx", "receiver_output")
g0.chain("vcsel", "pin", "rx")
g0.run()
p_tx = np.asarray(g0.receiver("rx").noiseless)
mu = np.asarray(r.noiseless)
syms = np.asarray(r.symbols)
N = mu.size
f = np.fft.rfftfreq(N, 1 / (BAUD * SPS))
b, a = signal.bessel(4, 2 * np.pi * 0.5 * BAUD, analog=True, norm="mag")
_, H_bt = signal.freqs(b, a, worN=2 * np.pi * f)
fr, z = 28e9, 0.7
H_v = fr**2 / (fr**2 - f**2 + 2j * z * fr * f)


def noise(shape, level, seed=1):
    """Unit-scale noise: white or RO-peaked spectrum, times a level factor of the waveform."""
    rng = np.random.default_rng(seed)
    w = rng.normal(size=N)
    W = np.fft.rfft(w)
    if shape == "ro":
        W = W * np.abs(H_v)  # RIN with the relaxation-oscillation peak of the VCSEL response
    elif shape == "lowpass":
        W = W / np.sqrt(1 + (f / 10e9) ** 2)  # noise concentrated at low frequencies (e.g. MPN, modal)
    n = np.fft.irfft(W, N)
    if level == "power":
        n = n * p_tx / p_tx.mean()  # σ ∝ P(t) before the reference receiver (Lightstone's RIN)
    n = np.fft.irfft(np.fft.rfft(n) * H_bt, N)  # through the reference receiver
    return n / n.std()


def tq(w, k):
    o = dict(ffe_taps=9, precursors=3, threshold_adjust=0.02)
    if FA[k]:
        o["fiber_emulation"] = FA[k]
    return ls.tdecq(w, syms, SPS, BAUD, **o)["tdecq_db"]


oma = None
for shape, level in [("white", "power"), ("white", "constant"), ("ro", "power"), ("ro", "constant"), ("lowpass", "power"), ("lowpass", "constant")]:
    if True:
        n = noise(shape, level)
        a_ = brentq(lambda s: (tq(mu + s * n, "F1") or 99) - m["F1"], 1e-7, 1e-4, xtol=1e-8)
        pred = {k: tq(mu + a_ * n, k) for k in ("F2", "F3", "F4")}
        th0 = ls.tdecq(mu + a_ * n, syms, SPS, BAUD, ffe_taps=9, precursors=3)["tdecq_db"]
        print(f"{shape:5s} {level:8s} σ {a_ / mu.mean():.4f}·P̄  " + "  ".join(f"{k} {v:.2f} ({v - PUB[k]:+.2f})" for k, v in pred.items())
              + f"   F1 without threshold adj. {th0:.2f} (+{th0 - m['F1']:.2f})", flush=True)
