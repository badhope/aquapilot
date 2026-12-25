# Reference-oracle fixtures: `bsm2-python` 0.0.19

- Upstream: https://github.com/fau-evt/bsm2-python (PyPI `bsm2-python==0.0.19`, downloaded 2026-12-25)
- License: BSD-3-Clause (see `LICENSE` in this directory)
- Files copied verbatim (small reference tables only; no executable code):
  - `constinfluent_bsm2.csv`
  - `asm1_values_ss_ps.csv` (closed-loop steady-state ASM1 profile, DO controlled at 2 mg/L in reactors 3/4)
  - `asm1_aerationvalues_ss_ps.csv`
  - `bsm2_values_ss.csv`
  - `evaluation_ss.csv`
- Purpose: third-party IWA/BSM reference implementation data used as a **cross-check / future parity oracle** for AquaPilot V2. These are simulation-reference values from `bsm2-python`, not statutory discharge measurements and not an IWA certification.
- Not runtime dependencies; no code is linked or executed. They are inspected by tests/docs only.
