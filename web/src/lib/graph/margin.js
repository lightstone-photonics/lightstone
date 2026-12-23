// Link budget with simulated receiver sensitivity (docs/link-budget.md): extra loss is added at
// a point of the link (by default the receiver's optical input) until the analyzer's BER reaches
// the target. That loss is the link margin; the power at that point minus the margin is the
// receiver sensitivity (at the target BER, for this transmitter and channel). Pure functions;
// the runs are done by an injected `run(graph) → summary` (the editor's sweep channel).

const split = (ref) => {
  const i = ref.lastIndexOf('.');
  return i < 0 ? [ref, ''] : [ref.slice(0, i), ref.slice(i + 1)];
};

/** Analyzer kinds with a BER, and their default BER target. */
export const MARGIN_KINDS = {
  pam4_analyzer: 'kp4',
  coherent_dsp: 'hd_fec',
  coherent_receiver: 'hd_fec',
};

/** BER targets (pre-FEC thresholds). */
export const TARGETS = {
  kp4: { ber: 2.4e-4, label: 'KP4 RS(544,514): 2.4 × 10⁻⁴' },
  kr4: { ber: 5e-5, label: 'KR4 RS(528,514): 5 × 10⁻⁵ (approx.)' },
  hd_fec: { ber: 3.8e-3, label: 'HD-FEC 7 % overhead: 3.8 × 10⁻³' },
  sd_fec: { ber: 2e-2, label: 'SD-FEC ~20 % overhead: 2 × 10⁻² (typical)' },
  ber_1e12: { ber: 1e-12, label: 'No FEC: 10⁻¹²' },
};

/**
 * BER of an analyzer report for the search: PAM-4/NRZ analyzers report a semi-analytic BER
 * (smooth down to 10⁻¹⁹). The coherent DSP counts errors; with fewer than 10 errors the count
 * is too coarse and the BER from the measured SNR (Gaussian noise) is used instead.
 */
export function berOf(r) {
  if (!r) return null;
  if (r.type === 'coherent') {
    if ((r.bit_errors ?? 0) >= 10) return r.ber;
    return r.ber_from_snr ?? r.ber;
  }
  return r.ber ?? null;
}

const portType = (ports, ref, side) => {
  const [n, p] = split(ref);
  return (ports[n]?.[side === 'in' ? 'inputs' : 'outputs'] ?? []).find((x) => x.name === p)?.type;
};

/**
 * Optical wires upstream of analyzer `id` (by any wires, data references excluded), the
 * receiver's optical input first: the first optical wire met walking back from the analyzer.
 * Returns [{ from, to }].
 */
export function marginPoints(graph, ports, id) {
  const wires = graph?.wires ?? [];
  const out = [];
  const seen = new Set([id]);
  let front = [id];
  while (front.length) {
    const next = [];
    for (const n of front) {
      for (const w of wires) {
        const [t] = split(w.to);
        if (t !== n || portType(ports, w.to, 'in') === 'data') continue;
        if (portType(ports, w.from, 'out') === 'optical') out.push({ from: w.from, to: w.to });
        const [f] = split(w.from);
        if (!seen.has(f)) {
          seen.add(f);
          next.push(f);
        }
      }
    }
    front = next;
  }
  // Breadth-first: the receiver's input comes first.
  const uniq = [];
  for (const w of out) if (!uniq.some((u) => u.from === w.from && u.to === w.to)) uniq.push(w);
  return uniq;
}

/** A copy of the graph with an attenuator of `lossDb` inserted into wire `at` ({ from, to }). */
export function withLoss(graph, at, lossDb, id = '__margin_att') {
  const g = JSON.parse(JSON.stringify(graph));
  g.nodes.push({ id, kind: 'attenuator', params: { loss_db: lossDb } });
  g.wires = g.wires.filter((w) => !(w.from === at.from && w.to === at.to));
  g.wires.push({ from: at.from, to: `${id}.in` }, { from: `${id}.out`, to: at.to });
  return g;
}

/**
 * Margin search. `ber(lossDb)` (async) returns the analyzer's BER with that extra loss.
 * Returns { margin, ber0, closes, steps, bracket } (dB): the loss where log10 BER crosses
 * log10 target, interpolated in the final bracket (< `tol` dB wide). `closes` is false if the
 * link already misses the target without extra loss (margin < 0, not searched below 0).
 * Gives up above `maxLoss` (then margin ≥ maxLoss).
 */
export async function findMargin(ber, target, { tol = 0.05, maxLoss = 60, first = 3, onstep = () => {} } = {}) {
  const lt = Math.log10(target);
  const L = (b) => Math.log10(Math.max(b, 1e-300));
  let steps = 0;
  const at = async (x) => {
    const b = await ber(x);
    steps++;
    onstep(x, b, steps);
    if (b === null || b === undefined || Number.isNaN(b)) throw new Error('the analyzer reported no BER');
    return b;
  };
  const b0 = await at(0);
  if (L(b0) > lt) return { margin: null, ber0: b0, closes: false, steps, bracket: null };
  // Bracket by doubling.
  let lo = 0, blo = b0, hi = first, bhi = await at(hi);
  while (L(bhi) <= lt) {
    if (hi >= maxLoss) return { margin: maxLoss, ber0: b0, closes: true, steps, bracket: [lo, hi], atLimit: true };
    lo = hi;
    blo = bhi;
    hi = Math.min(maxLoss, hi * 2);
    bhi = await at(hi);
  }
  // Bisection.
  while (hi - lo > tol) {
    const mid = (lo + hi) / 2;
    const bm = await at(mid);
    if (L(bm) <= lt) {
      lo = mid;
      blo = bm;
    } else {
      hi = mid;
      bhi = bm;
    }
  }
  const f = (lt - L(blo)) / Math.max(1e-12, L(bhi) - L(blo));
  return { margin: lo + Math.max(0, Math.min(1, f)) * (hi - lo), ber0: b0, closes: true, steps, bracket: [lo, hi] };
}

/**
 * Link budget along the main optical chain into wire `at`: from the source, through every part,
 * to the point where the margin is measured. At parts with several optical inputs the strongest
 * one is followed. Rows: [{ id, kind, pout, gainDb }] in signal order (`pout` [W] at the part's
 * output on the chain, `gainDb` from its input); the first row is the source.
 */
export function budgetChain(graph, ports, portValues, at) {
  const kind = Object.fromEntries((graph?.nodes ?? []).map((n) => [n.id, n.kind]));
  const pw = (ref) => {
    if (!ref) return null;
    const [n, p] = split(ref);
    const v = portValues?.[n]?.[p];
    return v?.type === 'optical' ? v.average_power : null;
  };
  const rows = [];
  let ref = at.from;
  const seen = new Set();
  while (ref && !seen.has(ref)) {
    seen.add(ref);
    const [n] = split(ref);
    const ins = (graph?.wires ?? []).filter((w) => split(w.to)[0] === n && portType(ports, w.from, 'out') === 'optical');
    const best = ins.reduce((a, w) => ((pw(w.from) ?? -1) > (pw(a?.from) ?? -1) ? w : a), null);
    const pout = pw(ref), pin = best ? pw(best.from) : null;
    rows.unshift({ id: n, kind: kind[n], pout, gainDb: pin > 0 && pout > 0 ? 10 * Math.log10(pout / pin) : null });
    ref = best?.from ?? null;
  }
  return rows;
}

/**
 * The whole computation for analyzer `id`: { at, power, target, ber0, margin, sensitivity,
 * closes, rows, steps }. `run(graph)` resolves with a run summary ({ ok, reports, issues }).
 * `at` defaults to the receiver's optical input; `targetKey` to the analyzer's default.
 */
export async function linkMargin({ graph, ports, portValues, id, run, at = null, targetKey = null, onstep }) {
  const n = graph.nodes.find((x) => x.id === id);
  if (!n || !MARGIN_KINDS[n.kind]) throw new Error(`“${id}” is not an analyzer with a BER`);
  const points = marginPoints(graph, ports, id);
  const point = at ?? points[0];
  if (!point) throw new Error(`no optical link before “${id}”`);
  const key = targetKey ?? MARGIN_KINDS[n.kind];
  const target = TARGETS[key]?.ber ?? Number(key);
  const ber = async (loss) => {
    const s = await run(withLoss(graph, point, loss));
    if (!s?.ok) throw new Error(s?.issues?.[0]?.message ?? 'the graph does not run');
    return berOf(s.reports?.[id]);
  };
  const r = await findMargin(ber, target, { onstep });
  const [pn, pp] = split(point.from);
  const p = portValues?.[pn]?.[pp];
  const power = p?.type === 'optical' ? p.average_power : null;
  const dbm = power > 0 ? 10 * Math.log10(power / 1e-3) : null;
  return {
    at: point, points, power, target, targetKey: key, ber0: r.ber0, margin: r.margin, closes: r.closes, atLimit: !!r.atLimit, steps: r.steps,
    sensitivityDbm: r.closes && dbm !== null ? dbm - r.margin : null,
    rows: budgetChain(graph, ports, portValues, point),
  };
}
