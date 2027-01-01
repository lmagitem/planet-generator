//! Checks the rules that every generated system must follow, whatever its seed.

use planet_generator::prelude::*;
use std::collections::HashSet;
use std::rc::Rc;

/// Seeds of the galaxies in which the systems are looked for.
const SEEDS: [&str; 4] = ["rules-0", "rules-1", "rules-2", "rules-3"];
/// Fewer systems than this wouldn't say much about a rule.
const MINIMUM_SYSTEMS: usize = 2_000;

/// The planet or moon at the given place, if there is one, with its peculiarities.
fn get_body(point: &OrbitalPoint) -> Option<(&CelestialBody, &[CelestialBodySpecialTrait])> {
    let (AstronomicalObject::TelluricBody(body)
    | AstronomicalObject::IcyBody(body)
    | AstronomicalObject::GaseousBody(body)) = &point.object
    else {
        return None;
    };
    let special_traits = match &body.details {
        CelestialBodyDetails::Telluric(details) => &details.special_traits,
        CelestialBodyDetails::Icy(details) => &details.special_traits,
        CelestialBodyDetails::Gaseous(details) => &details.special_traits,
        CelestialBodyDetails::Cloud(_) => return None,
    };
    Some((body, special_traits))
}

/// Calls the given function for each system of a few crowded places.
fn for_each_system(mut check: impl FnMut(&StarSystem)) {
    let mut systems = 0;
    for seed in SEEDS {
        let settings = GenerationSettings {
            seed: Rc::from(seed),
            sector: SectorSettings {
                max_one_system_per_hex: false,
                density_by_hex_instead_of_parsec: false,
                hex_size: (2, 2, 2),
                flat_map: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let universe = Universe::generate(&settings, &mut Diagnostics::default());
        let neighborhood =
            GalacticNeighborhood::generate(universe, &settings, &mut Diagnostics::default());
        let mut galaxy = Galaxy::generate(neighborhood, 0, &settings);
        for x in [0, 37, 111] {
            let hex = galaxy
                .get_hex(SpaceCoordinates::new(x, 0, 0))
                .expect("the place should be in the galaxy");
            for system in hex.contents.iter().take(400) {
                systems += 1;
                check(system);
            }
        }
    }
    assert!(
        systems >= MINIMUM_SYSTEMS,
        "only {systems} systems were checked"
    );
}

/// The steps between orbits go from 1.4 to 2. Near the star, orbits are at least 0.135 AU apart
/// instead, which can bring two of them a bit closer than 1.4.
#[test]
fn orbits_around_a_star_keep_their_distance() {
    for_each_system(|system| {
        for point in &system.all_objects {
            let AstronomicalObject::Star(star) = &point.object else {
                continue;
            };
            for orbits in point.orbits.windows(2) {
                let (inner, outer) = (orbits[0].average_distance, orbits[1].average_distance);
                assert!(
                    outer >= inner * 1.3,
                    "{} has orbits at {inner} and {outer} AU",
                    star.name
                );
            }
        }
    });
}

/// Without a gas giant that formed first, the orbits of a star are spaced out from one near the
/// edge of its outer zone, at 1 / 1.3 of that distance or more.
#[test]
fn planets_can_form_near_the_edge_of_the_outer_zone() {
    let mut stars = 0;
    for_each_system(|system| {
        let mut lone_star = None;
        for point in &system.all_objects {
            if let AstronomicalObject::Star(star) = &point.object {
                let is_only_star = lone_star.replace((star, &point.orbits)).is_none();
                if !is_only_star {
                    return;
                }
            }
            let has_formed_first = get_body(point).is_some_and(|(_, special_traits)| {
                special_traits.contains(&CelestialBodySpecialTrait::ProtoGiant)
            });
            if has_formed_first {
                return;
            }
        }
        let Some((star, orbits)) = lone_star else {
            return;
        };
        let outer_zone = star
            .zones
            .iter()
            .find(|zone| zone.zone_type == ZoneType::OuterZone);
        if let Some(outer_zone) = outer_zone {
            stars += 1;
            let farthest = orbits.last().map_or(0.0, |orbit| orbit.average_distance);
            assert!(
                farthest >= outer_zone.end / 1.31,
                "{} has its farthest orbit at {farthest} AU, but its outer zone ends at {} AU",
                star.name,
                outer_zone.end
            );
        }
    });
    assert!(stars > 0);
}

/// Gas giants stay at least 0.5 AU away from each other. Other planets can be closer to them.
#[test]
fn gas_giants_only_keep_their_distance_from_each_other() {
    let mut giants_close_to_another_planet = 0;
    for_each_system(|system| {
        for point in &system.all_objects {
            let AstronomicalObject::Star(star) = &point.object else {
                continue;
            };
            let mut last_giant: Option<f64> = None;
            let mut last_planet: Option<f64> = None;
            for orbit in &point.orbits {
                let Some(planet) = orbit.id.and_then(|id| system.get_point(id)) else {
                    continue;
                };
                let distance = orbit.average_distance;
                let is_close = |other: Option<f64>| other.is_some_and(|d| distance - d < 0.5);
                match planet.object {
                    AstronomicalObject::GaseousBody(_) => {
                        assert!(
                            !is_close(last_giant),
                            "{} has gas giants at {last_giant:?} and {distance} AU",
                            star.name
                        );
                        // The first gas giant is placed before all other planets, wherever they end up.
                        let is_first_giant = get_body(planet).is_some_and(|(_, traits)| {
                            traits.contains(&CelestialBodySpecialTrait::ProtoGiant)
                        });
                        if is_close(last_planet) && !is_first_giant {
                            giants_close_to_another_planet += 1;
                        }
                        last_giant = Some(distance);
                        last_planet = None;
                    }
                    AstronomicalObject::TelluricBody(_) | AstronomicalObject::IcyBody(_) => {
                        last_planet = Some(distance);
                    }
                    _ => {}
                }
            }
        }
    });
    assert!(giants_close_to_another_planet > 0);
}

/// A negative rotation stands for a world that turns backwards.
#[test]
fn only_retrograde_worlds_turn_backwards() {
    let retrograde =
        CelestialBodySpecialTrait::UnusualRotation(TelluricRotationDifference::Retrograde);
    for_each_system(|system| {
        for point in &system.all_objects {
            let (Some((body, special_traits)), Some(orbit)) = (get_body(point), &point.own_orbit)
            else {
                continue;
            };
            assert_eq!(
                orbit.rotation < 0.0,
                special_traits.contains(&retrograde),
                "{} turns in {} days and is {special_traits:?}",
                body.name,
                orbit.rotation
            );
        }
    });
}

/// An inclination above 90 degrees stands for a body that goes around the other way.
#[test]
fn only_retrograde_orbits_go_backwards() {
    let mut giants_going_backwards = 0;
    for_each_system(|system| {
        for point in &system.all_objects {
            let (Some((body, special_traits)), Some(orbit)) = (get_body(point), &point.own_orbit)
            else {
                continue;
            };
            let goes_backwards = orbit.inclination > 90.0;
            assert_eq!(
                goes_backwards,
                special_traits.contains(&CelestialBodySpecialTrait::RetrogradeOrbit),
                "{} has an inclination of {} degrees and is {special_traits:?}",
                body.name,
                orbit.inclination
            );
            if goes_backwards && matches!(point.object, AstronomicalObject::GaseousBody(_)) {
                giants_going_backwards += 1;
            }
        }
    });
    assert!(giants_going_backwards > 0);
}

/// A planet is as far from the center of the system as its star, plus its distance from that star.
/// The same goes for a moon and its planet.
#[test]
fn distances_from_the_center_of_a_system_add_up() {
    let mut planets_of_a_pair = 0;
    let mut moons = 0;
    for_each_system(|system| {
        for point in &system.all_objects {
            let (Some((body, _)), Some(orbit)) = (get_body(point), &point.own_orbit) else {
                continue;
            };
            let primary = system
                .get_point(orbit.primary_body_id)
                .expect("a body should turn around something in its system");
            let primary_distance = primary
                .own_orbit
                .as_ref()
                .map_or(0.0, |orbit| orbit.average_distance_from_system_center);
            let expected = primary_distance + orbit.average_distance;
            let distance = orbit.average_distance_from_system_center;
            assert!(
                (distance - expected).abs() <= expected * 1e-9,
                "{} is {distance} AU from the center instead of {expected} AU",
                body.name
            );
            if get_body(primary).is_some() {
                moons += 1;
            } else if primary_distance > 0.0 {
                planets_of_a_pair += 1;
            }
        }
    });
    assert!(planets_of_a_pair > 0 && moons > 0);
}

#[test]
fn every_planet_lists_its_moons_and_rings() {
    let mut ice_giants_with_moons = 0;
    for_each_system(|system| {
        for point in &system.all_objects {
            let Some((body, _)) = get_body(point) else {
                continue;
            };
            let mut moons: Vec<_> = system
                .all_objects
                .iter()
                .filter(|other| {
                    let orbit = other.own_orbit.as_ref();
                    orbit.is_some_and(|orbit| orbit.primary_body_id == point.id)
                })
                .map(|moon| Some(moon.id))
                .collect();
            let mut listed: Vec<_> = point.orbits.iter().map(|orbit| orbit.id).collect();
            moons.sort_unstable();
            listed.sort_unstable();
            assert_eq!(listed, moons, "{} lists the wrong moons", body.name);
            if !moons.is_empty() && matches!(point.object, AstronomicalObject::IcyBody(_)) {
                ice_giants_with_moons += 1;
            }
        }
    });
    assert!(ice_giants_with_moons > 0);
}

#[test]
fn every_belt_and_ring_knows_its_orbit() {
    let mut belts = 0;
    let mut rings = 0;
    for_each_system(|system| {
        for point in &system.all_objects {
            let (AstronomicalObject::TelluricDisk(disk)
            | AstronomicalObject::IcyDisk(disk)
            | AstronomicalObject::GaseousDisk(disk)) = &point.object
            else {
                continue;
            };
            assert!(disk.orbit.is_some(), "{} has no orbit", disk.name);
            assert_eq!(disk.orbit, point.own_orbit, "{}", disk.name);
            assert_eq!(disk.orbital_point_id, point.id, "{}", disk.name);
            match disk.details {
                CelestialDiskType::Ring(_) => rings += 1,
                _ => belts += 1,
            }
        }
    });
    assert!(belts > 0 && rings > 0);
}

#[test]
fn every_world_has_a_size_and_a_mass() {
    for_each_system(|system| {
        for point in &system.all_objects {
            let Some((body, _)) = get_body(point) else {
                continue;
            };
            assert!(
                body.radius > 0.0 && body.mass > 0.0 && body.gravity > 0.0,
                "{} has a radius of {} and a mass of {} at {} K",
                body.name,
                body.radius,
                body.mass,
                body.blackbody_temperature
            );
            assert!(body.blackbody_temperature >= 3, "{} is too cold", body.name);
        }
    });
}

#[test]
fn every_name_is_given_once_in_a_system() {
    for_each_system(|system| {
        let mut names = HashSet::new();
        for point in &system.all_objects {
            let name = match &point.object {
                AstronomicalObject::Star(star) => &star.name,
                AstronomicalObject::TelluricBody(body)
                | AstronomicalObject::IcyBody(body)
                | AstronomicalObject::GaseousBody(body) => &body.name,
                AstronomicalObject::TelluricDisk(disk)
                | AstronomicalObject::IcyDisk(disk)
                | AstronomicalObject::GaseousDisk(disk) => &disk.name,
                _ => continue,
            };
            assert!(names.insert(name), "{name} is there twice");
        }
    });
}

#[test]
fn worlds_without_air_list_no_atmosphere() {
    let mut worlds_with_air = 0;
    let mut worlds_without_air = 0;
    for_each_system(|system| {
        for point in &system.all_objects {
            let Some((body, _)) = get_body(point) else {
                continue;
            };
            let CelestialBodyDetails::Telluric(details) = &body.details else {
                continue;
            };
            if details.atmospheric_pressure > 0.0 {
                worlds_with_air += 1;
            } else {
                worlds_without_air += 1;
                assert!(
                    details.atmospheric_composition.is_empty(),
                    "{} has no air, but lists {:?}",
                    body.name,
                    details.atmospheric_composition
                );
            }
        }
    });
    assert!(worlds_with_air > 0 && worlds_without_air > 0);
}
