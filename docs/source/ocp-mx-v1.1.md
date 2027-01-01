# OCP MX specification v1.1 — sections used by this crate

Label: verified-by-fetch
Fetched: 2027-01-01
Source: https://www.opencompute.org/documents/ocp-microxcaling-mx-specification-v1-1-0/
Document date: 10/9/2026
Version: 1.1

This note records the clauses the decoder relies on. It is not a substitute
for the specification.

## 5.1 Microscaling

An MX-compliant format has a scale data type, an element data type, and a
scaling block size `k`. The layout of the block in physical memory is not
prescribed. When the scale is NaN, every value in the block is NaN and the
element encodings are ignored.

## 5.2 Concrete formats

Table 1, all with scaling block size `k = 32` and scale type UE8M0:

| format | element | element bits |
|---|---|---|
| MXFP8 | FP8 E5M2 or E4M3 | 8 |
| MXFP6 | FP6 E3M2 or E2M3 | 6 |
| MXFP4 | FP4 E2M1 | 4 |
| MXINT8 | INT8 | 8 |

## 5.3.3 FP4 E2M1

No Inf or NaN encodings. Max normal magnitude 6.0. Min subnormal magnitude
0.5. Conversion to FP4 must support roundTiesToEven.

## 5.3.4 INT8

Two's complement. Implicit scale `2^-6`. Max symmetric magnitude `1 63/64`.
The most negative encoding may be left unused; this crate still decodes
`-128` as `-2` after the implicit scale.

## 5.4.1 UE8M0

Exponent bias 127. Supported exponent range -127 to 127. No Inf. No Zero.
NaN encoding `11111111`. Scale value is `2^(code-127)`.

## 6.1 Dot product

The internal precision of the dot product and the order of operations are
implementation-defined. When the dot product is outside the range of the
output type, the result is implementation-defined.

That clause is why a certificate has to name the accumulation contract
separately from the stored format. This crate names the CPU exact sum and
the correctly rounded binary32 target. It does not name a GPU kernel.
