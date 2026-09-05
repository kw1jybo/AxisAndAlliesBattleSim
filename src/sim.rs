//! Monte Carlo driver: run one battle many times and aggregate the outcomes.

use rayon::prelude::*;

use crate::combat::{resolve_battle, BattleOutcome, Force};

/// Golden-ratio odd constant; mixing the trial index with it gives each trial a
/// well-spread sub-seed so results stay reproducible no matter how Rayon splits
/// the work across threads.
const SEED_MIX: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy)]
pub struct SimResult {
    pub trials: u64,
    pub attacker_wins: u64,
    pub defender_wins: u64,
    pub mutual: u64,
    pub avg_rounds: f64,
    pub avg_attacker_ipc_left: f64,
    pub avg_defender_ipc_left: f64,
}

impl SimResult {
    pub fn attacker_win_pct(&self) -> f64 {
        self.pct(self.attacker_wins)
    }

    pub fn defender_win_pct(&self) -> f64 {
        self.pct(self.defender_wins)
    }

    pub fn mutual_pct(&self) -> f64 {
        self.pct(self.mutual)
    }

    fn pct(&self, n: u64) -> f64 {
        if self.trials == 0 {
            0.0
        } else {
            n as f64 / self.trials as f64 * 100.0
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Tally {
    attacker_wins: u64,
    defender_wins: u64,
    mutual: u64,
    rounds: u64,
    attacker_ipc: u64,
    defender_ipc: u64,
}

impl Tally {
    fn merge(self, other: Tally) -> Tally {
        Tally {
            attacker_wins: self.attacker_wins + other.attacker_wins,
            defender_wins: self.defender_wins + other.defender_wins,
            mutual: self.mutual + other.mutual,
            rounds: self.rounds + other.rounds,
            attacker_ipc: self.attacker_ipc + other.attacker_ipc,
            defender_ipc: self.defender_ipc + other.defender_ipc,
        }
    }
}

/// Simulate `attacker` vs `defender` for `trials` battles, in parallel.
///
/// Pass `Some(seed)` for a reproducible run; `None` seeds from system entropy.
pub fn run_monte_carlo(
    attacker: &Force,
    defender: &Force,
    trials: u64,
    seed: Option<u64>,
) -> SimResult {
    let tally = (0..trials)
        .into_par_iter()
        .fold(
            || (Tally::default(), new_rng(seed)),
            |(mut tally, mut rng), i| {
                if let Some(base) = seed {
                    rng = fastrand::Rng::with_seed(base ^ i.wrapping_mul(SEED_MIX));
                }
                let result = resolve_battle(attacker.clone(), defender.clone(), &mut rng);
                match result.outcome {
                    BattleOutcome::AttackerWins => tally.attacker_wins += 1,
                    BattleOutcome::DefenderWins => tally.defender_wins += 1,
                    BattleOutcome::MutualAnnihilation => tally.mutual += 1,
                }
                tally.rounds += u64::from(result.rounds);
                tally.attacker_ipc += u64::from(result.attacker_survivors.ipc_value());
                tally.defender_ipc += u64::from(result.defender_survivors.ipc_value());
                (tally, rng)
            },
        )
        .map(|(tally, _rng)| tally)
        .reduce(Tally::default, Tally::merge);

    let divisor = trials.max(1) as f64;
    SimResult {
        trials,
        attacker_wins: tally.attacker_wins,
        defender_wins: tally.defender_wins,
        mutual: tally.mutual,
        avg_rounds: tally.rounds as f64 / divisor,
        avg_attacker_ipc_left: tally.attacker_ipc as f64 / divisor,
        avg_defender_ipc_left: tally.defender_ipc as f64 / divisor,
    }
}

fn new_rng(seed: Option<u64>) -> fastrand::Rng {
    match seed {
        Some(s) => fastrand::Rng::with_seed(s),
        None => fastrand::Rng::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::UnitKind;

    #[test]
    fn same_seed_gives_identical_aggregates() {
        let mut attacker = Force::new();
        attacker.add(UnitKind::Infantry, 6);
        attacker.add(UnitKind::Tank, 3);
        let mut defender = Force::new();
        defender.add(UnitKind::Infantry, 5);
        defender.add(UnitKind::Artillery, 1);

        let a = run_monte_carlo(&attacker, &defender, 20_000, Some(7));
        let b = run_monte_carlo(&attacker, &defender, 20_000, Some(7));

        assert_eq!(a.attacker_wins, b.attacker_wins);
        assert_eq!(a.defender_wins, b.defender_wins);
        assert_eq!(a.mutual, b.mutual);
    }

    #[test]
    fn overwhelming_attacker_almost_always_wins() {
        let mut attacker = Force::new();
        attacker.add(UnitKind::Tank, 20);
        let mut defender = Force::new();
        defender.add(UnitKind::Infantry, 1);

        let result = run_monte_carlo(&attacker, &defender, 50_000, Some(1));

        assert!(result.attacker_win_pct() > 99.0);
    }
}
