# Precise mode

The same physics as the browser version, written again in Rust for the main processor. There is no picture yet, only readings. It has no dependencies.

You choose how exact the numbers are:

| | 32-bit | 64-bit (default) |
|---|---|---|
| Digits | about 7 | about 16 |
| Memory, 128 nodes a side | 117 MB | 235 MB |

Both use one set of source code. The program itself is an ordinary 64-bit program.

## Run it
Install [Rust](https://rustup.rs), then in this folder:
```
cargo run --release -- run --start stir --steps 1000
cargo run --release -- run --start one --charge 0.1 --lump 800 --speed 0.6 --n 128 --steps 200 --every 50
cargo run --release -- run --start stir --steps 1000 --turn 500 --bits 32
cargo run --release -- check
```
`cargo run --release` on its own lists every setting.

## What it is for
1. **Checking the browser version.** Both start from the same state and must give the same readings. `browser-reference.txt` holds the browser's; `node tools/reference.mjs` records them again.
2. **Seeing what rounding does.** Run the same thing with `--bits 32` and `--bits 64`.
3. **Longer runs backwards in time.** Rounding errors start about a billion times smaller.

It has already found one fault. The graphics chip's own sine and cosine were wrong by up to 3 parts in 100,000, which put the browser's readings out by up to 0.1%. The shader now works out its own, and the two versions agree to 0.0002%.

It cannot show gravity at its real strength. That dip is about 1 part in 10^32, and 64-bit numbers stop at about 1 in 10^16.

## Results
All 16 checks passed on 30 December 2026, on a laptop with 4 cores.

| Check | Result |
|---|---|
| Same readings as the browser version, three starts | Within 0.0002%, with the same number of lumps each time |
| Energy kept, 64-bit | To 0.013%. Half the time step gives a quarter of the error, so this comes from the step size, not rounding |
| Charge kept, 64-bit | To 6 parts in 10^14 |
| Do 32-bit and 64-bit tell the same story? | Yes, the same lumps form |
| Time turned round after 500 steps | The worst node misses its start by 4 parts in 10^5 in 32-bit, and 6 in 10^14 in 64-bit |
| Time turned round after 1,500 steps | 3 parts in 10^3 in 32-bit, and 4 in 10^12 in 64-bit |
| Box set to 293 K | Read 291.9 K |
| Fast lump at 0.578 of light speed | 1.244 times the rest energy; Einstein says 1.226 |
| Like charges push apart | Moved 3.79, predicted 3.81 |
| Opposite charges attract | Moved -4.03, predicted -4.15 |
