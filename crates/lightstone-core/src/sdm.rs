//! Space-division multiplexing by mode groups (docs/model/fmf.md, mode-mux.md, mode-demux.md;
//! design: design-document Section 19).
//!
//! Mode-group division multiplexing with direct detection: a mode-group multiplexer launches
//! channel k into principal mode group g_k of a few-mode fiber, the fiber couples adjacent
//! groups weakly (`eq:fmf-coupling`, in the fiber span), and a mode-group demultiplexer sends
//! group g_k to receiver k. Modes inside a group mix and are detected together; crosstalk
//! between groups is an impairment (no MIMO).
//!
//! `eq:mg-mux` — lumped crosstalk of a multiplexer/demultiplexer port for group g: (1 − n·x)
//! into g and x into each of the n adjacent groups (n = 1 or 2), x = 10^(XT/10), times the
//! insertion loss.

use crate::component::*;
use crate::components::{forward_of, one_optical, optical};
use crate::config::{
    FiberConfig, FmfType, ModeCouplingSpec, RotationSpec, FMF_MAX_ATTENUATION_DB_PER_KM,
};
use crate::signal::{OpticalSignal, OpticalWave, Propagation};
use crate::units::db_to_lin;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Few-mode fiber (node kind `fmf`): a preset plus length, losses and the distributed coupling
/// between adjacent mode groups.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FmfParams {
    #[serde(rename = "type")]
    pub fiber_type: FmfType,
    pub length: f64,
    pub attenuation_db_per_km: f64,
    pub extra_loss_db: f64,
    /// Power moved into each adjacent mode group per km \[dB\]; `None` = no coupling.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crosstalk_db_per_km: Option<f64>,
    /// Fixed random polarization rotation of the span (as `smf`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotation: Option<RotationSpec>,
}

impl Default for FmfParams {
    fn default() -> Self {
        let c = FmfType::Graded.config();
        Self {
            fiber_type: FmfType::Graded,
            length: c.length,
            attenuation_db_per_km: c.attenuation_db_per_km,
            extra_loss_db: c.extra_loss_db,
            crosstalk_db_per_km: None,
            rotation: None,
        }
    }
}

impl FmfParams {
    /// The fiber configuration of an `fmf` node's parameters.
    pub fn fiber(p: &serde_json::Value) -> Result<FiberConfig, String> {
        let m: FmfParams = serde_json::from_value(p.clone()).map_err(|e| {
            format!(
                "{e}. A few-mode fiber (fmf) takes type, length, attenuation_db_per_km, \
                 extra_loss_db, crosstalk_db_per_km and rotation; use a custom_fiber to change \
                 its core"
            )
        })?;
        if !(0.0..=FMF_MAX_ATTENUATION_DB_PER_KM).contains(&m.attenuation_db_per_km) {
            return Err(format!(
                "Few-mode fiber attenuation must be 0 … {FMF_MAX_ATTENUATION_DB_PER_KM} dB/km."
            ));
        }
        if let Some(x) = m.crosstalk_db_per_km {
            if !(-80.0..=-5.0).contains(&x) {
                return Err("crosstalk_db_per_km must be −80 … −5 dB/km.".into());
            }
        }
        Ok(FiberConfig {
            length: m.length,
            attenuation_db_per_km: m.attenuation_db_per_km,
            extra_loss_db: m.extra_loss_db,
            rotation: m.rotation,
            mode_coupling: m.crosstalk_db_per_km.map(|x| ModeCouplingSpec {
                crosstalk_db_per_km: x,
            }),
            ..m.fiber_type.config()
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModeGroupMuxParams {
    /// Principal mode group of each port (port k ↔ `groups[k]`), 1-based.
    pub groups: Vec<u32>,
    pub insertion_loss_db: f64,
    /// Lumped power into each adjacent group \[dB\] (`eq:mg-mux`).
    pub crosstalk_db: f64,
}

impl Default for ModeGroupMuxParams {
    fn default() -> Self {
        Self {
            groups: vec![1, 2, 3],
            insertion_loss_db: 1.0,
            crosstalk_db: -20.0,
        }
    }
}

impl ModeGroupMuxParams {
    pub fn check(&self) -> Result<(), String> {
        if self.groups.is_empty() || self.groups.len() > 8 {
            return Err("A mode-group (de)multiplexer has 1 to 8 ports.".into());
        }
        if self.groups.iter().any(|&g| g == 0 || g > 20) {
            return Err("Mode groups are numbered 1 … 20 (1 = LP01).".into());
        }
        let mut g = self.groups.clone();
        g.sort_unstable();
        g.dedup();
        if g.len() != self.groups.len() {
            return Err("Each mode group may appear on one port only.".into());
        }
        if self.insertion_loss_db < 0.0 {
            return Err("Insertion loss must be ≥ 0 dB.".into());
        }
        if self.crosstalk_db > -3.0 {
            return Err("Crosstalk must be ≤ −3 dB.".into());
        }
        Ok(())
    }

    /// Power fractions of a port for group `g` into groups (g, adjacent groups), including the
    /// insertion loss (`eq:mg-mux`).
    pub fn spread(&self, g: u32) -> Vec<(u32, f64)> {
        let x = db_to_lin(self.crosstalk_db);
        let t = db_to_lin(-self.insertion_loss_db);
        let adj: Vec<u32> = [g.wrapping_sub(1), g + 1]
            .into_iter()
            .filter(|&h| h >= 1)
            .collect();
        let mut v = vec![(g, t * (1.0 - adj.len() as f64 * x))];
        v.extend(adj.into_iter().map(|h| (h, t * x)));
        v
    }
}

/// Mode-group multiplexer (`mode_mux`, photonic lantern / multi-plane light converter):
/// `in0` … → `out`. Input k is launched into mode group `groups[k]` of the following fiber.
pub struct ModeGroupMux(pub ModeGroupMuxParams);

impl Component for ModeGroupMux {
    fn inputs(&self) -> Vec<PortSpec> {
        (0..self.0.groups.len())
            .map(|i| PortSpec::new(&format!("in{i}"), optical()))
            .collect()
    }
    fn outputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("out", optical())]
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let first = forward_of(&inputs[0])?;
        let mut out = OpticalSignal {
            level: first.level,
            resolution: first.resolution,
            contributions: vec![],
        };
        for (k, i) in inputs.iter().enumerate() {
            let launch = self.0.spread(self.0.groups[k]);
            for mut c in forward_of(i)?.contributions.clone() {
                match &mut c.prop {
                    Propagation::FreeSpace { launch_groups, .. } => {
                        if launch_groups.is_some() {
                            return Err(
                                "The light has passed a mode-group multiplexer already.".into()
                            );
                        }
                        *launch_groups = Some(launch.clone());
                    }
                    Propagation::Guided { .. } => {
                        return Err("Connect the transmitters to the mode-group multiplexer \
                                    directly (or through connectors and attenuators): its \
                                    inputs are single-mode pigtails, a fiber before it is not \
                                    modeled."
                            .into());
                    }
                }
                out.contributions.push(c);
            }
        }
        Ok(one_optical(out))
    }
}

/// Mode-group demultiplexer (`mode_demux`): `in` → `out0` …; output k carries mode group
/// `groups[k]` (and the lumped leakage of the adjacent groups).
pub struct ModeGroupDemux(pub ModeGroupMuxParams);

impl Component for ModeGroupDemux {
    fn inputs(&self) -> Vec<PortSpec> {
        vec![PortSpec::new("in", optical())]
    }
    fn outputs(&self) -> Vec<PortSpec> {
        (0..self.0.groups.len())
            .map(|i| PortSpec::new(&format!("out{i}"), optical()))
            .collect()
    }
    fn linearity(&self) -> Linearity {
        Linearity::Linear
    }
    fn process(&self, _: &mut ProcessCtx, inputs: &[Signal]) -> Result<Output, String> {
        let s = forward_of(&inputs[0])?;
        let mut outs = Vec::new();
        for &g in &self.0.groups {
            // Bins of group h reach this port with the fraction of h in the spread of g
            // (the lumped crosstalk is symmetric).
            let pass = self.0.spread(g);
            let mut o = s.clone();
            // Cladding pump light does not reach the single-mode outputs.
            o.contributions
                .retain(|c| !c.source.pump.is_some_and(|p| p.cladding));
            for c in o.contributions.iter_mut() {
                let Propagation::Guided { mode_bins, .. } = &mut c.prop else {
                    return Err("The mode-group demultiplexer needs light guided in a \
                                few-mode fiber at its input."
                        .into());
                };
                mode_bins.retain_mut(|b| match pass.iter().find(|x| x.0 == b.group) {
                    Some(&(_, f)) => {
                        b.state.scale(f);
                        true
                    }
                    None => false,
                });
            }
            o.contributions.retain(|c| match &c.prop {
                Propagation::Guided { mode_bins, .. } => !mode_bins.is_empty(),
                _ => true,
            });
            outs.push(Signal::Optical(Arc::new(OpticalWave::forward(o))));
        }
        Ok(Output::signals(outs))
    }
}
