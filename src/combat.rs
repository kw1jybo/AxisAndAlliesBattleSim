//! Core Axis & Allies land-combat model: unit stats, a force roster, and
//! resolution of a single battle fought to the death (no retreat, no AA guns,
//! no amphibious modifiers yet).

/// One unit type in the simplified land-combat model.
///
/// Stats are the classic values: attack / defense / IPC cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnitKind {
    // Declared in ascending IPC cost so the *derived* `Ord` also gives us the
    // default casualty order: "lose the cheapest unit first".
    Infantry,
    Artillery,
    Tank,
    Fighter,
    Bomber,
}

impl UnitKind {
    pub fn attack(self) -> u8 {
        match self {
            UnitKind::Infantry => 1,
            UnitKind::Artillery => 2,
            UnitKind::Tank => 3,
            UnitKind::Fighter => 3,
            UnitKind::Bomber => 4,
        }
    }

    pub fn defense(self) -> u8 {
        match self {
            UnitKind::Infantry => 2,
            UnitKind::Artillery => 2,
            UnitKind::Tank => 3,
            UnitKind::Fighter => 4,
            UnitKind::Bomber => 1,
        }
    }

    pub fn cost(self) -> u8 {
        match self {
            UnitKind::Infantry => 3,
            UnitKind::Artillery => 4,
            UnitKind::Tank => 5,
            UnitKind::Fighter => 10,
            UnitKind::Bomber => 12,
        }
    }

    /// Accepts full names and common shorthands ("inf", "art", "t", ...).
    pub fn parse(name: &str) -> Option<UnitKind> {
        match name.trim().to_ascii_lowercase().as_str() {
            "infantry" | "inf" | "i" => Some(UnitKind::Infantry),
            "artillery" | "art" | "a" => Some(UnitKind::Artillery),
            "tank" | "armour" | "armor" | "arm" | "t" => Some(UnitKind::Tank),
            "fighter" | "fig" | "f" => Some(UnitKind::Fighter),
            "bomber" | "bom" | "b" => Some(UnitKind::Bomber),
            _ => None,
        }
    }
}

/// Every unit kind, in the fixed order used for display and iteration.
pub const ALL_KINDS: [UnitKind; 5] = [
    UnitKind::Infantry,
    UnitKind::Artillery,
    UnitKind::Tank,
    UnitKind::Fighter,
    UnitKind::Bomber,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Attacker,
    Defender,
}

fn count_kind(units: &[UnitKind], kind: UnitKind) -> usize {
    units.iter().filter(|&&u| u == kind).count()
}

/// The d6 value each unit must roll at or under to score a hit this round.
///
/// Attacker infantry are boosted to attack value 2 while supporting artillery
/// is available (one boost per artillery piece). Shared by the Monte Carlo
/// roller and the exact solver so the rules live in one place.
pub fn hit_targets(units: &[UnitKind], side: Side) -> impl Iterator<Item = u8> + '_ {
    let mut boosts_left = match side {
        Side::Attacker => {
            count_kind(units, UnitKind::Artillery).min(count_kind(units, UnitKind::Infantry))
        }
        Side::Defender => 0,
    };

    units.iter().map(move |&unit| match (side, unit) {
        (Side::Attacker, UnitKind::Infantry) if boosts_left > 0 => {
            boosts_left -= 1;
            2
        }
        (Side::Attacker, _) => unit.attack(),
        (Side::Defender, _) => unit.defense(),
    })
}

/// A side's roster, stored as a flat list of individual units kept sorted in
/// casualty order (cheapest first) so removing losses is just a front truncation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Force {
    units: Vec<UnitKind>,
}

impl Force {
    pub fn new() -> Force {
        Force { units: Vec::new() }
    }

    pub fn add(&mut self, kind: UnitKind, count: u32) {
        self.units.extend(std::iter::repeat_n(kind, count as usize));
        self.units.sort_unstable();
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub fn count(&self, kind: UnitKind) -> usize {
        count_kind(&self.units, kind)
    }

    /// Units in casualty order (cheapest first).
    pub fn units(&self) -> &[UnitKind] {
        &self.units
    }

    /// Total IPC value still on the board.
    pub fn ipc_value(&self) -> u32 {
        self.units.iter().map(|u| u.cost() as u32).sum()
    }

    /// Roll every unit once; return the number of hits scored this round.
    fn roll_hits(&self, side: Side, rng: &mut fastrand::Rng) -> u32 {
        let hits = hit_targets(&self.units, side)
            .filter(|&target| rng.u8(1..=6) <= target)
            .count();
        hits as u32
    }

    /// Remove `hits` casualties from the front of the roster (cheapest first).
    fn take_casualties(&mut self, hits: u32) {
        let remove = (hits as usize).min(self.units.len());
        self.units.drain(0..remove);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleOutcome {
    AttackerWins,
    DefenderWins,
    MutualAnnihilation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleResult {
    pub outcome: BattleOutcome,
    pub rounds: u32,
    pub attacker_survivors: Force,
    pub defender_survivors: Force,
}

/// Resolve one battle to the death: both sides roll each round, casualties are
/// applied simultaneously, repeat until at least one side is empty.
pub fn resolve_battle(
    mut attacker: Force,
    mut defender: Force,
    rng: &mut fastrand::Rng,
) -> BattleResult {
    let mut rounds = 0;
    while !attacker.is_empty() && !defender.is_empty() {
        rounds += 1;

        let attacker_hits = attacker.roll_hits(Side::Attacker, rng);
        let defender_hits = defender.roll_hits(Side::Defender, rng);
        attacker.take_casualties(defender_hits);
        defender.take_casualties(attacker_hits);

        // A fight-to-the-death always terminates with probability 1; this only
        // guards against a future rule change that could stall the loop.
        if rounds > 500 {
            break;
        }
    }

    let outcome = match (attacker.is_empty(), defender.is_empty()) {
        (false, true) => BattleOutcome::AttackerWins,
        (true, false) => BattleOutcome::DefenderWins,
        _ => BattleOutcome::MutualAnnihilation,
    };

    BattleResult {
        outcome,
        rounds,
        attacker_survivors: attacker,
        defender_survivors: defender,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacker_with_no_opposition_wins_without_firing() {
        let mut attacker = Force::new();
        attacker.add(UnitKind::Tank, 3);
        let result = resolve_battle(attacker, Force::new(), &mut fastrand::Rng::with_seed(1));
        assert_eq!(result.outcome, BattleOutcome::AttackerWins);
        assert_eq!(result.rounds, 0);
        assert_eq!(result.attacker_survivors.count(UnitKind::Tank), 3);
        assert!(result.defender_survivors.is_empty());
    }

    #[test]
    fn seeded_battles_are_reproducible() {
        let build = || {
            let mut attacker = Force::new();
            attacker.add(UnitKind::Infantry, 10);
            attacker.add(UnitKind::Tank, 4);
            let mut defender = Force::new();
            defender.add(UnitKind::Infantry, 8);
            defender.add(UnitKind::Artillery, 2);
            (attacker, defender)
        };

        let (a1, d1) = build();
        let (a2, d2) = build();
        let r1 = resolve_battle(a1, d1, &mut fastrand::Rng::with_seed(42));
        let r2 = resolve_battle(a2, d2, &mut fastrand::Rng::with_seed(42));

        assert_eq!(r1, r2);
    }

    #[test]
    fn casualties_remove_cheapest_first() {
        let mut force = Force::new();
        force.add(UnitKind::Tank, 1);
        force.add(UnitKind::Infantry, 2);
        force.add(UnitKind::Fighter, 1);

        force.take_casualties(2);

        assert_eq!(force.count(UnitKind::Infantry), 0);
        assert_eq!(force.count(UnitKind::Tank), 1);
        assert_eq!(force.count(UnitKind::Fighter), 1);
    }

    #[test]
    fn casualties_exceeding_force_size_remove_all() {
        let mut force = Force::new();
        force.add(UnitKind::Infantry, 3);
        force.take_casualties(5);
        assert!(force.is_empty());
    }
}
