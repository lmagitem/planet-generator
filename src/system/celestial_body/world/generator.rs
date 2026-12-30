use crate::diagnostics::types::GenerationError;
use crate::life::types::LifeLevel;
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::telluric::TelluricBodyDetails;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodyDetails;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::air::{
    generate_atmospheric_composition, generate_atmospheric_pressure, generate_unusual_elements,
};
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::climate::{
    adjust_blackbody_temperature, check_if_ribbon_world, generate_climate,
};
use crate::system::celestial_body::world::interior::{
    generate_core_heat, generate_magnetic_field, generate_tectonic_activity, generate_volcanism,
    set_as_geoactive_if_extreme,
};
use crate::system::celestial_body::world::types::CelestialBodyCoreHeat;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::MagneticFieldStrength;
use crate::system::celestial_body::world::types::WorldClimateType;
use crate::system::celestial_body::world::types::WorldTemperatureCategory;
use crate::system::celestial_body::world::utils::get_category_from_temperature;
use crate::system::celestial_body::world::water::{
    check_for_volatiles_presence, compute_oceans, compute_subsurface_oceans,
    generate_cryosphere_and_adjust_hydrosphere, generate_hydrosphere, generate_relative_humidity,
    set_as_ocean_if_too_much_water, set_ocean_as_terrestrial_if_too_little_water,
};
use crate::system::celestial_body::world::WorldGenerator;
use crate::system::celestial_body::CelestialBody;
use crate::system::contents::zones::get_orbit_with_updated_zone;
use crate::system::orbital_point::types::AstronomicalObject;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use crate::utils::string::StringUtils;
use std::rc::Rc;

impl WorldGenerator {
    pub(crate) fn bundle_world_first_pass(
        star_name: Rc<str>,
        populated_orbit_index: u32,
        orbital_point_id: u32,
        orbit: Orbit,
        _orbits: Vec<Orbit>,
        size: CelestialBodySize,
        blackbody_temperature: u32,
        density: f32,
        radius: f64,
        mass: f64,
        gravity: f32,
        body_type: TelluricBodyComposition,
        world_type: CelestialBodyWorldType,
        special_traits: Vec<CelestialBodySpecialTrait>,
        moons: &Vec<OrbitalPoint>,
        _is_moon: bool,
    ) -> OrbitalPoint {
        OrbitalPoint::new(
            orbital_point_id,
            Some(orbit),
            AstronomicalObject::TelluricBody(CelestialBody {
                stub: true,
                name: format!(
                    "{}{}",
                    star_name,
                    StringUtils::number_to_lowercase_letter(populated_orbit_index as u8 + 1)
                )
                .into(),
                orbit: None,
                orbital_point_id,
                mass,
                radius,
                density,
                gravity,
                blackbody_temperature,
                tidal_heating: 0,
                size,
                details: CelestialBodyDetails::Telluric(TelluricBodyDetails::new(
                    body_type,
                    world_type,
                    special_traits,
                    CelestialBodyCoreHeat::ActiveCore,
                    MagneticFieldStrength::None,
                    0.0,
                    Vec::new(),
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    WorldTemperatureCategory::Frozen,
                    WorldClimateType::Dead,
                )),
            }),
            moons
                .iter()
                .filter_map(|o| o.own_orbit.clone())
                .collect::<Vec<Orbit>>(),
        )
    }

    pub(crate) fn generate_world(
        ctx: &StarGenContext,
        world: CelestialBody,
        own_orbit: Orbit,
        orbits: Vec<Orbit>,
        moons: &Vec<OrbitalPoint>,
        distance_from_star: f64,
        orbital_point_id: u32,
        tidal_heating: u32,
        is_moon: bool,
    ) -> OrbitalPoint {
        let CelestialBody {
            name,
            orbit,
            mass,
            radius,
            density,
            gravity,
            mut blackbody_temperature,
            size,
            details,
            ..
        } = world;
        let (body_type, mut world_type, mut special_traits) = match details {
            CelestialBodyDetails::Telluric(TelluricBodyDetails {
                body_type,
                world_type,
                special_traits,
                ..
            }) => (body_type, world_type, special_traits),
            other_details => {
                // Unreachable: this generator is only called on telluric bodies. Record
                // the broken invariant and return the body unmodified instead of panicking.
                ctx.system.fail(GenerationError::InternalInvariant(
                    "WorldGenerator::generate_world requires telluric body details",
                ));
                return OrbitalPoint::new(
                    orbital_point_id,
                    Some(own_orbit),
                    AstronomicalObject::TelluricBody(CelestialBody::new(
                        orbit,
                        orbital_point_id,
                        name,
                        mass,
                        radius,
                        density,
                        gravity,
                        blackbody_temperature,
                        tidal_heating,
                        size,
                        other_details,
                    )),
                    orbits,
                );
            }
        };

        let basics = WorldBasics {
            ctx,
            id: orbital_point_id,
            own_orbit: &own_orbit,
            moons,
            distance_from_star,
            size,
            mass,
            density,
            gravity,
            body_type,
            tidal_heating,
            is_moon,
        };
        let is_ribbon_world = check_if_ribbon_world(&special_traits);

        let core_heat = generate_core_heat(&basics, world_type, &special_traits);

        let magnetic_field = generate_magnetic_field(&basics, &special_traits, core_heat);

        let mut hydrosphere =
            generate_hydrosphere(&basics, world_type, &special_traits, magnetic_field);
        world_type = set_as_ocean_if_too_much_water(world_type, hydrosphere);

        let volcanism = generate_volcanism(&basics, world_type, &special_traits, core_heat);

        let tectonics = generate_tectonic_activity(
            &basics,
            world_type,
            &special_traits,
            core_heat,
            hydrosphere,
            volcanism,
        );
        world_type = set_as_geoactive_if_extreme(world_type, volcanism, tectonics);

        let mut atmospheric_pressure =
            generate_atmospheric_pressure(&basics, world_type, volcanism + tectonics, hydrosphere);

        blackbody_temperature = adjust_blackbody_temperature(
            &basics,
            blackbody_temperature,
            world_type,
            hydrosphere,
            atmospheric_pressure,
        );
        let temperature_category = get_category_from_temperature(blackbody_temperature);

        (hydrosphere, atmospheric_pressure) = compute_oceans(
            &basics,
            world_type,
            blackbody_temperature,
            &mut special_traits,
            hydrosphere,
            atmospheric_pressure,
        );
        world_type = set_ocean_as_terrestrial_if_too_little_water(world_type, hydrosphere);

        compute_subsurface_oceans(&basics, world_type, core_heat, &mut special_traits);

        let (
            is_there_surface_water,
            _is_there_underground_water,
            is_there_something_else_than_water,
        ) = check_for_volatiles_presence(&special_traits);

        let ice_over_water;
        let ice_over_land;
        (hydrosphere, ice_over_water, ice_over_land) = generate_cryosphere_and_adjust_hydrosphere(
            &basics,
            world_type,
            is_ribbon_world,
            is_there_something_else_than_water,
            hydrosphere,
            temperature_category,
        );
        let cryosphere = ice_over_water + ice_over_land;
        // Clamped at 0: on worlds whose surface liquid isn't water (ammonia, methane...),
        // the liquid and the water ice are accounted separately and can legitimately
        // exceed 100% together in this model — in that case there is simply no land left.
        let land_area_percentage = (100.0 - hydrosphere - cryosphere).max(0.0);

        let humidity = generate_relative_humidity(
            &basics,
            blackbody_temperature,
            is_there_surface_water,
            is_there_something_else_than_water,
            hydrosphere,
            atmospheric_pressure,
            cryosphere,
            land_area_percentage,
        );

        // TODO: Planetary imbalances
        generate_unusual_elements(
            &basics,
            blackbody_temperature,
            atmospheric_pressure,
            &mut special_traits,
        );

        // TODO: Atmospheric composition
        let atmospheric_composition = generate_atmospheric_composition(
            &basics,
            &special_traits,
            magnetic_field,
            volcanism,
            hydrosphere,
            blackbody_temperature,
            atmospheric_pressure,
        );

        // TODO: Life
        let life_level = {
            // Bonii:
            //
            // Age of system
            // Liquid water (scale with quantity)
            // Yellow/orange/red star
            //
            // Malii:
            //
            // Not moderate zone
            // Not main sequence
            // No oxygen/carbon dioxide/methane in atmosphere
            // No mangetosphere
            // No atmosphere (scale)
            // Carbon system
            // Planet younger than 100 million years old/500 million years old/2 billion years old/4 billion years old
            // Star population II or III
            // Adjacent to belt?
            // Variable/flare star
            // High debris
            // Is gas planet
            LifeLevel::Sentient
        };

        let climate = generate_climate(
            blackbody_temperature,
            world_type,
            is_ribbon_world,
            hydrosphere,
            cryosphere,
            humidity,
            is_moon,
            life_level,
        );

        OrbitalPoint::new(
            orbital_point_id,
            Some(get_orbit_with_updated_zone(
                own_orbit.clone(),
                blackbody_temperature,
            )),
            AstronomicalObject::TelluricBody(CelestialBody::new(
                None, // No need to fill it inside the object, a call to update_existing_orbits will be made at the end of the generation
                orbital_point_id,
                name,
                mass,
                radius,
                density,
                gravity,
                blackbody_temperature,
                tidal_heating,
                size,
                CelestialBodyDetails::Telluric(TelluricBodyDetails::new(
                    if body_type == TelluricBodyComposition::Icy && blackbody_temperature >= 170 {
                        TelluricBodyComposition::Rocky
                    } else {
                        body_type
                    },
                    world_type,
                    special_traits,
                    core_heat,
                    magnetic_field,
                    atmospheric_pressure,
                    atmospheric_composition,
                    hydrosphere,
                    ice_over_water,
                    land_area_percentage,
                    ice_over_land,
                    volcanism,
                    tectonics,
                    humidity,
                    temperature_category,
                    climate,
                )),
            )),
            orbits.clone(),
        )
    }
}
