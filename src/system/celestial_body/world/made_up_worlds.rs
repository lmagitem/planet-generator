//! Generates many made-up worlds and compares them with stored values.
//!
//! Whole galaxies hold few metallic worlds, very old stars or worlds right at the limit between two
//! rules. Here every input is drawn at random, and often from values close to such a limit, so that
//! the rare rules are used as well.
//!
//! Each step has a stored value of its own. The steps are listed in the order in which a world goes
//! through them, so the first one that differs is where to look. The liquids and the air pressure
//! can also change later, when the oceans form.
//!
//! When a rule changes on purpose, the failing test prints the new list to store.

use crate::galaxy::map::hex::types::SpaceCoordinates;
use crate::galaxy::map::hex::GalacticHex;
use crate::generator::types::GenerationSettings;
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::telluric::TelluricBodyDetails;
use crate::system::celestial_body::traits::types::*;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::{CelestialBodyDetails, CelestialBodySize};
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::WorldGenerator;
use crate::system::celestial_body::CelestialBody;
use crate::system::contents::elements::{
    ChemicalComponent, ElementPresenceOccurrence, MOST_COMMON_ELEMENTS,
};
use crate::system::contents::types::GasGiantArrangement;
use crate::system::orbital_point::types::{AstronomicalObject, Orbit};
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::{
    StarGenContext, StarLuminosityClass, StarMetallicityDifference, StarPeculiarity,
    StarSpectralType, ZoneType,
};
use crate::system::types::{SystemGenContext, SystemPeculiarity};
use crate::universe::Universe;
use seeded_dice_roller::SeededDiceRoller;
use std::fmt::Debug;
use std::rc::Rc;

const WORLDS: u32 = 40_000;

/// One hash for each step, over all worlds.
const STORED: &[(&str, u64)] = &[
    ("core heat", 0x41b315165453b8ae),
    ("magnetic field", 0x1111f17c1bfefefa),
    ("liquids", 0xc87c140583f90fb9),
    ("volcanism", 0x0f0418748e3b8fd7),
    ("tectonic activity", 0xe137720e02b579ec),
    ("air pressure", 0x8dd42953f9ca5dba),
    ("temperature", 0xd7e7a3b6701441f4),
    ("peculiarities", 0xa03cd6e931960850),
    ("ice", 0x32f4c2938a91e678),
    ("land", 0x759607c4f77a9cc3),
    ("humidity", 0xe7642892c349882b),
    ("air composition", 0x57c5ddd5d3fbd841),
    ("climate", 0x525c3912cfbea655),
    ("everything", 0xc0c8f187e7121ffa),
];

fn pick<T: Copy>(rng: &mut SeededDiceRoller, values: &[T]) -> T {
    values[rng.gen_range(0..values.len())]
}

/// A value at, just below, just above or around one of the limits.
fn near(rng: &mut SeededDiceRoller, limits: &[f64]) -> f64 {
    let limit = pick(rng, limits);
    match rng.gen_range(0..4) {
        0 => limit,
        1 => limit * 0.98,
        2 => limit * 1.02,
        _ => limit * rng.gen_range(0.6..1.5),
    }
}

fn made_up_star(rng: &mut SeededDiceRoller) -> (StarSpectralType, StarLuminosityClass) {
    let kind = pick(
        rng,
        &[
            StarSpectralType::WR(3),
            StarSpectralType::O(5),
            StarSpectralType::B(2),
            StarSpectralType::A(7),
            StarSpectralType::F(4),
            StarSpectralType::G(2),
            StarSpectralType::K(6),
            StarSpectralType::M(1),
            StarSpectralType::L(0),
            StarSpectralType::T(8),
            StarSpectralType::Y(9),
            StarSpectralType::DA,
            StarSpectralType::DB,
            StarSpectralType::DC,
            StarSpectralType::DO,
            StarSpectralType::DZ,
            StarSpectralType::DQ,
            StarSpectralType::DX,
            StarSpectralType::XNS,
            StarSpectralType::XBH,
        ],
    );
    let class = pick(
        rng,
        &[
            StarLuminosityClass::O,
            StarLuminosityClass::Ia,
            StarLuminosityClass::Ib,
            StarLuminosityClass::II,
            StarLuminosityClass::III,
            StarLuminosityClass::IV,
            StarLuminosityClass::V,
            StarLuminosityClass::V,
            StarLuminosityClass::V,
            StarLuminosityClass::VI,
            StarLuminosityClass::VII,
            StarLuminosityClass::Y,
            StarLuminosityClass::XNS,
            StarLuminosityClass::XBH,
        ],
    );
    (kind, class)
}

/// Often one of the liquids that oceans are made of, because their presence decides the most.
fn made_up_element(rng: &mut SeededDiceRoller) -> (ChemicalComponent, ElementPresenceOccurrence) {
    let element = if rng.gen_bool() {
        pick(
            rng,
            &[
                ChemicalComponent::Water,
                ChemicalComponent::Ammonia,
                ChemicalComponent::Methane,
            ],
        )
    } else {
        pick(rng, &MOST_COMMON_ELEMENTS)
    };
    let amount = pick(
        rng,
        &[
            ElementPresenceOccurrence::Absence,
            ElementPresenceOccurrence::VeryLow,
            ElementPresenceOccurrence::Low,
            ElementPresenceOccurrence::Normal,
            ElementPresenceOccurrence::High,
            ElementPresenceOccurrence::VeryHigh,
            ElementPresenceOccurrence::Omnipresence,
        ],
    );
    (element, amount)
}

fn made_up_star_peculiarity(rng: &mut SeededDiceRoller) -> StarPeculiarity {
    let element = made_up_element(rng);
    pick(
        rng,
        &[
            StarPeculiarity::ChaoticOrbits,
            StarPeculiarity::NoMetals,
            StarPeculiarity::ExcessiveRadiation,
            StarPeculiarity::PowerfulStellarWinds,
            StarPeculiarity::StrongMagneticField,
            StarPeculiarity::UnusualMetallicity(StarMetallicityDifference::MuchLower),
            StarPeculiarity::UnusualMetallicity(StarMetallicityDifference::Lower),
            StarPeculiarity::UnusualMetallicity(StarMetallicityDifference::Higher),
            StarPeculiarity::UnusualMetallicity(StarMetallicityDifference::MuchHigher),
            StarPeculiarity::UnusualElementPresence(element),
            StarPeculiarity::UnusualElementPresence(element),
            StarPeculiarity::UnusualElementPresence(element),
        ],
    )
}

fn made_up_world_peculiarity(rng: &mut SeededDiceRoller) -> CelestialBodySpecialTrait {
    pick(
        rng,
        &[
            CelestialBodySpecialTrait::RetrogradeOrbit,
            CelestialBodySpecialTrait::SpecificGeologicActivity(
                TelluricGeologicActivity::GeologicallyDead,
            ),
            CelestialBodySpecialTrait::SpecificGeologicActivity(
                TelluricGeologicActivity::GeologicallyExtinct,
            ),
            CelestialBodySpecialTrait::SpecificGeologicActivity(
                TelluricGeologicActivity::GeologicallyActive,
            ),
            CelestialBodySpecialTrait::SpecificTerrainRelief(TelluricTerrainRelief::FlatTerrain),
            CelestialBodySpecialTrait::TideLocked(TideLockTarget::Orbited),
            CelestialBodySpecialTrait::TideLocked(TideLockTarget::Orbited),
            CelestialBodySpecialTrait::TideLocked(TideLockTarget::Satellite),
            CelestialBodySpecialTrait::UnusualVolatileDensity(
                TelluricVolatileDensityDifference::Poor,
            ),
            CelestialBodySpecialTrait::UnusualVolatileDensity(
                TelluricVolatileDensityDifference::Rich,
            ),
            CelestialBodySpecialTrait::UnusualMagneticField(
                TelluricMagneticFieldDifference::MuchWeaker,
            ),
            CelestialBodySpecialTrait::UnusualMagneticField(
                TelluricMagneticFieldDifference::Weaker,
            ),
            CelestialBodySpecialTrait::UnusualMagneticField(
                TelluricMagneticFieldDifference::Stronger,
            ),
            CelestialBodySpecialTrait::UnusualMagneticField(
                TelluricMagneticFieldDifference::MuchStronger,
            ),
            CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Slow),
            CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Resonant),
            CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Coreless),
            CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Smaller),
            CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Larger),
        ],
    )
}

fn made_up_orbit(rng: &mut SeededDiceRoller) -> Orbit {
    Orbit {
        zone: pick(
            rng,
            &[
                ZoneType::Corona,
                ZoneType::InnerLimit,
                ZoneType::InnerZone,
                ZoneType::BioZone,
                ZoneType::OuterZone,
                ZoneType::ForbiddenZone,
            ],
        ),
        average_distance: near(rng, &[0.2, 2.0, 10.0]),
        eccentricity: near(rng, &[0.05, 0.1, 0.3]) as f32,
        rotation: (near(rng, &[0.3, 0.7, 1.1, 30.0]) * pick(rng, &[1.0, 1.0, -1.0])) as f32,
        ..Default::default()
    }
}

fn made_up_moons(rng: &mut SeededDiceRoller) -> Vec<OrbitalPoint> {
    (0..pick(rng, &[0, 0, 1, 2, 3]))
        .map(|id| {
            let moon = CelestialBody {
                size: pick(rng, &[CelestialBodySize::Puny, CelestialBodySize::Tiny]),
                ..Default::default()
            };
            OrbitalPoint::new(id, None, AstronomicalObject::TelluricBody(moon), Vec::new())
        })
        .collect()
}

/// Worlds that can hold liquid water come up more often than the others: only they have a climate.
fn made_up_body(rng: &mut SeededDiceRoller) -> CelestialBody {
    let is_mild = rng.gen_range(0..3) == 0;
    let world_type = if is_mild {
        pick(
            rng,
            &[
                CelestialBodyWorldType::Ocean,
                CelestialBodyWorldType::Terrestrial,
            ],
        )
    } else {
        pick(
            rng,
            &[
                CelestialBodyWorldType::ProtoWorld,
                CelestialBodyWorldType::Ice,
                CelestialBodyWorldType::DirtySnowball,
                CelestialBodyWorldType::GeoActive,
                CelestialBodyWorldType::Rock,
                CelestialBodyWorldType::Hadean,
                CelestialBodyWorldType::Ammonia,
                CelestialBodyWorldType::Ocean,
                CelestialBodyWorldType::Terrestrial,
                CelestialBodyWorldType::Greenhouse,
                CelestialBodyWorldType::Chthonian,
            ],
        )
    };
    let size = pick(
        rng,
        &[
            CelestialBodySize::Puny,
            CelestialBodySize::Tiny,
            CelestialBodySize::Small,
            CelestialBodySize::Standard,
            CelestialBodySize::Large,
            CelestialBodySize::Giant,
        ],
    );
    let body_type = pick(
        rng,
        &[
            TelluricBodyComposition::Metallic,
            TelluricBodyComposition::Rocky,
            TelluricBodyComposition::Icy,
        ],
    );
    let special_traits = (0..pick(rng, &[0, 0, 1, 1, 2, 3]))
        .map(|_| made_up_world_peculiarity(rng))
        .collect();
    CelestialBody {
        mass: near(rng, &[0.1, 1.0, 3.0, 6.0, 10.0, 20.0]),
        radius: rng.gen_range(0.1..3.0),
        density: near(rng, &[1.5, 1.9, 2.5, 3.0, 5.0, 7.0, 10.0]) as f32,
        gravity: rng.gen_range(0.05..3.0),
        blackbody_temperature: if is_mild {
            rng.gen_range(190..380)
        } else {
            rng.gen_range(20..700)
        },
        size,
        details: CelestialBodyDetails::Telluric(TelluricBodyDetails {
            body_type,
            world_type,
            special_traits,
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn made_up_world(id: u32, systems: &[&SystemGenContext]) -> OrbitalPoint {
    let rng = &mut SeededDiceRoller::new("made-up-worlds", &id.to_string());
    let (star_type, star_class) = made_up_star(rng);
    let star_traits = (0..pick(rng, &[0, 1, 1, 2]))
        .map(|_| made_up_star_peculiarity(rng))
        .collect();
    let star_age = near(
        rng,
        &[
            0.1, 0.703, 1.251, 1.6, 2.0, 5.0, 5.73, 7.0, 10.0, 14.05, 20.0, 25.0, 30.0, 35.0,
        ],
    ) as f32;
    let ctx = StarGenContext {
        system: systems[id as usize % systems.len()],
        star_id: 1,
        star_name: Rc::from("Made-up"),
        star_age,
        star_mass: 1.0,
        star_luminosity: 1.0,
        star_type,
        star_class,
        star_traits,
        primary_star_mass: 1.0,
        gas_giant_arrangement: GasGiantArrangement::default(),
    };
    WorldGenerator::generate_world(
        &ctx,
        made_up_body(rng),
        made_up_orbit(rng),
        Vec::new(),
        &made_up_moons(rng),
        near(rng, &[0.1, 0.5, 1.5, 5.0]),
        id,
        pick(rng, &[0, 0, 0, 1, 2, 3, 4, 5, 6, 10, 15, 30]),
        rng.gen_range(0..3) == 0,
    )
}

/// The name of each step and the hash of all that it decided.
#[derive(Default)]
struct Steps(Vec<(&'static str, u64)>);

impl Steps {
    fn add(&mut self, name: &'static str, value: &impl Debug) {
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
}

fn hash_made_up_worlds() -> Vec<(&'static str, u64)> {
    let settings = GenerationSettings {
        seed: Rc::from("made-up-worlds"),
        ..Default::default()
    };
    let (ordinary, carbon_rich) = (Vec::new(), vec![SystemPeculiarity::CarbonRich]);
    let hex = GalacticHex::default();
    let system = |traits| {
        SystemGenContext::new(
            0,
            &settings,
            SpaceCoordinates::new(1, 2, 3),
            0,
            traits,
            &hex,
            Universe::default(),
        )
    };
    let systems = [
        &system(&ordinary),
        &system(&ordinary),
        &system(&carbon_rich),
    ];

    let mut steps = Steps::default();
    for id in 0..WORLDS {
        let point = made_up_world(id, &systems);
        let AstronomicalObject::TelluricBody(body) = &point.object else {
            panic!("World {id} should be a telluric body.");
        };
        let CelestialBodyDetails::Telluric(world) = &body.details else {
            panic!("World {id} should have the details of a telluric body.");
        };
        steps.add("core heat", &world.core_heat);
        steps.add("magnetic field", &world.magnetic_field);
        steps.add("liquids", &world.hydrosphere);
        steps.add("volcanism", &world.volcanism);
        steps.add("tectonic activity", &world.tectonic_activity);
        steps.add("air pressure", &world.atmospheric_pressure);
        steps.add("temperature", &body.blackbody_temperature);
        steps.add("peculiarities", &world.special_traits);
        steps.add("ice", &(world.ice_over_water, world.ice_over_land));
        steps.add("land", &world.land_area_percentage);
        steps.add("humidity", &world.humidity);
        steps.add("air composition", &world.atmospheric_composition);
        steps.add("climate", &world.climate);
        steps.add("everything", &point);
    }
    steps.0
}

#[test]
fn made_up_worlds_match_the_stored_values() {
    let actual = hash_made_up_worlds();
    let different: Vec<&str> = actual
        .iter()
        .filter(|step| !STORED.contains(step))
        .map(|step| step.0)
        .collect();
    let to_store: String = actual
        .iter()
        .map(|(name, hash)| format!("    (\"{name}\", {hash:#018x}),\n"))
        .collect();
    assert!(
        different.is_empty(),
        "The made-up worlds changed in: {}.\nIf a rule changed on purpose, store:\n{to_store}",
        different.join(", ")
    );
}
