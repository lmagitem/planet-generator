use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use seeded_dice_roller::SeededDiceRoller;

/// What is known about a world before its core, water, air and climate are decided. None of the
/// steps that decide them changes it.
#[derive(Clone, Copy)]
pub(super) struct WorldBasics<'a> {
    pub ctx: &'a StarGenContext<'a>,
    /// The id of the orbital point of the world.
    pub id: u32,
    pub own_orbit: &'a Orbit,
    pub moons: &'a Vec<OrbitalPoint>,
    /// In astronomical units. For a moon, this is the distance of its planet.
    pub distance_from_star: f64,
    pub size: CelestialBodySize,
    /// In Earth masses.
    pub mass: f64,
    /// In g/cm³.
    pub density: f32,
    /// In g.
    pub gravity: f32,
    pub body_type: TelluricBodyComposition,
    pub tidal_heating: u32,
    pub is_moon: bool,
}

impl WorldBasics<'_> {
    /// The dice of one step. They only depend on the seed, the world and the name of the step, so a
    /// step that rolls more or less often doesn't change the others.
    pub fn dice(&self, step: &str) -> SeededDiceRoller {
        self.ctx.body_dice(self.id, step)
    }
}

/// Calls a test with an ordinary world: a rocky one of standard size without moons, around a star
/// like the Sun that has the given peculiarities.
#[cfg(test)]
pub(super) fn with_ordinary_world<T>(
    star_traits: Vec<crate::system::star::types::StarPeculiarity>,
    test: impl FnOnce(&WorldBasics) -> T,
) -> T {
    use crate::galaxy::map::hex::types::SpaceCoordinates;
    use crate::galaxy::map::hex::GalacticHex;
    use crate::generator::types::GenerationSettings;
    use crate::system::contents::types::GasGiantArrangement;
    use crate::system::star::types::{StarLuminosityClass, StarSpectralType};
    use crate::system::types::SystemGenContext;
    use crate::universe::Universe;

    let settings = GenerationSettings {
        seed: "ordinary-world".into(),
        ..Default::default()
    };
    let system_traits = Vec::new();
    let hex = GalacticHex::default();
    let system = SystemGenContext::new(
        0,
        &settings,
        SpaceCoordinates::new(1, 2, 3),
        0,
        &system_traits,
        &hex,
        Universe::default(),
    );
    test(&WorldBasics {
        ctx: &StarGenContext {
            system: &system,
            star_id: 1,
            star_name: "Star".into(),
            star_age: 4.5,
            star_mass: 1.0,
            star_luminosity: 1.0,
            star_type: StarSpectralType::G(2),
            star_class: StarLuminosityClass::V,
            star_traits,
            primary_star_mass: 1.0,
            gas_giant_arrangement: GasGiantArrangement::default(),
        },
        id: 7,
        own_orbit: &Orbit {
            average_distance: 1.0,
            rotation: 1.0,
            ..Default::default()
        },
        moons: &Vec::new(),
        distance_from_star: 1.0,
        size: CelestialBodySize::Standard,
        mass: 1.0,
        density: 5.5,
        gravity: 1.0,
        body_type: TelluricBodyComposition::Rocky,
        tidal_heating: 0,
        is_moon: false,
    })
}
