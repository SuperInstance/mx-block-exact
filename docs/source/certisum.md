# CertiSum — abstract and the bound this crate re-derived

Label: verified-by-fetch
Fetched: 2027-01-01
Source: https://arxiv.org/abs/2611.21584
Paper: arXiv:2611.21584v1, 16 Nov 2026
Authors: Steve Rhyner, Yubo Gao, Stefan de Lasa, Sankeerth Durvasula,
Nandita Vijaykumar

Code: not found. The author page https://srhyner.com/ lists CertiSum as
under review at MLSys 2027 and links the PDF and arXiv. It does not link
code. This crate does not copy an unreleased artifact.

## Abstract, as fetched

Training with MXFP4, a 4-bit microscaling format, is non-deterministic:
identical inputs can produce different results across parallelism layouts
and GPU vendors. These differences complicate debugging and training audits
and can cause training and inference engines to disagree. We present
CertiSum to make MXFP4 training bitwise invariant across runs, parallelism
layouts, and GPU vendors. Its key insight is that native FP32 accumulation
of MXFP4 products is often already exact for every summation order.
CertiSum collects statistics during quantization to certify native matrix
multiplication results, recomputes uncertified outputs exactly, and uses
exact kernels directly where certification rarely succeeds. CertiSum keeps
quantization blocks unchanged across layouts and merges partial sums
without rounding, including in attention and weight-gradient computation.
In 200-step Qwen3-8B-Base experiments, CertiSum preserves training states
bit for bit across AMD MI350X and NVIDIA GB200 and across changes in data,
tensor, and context parallelism on MI350X. Across three 8B-14B models on
FineWeb-Edu using MI350X, it adds 11.8-60.5% to training-step latency
relative to its non-exact MXFP4 counterpart at the larger evaluated input
shapes, with speedups of up to 1.24x over BF16 and 1.70x over deterministic
BF16.

Those experimental figures are the authors' own. This crate did not re-run
them. The 99.2% sentence in the paper does not print the raw count of GEMM
outputs.

## Bound re-derived here

For a nonzero row `x`, `lambda_x` is half the smallest MX scale among
blocks containing nonzero values. Then `x_k = lambda_x * a_k` with `a_k`
an integer, and likewise for `y`. With `lambda = lambda_x * lambda_y`,

```text
T = sum |a_k b_k| <= T-bar < 2^24
```

Equation (2):

```text
B_row = min(L_a M_b, M_a L_b, sqrt(Q_a Q_b)) >= T
```

where `L_v = sum |v_k|`, `M_v = max |v_k|`, and `Q_v = sum v_k^2`.

Appendix B.1, Equation (5), adds the exponent guards:

```text
2^-126 <= lambda <= 2^103
```

These are sufficient conditions, not necessary ones. The paper states that
MXFP6 keeps the power-of-two block scales, that an NVFP4 E4M3 block scale
is a small integer times a power of two, and that MXFP8 fits the same
integer design but certifies less often because its elements are wider.
Each needs format-specific bounds and kernels.

This crate evaluates `B_row` in integers and uses a ceiling square root, so
the stored `T-bar` stays an upper bound. It uses `B_row` as `T-bar`. It
does not implement the paper's tighter block bound or tight bound.
