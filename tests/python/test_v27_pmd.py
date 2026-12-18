"""V27: polarization-mode dispersion (docs/model/smf.md, "PMD"). The exact checks (Q1–Q3) are Rust
tests (`graph_tests.rs`, `pmd`); here the effect on a link: an EML at 1310 nm with 53.125 GBd
PAM-4 over a fiber with large PMD, SER against the DGD and the launch polarization, and the
DGD reported by the Poincaré analyzer."""

import math

import lightstone as ls


def link(pmd=None, stokes=(1.0, 0.0, 1.0, 0.0), level="field"):
    g = ls.Graph(settings={"sps": 8, "level": level})
    g.add("src", "prbs13q").add("drv", "driver")
    g.add("eml", "eml", stokes=list(stokes), eml={"wavelength": 1310e-9})
    smf = {"length": 10000.0, "dispersion": {"zero_dispersion_wavelength": 1310e-9, "dispersion_slope": 92.0}}
    if pmd:
        smf["pmd"] = pmd
    g.add("fib", "smf", **smf).add("poi", "poincare_analyzer")
    g.add("pin", "pin", responsivity=0.8, responsivity_wavelength=1310e-9)
    g.add("tia", "tia").add("rxf", "bessel_thomson").add("ffe", "ffe", n_taps=5).add("ana", "pam4_analyzer")
    g.chain("src", "drv", "eml", "fib", "pin", "tia", "rxf", "ffe", "ana")
    g.wire("fib", "poi").wire("src", "ffe.ref").wire("src", "ana.ref")
    return g.run()


def test_v27_dgd_and_ser():
    base = link().report("ana")["ser"]
    print("\nV27 PMD: 10 km, 53.125 GBd PAM-4 at 1310 nm, launch at 45° to the fiber axes")
    print(f"     no PMD          SER {base:.1e}")
    sers = []
    for coef in (1.0, 3.0, 5.0):
        r = link({"ps_per_sqrt_km": coef, "sections": 100, "seed": 11})
        dgd = r.report("poi")["contributions"][0]["dgd"] * 1e12
        ser = r.report("ana")["ser"]
        sers.append(ser)
        print(f"     {coef:.0f} ps/√km  DGD {dgd:5.1f} ps ({dgd / 18.82:.2f} UI)  SER {ser:.1e}")
        assert dgd > 0
    assert sers[-1] > sers[0] >= base * 0.999


def test_v27_principal_state_launch_has_no_penalty():
    # Launch on the input principal state: no first-order PMD penalty (all light in one state).
    spec = {"ps_per_sqrt_km": 3.0, "sections": 1, "seed": 5}
    r = link(spec)
    c = r.report("poi")["contributions"][0]
    assert c["dgd"] > 5e-12
    # With one section, the input PSP is the output PSP rotated back; search the launch states for
    # the best and worst SER.
    worst, best = 0.0, 1.0
    for ang in range(0, 180, 15):
        a = math.radians(ang)
        s = (1.0, math.cos(2 * a), math.sin(2 * a), 0.0)
        ser = link(spec, stokes=s).report("ana")["ser"]
        worst, best = max(worst, ser), min(best, ser)
    assert worst > 10 * max(best, 1e-30)
