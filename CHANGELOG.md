# Changelog

## 0.1.1 — 2027-01-01

Prose hygiene patch. No code change. Present-tense unpublished claims
are corrected to publication truth: `mx-block-exact` 0.1.0 is live on crates.io.
Historical build-session measurements and dated HTTP 404 records stay.
`src/` and `tests/` are unchanged.

## 0.1.0 — 2027-01-01

First CPU certificate for one MX block GEMM output.

- Decode MXFP4, MXFP6, MXFP8, and MXINT8 blocks with UE8M0 scales, and
  NVFP4 blocks with E4M3 scales, into `dyadic-exact` values.
- Re-derive the CertiSum row bound from arXiv:2611.21584 and use
  format-specific units for MXFP6, MXFP8, MXINT8, and NVFP4.
- Record `native-exact-sufficient` or `recompute-required`, the exact sum,
  and the correctly rounded binary32 target.
- Print `certified_outputs/outputs_checked` and
  `repaired_outputs/outputs_checked`.
- Pre-register two MXFP4 fixtures and three kills before the first test.
- GPU native arm on the RTX 4050: `CouldNotLook`. Qwen3-8B cross-vendor
  training is out of scope.

This release was not published at the 0.1.0 session. Subsequently published on crates.io.
