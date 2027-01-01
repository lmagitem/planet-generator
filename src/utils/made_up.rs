//! Shared by the tests that generate many made-up things: random inputs, and one stored value for
//! each step of the generation.

use seeded_dice_roller::SeededDiceRoller;
use std::fmt::Debug;

pub(crate) fn pick<T: Copy>(rng: &mut SeededDiceRoller, values: &[T]) -> T {
    values[rng.gen_range(0..values.len())]
}

/// A value at, just below, just above or around one of the limits.
pub(crate) fn near(rng: &mut SeededDiceRoller, limits: &[f64]) -> f64 {
    let limit = pick(rng, limits);
    match rng.gen_range(0..4) {
        0 => limit,
        1 => limit * 0.98,
        2 => limit * 1.02,
        _ => limit * rng.gen_range(0.6..1.5),
    }
}

/// The name of each step and the hash of all that it decided.
#[derive(Default)]
pub(crate) struct Steps(Vec<(&'static str, u64)>);

impl Steps {
    pub(crate) fn add(&mut self, name: &'static str, value: &impl Debug) {
        let position = self.0.iter().position(|step| step.0 == name);
        let position = position.unwrap_or_else(|| {
            self.0.push((name, 0xcbf2_9ce4_8422_2325));
            self.0.len() - 1
        });
        let hash = &mut self.0[position].1;
        for byte in format!("{value:?};").bytes() {
            *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// Fails when a step differs from its stored value, and prints the new list to store.
    pub(crate) fn assert_stored(&self, stored: &[(&str, u64)]) {
        let different: Vec<&str> = self
            .0
            .iter()
            .filter(|step| !stored.contains(step))
            .map(|step| step.0)
            .collect();
        let to_store: String = self
            .0
            .iter()
            .map(|(name, hash)| format!("    (\"{name}\", {hash:#018x}),\n"))
            .collect();
        assert!(
            different.is_empty(),
            "The result changed in: {}.\nIf a rule changed on purpose, store:\n{to_store}",
            different.join(", ")
        );
    }
}
