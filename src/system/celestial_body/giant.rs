use crate::system::celestial_body::moon::types::ParentBodyInfo;
use crate::system::celestial_body::moon::MoonGenerator;
use crate::system::celestial_body::place::BodyPlace;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::{CelestialBodyDetails, CelestialBodySize};
use crate::system::celestial_body::CelestialBody;
use crate::system::contents::utils::{calculate_radius, calculate_surface_gravity};
use crate::system::contents::zones::get_orbit_with_updated_zone;
use crate::system::orbital_point::generator::{
    generate_path, generate_turning, OrbitingBody, Primary,
};
use crate::system::orbital_point::types::{AstronomicalObject, Orbit};
use crate::system::orbital_point::OrbitalPoint;

/// A giant of gas or ice with its orbit and its moons.
pub(crate) struct Giant {
    body: CelestialBody,
    orbit: Orbit,
    moons: Vec<OrbitalPoint>,
}

impl Giant {
    /// Puts the giant on its orbit, where it lists the orbits of its moons.
    pub fn into_point(
        self,
        to_object: fn(CelestialBody) -> AstronomicalObject,
    ) -> (OrbitalPoint, Vec<OrbitalPoint>) {
        let moon_orbits = self.moons.iter().filter_map(|moon| moon.own_orbit.clone());
        let point = OrbitalPoint::new(
            self.body.orbital_point_id,
            Some(self.orbit),
            to_object(self.body),
            moon_orbits.collect(),
        );
        (point, self.moons)
    }
}

/// Generates the orbit, the moons and the rotation of a giant whose mass (in Earth's masses) and density (in g/cm³)
/// are known. `to_details` receives the peculiarities of the way it turns.
pub(crate) fn complete_giant(
    place: &BodyPlace,
    size: CelestialBodySize,
    mass: f64,
    density: f32,
    next_id: &mut u32,
    to_details: impl FnOnce(Vec<CelestialBodySpecialTrait>) -> CelestialBodyDetails,
) -> Giant {
    let &BodyPlace {
        ctx,
        id,
        populated_orbit_index,
        distance,
        blackbody_temperature,
        ..
    } = place;
    let radius = calculate_radius(mass, density as f64);
    let body = OrbitingBody {
        ctx,
        id,
        distance,
        mass,
        radius,
        size,
        is_gas_giant: true,
        blackbody_temperature,
        around: Primary::Star,
    };
    let path = generate_path(&body, place.own_orbit.clone().unwrap_or_default());
    let path = get_orbit_with_updated_zone(path, blackbody_temperature);

    let moons = MoonGenerator::generate_giants_moons(
        ctx,
        &ParentBodyInfo {
            parent_orbit: path.clone(),
            planet_id: id,
            planet_size: size,
            planet_mass: mass,
            planet_density: density,
            planet_radius: radius,
            planet_orbital_period: path.orbital_period,
            blackbody_temperature,
        },
        populated_orbit_index,
        false,
        next_id,
    );

    let mut special_traits = Vec::new();
    let orbit = generate_turning(&body, path, &moons, &mut special_traits);

    Giant {
        body: CelestialBody::new(
            None, // No need to fill it inside the object, a call to update_existing_orbits will be made at the end of the generation
            id,
            place.name(),
            mass,
            radius,
            density,
            calculate_surface_gravity(density, radius),
            blackbody_temperature,
            0,
            size,
            to_details(special_traits),
        ),
        orbit,
        moons,
    }
}
