---
component: eye-diagram
title: Eye diagram
validation: []
references: [ieee-802.3]
---

## What it models

The eye diagram (node kind `eye_diagram`): a density picture of the electrical signal at its input, like a sampling oscilloscope in persistence mode. All symbols are overlaid in a 2-UI window centred at the optimal sampling instant. It observes only (monitor inputs) and draws the noisy waveform, i.e. what a scope would capture. In the editor the node shows the eye as a thumbnail; the inspector shows it as a scope screen (see *Scope view* below).

Inputs: `in` (electrical) and `ref`, the transmitted symbols from the pattern source (`prbs-pattern.md`), used to align the waveform and find the sampling phase in the same way as the PAM-4/NRZ analyzer (`pam4-analysis.md`).

## Equations

**Eye density** (`eq:eye-density`): the window spans $t \in [-T, T]$ around the sampling instant of every symbol ($T$ the symbol period), divided into `width` columns, and the vertical range $[v_\text{lo}, v_\text{hi}]$ into `height` rows. For each symbol $n$ the noisy waveform $y(t)$ is traced through the window with linear interpolation between samples; every histogram bin the trace crosses is counted once, so vertical gaps between columns are filled. The result is the count per bin, `counts` (rows × columns, row 0 at the top), and its maximum `max_count`.

Here $y(t)$ is the input waveform in its unit (V after the TIA), $n$ the symbol index, and $v_\text{lo}$, $v_\text{hi}$ the vertical limits (`v_range`; by default the waveform's minimum and maximum with a 5 % margin).

**Zoomed window and acquisition** (`eq:eye-window`): the same rasterization over a time window $t \in [t_0, t_1] \subseteq [-T, T]$, a vertical window, and a range of symbols $n_0 \le n < n_0 + N$. Counts of consecutive symbol ranges add up exactly to the counts of the whole pattern, so building the eye chunk by chunk ends in the same picture as the node.

**Level measurements** (`eq:eye-levels`): the level means $\mu_0 < \mu_1 < \dots$, standard deviations, thresholds, eye heights and widths come from the same analysis as the PAM-4/NRZ analyzer (`pam4-analysis.md`), at the sampling phase found there. The outer amplitude is $A = \mu_{M-1} - \mu_0$ (the outer OMA when the waveform is optical power).

**Level mismatch** (`eq:rlm`), PAM-4 only, as in IEEE 802.3 Clause 94: with $\mu_\text{mid} = (\mu_0 + \mu_3)/2$, $ES_1 = (\mu_1 - \mu_\text{mid})/(\mu_0 - \mu_\text{mid})$ and $ES_2 = (\mu_2 - \mu_\text{mid})/(\mu_3 - \mu_\text{mid})$,

$$R_\text{LM} = \min(3 ES_1,\mskip5mu 3 ES_2,\mskip5mu 2 - 3 ES_1,\mskip5mu 2 - 3 ES_2).$$

Equally spaced levels give $R_\text{LM} = 1$.

**Overshoot and undershoot** (`eq:overshoot`) at a hit ratio $h$ ($10^{-2}$ and $3 \cdot 10^{-3}$): $y_h^+$ is the value that a fraction $h$ of all samples of the waveform reach or exceed, $y_h^-$ the value that a fraction $h$ reach or fall below, and

$$\text{overshoot} = \frac{y_h^+ - \mu_{M-1}}{A}, \qquad \text{undershoot} = \frac{\mu_0 - y_h^-}{A}.$$

All samples count, not only those near the sampling instant.

## Assumptions & limits

- Overshoot/undershoot follow the idea of the 802.3cu/802.3db transmitter overshoot specification (a hit ratio of the whole waveform), but are measured on the node's input, not after the TDECQ reference receiver, and the exact definition in the standard has not been checked against its text. Treat them as indicative.
- One noise realization: the eye shows the noise of this run, not a probability contour (for those, use the analyzer's eye heights).
- Linear interpolation between samples; with few samples per symbol, fast edges look slightly straighter than they are.

## Parameters

| Name | Unit | Default | Meaning |
|---|---|---|---|
| `width` | — | 600 | columns over 2 UI |
| `height` | — | 400 | rows |
| `v_range` | signal unit | none (auto) | vertical range [low, high] |
| `phases_per_ui` | — | 64 | phase search for the sampling instant |

## Scope view (editor)

The inspector shows the eye like a sampling-scope screen: 10 × 8 graticule, scale readouts (V/div and offset, UI/div and ps/div, acquired symbols, symbol rate), colour grade or grey persistence, threshold and sampling-instant annotations, a hover readout (time, value, hits), X/Y markers with ΔX and ΔY, and the measurements above with the TDECQ of every TDECQ node in the graph.

- **Zoom and pan:** Ctrl + wheel (wheel in fullscreen), pinch, Shift-drag a box, drag to pan, double-click or *Auto scale* for the whole eye. Every zoomed view is recomputed from the waveform at full resolution (`eq:eye-window`), not scaled up.
- **Run / Stop / Single / Clear:** the eye is built from the simulated waveform about 1/48 of the pattern at a time (one full pattern in about 2 s). *Single* acquires the pattern once; *Run* repeats it (the display restarts with every pattern). These are the real traces of this run.
- **Fullscreen** shows the screen at 1200 × 800 with the results beside it; Escape or ✕ closes it. The node on the graph is a miniature of the same screen (graticule, thresholds, scale); its *↗ Scope* button or a double-click on its eye opens the fullscreen scope directly.

## Validation

- The `eye_diagram` node gives the same counts as the eye-density function applied to the lane results (identical, `tests/analysis_nodes.rs`), and the analyzer's level means, eye heights and the amplitude measurements of the same waveform.
- Chunks of symbols add up exactly to the whole eye; a zoomed window equals the matching block of a finer whole eye (`eye.rs`, `chunks_add_up_and_windows_match`).
- $R_\text{LM}$ = 1 for equally spaced levels and 0.6 for inner levels pulled to $\pm 0.2$ of the half amplitude; overshoot/undershoot exactly 10 % for a waveform with 1 % of its samples 10 % beyond the outer levels (`amplitude_rlm_and_overshoot`).
