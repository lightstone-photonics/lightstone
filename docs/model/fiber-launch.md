---
component: fiber_launch
title: Fiber launch system (lens and 3-axis stage)
validation: [V29]
references: [kogelnik-li-1966, joyce-deloach-1984]
---

## What it models

A fiber launch system (node kind `fiber_launch`), as sold for laboratory benches: a lens or microscope objective focuses a collimated free-space laser beam onto the facet of a fiber held on a 3-axis stage. The stage moves the fiber by X and Y across the beam and by Z along it. A tilt adjustment sets the beam's angle to the fiber axis. Getting light into single-mode fiber this way is a classic alignment task: tolerances are a few µm across the beam and a few tens of µm along it.

Place it between a free-space source (a `laser`, an IQ modulator, an EML) and the first fiber. The fiber after it computes how much of the focused beam couples into its modes. The editor shows that as the launch efficiency, with an **alignment map** over two stage axes. In the 3D bench the stage's micrometers and the tilt screws can be turned.

## Equations

**Focused spot** (`eq:launch-focus`; Kogelnik & Li 1966). A collimated Gaussian beam of 1/e² radius w_in = D/2 at the lens (focal length f) has its waist in the focal plane:

$$w_0 = \frac{\lambda f}{\pi w_\mathrm{in}}, \qquad z_R = \frac{\pi w_0^2}{\lambda}$$

with the Rayleigh range z_R. At the default (f = 11 mm, D = 2 mm, 1550 nm), w₀ = 5.43 µm (10.9 µm spot diameter) and z_R = 60 µm.

**Beam at the facet.** The stage sets the facet at Z behind the focus. There the beam has the radius and wavefront curvature

$$w(Z) = w_0\sqrt{1 + (Z/z_R)^2}, \qquad \frac{1}{R(Z)} = \frac{Z}{Z^2 + z_R^2}$$

The field across the facet, centred at the stage offset (X, Y) and tilted by (θx, θy), is

$$E(x, y) \propto \exp\Bigl(-\frac{\rho^2}{w^2} - j\frac{k\rho^2}{2R} + jk(x\sin\theta_x + y\sin\theta_y)\Bigr), \qquad \rho^2 = (x - X)^2 + (y - Y)^2$$

**Coupling.** The power coupled into each fiber mode is the squared overlap integral of E with the mode field (`coupling.rs`, as for every launch in Lightstone). The sum over the guided modes is the fraction of the beam that the fiber guides. For a Gaussian mode of radius w_f (close to the LP01 mode of single-mode fiber) it has closed forms (Joyce & DeLoach 1984), which the tests check:
- **Offset:** $\eta = \eta_0 \exp\bigl(-2d^2/(w_0^2 + w_f^2)\bigr)$ with $\eta_0 = \bigl(2w_0w_f/(w_0^2 + w_f^2)\bigr)^2$.
- **Tilt:** $\eta = \eta_0 \exp\bigl(-k^2\theta^2 w_0^2w_f^2/(2(w_0^2 + w_f^2))\bigr)$.
- **Focus error:** $\eta = 4/\bigl((w/w_f + w_f/w)^2 + (k w w_f/(2R))^2\bigr)$. With a matched waist this is $1/(1 + (Z/(2z_R))^2)$.

**Losses of the lens.** The clear aperture D_a clips the Gaussian input, $T_\mathrm{clip} = 1 - \exp(-2(D_a/2)^2/w_\mathrm{in}^2)$. The lens loss (surfaces, coatings) adds a fixed insertion loss.

## Typical numbers

Default lens, 10 dBm at 1550 nm into G.652 (from the example `fiber-launch-1550`):

| Change from the best alignment | Loss |
|---|---|
| none (99 % of the beam coupled; with the lens loss) | 9.75 dBm at the fiber's end |
| X = 1 / 2 / 3 µm | 0.15 / 0.59 / 1.32 dB |
| Z = 50 / 100 / 200 µm | 0.81 / 2.44 / 5.59 dB |
| tilt 10 / 20 mrad | 0.05 / 0.21 dB |
| lens f = 8 / 15 mm instead of 11 mm | 0.35 / 0.34 dB |
| lens f = 6 / 20 mm | 1.28 / 1.21 dB |

The best focal length matches the spot to the fiber's mode field, f ≈ π w_f w_in/λ (10.5 mm here). Multimode fiber is far more forgiving: its large core guides an offset or defocused spot too, but the launch then excites more mode groups, which costs bandwidth (`mmf.md`).

## Assumptions & limits

- **Ideal collimated input:** the input is a collimated Gaussian beam of the given diameter (a collimated laser head or a fiber collimator), with its waist at the lens. The source's own near field is not used. A multimode source (VCSEL) keeps its mode groups, all focused to the same waist.
- **Paraxial Gaussian beams:** the node warns above a focusing NA of 0.3. No lens aberrations, and no Fresnel reflection at the facet.
- **Wavefront in air:** the facet's wavefront is evaluated in air. The beam's angle is the external angle.
- **Only stage and tilt:** the steering mirrors of a full launch system (beam walk with two mirrors) are not included yet. The tilt parameters stand for them.
- **Connector after a launch:** a connector between the launch and the fiber overrides the lateral offset and tilt; focus and spot size stay.

## Parameters

| Name | Symbol | Unit | Default | Range |
|---|---|---|---|---|
| `beam_diameter` | D = 2w_in | m | 0.002 | > 0 |
| `focal_length` | f | m | 0.011 | > 0 |
| `clear_aperture` | D_a | m | 0.005 | > 0 |
| `x`, `y` | X, Y | m | 0 | stage across the beam |
| `z` | Z | m | 0 | facet behind the focus |
| `tilt_x`, `tilt_y` | θx, θy | rad | 0 | ±0.5 |
| `insertion_loss_db` | — | dB | 0.2 | ≥ 0 |

## Validation

V29 (`coupling.rs`, `graph_tests.rs`):
- **L1–L3:** the launch coupling into the Gaussian LP01 mode of a parabolic-index fiber matches the closed forms above for offset in x and y, tilt in x and y, and focus error, within 0.2 %, for matched and unmatched waists.
- **L4:** offset, tilt and focus error together; power is conserved.
- **L5:** the fiber launch in a graph: the power after the fiber equals laser power × lens × clipping × overlap, for five settings of stage and lens (to 10⁻⁹). 2 µm of offset cost 0.6 dB and 100 µm of focus error 2.4 dB on G.652.
- **L6:** a fiber launch after a fiber is refused.
- **Alignment map:** peaks at the aligned position, symmetric in X; the 32-point angular quadrature equals 256 points to 10⁻¹⁵.

Not compared with a measured launch.
