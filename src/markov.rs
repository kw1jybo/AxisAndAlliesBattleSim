//! Exact solver: a battle is an absorbing Markov chain.
//!
//! Casualties always come off the front of the sorted roster, so after any
//! number of rounds a side's roster is a suffix of its starting list. A battle
//! state is therefore just `(attacker units lost, defender units lost)`, and
//! every transition moves to a state with at least as many losses. The only
//! cycle is the "nobody scored a hit" self-loop, which is divided out.

use crate::combat::{hit_targets, Force, Side, UnitKind};

#[derive(Debug, Clone, Copy)]
pub struct ExactResult {
    pub states: usize,
    pub attacker_win: f64,
    pub defender_win: f64,
    pub mutual: f64,
    pub avg_rounds: f64,
    pub avg_attacker_ipc_left: f64,
    pub avg_defender_ipc_left: f64,
}

impl ExactResult {
    pub fn attacker_win_pct(&self) -> f64 {
        self.attacker_win * 100.0
    }

    pub fn defender_win_pct(&self) -> f64 {
        self.defender_win * 100.0
    }

    pub fn mutual_pct(&self) -> f64 {
        self.mutual * 100.0
    }
}

/// Outcome probabilities and expected values from one state onward.
#[derive(Debug, Clone, Copy, Default)]
struct Value {
    attacker_win: f64,
    defender_win: f64,
    mutual: f64,
    rounds: f64,
    attacker_ipc: f64,
    defender_ipc: f64,
}

impl Value {
    fn add_scaled(&mut self, other: &Value, weight: f64) {
        self.attacker_win += other.attacker_win * weight;
        self.defender_win += other.defender_win * weight;
        self.mutual += other.mutual * weight;
        self.rounds += other.rounds * weight;
        self.attacker_ipc += other.attacker_ipc * weight;
        self.defender_ipc += other.defender_ipc * weight;
    }

    fn scaled(&self, factor: f64) -> Value {
        let mut result = Value::default();
        result.add_scaled(self, factor);
        result
    }
}

/// Solve `attacker` vs `defender` exactly, with no sampling.
pub fn solve_exact(attacker: &Force, defender: &Force) -> ExactResult {
    let a_units = attacker.units();
    let d_units = defender.units();
    let (na, nd) = (a_units.len(), d_units.len());

    let a_hits = hit_distributions(a_units, Side::Attacker);
    let d_hits = hit_distributions(d_units, Side::Defender);
    let a_ipc = suffix_ipc(a_units);
    let d_ipc = suffix_ipc(d_units);

    // values[i][j]: attacker has lost its first i units, defender its first j.
    let mut values = vec![vec![Value::default(); nd + 1]; na + 1];
    for i in (0..=na).rev() {
        for j in (0..=nd).rev() {
            values[i][j] = if i == na || j == nd {
                terminal_value(i == na, j == nd, a_ipc[i], d_ipc[j])
            } else {
                let mut next = Value {
                    rounds: 1.0,
                    ..Value::default()
                };
                let mut stay = 0.0;
                for (attacker_hits, &pa) in a_hits[i].iter().enumerate() {
                    for (defender_hits, &pd) in d_hits[j].iter().enumerate() {
                        let p = pa * pd;
                        let to_i = (i + defender_hits).min(na);
                        let to_j = (j + attacker_hits).min(nd);
                        if (to_i, to_j) == (i, j) {
                            stay += p;
                        } else {
                            next.add_scaled(&values[to_i][to_j], p);
                        }
                    }
                }
                // stay < 1: every unit hits with probability >= 1/6.
                next.scaled(1.0 / (1.0 - stay))
            };
        }
    }

    let start = values[0][0];
    ExactResult {
        states: (na + 1) * (nd + 1),
        attacker_win: start.attacker_win,
        defender_win: start.defender_win,
        mutual: start.mutual,
        avg_rounds: start.rounds,
        avg_attacker_ipc_left: start.attacker_ipc,
        avg_defender_ipc_left: start.defender_ipc,
    }
}

fn terminal_value(attacker_empty: bool, defender_empty: bool, a_ipc: f64, d_ipc: f64) -> Value {
    Value {
        attacker_win: f64::from(u8::from(!attacker_empty && defender_empty)),
        defender_win: f64::from(u8::from(attacker_empty && !defender_empty)),
        mutual: f64::from(u8::from(attacker_empty && defender_empty)),
        rounds: 0.0,
        attacker_ipc: a_ipc,
        defender_ipc: d_ipc,
    }
}

/// `result[lost][hits]`: chance the side scores `hits` hits in one round once
/// its first `lost` units are gone.
fn hit_distributions(units: &[UnitKind], side: Side) -> Vec<Vec<f64>> {
    (0..=units.len())
        .map(|lost| hit_distribution(&units[lost..], side))
        .collect()
}

/// Poisson-binomial distribution: each unit hits independently on its own odds.
fn hit_distribution(units: &[UnitKind], side: Side) -> Vec<f64> {
    let mut dist = vec![1.0];
    for target in hit_targets(units, side) {
        let p = f64::from(target) / 6.0;
        let mut next = vec![0.0; dist.len() + 1];
        for (hits, &prob) in dist.iter().enumerate() {
            next[hits] += prob * (1.0 - p);
            next[hits + 1] += prob * p;
        }
        dist = next;
    }
    dist
}

/// `result[lost]`: IPC value of the units that remain after losing `lost`.
fn suffix_ipc(units: &[UnitKind]) -> Vec<f64> {
    let mut totals = vec![0.0; units.len() + 1];
    for (lost, unit) in units.iter().enumerate().rev() {
        totals[lost] = totals[lost + 1] + f64::from(unit.cost());
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::run_monte_carlo;

    fn force(units: &[(UnitKind, u32)]) -> Force {
        let mut force = Force::new();
        for &(kind, count) in units {
            force.add(kind, count);
        }
        force
    }

    fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "{what}: exact {actual} vs expected {expected} (tolerance {tolerance})"
        );
    }

    #[test]
    fn attacker_with_no_opposition_wins_in_zero_rounds() {
        let result = solve_exact(&force(&[(UnitKind::Tank, 3)]), &Force::new());

        assert_close(result.attacker_win, 1.0, 1e-12, "attacker win");
        assert_close(result.avg_rounds, 0.0, 1e-12, "rounds");
        assert_close(result.avg_attacker_ipc_left, 15.0, 1e-12, "attacker ipc");
    }

    #[test]
    fn one_infantry_duel_matches_hand_calculation() {
        // Attacker hits on 1 (1/6), defender on 2 (2/6). Per round: mutual
        // 2/36, attacker-only 4/36, defender-only 10/36, nobody 20/36.
        let result = solve_exact(
            &force(&[(UnitKind::Infantry, 1)]),
            &force(&[(UnitKind::Infantry, 1)]),
        );

        assert_close(result.attacker_win, 4.0 / 16.0, 1e-12, "attacker win");
        assert_close(result.defender_win, 10.0 / 16.0, 1e-12, "defender win");
        assert_close(result.mutual, 2.0 / 16.0, 1e-12, "mutual");
        assert_close(result.avg_rounds, 36.0 / 16.0, 1e-12, "rounds");
    }

    #[test]
    fn outcome_probabilities_sum_to_one() {
        let result = solve_exact(
            &force(&[
                (UnitKind::Infantry, 10),
                (UnitKind::Artillery, 2),
                (UnitKind::Tank, 5),
                (UnitKind::Fighter, 1),
            ]),
            &force(&[(UnitKind::Infantry, 8), (UnitKind::Tank, 3)]),
        );

        let total = result.attacker_win + result.defender_win + result.mutual;
        assert_close(total, 1.0, 1e-9, "probability total");
    }

    #[test]
    fn agrees_with_monte_carlo_within_sampling_error() {
        let attacker = force(&[
            (UnitKind::Infantry, 6),
            (UnitKind::Artillery, 2),
            (UnitKind::Tank, 3),
            (UnitKind::Bomber, 1),
        ]);
        let defender = force(&[
            (UnitKind::Infantry, 7),
            (UnitKind::Artillery, 1),
            (UnitKind::Fighter, 1),
        ]);

        let exact = solve_exact(&attacker, &defender);
        let sampled = run_monte_carlo(&attacker, &defender, 200_000, Some(11));

        assert_close(
            sampled.attacker_win_pct(),
            exact.attacker_win_pct(),
            1.0,
            "attacker win %",
        );
        assert_close(
            sampled.defender_win_pct(),
            exact.defender_win_pct(),
            1.0,
            "defender win %",
        );
        assert_close(sampled.mutual_pct(), exact.mutual_pct(), 1.0, "mutual %");
        assert_close(sampled.avg_rounds, exact.avg_rounds, 0.05, "average rounds");
        assert_close(
            sampled.avg_attacker_ipc_left,
            exact.avg_attacker_ipc_left,
            0.2,
            "attacker IPC left",
        );
        assert_close(
            sampled.avg_defender_ipc_left,
            exact.avg_defender_ipc_left,
            0.2,
            "defender IPC left",
        );
    }
}
