//! `aa-sim` — headless Monte Carlo simulator for simplified Axis & Allies land
//! combat.
//!
//! Example:
//!   aa-sim -a "inf=10,art=2,tank=5,fig=1" -d "inf=8,tank=3" -t 200000

mod combat;
mod sim;

use std::time::Instant;

use clap::Parser;

use crate::combat::{Force, UnitKind, ALL_KINDS};
use crate::sim::run_monte_carlo;

/// Monte Carlo simulator for simplified Axis & Allies land combat.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Cli {
    /// Attacking force, e.g. "inf=10,art=2,tank=5,fig=1".
    #[arg(short, long, value_parser = parse_force)]
    attacker: Force,

    /// Defending force, e.g. "inf=8,tank=3".
    #[arg(short, long, value_parser = parse_force)]
    defender: Force,

    /// Number of Monte Carlo trials to run.
    #[arg(short, long, default_value_t = 100_000)]
    trials: u64,

    /// RNG seed for a reproducible run (omit for a fresh random run).
    #[arg(short, long)]
    seed: Option<u64>,
}

/// Parse a force spec like `"inf=10, art=2, tank=5"` into a [`Force`].
fn parse_force(spec: &str) -> Result<Force, String> {
    let mut force = Force::new();
    for token in spec.split(',') {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let (name, count) = token
            .split_once('=')
            .ok_or_else(|| format!("expected NAME=COUNT, got '{token}'"))?;
        let kind =
            UnitKind::parse(name).ok_or_else(|| format!("unknown unit type '{}'", name.trim()))?;
        let count: u32 = count
            .trim()
            .parse()
            .map_err(|_| format!("invalid count '{}' for '{}'", count.trim(), name.trim()))?;
        force.add(kind, count);
    }
    if force.is_empty() {
        return Err("force has no units".to_string());
    }
    Ok(force)
}

fn describe(force: &Force) -> String {
    let parts: Vec<String> = ALL_KINDS
        .into_iter()
        .filter_map(|kind| match force.count(kind) {
            0 => None,
            n => Some(format!("{n} {kind:?}")),
        })
        .collect();
    parts.join(", ")
}

fn main() {
    let cli = Cli::parse();

    let started = Instant::now();
    let result = run_monte_carlo(&cli.attacker, &cli.defender, cli.trials, cli.seed);
    let elapsed = started.elapsed().as_secs_f64();

    println!("Axis & Allies battle simulation");
    println!("  attacker : {}", describe(&cli.attacker));
    println!("  defender : {}", describe(&cli.defender));
    println!("  trials   : {}", result.trials);
    if let Some(seed) = cli.seed {
        println!("  seed     : {seed}");
    }
    println!();
    println!("  attacker wins : {:6.2}%", result.attacker_win_pct());
    println!("  defender wins : {:6.2}%", result.defender_win_pct());
    println!("  mutual loss   : {:6.2}%", result.mutual_pct());
    println!();
    println!("  avg rounds fought         : {:.2}", result.avg_rounds);
    println!(
        "  avg attacker IPC surviving : {:.2}",
        result.avg_attacker_ipc_left
    );
    println!(
        "  avg defender IPC surviving : {:.2}",
        result.avg_defender_ipc_left
    );
    println!();
    let rate = if elapsed > 0.0 {
        result.trials as f64 / elapsed
    } else {
        f64::INFINITY
    };
    println!(
        "  {} trials in {:.3}s  ({:.0} battles/sec)",
        result.trials, elapsed, rate
    );
}
