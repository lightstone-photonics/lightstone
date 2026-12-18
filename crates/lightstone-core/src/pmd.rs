//! Polarization-mode dispersion (docs/model/smf.md, "PMD"; validation V27).
//!
//! `eq:pmd-sections` — a fiber with PMD is a chain of N birefringent sections with random
//! orientation: J(ω) = Π_k D_k(ω)·U_k, D_k = diag(e^{−jωτ_s/2}, e^{jωτ_s/2}), U_k uniformly
//! random in SU(2). With equal sections the mean differential group delay (DGD) of the chain is
//! ⟨Δτ⟩ = √(8N/(3π))·τ_s for large N; τ_s is chosen so that ⟨Δτ⟩ = D_PMD·√L. The DGD then
//! follows a Maxwell distribution (⟨Δτ²⟩ = 3π/8·⟨Δτ⟩²).
//!
//! `eq:pmd-first-order` — at a polarization-insensitive detector, light in state v sees the
//! transfer T(ω) ≈ T₀ + ω T₁ (T includes the polarization optics after the fiber). With
//! G = T₀†T₀ and H = Herm(j T₀†T₁), the generalized eigenvectors H u = λ G u (G-orthonormal)
//! are the principal states: power |u±†G v|² arrives with delay λ±. Exact for first-order PMD
//! (one section, or any chain within its PMD bandwidth) and full collection; with unitary T it
//! is the classic split γ = (1 + ŝ·p̂)/2 at ±Δτ/2.

use crate::signal::{jones_mul, jones_to_stokes, Jones};
use num_complex::Complex64 as C;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// PMD of a fiber span.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PmdSpec {
    /// PMD coefficient D_PMD \[ps/√km\]: mean DGD = D_PMD·√L.
    pub ps_per_sqrt_km: f64,
    /// Birefringent sections per span.
    pub sections: usize,
    /// Seed of the random section orientations (one realization of the fiber).
    #[serde(with = "crate::seed::plain")]
    pub seed: u64,
}

impl Default for PmdSpec {
    fn default() -> Self {
        Self {
            ps_per_sqrt_km: 0.1,
            sections: 100,
            seed: 1,
        }
    }
}

impl PmdSpec {
    pub fn check(&self) -> Result<(), String> {
        if !(0.0..=10.0).contains(&self.ps_per_sqrt_km)
            || self.sections == 0
            || self.sections > 10_000
        {
            return Err("PMD: coefficient 0 … 10 ps/√km, 1 … 10 000 sections.".into());
        }
        Ok(())
    }

    /// Mean DGD of a span of `length` \[s\].
    pub fn mean_dgd(&self, length: f64) -> f64 {
        self.ps_per_sqrt_km * 1e-12 * (length / 1000.0).sqrt()
    }

    /// Sections of a span of `length`: (U_k, τ_s).
    pub fn sections(&self, length: f64) -> Vec<(Jones, f64)> {
        let n = self.sections;
        let tau = self.mean_dgd(length) * (3.0 * PI / (8.0 * n as f64)).sqrt();
        let mut rng = crate::rng::Rng::new(self.seed ^ 0x504D_445F_5345_4544);
        (0..n)
            .map(|_| {
                let q: [f64; 4] = std::array::from_fn(|_| rng.normal());
                let m = q.iter().map(|x| x * x).sum::<f64>().sqrt();
                let [a, b, c, d] = q.map(|x| x / m);
                (
                    [[C::new(a, b), C::new(c, d)], [C::new(-c, d), C::new(a, -b)]],
                    tau,
                )
            })
            .collect()
    }
}

/// Accumulated PMD of a contribution: J(ω) = Π_k D(τ_k, ω)·U_k (the first section acts first).
/// Fixed polarization elements between PMD spans are folded into the U of the next span's
/// first section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PmdChain {
    pub sections: Vec<(Jones, f64)>,
}

const I2: Jones = [
    [C { re: 1.0, im: 0.0 }, C { re: 0.0, im: 0.0 }],
    [C { re: 0.0, im: 0.0 }, C { re: 1.0, im: 0.0 }],
];

impl PmdChain {
    /// J(ω), ω = 2πf relative to the carrier \[rad/s\].
    pub fn at(&self, w: f64) -> Jones {
        let mut j = I2;
        for (u, t) in &self.sections {
            let d = [
                [C::from_polar(1.0, -0.5 * w * t), C::new(0.0, 0.0)],
                [C::new(0.0, 0.0), C::from_polar(1.0, 0.5 * w * t)],
            ];
            j = jones_mul(&d, &jones_mul(u, &j));
        }
        j
    }

    /// Sum of the section delays \[s\] (sets the step of the numerical derivative).
    pub fn total_tau(&self) -> f64 {
        self.sections.iter().map(|s| s.1).sum()
    }
}

fn adj(a: &Jones) -> Jones {
    [
        [a[0][0].conj(), a[1][0].conj()],
        [a[0][1].conj(), a[1][1].conj()],
    ]
}

/// First-order principal states of the transfer `t(ω)` (`eq:pmd-first-order`): two (u, λ) with
/// u†G u = 1, G = T₀†T₀; `total_tau` sets the derivative step. Directions that the transfer
/// blocks completely are left out.
pub fn principal_states(t: impl Fn(f64) -> Jones, total_tau: f64) -> Vec<([C; 2], f64)> {
    let h = if total_tau > 0.0 {
        1e-5 / total_tau
    } else {
        1.0
    };
    let t0 = t(0.0);
    let (tp, tm) = (t(h), t(-h));
    let mut t1 = [[C::new(0.0, 0.0); 2]; 2];
    for i in 0..2 {
        for k in 0..2 {
            t1[i][k] = (tp[i][k] - tm[i][k]) / (2.0 * h);
        }
    }
    let g = jones_mul(&adj(&t0), &t0);
    let m = jones_mul(&adj(&t0), &t1);
    let j = C::new(0.0, 1.0);
    // H = (jM + (jM)†)/2.
    let jm = [[j * m[0][0], j * m[0][1]], [j * m[1][0], j * m[1][1]]];
    let ja = adj(&jm);
    let hm = [
        [(jm[0][0] + ja[0][0]) * 0.5, (jm[0][1] + ja[0][1]) * 0.5],
        [(jm[1][0] + ja[1][0]) * 0.5, (jm[1][1] + ja[1][1]) * 0.5],
    ];
    // det(H − λG) = det(G)λ² − bλ + det(H) (real for Hermitian H, G).
    let det = |a: &Jones| (a[0][0] * a[1][1] - a[0][1] * a[1][0]).re;
    let dg = det(&g);
    let b = (hm[0][0] * g[1][1] + hm[1][1] * g[0][0] - hm[0][1] * g[1][0] - hm[1][0] * g[0][1]).re;
    let dh = det(&hm);
    let scale = (g[0][0].re + g[1][1].re).max(1e-300);
    let mut lams = Vec::new();
    if dg.abs() > 1e-9 * scale * scale {
        let disc = (b * b - 4.0 * dg * dh).max(0.0).sqrt();
        lams.push((b + disc) / (2.0 * dg));
        lams.push((b - disc) / (2.0 * dg));
    } else if b.abs() > 0.0 {
        lams.push(dh / b);
    }
    let null = |l: f64| -> [C; 2] {
        let a = [
            [hm[0][0] - g[0][0] * l, hm[0][1] - g[0][1] * l],
            [hm[1][0] - g[1][0] * l, hm[1][1] - g[1][1] * l],
        ];
        // Null vector from the larger row.
        let r0 = a[0][0].norm_sqr() + a[0][1].norm_sqr();
        let r1 = a[1][0].norm_sqr() + a[1][1].norm_sqr();
        let (p, q) = if r0 >= r1 {
            (a[0][0], a[0][1])
        } else {
            (a[1][0], a[1][1])
        };
        let nn = (p.norm_sqr() + q.norm_sqr()).sqrt();
        if nn == 0.0 {
            [C::new(1.0, 0.0), C::new(0.0, 0.0)]
        } else {
            [q / nn, -p / nn]
        }
    };
    let mut out: Vec<([C; 2], f64)> = Vec::new();
    for (k, &l) in lams.iter().enumerate() {
        let mut u = null(l);
        // Degenerate (no DGD): use an orthogonal pair of the power metric.
        if k == 1 && (lams[0] - lams[1]).abs() <= 1e-12 * lams[0].abs().max(1e-30) {
            let u0 = out[0].0;
            let gu = [
                g[0][0] * u0[0] + g[0][1] * u0[1],
                g[1][0] * u0[0] + g[1][1] * u0[1],
            ];
            u = [-gu[1].conj(), gu[0].conj()];
        }
        let gu = [
            g[0][0] * u[0] + g[0][1] * u[1],
            g[1][0] * u[0] + g[1][1] * u[1],
        ];
        let n = (u[0].conj() * gu[0] + u[1].conj() * gu[1]).re;
        if n > 1e-12 * scale {
            let s = 1.0 / n.sqrt();
            out.push(([u[0] * s, u[1] * s], l));
        }
    }
    out
}

/// Split of the Jones vectors `vs` (one light state) over the principal states: (power, delay)
/// per state, power = Σ_v |u†G v|².
pub fn split(states: &[([C; 2], f64)], g: &Jones, vs: &[[C; 2]]) -> Vec<(f64, f64)> {
    states
        .iter()
        .map(|(u, l)| {
            let gu = [
                g[0][0] * u[0] + g[0][1] * u[1],
                g[1][0] * u[0] + g[1][1] * u[1],
            ];
            let p: f64 = vs
                .iter()
                .map(|v| (gu[0].conj() * v[0] + gu[1].conj() * v[1]).norm_sqr())
                .sum();
            (p, *l)
        })
        .collect()
}

/// DGD \[s\] and the output principal state (normalized Stokes, the slow one) of a transfer.
pub fn dgd_and_psp(t: impl Fn(f64) -> Jones, total_tau: f64) -> (f64, [f64; 3]) {
    let t0 = t(0.0);
    let ps = principal_states(&t, total_tau);
    if ps.len() < 2 {
        return (0.0, [0.0; 3]);
    }
    let (u, _) = if ps[0].1 >= ps[1].1 { ps[0] } else { ps[1] };
    let o = crate::signal::jones_apply(&t0, &u);
    let s = jones_to_stokes(&o);
    let n = s[0].max(1e-300);
    ((ps[0].1 - ps[1].1).abs(), [s[1] / n, s[2] / n, s[3] / n])
}

/// G = T₀†T₀ of a transfer at the carrier.
pub fn power_metric(t0: &Jones) -> Jones {
    jones_mul(&adj(t0), t0)
}
