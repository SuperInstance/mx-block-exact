# Pre-registration — mx-block-exact 0.1.0

Frozen: 2027-01-01, before the first `cargo test`.
Status at freeze: fixtures specified, kills specified, no test run yet.

This file is not re-tuned after the first test. A negative result stays a
result. If the row bound certifies neither fixture, that negative is
reported with its denominator.

## Scope

CPU decode of OCP MX v1.1 blocks and the CertiSum row bound. The GPU
native arm on the RTX 4050 is not part of this registration. Qwen3-8B
cross-vendor training is out of scope.

The bound is the CertiSum row bound from arXiv:2611.21584, re-derived
from the paper:

```text
T = sum |a_k b_k|
T-bar = B_row = min(L_a M_b, M_a L_b, ceil_sqrt(Q_a Q_b))
sufficient iff T-bar < 2^24 and 2^-126 <= lambda <= 2^103
```

MXFP4 unit: `lambda_x` is half the smallest UE8M0 scale among blocks that
contain a nonzero value. Both fixtures use that unit. The Cauchy-Schwarz
term is an integer ceiling square root, so `T-bar` is an upper bound.

Packing for these fixtures: logical E2M1 codes, one code per element.
Scale bytes are UE8M0. Block size is 32.

## Fixture A — exact T below 2^24

Name: `mxfp4-t-below`

- format: MXFP4-E2M1
- scale type: UE8M0
- block size: 32
- K: 32
- left and right: one block each
- scale code: 127 (`2^0`)
- every element code: 2 (E2M1 `+1`)

Paper arithmetic, frozen:

- `lambda_x = lambda_y = 2^-1`
- integer row: thirty-two values of `2`
- `L = 64`, `M = 2`, `Q = 128`
- exact `T = 128`
- `B_row = 128`
- `lambda = 2^-2`
- guards hold
- exact sum: `32`
- correctly rounded binary32 bits: `0x42000000`
- expected class: `native-exact-sufficient`

## Fixture B — exact T at least 2^24

Name: `mxfp4-t-at-least`

- format: MXFP4-E2M1
- scale type: UE8M0
- block size: 32
- K: 64
- left and right: two blocks each
- block 0: scale code 127, every element code 7 (E2M1 `+6`)
- block 1: scale code 139 (`2^12`), every element code 7

Paper arithmetic, frozen:

- smallest nonzero-block scale code: 127
- `lambda_x = lambda_y = 2^-1`
- integer row: thirty-two values of `12`, then thirty-two values of `49152`
- `L = 1573248`, `M = 49152`, `Q = 77309415936`
- exact `T = 77309415936`
- `B_row = 77309415936`
- `lambda = 2^-2`
- exact sum: `19327353984`
- correctly rounded binary32 bits: `0x50900001`
- expected class: `recompute-required`
- the sufficient condition must not accept this fixture

A single MXFP4 block cannot reach `T >= 2^24`: the largest block product
sum in the half-unit is bounded by `32 * 12 * 12 = 4608`. Fixture B uses
two blocks and a scale delta of 12 so the rebased integers cross `2^24`.

## Campaign denominator

The two fixtures are two outputs.

- expected `certified_outputs/outputs_checked = 1/2`
- expected `repaired_outputs/outputs_checked = 1/2`

If fixture A is not certified, the certified count is reported as
measured, including `0/2`. That negative is a deliverable. The fixture is
not replaced.

## Kills

K1. The sufficient condition accepts fixture B.
Fires if `bound.sufficient` is true for fixture B, or if fixture B's
receipt class is `native-exact-sufficient`.

K2. The exact recompute disagrees with a direct `dyadic-exact` sum.
Fires if, for fixture A or fixture B, the receipt exact sum differs from
`dyadic_exact::gemm::exact_dot` of the decoded rows.

K3. A certificate that omits the scale type or the block size verifies.
Fires if `verify_receipt` accepts the fixture A receipt after the
`scale_type` line is removed, or after the `block_size` line is removed.

A kill that fires is reported as fired. The threshold `2^24`, the fixture
codes, and the kill conditions are not changed to make a kill hold.

## Not a kill

- Fixture A failing the sufficient condition is a negative, not a re-tune.
- A native bit pattern that differs from the named target is not accepted.
  Failure to certify is not recorded as a wrong result.
- GPU MXFP4 on the RTX 4050, if unmeasured, is `CouldNotLook`.
