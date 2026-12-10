//! `aa-sim` — simulator for simplified Axis & Allies land combat, solved
//! exactly as a Markov chain or sampled by Monte Carlo.
//!
//! Examples:
//!   aa-sim -a "inf=10,art=2,tank=5,fig=1" -d "inf=8,tank=3"
//!   aa-sim -a "inf=10,art=2,tank=5,fig=1" -d "inf=8,tank=3" -m -t 200000

mod combat;
mod markov;
mod sim;

use std::time::Instant;

use clap::Parser;

use crate::combat::{Force, UnitKind, ALL_KINDS};
use crate::markov::{solve_exact, ExactResult};
use crate::sim::{run_monte_carlo, SimResult};

/// Simulator for simplified Axis & Allies land combat.
#[derive(Parser, Debug)]
#[command(version, about)]
struct Cli {
    /// Attacking force, e.g. "inf=10,art=2,tank=5,fig=1".
    #[arg(short, long, value_parser = parse_force)]
    attacker: Force,

    /// Defending force, e.g. "inf=8,tank=3".
    #[arg(short, long, value_parser = parse_force)]
    defender: Force,

    /// Sample with Monte Carlo instead of solving the Markov chain exactly.
    #[arg(short, long)]
    monte_carlo: bool,

    /// Number of Monte Carlo trials to run.
    #[arg(short, long, default_value_t = 100_000, requires = "monte_carlo")]
    trials: u64,

    /// RNG seed for a reproducible Monte Carlo run (omit for a fresh random run).
    #[arg(short, long, requires = "monte_carlo")]
    seed: Option<u64>,
}

/// The figures both engines report, so the printout is engine-agnostic.
struct Report {
    attacker_win_pct: f64,
    defender_win_pct: f64,
    mutual_pct: f64,
    avg_rounds: f64,
    avg_attacker_ipc_left: f64,
    avg_defender_ipc_left: f64,
}

impl From<SimResult> for Report {
    fn from(r: SimResult) -> Report {
        Report {
            attacker_win_pct: r.attacker_win_pct(),
            defender_win_pct: r.defender_win_pct(),
            mutual_pct: r.mutual_pct(),
            avg_rounds: r.avg_rounds,
            avg_attacker_ipc_left: r.avg_attacker_ipc_left,
            avg_defender_ipc_left: r.avg_defender_ipc_left,
        }
    }
}

impl From<ExactResult> for Report {
    fn from(r: ExactResult) -> Report {
        Report {
            attacker_win_pct: r.attacker_win_pct(),
            defender_win_pct: r.defender_win_pct(),
            mutual_pct: r.mutual_pct(),
            avg_rounds: r.avg_rounds,
            avg_attacker_ipc_left: r.avg_attacker_ipc_left,
            avg_defender_ipc_left: r.avg_defender_ipc_left,
        }
    }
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
    let (report, engine) = if cli.monte_carlo {
        let result = run_monte_carlo(&cli.attacker, &cli.defender, cli.trials, cli.seed);
        (Report::from(result), "Monte Carlo".to_string())
    } else {
        let result = solve_exact(&cli.attacker, &cli.defender);
        let engine = format!("exact Markov chain ({} states)", result.states);
        (Report::from(result), engine)
    };
    let elapsed = started.elapsed().as_secs_f64();

    println!("Axis & Allies battle simulation");
    println!("  attacker : {}", describe(&cli.attacker));
    println!("  defender : {}", describe(&cli.defender));
    println!("  engine   : {engine}");
    if cli.monte_carlo {
        println!("  trials   : {}", cli.trials);
        if let Some(seed) = cli.seed {
            println!("  seed     : {seed}");
        }
    }
    println!();
    println!("  attacker wins : {:6.2}%", report.attacker_win_pct);
    println!("  defender wins : {:6.2}%", report.defender_win_pct);
    println!("  mutual loss   : {:6.2}%", report.mutual_pct);
    println!();
    println!("  avg rounds fought         : {:.2}", report.avg_rounds);
    println!(
        "  avg attacker IPC surviving : {:.2}",
        report.avg_attacker_ipc_left
    );
    println!(
        "  avg defender IPC surviving : {:.2}",
        report.avg_defender_ipc_left
    );
    println!();
    if cli.monte_carlo {
        let rate = if elapsed > 0.0 {
            cli.trials as f64 / elapsed
        } else {
            f64::INFINITY
        };
        println!(
            "  {} trials in {:.3}s  ({:.0} battles/sec)",
            cli.trials, elapsed, rate
        );
    } else {
        println!("  solved in {elapsed:.3}s");
    }
}
