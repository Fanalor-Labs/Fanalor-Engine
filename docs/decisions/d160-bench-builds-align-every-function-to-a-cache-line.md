# Bench builds align every function to a cache line

After 0.6.1. CI's bench job failed pull requests on benchmarks whose code
they did not touch: #255 changed only `fanalor-scene`'s skinning and
`fanalor-bench`'s skinning suite, and `interest/per-pair/1k-entities-8-clients`
read 13.41 → 16.61 µs (+23.9 %), `-64-clients` 117.1 → 135.6 µs
(+15.8 %), each round within 0.1–0.2 % of the others (job 158699452026).
#254 at fa84c4e4 moved the same two +18.6 % and +22.2 %; at d065e9f2
`replication3d/encode-diff/1k-transforms` instead, 112 → 130 µs
(+15.9 %). Stable inside a run and moving with an unrelated change: a
property of the binary, not of the runner.

**What moved.** Base (54d77914) and the three heads built as CI builds
them (`--profile bench`: thin LTO, one codegen unit, one target dir):

| | base | #255 868d2a77 | #254 fa84c4e4 | #254 d065e9f2 |
| --- | --- | --- | --- | --- |
| per-pair's loop (`harness::iter::<per_pair::{closure}>`), start mod 64 | 0 | 16 | 32 | 48 |
| its code, addresses masked | same | same | same | same |
| its instructions per iteration (callgrind, 8 clients) | 186 k | 185 k | — | — |
| `SmallestThree::encode` (encode-diff's top function), start mod 64 | 0 | 0 | 16 | 32 |
| functions of one name and size in both, at the same offset mod 64 | — | 57.5 % | 0.4 % | 57.4 % |
| CI, per-pair 8 / 64 clients | 13.4 / 117 µs | +23.9 / +15.8 % | +18.6 / +22.2 % | +0.0 / +0.6 % (another runner) |

The hot code is byte for byte the same and runs the same instructions
(185–186 k per iteration, the difference following the number of
iterations callgrind saw, as the first one grows the sets); only where it
starts within its 64-byte line changed. One codegen unit with LTO puts
the whole program in one object, so code added anywhere shifts every
function after it, and rustc's x86-64 functions are aligned to 16 bytes:
a quarter of the time a function keeps its offset by chance. The
per-pair loop's taken path is its 0x51-byte head block and an 0x12-byte
latch; laid on 64-byte windows it touches 3 of them at base and at
d065e9f2, 4 at 868d2a77 and fa84c4e4 — the two that ran slow. That fits
a front end that fetches and caches decoded instructions by aligned
window (AMD's op cache works in 64-byte windows; Intel's JCC-erratum
fix in 32-byte ones would rank them the other way). This container
(Xeon, family 6 model 207, under a hypervisor without a PMU) does not
show the effect above its own process-to-process noise: the best of 15
interleaved runs of each binary differ by at most 4.7 % (per-pair) and
1.6 % (encode-diff). The CI runners do, three rounds alike.

**The others.** rustc-perf makes instruction counts its primary metric
and wall time secondary because of this; "Producing wrong data without
doing anything obviously wrong" (Mytkowicz et al., 2009) measured the
same swings from link order and environment size; Stabilizer
(Curtsinger and Berger, 2013) re-randomises layout during a run so a
comparison averages over layouts; .NET's JIT aligns hot methods to 32
bytes (.NET 5) and their loops (.NET 6) after its performance lab kept
flagging code nobody had changed. Instruction counts need hardware counters a hosted runner does not
give (callgrind would, at fifty times the time and blind to caches and
branches); re-randomising layout is a runtime of its own; raising the
thresholds would pass a real regression of the same size.

- **Every function of a bench build starts on 64 bytes**:
  `-C llvm-args=-align-all-functions=6` (log2 of the alignment; a
  target-independent LLVM codegen option, checked with rustc 1.97's
  LLVM 22). A function
  whose code is the same now sits at the same offset in its line in base
  and head, whatever else moved: all 19.4 k such functions in each pair
  above, against 0.4–57.5 % before, per-pair's loop and every
  encode-diff function at 0 in all four binaries. Loops get no extra
  alignment: inside a function that did not change they are already
  where they were, and in one that did, the move is the change's own.
- **The flags are a file, `crates/fanalor-bench/rustflags.txt`.** A
  profile cannot carry `rustflags` on stable cargo (`profile-rustflags`
  is unstable), so the flags go through `RUSTFLAGS`. `cargo xtask bench`
  adds the file's line to the `RUSTFLAGS` (or `CARGO_ENCODED_RUSTFLAGS`)
  it was run with; CI's bench job adds the head's to its own
  (`-D warnings`) for both sides, in a step before rust-cache's, so the
  cache is keyed by the flags it was built with. A file rather than a
  constant in xtask, so the job reads it without building xtask, which
  links the engine. Not `cargo rustc -- -C llvm-args=…` on the final
  crate alone, though under LTO that crate's rustc generates all the code
  and dependencies would need no rebuild: `cargo rustc` reads
  `--profile bench` as `cargo bench` does and builds the test harness
  (a 1.2 MB binary, not the suite), and renaming the profile would split
  base from head on the first pull request across it.
  Base and head are built with the same flags from the first pull
  request on: nothing to waive, unlike 173b's profile change. A run saved
  before this, compared with `cargo xtask bench --compare`, compares the
  flags as well as the code.
- **What it costs**: the bench binary grows 2.0 % (24.63 → 25.12 MB);
  code generation is otherwise the same (the hot functions above keep
  their masked hashes with the flag). Measured here with the flag
  against without, best of 15 interleaved runs: per-pair −0.8 %,
  encode-diff −0.9 %, within the noise. Shipped builds (`dist`) and
  `--release` are untouched. Two costs fall on whoever runs `cargo xtask
  bench`: the first run rebuilds every dependency (cargo's fingerprint
  includes `RUSTFLAGS`; 11 min 40 s here, four cores, under load), and a
  `build.rustflags` or `target.….rustflags` from a cargo config is
  ignored, as it is whenever `RUSTFLAGS` is set — put such flags in
  `RUSTFLAGS` itself, which `cargo xtask bench` keeps.
- **It still catches a regression.** The per-pair loop slowed on purpose
  (`black_box` on each distance, +13.4 % instructions), built with the
  flag: best of 15 runs +24.9 % (8 clients) and +23.5 % (64 clients)
  against the aligned base, while the aligned #255 head read −1.2 % and
  −0.2 %.

**Not covered.** Offsets past 64 bytes still move — which L1i set or
branch-predictor entry a function lands on (its address mod 4 KiB) — a
smaller effect for a benchmark whose hot code is one function. Data is
not aligned by this: a constant table, string or static in `.rodata` or
`.data` still moves with whatever is added before it, and can still
cross a cache line in one build and not the other (the benchmarks' own
data is on the heap, placed by the allocator, not the linker). A change
to the measured function's own code moves its loops with it; that is the
change being measured. And not every unrelated flag is layout:
`batch/upload-fresh/100k` (+23.6 % on 0.6.1's docs-only run, passing on
a re-run) is the same binary on both sides; its base read 331, 464 and
465 µs over three rounds, and the head's `noise` suggested 50 % against
its 20 % threshold. That is lavapipe's noise, d150's to re-set from the
job's artifacts, not this decision's.
