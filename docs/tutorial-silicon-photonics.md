# Tutorial: Silicon Photonics Basics

Silicon photonics builds optical circuits on a silicon chip: waveguides instead of fibers, splitters, interferometers, filters and photodiodes, all a few micrometres to millimetres in size and made in the same kind of fab as computer chips. It is inside most 400G/800G single-mode data-centre transceivers today.

This tutorial explains the basic building blocks and how they work, with numbers for a typical silicon waveguide. It needs no prior knowledge of photonics beyond "light is a wave".

> **Lightstone does not simulate photonic circuits yet.** A circuit-level simulator is planned; the images marked *illustrative* and *concept* show what it could look like. The plots in this tutorial are computed from the textbook formulas given in the text (`scripts/make_siph_tutorial_figures.py`).

![Illustrative 3D view of a small silicon photonics chip: light enters by a fiber on a grating coupler, is split by an MMI into two arms with a heater on one arm, recombined, filtered by a ring resonator and detected by a germanium photodiode; inset with the waveguide cross-section.](img/siph-3d-mockup.png)

*Illustrative 3D mockup, not to scale and not a chip layout. The numbered parts are explained in Section 9.*

---

## 1. Why silicon?

- **It is transparent where fibers work best.** Silicon absorbs light only below about 1.1 µm (its bandgap). At 1310 nm and 1550 nm, the wavelengths of single-mode fiber, it is transparent.
- **It confines light very strongly.** Silicon has a refractive index of about 3.48, the glass (silicon dioxide) around it about 1.44. This large contrast squeezes the light into a core of 0.5 × 0.22 µm and lets waveguides bend with radii of a few micrometres. A whole interferometer fits in less than a millimetre.
- **It uses existing fabs.** Chips are made on silicon wafers with the lithography and etching of the electronics industry, in large volumes at low cost per chip.
- **What it cannot do well:** silicon does not emit light (its bandgap is indirect), so the laser is a separate chip (InP), bonded or coupled to the silicon chip. Detection at 1310/1550 nm uses germanium grown on the silicon.

The comparison with what Lightstone simulates today: an 850 nm VCSEL link uses a laser that is directly modulated and a multimode fiber; a silicon photonics transceiver uses a continuous-wave laser at 1310 nm, modulates its light *on the chip*, and sends it into single-mode fiber. Examples are 800G DR4/FR4 modules, whose DSPs drive silicon photonics modulators directly.

## 2. What it is used for

The short answer to "why": silicon photonics puts many optical functions on one small chip that is made, tested and packaged like an electronic chip. Wherever a system needs **many optical channels, small size, low power per bit or low cost in volume**, that wins over building the same thing from separate optical parts.

| Application | What the chip does | Why silicon photonics | Building blocks (this tutorial) |
|---|---|---|---|
| **Data-centre transceivers** (400G/800G/1.6T DR4, FR4, DR8) | modulates four or eight lanes of laser light with PAM-4 data, receives the same number of lanes | several modulators, multiplexers and photodiodes on one chip; wafer-scale testing; 1310 nm single-mode fiber reaches 500 m–2 km | MZ or ring modulators, grating/edge couplers, WDM filters, Ge photodiodes |
| **Co-packaged optics, optical I/O for AI clusters** | puts the optics next to the switch or GPU chip instead of at the front panel | at 100–200 Gb/s per lane, electrical traces of a few centimetres already cost a lot of power; light carries the data out of the package | modulators, rings for WDM, couplers to fiber arrays |
| **Coherent transceivers** (400ZR/800ZR, metro and data-centre interconnect) | modulates amplitude and phase in two polarizations, mixes the received light with a local laser | the whole IQ modulator and the coherent receiver (hybrids, balanced photodiodes) on one chip, small enough for a pluggable module | nested MZIs, 2×2 couplers and MMIs, phase shifters, photodiodes |
| **LiDAR** for cars and robots | steers a laser beam without moving parts and measures distance and speed | optical phased arrays: hundreds of phase shifters steer the beam; FMCW ranging needs stable interferometers on one chip | phase shifters, splitter trees, grating emitters, interferometers |
| **Biosensing and lab-on-chip** | detects molecules from the shift of a resonance | ring resonances are very sensitive to what touches the waveguide; many sensors on one cheap, disposable chip | rings, grating couplers |
| **Optical computing and AI accelerators** | multiplies vectors by matrices with light | a mesh of MZIs performs a matrix product as the light passes, in parallel and at low energy (research and early products) | MZI meshes, phase shifters, photodiodes |
| **Quantum photonics** | generates, routes and interferes single photons | complex interferometers must be stable to a fraction of a wavelength, which only a monolithic chip achieves | MZIs, phase shifters, directional couplers, rings as photon sources |
| **Telecom switching and monitoring** | switches wavelengths between fibers, monitors channels | many switches or filters integrated where discrete parts would be large | MZI switches, rings, power-monitor photodiodes |

**When it is *not* the best choice:**

- **Very short links (up to about 100 m):** an 850 nm VCSEL directly modulated over multimode fiber (what Lightstone simulates today) is usually cheaper and uses less power. Silicon photonics takes over where the reach, the lane count or the per-lane speed outgrow VCSELs.
- **Light sources:** silicon cannot lase; the laser remains a separate III–V chip, and attaching it is a large part of the cost.
- **Lowest-loss passive circuits, visible light:** silicon nitride waveguides (lower loss, transparent in the visible) or indium phosphide (lasers, amplifiers and modulators on one chip) are used instead or alongside.

The common theme for a designer: the chip's job is almost always to **shape, combine and switch light with interference**. The MZI and the ring of Sections 7 and 8 are therefore the two blocks to understand first.

## 3. The wafer: silicon on insulator

The chip starts as an **SOI wafer** (silicon-on-insulator):

| Layer | Thickness (typical) | Role |
|---|---|---|
| Top cladding (SiO₂) | 1–3 µm | protects the waveguides, carries metal heaters |
| Silicon device layer | 220 nm | the waveguides are etched into it |
| Buried oxide (BOX, SiO₂) | 2 µm | low-index layer below the waveguide, keeps the light away from the substrate |
| Silicon substrate | ~700 µm | mechanical carrier |

The waveguides are lines etched into the 220 nm silicon layer, typically **500 nm wide**. Everything else (splitters, rings, couplers) is a pattern in this same layer.

## 4. The waveguide

### 4.1 How it guides light

Light in the silicon core is guided by **total internal reflection**: at the boundary to the lower-index glass it is reflected back. More exactly, the light travels as a **mode**, a field pattern that keeps its shape along the waveguide. A 500 × 220 nm waveguide at 1550 nm carries one mode per polarization; this tutorial uses the TE mode (field mostly horizontal), the usual choice.

The mode is not completely inside the core: part of its field reaches into the glass around it (the **evanescent field**). This matters later: two waveguides placed close together exchange light through it (Section 6).

![Illustrative 3D cut-away of a silicon strip waveguide on buried oxide; on the cut face the guided mode glows around the silicon core.](img/siph3d-waveguide.svg)

*Illustrative, not to scale (heights exaggerated): a strip waveguide cut open, with the mode on the cut face.*

**Single mode, and why 500 nm.** A wider core holds more modes. At 220 nm thickness, a core narrower than about 0.6 µm carries only the fundamental TE mode at 1550 nm; 500 nm leaves margin for fabrication. A single mode matters because two modes would travel at different speeds and interfere unpredictably in every interferometer on the chip.

**Strip and rib.** A *strip* waveguide is etched through the whole 220 nm layer (the one shown here): tightest confinement, smallest bends. A *rib* waveguide is etched only partly, leaving a thin slab on both sides: a little less confinement and larger bends, but the slab can carry electrical current to the core, which the fast modulators of Section 7.2 need.

### 4.2 Effective index and group index

The mode travels as if the material had an **effective index** n_eff, between the core's 3.48 and the cladding's 1.44, for our waveguide about **2.44**. Over a length L the light picks up the phase

$$\varphi = \frac{2\pi}{\lambda}\thinspace n_\text{eff}\thinspace L$$

with the wavelength λ. Phases are what interferometers and rings work with.

A light *pulse*, or the envelope of a modulated signal, travels at the group velocity, set by the **group index** n_g ≈ **4.2**:

$$\tau = \frac{n_g\thinspace L}{c}$$

For 1 mm that is a delay of 14 ps. n_g is larger than n_eff because n_eff changes with wavelength (waveguide dispersion):

$$n_g = n_\text{eff} - \lambda\thinspace\frac{dn_\text{eff}}{d\lambda}$$

For our waveguide dn_eff/dλ ≈ (2.44 − 4.2)/1.55 µm ≈ −1.1 per µm: at longer wavelengths the mode spreads further into the glass and its effective index drops. Rule of thumb: **n_eff decides where resonances are, n_g decides how far apart they are** (Sections 7 and 8).

**Sensitive to nanometres.** Because the light is squeezed so tightly, n_eff depends strongly on the exact width and thickness of the core. A few nanometres of fabrication error shift ring resonances by about as many nanometres of wavelength. This is the main practical difficulty of silicon photonics, and why almost every filter on a real chip is tuned with a heater.

### 4.3 Loss and bends

- **Propagation loss:** about 1–3 dB/cm, mostly from light scattering at the rough etched sidewalls (a few nanometres of roughness). The high index contrast that makes silicon compact also makes it scatter more than glass fiber, whose loss is 0.2 dB per *kilometre*. A circuit of a few mm still loses well under 1 dB in its waveguides.
- **Bends:** radii down to about 5 µm with small loss, thanks to the strong confinement. Too tight a bend lets the outer part of the mode radiate away. A multimode fiber needs centimetres.
- **Absorption:** none in pure silicon at 1310/1550 nm, but free carriers absorb, so doped regions (modulators, Section 7.2) add loss.

## 5. Getting light on and off the chip

The fiber's mode is about 10 µm wide, the waveguide's mode about 0.5 µm: they must be matched, or most of the light is lost.

- **Grating coupler:** a periodic pattern of grooves etched into a widened waveguide (the "fan" in the 3D image). It diffracts light upward, out of the chip, into a fiber held a few degrees off vertical, and the other way round. Easy to place anywhere on the chip and to test on a whole wafer. Typical loss 2–5 dB, and it works over a limited band (1 dB bandwidth about 30–40 nm), because the diffraction angle depends on wavelength.

  The groove period Λ is chosen so that the light scattered by every groove adds up in phase towards the fiber:

  $$\Lambda = \frac{\lambda}{n_\text{eff,G} - n_\text{c}\sin\theta}$$

  with the average effective index of the grooved region n_eff,G ≈ 2.8, the cladding index n_c ≈ 1.44 and the fiber angle θ. For λ = 1550 nm and θ = 10° this gives Λ ≈ 0.6 µm. The fiber is tilted on purpose: at exactly 0° the grating would also reflect light straight back into the waveguide.
- **Edge coupler:** a waveguide taper at the polished chip edge, the fiber butted against it. The taper narrows the silicon to below 200 nm, so the mode spreads out into the glass until it is nearly as large as the fiber's. Broadband and lower loss (about 1–2 dB), but needs a clean facet and precise alignment.

![Illustrative 3D view of a grating coupler: a tilted fiber above a grooved region that tapers into the narrow waveguide, with the light cone between fiber and grating.](img/siph3d-grating.svg)

*Illustrative, not to scale: a grating coupler with the fiber above it.*

## 6. Splitting light

Three ways to split one waveguide into two:

- **Y-branch:** the waveguide forks. Simple, broadband, 50:50 by symmetry.
- **MMI (multimode interference) coupler:** a short, wide block (a few µm wide, a few to tens of µm long) where the light spreads into several modes. Because these modes travel at different speeds, they interfere and form copies ("self-images") of the input at specific lengths; at the right length there are two copies, one at each output. 1×2 and 2×2 versions, robust against fabrication errors, typical excess loss 0.1–0.3 dB. A 2×2 MMI gives its two outputs a 90° phase difference, which is useful in coherent receivers.
- **Directional coupler:** two waveguides run side by side, a few hundred nanometres apart. Through the evanescent field, the light slowly moves from one to the other and back. After a coupling length L, the power fractions are

$$P_\text{through} = \cos^2(\kappa L),\qquad P_\text{cross} = \sin^2(\kappa L)$$

with the coupling coefficient κ, which depends on the gap and the wavelength. Choosing L sets any split ratio; this makes directional couplers the usual way to couple light into rings.

- **Gap:** the evanescent field decays exponentially into the glass, so κ falls roughly exponentially with the gap. 200 nm instead of 250 nm can nearly double κ; fabrication accuracy matters.
- **Wavelength:** at longer wavelengths the mode spreads further, κ grows, and the split ratio drifts. MMIs are much flatter over wavelength; directional couplers are preferred where small, arbitrary split ratios are needed (rings).
- The cross-coupled light picks up a phase of −90° relative to the through light (the −j of coupled-mode theory). Interferometers built from couplers rely on it.

![Illustrative 3D view of a directional coupler: light enters one waveguide, the glow fades there along the coupling region and grows in the neighbouring waveguide, which carries all the light at its output.](img/siph3d-coupler.svg)

*Illustrative, not to scale: a coupler one coupling length long hands all the light to the other waveguide.*

![Directional coupler: the power moves from the input waveguide (through) to the other waveguide (cross) and back as the coupling length grows; 50:50 at 7.5 µm, complete transfer at 15 µm.](img/siph-coupler.svg)

*Directional coupler with full transfer after 15 µm (κ = π/(2 · 15 µm)). The split depends on the length and, through κ, on the wavelength and the fabricated gap.*

## 7. Interference: the Mach–Zehnder interferometer

The **Mach–Zehnder interferometer (MZI)** is the workhorse of photonic circuits. A splitter divides the light into two arms; a combiner brings them back together. What comes out depends on the **phase difference** Δφ between the arms.

**Where the cos² comes from.** With an ideal 50:50 splitter and combiner, each arm carries the field amplitude 1/√2 and the combiner adds them with another factor 1/√2. The output field and power are

$$E_\text{out} = \tfrac12\left(e^{-j\varphi_1} + e^{-j\varphi_2}\right),\qquad T = |E_\text{out}|^2 = \cos^2\mskip-3mu\left(\frac{\Delta\varphi}{2}\right),\quad \Delta\varphi = \varphi_1 - \varphi_2$$

with the phases φ₁, φ₂ the arms add (Section 4.2). With a power split t : (1 − t) in both splitter and combiner, the arms arrive with field amplitudes t and 1 − t, and T = |t e^(−jΔφ) + (1 − t)|².

![Illustrative 3D view of a Mach–Zehnder interferometer: an MMI splitter, two arms with a heater and bond pads on the upper arm, an MMI combiner, and light at half power at the output.](img/siph3d-mzi.svg)

*Illustrative, not to scale: an MZI with a heater on one arm, shown at Δφ = π/2.*

- Δφ = 0: the waves add up, all light comes out (T = 1).
- Δφ = π: the waves cancel, no light comes out at this port (it goes to the other output of a 2×2 combiner, or is radiated away by a 2×1 one).

Two ways to get a phase difference:

1. **Different arm lengths** ΔL: the phase difference depends on wavelength, so the MZI becomes a **wavelength filter** with transmission peaks repeating every **free spectral range (FSR)**

$$\mathrm{FSR} = \frac{\lambda^2}{n_g\thinspace\Delta L}$$

   For FSR = 30 nm at 1550 nm: ΔL = 19 µm.

2. **A phase shifter** in one arm (Section 7.1): the MZI becomes a **switch** or a **modulator**.

The depth of the "off" state, the **extinction ratio**, depends on how equal the split is: with a perfect 50:50 split the waves cancel completely; with a 48:52 split at both splitter and combiner, the two arms arrive with field amplitudes 0.48 and 0.52, and they cancel only down to (0.52 − 0.48)² = 0.0016 of the power, an extinction of **28 dB**.

![Left: MZI transmission vs. phase difference; a 50:50 split gives a deep null, 48:52 limits it to about 28 dB. Right: MZI with an arm imbalance, transmission vs. wavelength with nulls every 30 nm.](img/siph-mzi.svg)

*Left: transmission vs. phase difference. Right: an MZI with ΔL = 19 µm vs. wavelength: FSR 30 nm, nulls limited to 28 dB by the 48:52 split.*

### 7.1 Thermal phase shifters

A metal (or doped silicon) heater above the waveguide warms it; silicon's index rises by dn/dT ≈ 1.8 × 10⁻⁴ per kelvin, so a heated length L adds the phase

$$\Delta\varphi = \frac{2\pi}{\lambda}\thinspace\frac{dn}{dT}\thinspace\Delta T\thinspace L$$

A π phase shift over 300 µm needs ΔT ≈ 14 K, typically 20–30 mW of heater power (a few mW with thermally isolating trenches etched around the waveguide). Heaters are slow (microseconds) and draw power continuously, so they are used to tune filters, bias modulators and set switches, not to carry data. Heat also spreads to neighbouring waveguides (thermal crosstalk), a design concern in dense circuits.

### 7.2 Fast modulators: carrier depletion

Free electrons and holes lower silicon's refractive index and absorb a little light (the **plasma dispersion effect**). At 1550 nm (Soref and Bennett):

$$\Delta n \approx -8.8\times10^{-22}\thinspace\Delta N - 8.5\times10^{-18}\thinspace(\Delta P)^{0.8}$$

with the changes of electron and hole density ΔN, ΔP in cm⁻³. A **PN junction** across a rib waveguide uses this: a reverse voltage widens the depletion zone in the middle, where the light is, and removes carriers; the index rises by about 10⁻⁴ … 10⁻³. That is small, so the phase shifter is a few millimetres long, and the efficiency is quoted as V_π · L ≈ 1.5–3 V·cm (the voltage for a π shift times the length). In exchange it is fast: the carriers move in picoseconds, and bandwidths of 30–60 GHz are reached with travelling-wave electrodes that run along the waveguide at nearly the speed of the light.

![Illustrative 3D cut-away of a carrier-depletion phase shifter: rib waveguide with p- and n-doped halves, electrodes on both sides, depletion zone and optical mode at the junction on the cut face.](img/siph3d-modulator.svg)

*Illustrative, not to scale: the PN junction phase shifter of a silicon modulator.*

An MZI with fast phase shifters in both arms is a **Mach–Zehnder modulator (MZM)**. It is biased with a heater at half transmission (quadrature), where the cos² is steepest and most linear; the drive voltage is applied with opposite signs to the two arms (**push-pull**), which doubles the phase difference for a given voltage and cancels the chirp. Driving it around quadrature writes the PAM-4 levels onto the light; the cos² curve compresses the outer levels a little, which the driver pre-distorts.

## 8. Ring resonators

A **ring resonator** is a waveguide loop next to a straight "bus" waveguide, coupled to it by a directional coupler. Light that couples into the ring goes around and around. At wavelengths where one round trip is a whole number of wavelengths,

$$m\thinspace\lambda_m = n_\text{eff}\thinspace L_\text{ring},\qquad m = 1, 2, 3, \dots$$

all round trips add up in phase: the ring **resonates** and stores light. With a second bus waveguide on the other side (an **add-drop ring**), the resonant light leaves through that second bus, the **drop port**; all other wavelengths pass by on the **through port**.

**Transmission.** For a ring coupled to two identical buses, with self-coupling r = √(1 − κ²) at each coupler, round-trip field transmission a (from the loss) and round-trip phase θ = 2π n_eff L_ring / λ:

$$T_\text{through} = \frac{r^2 a^2 - 2 r^2 a\cos\theta + r^2}{1 - 2 r^2 a\cos\theta + r^4 a^2},\qquad T_\text{drop} = \frac{(1 - r^2)^2\thinspace a}{1 - 2 r^2 a\cos\theta + r^4 a^2}$$

At resonance (cos θ = 1) the drop port is maximal and the through port minimal; away from it the light passes by.

Key numbers, for a ring with radius R (L_ring = 2πR):

| Quantity | Formula | Ring with R = 10 µm, κ² = 0.10, 2 dB/cm |
|---|---|---|
| Free spectral range | FSR = λ² / (n_g · L_ring) | 9.1 nm |
| Resonance width (FWHM) | set by coupling and loss | 0.31 nm |
| Quality factor | Q = λ / FWHM | ≈ 5000 |
| Through-port extinction | deepest when the two couplers and the loss balance | 37 dB |
| Drop-port loss at resonance | from the round-trip loss | 0.12 dB |

κ² is the fraction of power that crosses each coupler. Weaker coupling gives narrower resonances (higher Q) but makes the ring more sensitive to loss.

Further quantities that follow from these:

- **Finesse** F = FSR / FWHM ≈ 29: roughly how many round trips the light makes before it leaves.
- **Bandwidth in frequency:** 0.31 nm at 1550 nm is about 39 GHz. Light stays in the ring for about Q/(2πf) ≈ 4 ps (photon lifetime). This limits how fast a ring modulator can be switched and how much signal bandwidth a ring filter passes: a 106 GBd PAM-4 signal spans about ±0.43 nm and would be distorted by this ring.
- **All-pass ring and critical coupling:** with only one bus, the through port goes to zero at resonance when the coupling equals the round-trip loss (κ² ≈ 1 − a²). There the ring absorbs all the light: the operating point of ring modulators and sensors.

![Illustrative 3D view of an add-drop ring resonator on resonance: light from the input bus circulates in the ring and leaves through the second bus; the through port is dark.](img/siph3d-ring.svg)

*Illustrative, not to scale: on resonance the light is handed from the input bus through the ring to the drop port.*

![Add-drop ring resonator: through transmission is flat with sharp dips every 9.1 nm; the drop port shows peaks at the same wavelengths.](img/siph-ring.svg)

*Add-drop ring, R = 10 µm: every 9.1 nm the light is pulled out of the through port into the drop port.*

What rings are used for:

- **Wavelength filters and WDM (de)multiplexers:** one ring per channel picks one wavelength off a bus.
- **Modulators:** a PN junction in the ring shifts the resonance; a laser sitting on its edge is switched on and off. Very small and efficient, but sensitive to temperature (the resonance moves about 0.07 nm per kelvin), so they need control loops.
- **Sensors:** a molecule near the ring changes n_eff and shifts the resonance.

## 9. Detecting light: germanium photodiodes

Silicon does not absorb at 1310/1550 nm, so the photodiode is a small block of **germanium** grown on the waveguide. Germanium absorbs up to about 1.6 µm; the light leaks from the silicon waveguide up into it over a few to tens of micrometres and produces a current. The responsivity is

$$R = \eta\thinspace\frac{q\thinspace\lambda}{h\thinspace c}$$

with the quantum efficiency η, the elementary charge q, Planck's constant h and the speed of light c. At 1550 nm a perfect detector (η = 1) gives 1.25 A/W; real waveguide photodiodes reach about 0.8–1 A/W (η ≈ 65–80 %). Because the germanium is tiny (low capacitance) and the carriers have short distances to travel, bandwidths above 50 GHz are reached. Dark currents are nA to µA. On a transceiver chip it is the receiver; elsewhere small "tap" photodiodes monitor power, for example to lock a ring to its laser.

**Putting it together.** The chip in the 3D image combines all of the above:

1. Single-mode fiber brings the laser light (and a second fiber takes the output).
2. A grating coupler couples it into the chip.
3. An MMI splits it into two arms.
4. Silicon waveguides guide it.
5. A heater on one arm shifts its phase.
6. A second MMI recombines the arms: the MZI sets how much light continues.
7. A ring resonator picks one wavelength out of the bus.
8. A germanium photodiode detects that wavelength (drop port); the rest leaves by the output grating coupler.
9. Bond pads and wire bonds bring the heater current in and the photodiode current out.
10. Everything sits on the SOI wafer of Section 3.

**A loss budget for the chip.** From fiber in to fiber out on the through path: two grating couplers at 3.5 dB each, two MMIs at 0.2 dB, 3 mm of waveguide at 2 dB/cm (0.6 dB) and the ring's through port off resonance (≈ 0 dB): about 8 dB, of which the gratings are almost 90 %. This is typical: coupling to the fiber dominates the loss of most silicon photonics chips, which is why edge couplers are used in products where every dB counts.

## 10. Optical computing: matrices made of light

Most of the arithmetic in a neural network is matrix–vector multiplication, y = M x. A linear photonic circuit does exactly this to the light passing through it: the output fields are a matrix times the input fields. The multiplication happens while the light propagates, in picoseconds, and costs no energy by itself. The energy goes into writing the inputs onto the light, holding the matrix (heaters) and reading the outputs. This is why programmable photonic circuits are studied as accelerators for AI.

### 10.1 The MZI as a programmable 2×2 matrix

An MZI built from two 50:50 directional couplers (Section 6), with a phase shifter θ on one inner arm and a phase shifter φ at one input, has the 2×2 transfer matrix

$$T(\theta, \varphi) = B\thinspace D(\theta)\thinspace B\thinspace D(\varphi)$$

where B is the 50:50 coupler (through amplitude 1/√2, cross amplitude j/√2) and D(α) applies the phase α to the first waveguide. θ sets the split: a fraction sin²(θ/2) of the power entering the first input stays on the first waveguide, the rest crosses over. φ sets the relative phase. With both, the MZI can realize any 2×2 unitary matrix (any lossless way of mixing two waveguides), up to output phases.

### 10.2 Meshes: any N × N unitary

Arranging MZIs in a mesh, each one mixing two neighbouring waveguides, builds up larger matrices. Two layouts are known to reach **every** N × N unitary matrix U with N(N − 1)/2 MZIs:

- **Reck** (triangular, 1994): a triangle of MZIs; simple, but the paths through it have different lengths and losses.
- **Clements** (rectangular, 2016): alternating columns of MZIs on the pairs (1, 2), (3, 4), … and (2, 3), (4, 5), …; all paths pass the same number of MZIs, so losses are balanced and errors hurt less.

For a 4 × 4 matrix that is 6 MZIs, for 8 × 8 it is 28, for 64 × 64 it is 2016. Finding the θ and φ of every MZI for a target U is a known algorithm (the "decomposition" of the matrix), so the chip is programmed by computing phases and setting heater powers.

![Illustrative 3D view of a 4 × 4 Clements mesh: four waveguides, six MZIs with heaters; light entering on waveguide 1 spreads over the four outputs (6 %, 35 %, 56 %, 2 %).](img/siph3d-mesh.svg)

*Illustrative, not to scale: a 4 × 4 mesh with six MZIs. The output percentages are computed from the mesh's transfer matrices for random heater settings and light on input 1.*

A matrix that is not unitary (most neural-network weights) is split by the **singular value decomposition** M = U Σ V†: two meshes for U and V† and a column of attenuators (or MZIs used as variable attenuators) for the diagonal Σ. This was the architecture of the first demonstrations of optical neural networks on silicon chips.

### 10.3 The incoherent alternative: weight banks

Instead of mixing fields, each input can travel on its own wavelength in one shared waveguide. A tunable ring per wavelength (Section 8) sends a chosen fraction of that wavelength to its drop port; a pair of photodiodes on the drop and through ports subtracts the two powers (**balanced detection**). The output is a weighted sum of the input powers with weights between −1 and +1. Phases do not matter here, which makes the scheme robust, but the rings must be tuned precisely and their neighbouring resonances must not overlap (crosstalk).

### 10.4 What limits the accuracy

Digital hardware computes exactly; a photonic chip computes with errors. The main ones:

- **Phase errors:** every heater setting is off by a little (fabrication, temperature, the resolution of the DAC that drives it). The errors add up through the mesh: the larger the mesh, the faster the implemented matrix drifts from the target.
- **Split errors** of the couplers: an MZI whose couplers are not exactly 50:50 cannot reach full extinction (Section 7), so some matrices cannot be reached exactly.
- **Loss** grows with the number of MZIs a path passes; unequal losses distort the matrix.
- **Thermal crosstalk:** a heater also warms its neighbours, so setting one MZI disturbs others.
- **Noise at the detectors** (thermal, shot and laser noise, as in a link receiver): it limits the precision of each output to a number of effective bits, ENOB ≈ (SNR_dB − 1.76)/6.02.

How close the implemented matrix U' is to the target U is measured by the **fidelity**

$$F = \frac{\lvert\mathrm{tr}(U^\dagger U')\rvert^2}{N^2}$$

which is 1 for a perfect match. Its decline with the phase error shows why large meshes need calibration:

![Mean fidelity of 4 × 4, 8 × 8 and 16 × 16 Clements meshes versus the rms phase error of every phase shifter: the 16 × 16 mesh falls to about 0.6 at 0.2 rad, the 4 × 4 stays above 0.9.](img/siph-mesh-fidelity.svg)

*Monte Carlo over random mesh settings with Gaussian errors on every phase shifter (`scripts/make_siph_tutorial_figures.py`).*

In practice, chips are calibrated after fabrication (measuring and correcting each MZI), heater crosstalk is compensated in software, and the nonlinear activation function between layers is usually applied electronically. Typical precisions reported are a few to about 8 bits, enough for inference with networks trained to tolerate it.

### 10.5 How it could be simulated in Lightstone (planned)

A photonic matrix processor is a passive circuit, so the planned circuit simulator could model it completely:

- generate Reck or Clements meshes of any size, and program them to a target matrix;
- compute the matrix the circuit really implements (with loss and wavelength dependence) and its fidelity;
- add fabrication and control errors and thermal crosstalk, and run Monte Carlo over them;
- add the input modulators and the detector noise of Lightstone's receiver models, giving SNR and effective bits per output;
- in Python, map a trained neural-network layer onto the simulated chip and compare its classification accuracy with the digital layer.

This is not implemented yet.

## 11. How such a chip is simulated

Designing a chip happens on three levels:

1. **Device level:** field solvers (mode solvers, FDTD) compute how one component behaves from its exact geometry, e.g. the κ of a coupler or the efficiency of a grating coupler. Slow and detailed.
2. **Circuit level:** every component is described by its **scattering matrix** S(λ): for each wavelength, how much light (amplitude and phase) goes from each port to every other port. The circuit is solved by connecting these matrices, including loops like rings and reflections. Fast: a full wavelength sweep in milliseconds. This is where filters, MZIs and whole transceivers are designed.
3. **Layout:** the mask drawing (GDS) for the fab, with design-rule checks.

A silicon photonics extension of Lightstone would work at the circuit level, with each component checked against the analytic formulas of this tutorial, and later connect a chip to the link simulator (laser, fiber, receiver, eye diagram, TDECQ).

![Concept of a Photonic-circuit tab in the Lightstone editor: component palette, circuit canvas with an MZI and a ring, wavelength sweep, measurements, and the chip used inside a 1310 nm link.](img/siph-concept.png)

*Concept image, not implemented: a circuit editor with a wavelength sweep and automatic measurements, and the circuit used as one component of a link.*

## 12. Further reading

- L. Chrostowski, M. Hochberg, *Silicon Photonics Design: From Devices to Systems*, Cambridge University Press, 2015: the standard textbook, from waveguides to circuits and layout.
- W. Bogaerts et al., "Silicon microring resonators", *Laser & Photonics Reviews* 6(1), 2012: rings in depth, with all formulas.
- G. T. Reed, A. P. Knights, *Silicon Photonics: An Introduction*, Wiley, 2004.
- R. A. Soref, B. R. Bennett, "Electrooptical effects in silicon", *IEEE J. Quantum Electron.* 23(1), 1987: the plasma dispersion effect behind silicon modulators.
- M. Reck et al., "Experimental realization of any discrete unitary operator", *Phys. Rev. Lett.* 73, 1994; W. R. Clements et al., "Optimal design for universal multiport interferometers", *Optica* 3, 2016: the two mesh layouts.
- Y. Shen et al., "Deep learning with coherent nanophotonic circuits", *Nature Photonics* 11, 2017: an optical neural network on a silicon MZI mesh.
- A. N. Tait et al., "Neuromorphic photonic networks using silicon photonic weight banks", *Scientific Reports* 7, 2017: ring weight banks.
- In this repository: [`tutorial-signals-and-math.md`](tutorial-signals-and-math.md) (signals, noise and PAM-4 in Lightstone's link simulator), [`tutorial-tdecq.md`](tutorial-tdecq.md) (how transmitters are graded).
