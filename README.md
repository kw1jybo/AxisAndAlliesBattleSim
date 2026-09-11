# Axis & Allies Battle Sim

A Monte Carlo simulator for **simplified** Axis & Allies land combat, written in
Rust as a language-learning project.

## Status

Headless CLI (`aa-sim`). Runs a battle N times in parallel and reports
win/loss/mutual-annihilation percentages, average rounds, and average surviving
IPC value on each side.

## Build & run

```sh
cargo run --release -- --attacker "inf=10,art=2,tank=5,fig=1" --defender "inf=8,tank=3" --trials 200000
```

Short flags: `-a`, `-d`, `-t`, and `-s`/`--seed` for a reproducible run.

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

These omissions, plus the items below, are the backlog. Each is a self-contained
next exercise.

## Backlog

- **Take at all cost** — an option that, if the attacker would otherwise win,
  constrains attacker casualties so at least one unit capable of *occupying*
  territory survives (Infantry / Artillery / Tank — not Fighter / Bomber, which
  can never capture a territory alone). Today `Force::take_casualties` always
  removes the globally cheapest unit first, via `UnitKind`'s derived `Ord`,
  with no notion of "can this unit occupy ground." Likely needs:
  - a way to ask a `UnitKind` whether it can occupy (e.g. `can_occupy(self) -> bool`,
    or split units into a land/air/sea `Category`)
  - a casualty rule that stops being pure "cheapest first": it must check
    whether removing the next-cheapest unit would leave zero occupiers on a
    battle the attacker is otherwise about to win, and if so remove the next
    cheapest *non-critical* unit instead
  - a flag threading through from the CLI down to `resolve_battle` (e.g. an
    `attacker_must_occupy: bool`, or a small `CombatRules` struct) — this only
    ever changes attacker-side behavior
  - tests: an all-air attacker force should still end up with zero occupiers
    regardless of the flag (nothing to protect); a mixed force should never
    drop to zero occupiers *with* the flag on, and should behave exactly as
    today with it off
- Retreat rule — attacker may withdraw after N rounds instead of fighting to the death.
- Configurable casualty order — let the caller supply a priority list instead of the derived `Ord`.
- Sea combat — submarines (surprise strike, can't hit/be hit by air), battleships (2 hits), etc.

## Layout

| File            | Responsibility                                    |
|-----------------|--------------------------------------------------|
| `src/combat.rs` | unit stats, `Force` roster, single-battle resolver |
| `src/sim.rs`    | parallel Monte Carlo loop + aggregation           |
| `src/main.rs`   | CLI parsing and output                             |

## Roadmap to a front end

1. Extract the current crate into a `lib.rs` (library) + thin `main.rs`.
2. **Desktop:** wrap the library in [Tauri](https://tauri.app/) — HTML/JS front
   end, Rust core exposed as commands. Ships a small Windows executable.
3. **Web:** compile the library to WebAssembly (`wasm-pack`) and call it from a
   static page — no backend, deploy anywhere.
