# Axis & Allies Battle Sim

A simulator for **simplified** Axis & Allies land combat, written in Rust as a
language-learning project. It has two engines: an exact Markov-chain solver
(default) and a Monte Carlo sampler.

## Status

Headless CLI (`aa-sim`). Reports win/loss/mutual-annihilation percentages,
average rounds, and average surviving IPC value on each side.

- **Exact (default)** — solves the battle as an absorbing Markov chain. Casualties
  come off the front of a sorted roster, so a battle state is just
  `(attacker units lost, defender units lost)`; the whole battle is solved in one
  pass with no sampling noise.
- **Monte Carlo (`-m`)** — runs the battle N times in parallel. Handles any rule
  a roster-only chain can't (e.g. player-chosen casualties or retreat decisions),
  and doubles as a cross-check on the exact solver.

## Build & run

```sh
cargo run --release -- --attacker "inf=10,art=2,tank=5,fig=1" --defender "inf=8,tank=3"
cargo run --release -- -a "inf=10,art=2,tank=5,fig=1" -d "inf=8,tank=3" --monte-carlo --trials 200000
```

Short flags: `-a`, `-d`, `-m`/`--monte-carlo`, and — Monte Carlo only — `-t`/`--trials`
and `-s`/`--seed` for a reproducible run.

Unit names accept shorthands: `inf` `art` `tank`/`arm` `fig` `bom`.

```sh
cargo test        # unit tests
cargo clippy      # lints
```

## Combat model (v1 — deliberately simplified)

| Unit      | Attack | Defense | Cost |
|-----------|:------:|:-------:|:----:|
| Infantry  | 1      | 2       | 3    |
| Artillery | 2      | 2       | 4    |
| Tank      | 3      | 3       | 5    |
| Fighter   | 3      | 4       | 10   |
| Bomber    | 4      | 1       | 12   |

- Both sides roll every round; casualties are applied **simultaneously**.
- One artillery boosts one infantry to attack value 2 (attacker only).
- Casualties are taken **cheapest unit first**.
- Battles are fought **to the death** — no retreat, no AA guns, no amphibious
  assault, no tech, no submarines/air-vs-sub rules.

These omissions are the backlog — tracked as GitHub issues, not here.

## Layout

| File            | Responsibility                                    |
|-----------------|--------------------------------------------------|
| `src/combat.rs` | unit stats, `Force` roster, single-battle resolver |
| `src/markov.rs` | exact Markov-chain solver                         |
| `src/sim.rs`    | parallel Monte Carlo loop + aggregation           |
| `src/main.rs`   | CLI parsing and output                             |

## Roadmap to a front end

1. Extract the current crate into a `lib.rs` (library) + thin `main.rs`.
2. **Desktop:** wrap the library in [Tauri](https://tauri.app/) — HTML/JS front
   end, Rust core exposed as commands. Ships a small Windows executable.
3. **Web:** compile the library to WebAssembly (`wasm-pack`) and call it from a
   static page — no backend, deploy anywhere.
