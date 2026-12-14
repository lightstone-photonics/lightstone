# Contributing to Lightstone

Thanks for your interest. The most useful contribution right now is **measured data**: eye diagrams, SER or TDECQ of a multimode link, with the setup (rates, pattern, fiber, VCSEL, scope settings). Open an issue with the *Measured data* template; even a single published or measured number with its setup helps (see `docs/validation.md`, V20/V21, for how such data is used).

## Reporting problems

- **Bug:** use the *Bug report* template. Include the graph (☰ Menu → *Save graph as…*, or *Copy link to this graph*) or the Python code, what you expected and what you got.
- **A result that looks wrong physically** is a bug too. Say which value and why you expect a different one; a reference (standard clause, paper, measurement) makes it actionable.

## Development

Layout: `crates/lightstone-core` (signals, components, graph engine), `crates/lightstone-analysis` (PAM-4/NRZ analysis, TDECQ, analyzer nodes), `crates/lightstone-py` (Python package), `crates/lightstone-wasm` and `web/` (browser editor). `docs/architecture.md` describes how they fit together.

```bash
# Rust
cargo test -p lightstone-core -p lightstone-analysis --release
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all

# Python (from the repository root, with a virtual environment in .venv)
(cd crates/lightstone-py && ../../.venv/bin/maturin develop --release)
.venv/bin/python -m pytest -q tests/python

# Web editor (Node 22+)
cd web && bash scripts/build-wasm.sh && npm ci && npm test && npm run build
DIST=dist npm run e2e        # browser tests (Playwright, Chromium)
```

CI runs all of these on every push and pull request.

## Rules for changes

- **Every change is tested**, in the layer it touches (Rust, Python, web unit or e2e). A bug fix comes with a test that fails without it.
- **Physics changes need a model document.** Each component kind has one in `docs/model/` (equations with their symbols explained, assumptions and limits, parameters, validation). Update it with the code; cite sources in `docs/references.yaml`.
- **Say what is validated and what is not.** Values that are assumptions, estimates or illustrations are marked as such in code, docs and example graphs. Validation results go into `docs/validation.md`, including disagreements.
- **Saved graphs keep working.** New parameters have defaults that reproduce the old behaviour, and defaults are not written into saved graphs (`skip_serializing_if`), so existing graphs and golden files do not change.
- Keep pull requests focused; describe what changed, how it was tested and anything not verified.

## License

Contributions are dual licensed under MIT and Apache-2.0, as the project (see `README.md`, *License*).
