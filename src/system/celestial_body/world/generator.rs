use crate::diagnostics::types::GenerationError;
use crate::life::types::LifeLevel;
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::telluric::TelluricBodyDetails;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodyDetails;
use crate::system::celestial_body::types::CelestialBodySize;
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
use crate::system::celestial_body::world::utils::has_element_in_normal_amount_or_more;
use crate::system::celestial_body::world::water::{
    check_for_volatiles_presence, compute_oceans, compute_subsurface_oceans,
    generate_cryosphere_and_adjust_hydrosphere, generate_hydrosphere, generate_relative_humidity,
    set_as_ocean_if_too_much_water, set_ocean_as_terrestrial_if_too_little_water,
};
use crate::system::celestial_body::world::WorldGenerator;
use crate::system::celestial_body::CelestialBody;
use crate::system::contents::elements::ChemicalComponent;
use crate::system::contents::elements::ChemicalComponentPresence;
use crate::system::contents::elements::ElementPresenceOccurrence;
use crate::system::contents::elements::MOST_COMMON_ELEMENTS;
use crate::system::contents::zones::get_orbit_with_updated_zone;
use crate::system::orbital_point::types::AstronomicalObject;
use crate::system::orbital_point::types::Orbit;
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use crate::system::star::types::StarLuminosityClass;
use crate::system::star::types::StarMetallicityDifference;
use crate::system::star::types::StarPeculiarity;
use crate::system::star::types::StarSpectralType;
use crate::system::star::types::ZoneType;
use crate::system::types::SystemPeculiarity;
use crate::utils::string::StringUtils;
use seeded_dice_roller::SeededDiceRoller;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::mem::discriminant;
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
        {
            let mut rng = basics.dice("cmp");
            for special_trait in &ctx.star_traits {
                if let StarPeculiarity::UnusualElementPresence(component_and_occurrence) =
                    special_trait
                {
                    let component = component_and_occurrence.0;
                    let roll = rng.roll(
                        6,
                        10,
                        match component_and_occurrence.1 {
                            ElementPresenceOccurrence::Absence => -40,
                            ElementPresenceOccurrence::VeryLow => -30,
                            ElementPresenceOccurrence::Low => -15,
                            ElementPresenceOccurrence::Normal => 0,
                            ElementPresenceOccurrence::High => 15,
                            ElementPresenceOccurrence::VeryHigh => 30,
                            ElementPresenceOccurrence::Omnipresence => 40,
                        },
                    );

                    let new_occurence = if roll <= 3 {
                        ElementPresenceOccurrence::Absence
                    } else if roll <= 13 {
                        ElementPresenceOccurrence::VeryLow
                    } else if roll <= 23 {
                        ElementPresenceOccurrence::Low
                    } else if roll <= 43 {
                        ElementPresenceOccurrence::Normal
                    } else if roll <= 53 {
                        ElementPresenceOccurrence::High
                    } else if roll <= 63 {
                        ElementPresenceOccurrence::VeryHigh
                    } else {
                        ElementPresenceOccurrence::Omnipresence
                    };

                    if new_occurence != ElementPresenceOccurrence::Normal
                        && component
                            .is_chemically_stable(blackbody_temperature, atmospheric_pressure)
                    {
                        special_traits.push(CelestialBodySpecialTrait::UnusualElementPresence((
                            component,
                            new_occurence,
                        )));
                    }
                }
            }
        }

        // TODO: Atmospheric composition
        let atmospheric_composition = {
            // Adjust planet magnetic field with strength of radiation from the star
            let adjusted_magnetic_field = {
                let mut strength = match magnetic_field {
                    MagneticFieldStrength::None => 0,
                    MagneticFieldStrength::Weak => 1,
                    MagneticFieldStrength::Moderate => 3,
                    MagneticFieldStrength::Strong => 6,
                    MagneticFieldStrength::VeryStrong => 8,
                    MagneticFieldStrength::Extreme => 10,
                };
                strength += match own_orbit.zone {
                    ZoneType::Corona => -3,
                    ZoneType::InnerLimit => -2,
                    ZoneType::InnerZone => -1,
                    _ => 0,
                } * match ctx.star_type {
                    StarSpectralType::WR(_) | StarSpectralType::O(_) | StarSpectralType::B(_) => 3,
                    StarSpectralType::A(_) | StarSpectralType::F(_) => 2,
                    _ => 1,
                };

                if strength <= 0 {
                    MagneticFieldStrength::None
                } else if strength <= 1 {
                    MagneticFieldStrength::Weak
                } else if strength <= 3 {
                    MagneticFieldStrength::Moderate
                } else if strength <= 6 {
                    MagneticFieldStrength::Strong
                } else if strength <= 8 {
                    MagneticFieldStrength::VeryStrong
                } else {
                    MagneticFieldStrength::Extreme
                }
            };
            let mut guess_composition: Vec<(ChemicalComponentPresence, ChemicalComponent)> =
                Vec::new();
            let _final_composition: Vec<(f32, ChemicalComponent)> = Vec::new();
            if atmospheric_pressure > 0.0 {
                let mut rng = basics.dice("atcmp");
                let star_type = &ctx.star_type;
                let mut carbon_system = false;
                for special_trait in ctx.system.system_traits {
                    if special_trait == &SystemPeculiarity::CarbonRich {
                        carbon_system = true;
                    }
                }

                if volcanism >= 5.0 {
                    let mut ejected_by_volcanism: Vec<(
                        Vec<(ChemicalComponent, Option<ChemicalComponent>)>,
                        ChemicalComponentPresence,
                    )> = Vec::new();

                    // For a start, if there is an abundance of specific elements in the system, add them if applicable
                    for special_trait in &special_traits {
                        if let CelestialBodySpecialTrait::UnusualElementPresence(
                            component_and_occurrence,
                        ) = special_trait
                        {
                            let component_present = component_and_occurrence.0;
                            let mut add_atmospheric_component = false;
                            let mut presence_modifier = if volcanism <= 30.0 {
                                1
                            } else if volcanism <= 55.0 {
                                2
                            } else if volcanism <= 75.0 {
                                3
                            } else {
                                4
                            };
                            match component_and_occurrence.1 {
                                ElementPresenceOccurrence::High => {
                                    add_atmospheric_component = true;
                                }
                                ElementPresenceOccurrence::VeryHigh => {
                                    add_atmospheric_component = true;
                                    presence_modifier *= 2;
                                }
                                ElementPresenceOccurrence::Omnipresence => {
                                    add_atmospheric_component = true;
                                    presence_modifier *= 3;
                                }
                                _ => (),
                            };
                            if add_atmospheric_component {
                                let presence = if presence_modifier >= 5 {
                                    ChemicalComponentPresence::Dominant
                                } else if presence_modifier >= 4 {
                                    ChemicalComponentPresence::Significant
                                } else if presence_modifier >= 3 {
                                    ChemicalComponentPresence::Notable
                                } else if presence_modifier >= 2 {
                                    ChemicalComponentPresence::Minor
                                } else {
                                    ChemicalComponentPresence::Traces
                                };

                                let mut add_one_of_those_possible_components = None;
                                // If first element is present, the vec of possible elements can be produced.
                                // If there is an optional element in the pair representing the produced element, then the element can only be produced if the optional element is present.
                                let possible_components_produced: Vec<(
                                    ChemicalComponent,
                                    Vec<(ChemicalComponent, Option<ChemicalComponent>)>,
                                )> = vec![
                                    (
                                        ChemicalComponent::Sulfur,
                                        vec![
                                            (ChemicalComponent::SulfurDioxide, None),
                                            (ChemicalComponent::HydrogenSulfide, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Carbon,
                                        vec![
                                            (ChemicalComponent::CarbonDioxide, None),
                                            (ChemicalComponent::Methane, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Oxygen,
                                        vec![
                                            (ChemicalComponent::SulfurDioxide, None),
                                            (ChemicalComponent::CarbonDioxide, None),
                                            (ChemicalComponent::Water, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Iron,
                                        vec![
                                            (ChemicalComponent::IronOxide, None),
                                            (
                                                ChemicalComponent::IronSulfide,
                                                Some(ChemicalComponent::Sulfur),
                                            ),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Silicon,
                                        vec![(ChemicalComponent::SiliconDioxide, None)],
                                    ),
                                    (
                                        ChemicalComponent::Aluminum,
                                        vec![
                                            (ChemicalComponent::AluminiumOxide, None),
                                            (ChemicalComponent::Silicates, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Calcium,
                                        vec![(ChemicalComponent::CalciumOxide, None)],
                                    ),
                                    (
                                        ChemicalComponent::Magnesium,
                                        vec![(ChemicalComponent::MagnesiumOxide, None)],
                                    ),
                                    (
                                        ChemicalComponent::Sodium,
                                        vec![
                                            (ChemicalComponent::SodiumChloride, None),
                                            (ChemicalComponent::SodiumOxide, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Potassium,
                                        vec![
                                            (ChemicalComponent::PotassiumChloride, None),
                                            (ChemicalComponent::PotassiumOxide, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Titanium,
                                        vec![
                                            (ChemicalComponent::TitaniumDioxide, None),
                                            (
                                                ChemicalComponent::TitaniumTetrachloride,
                                                Some(ChemicalComponent::Chlorine),
                                            ),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Phosphorus,
                                        vec![(ChemicalComponent::PhosphorusPentoxide, None)],
                                    ),
                                    (
                                        ChemicalComponent::Manganese,
                                        vec![
                                            (ChemicalComponent::ManganeseDioxide, None),
                                            (ChemicalComponent::ManganeseOxide, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Nickel,
                                        vec![
                                            (ChemicalComponent::NickelOxide, None),
                                            (
                                                ChemicalComponent::NickelSulfide,
                                                Some(ChemicalComponent::Sulfur),
                                            ),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Chromium,
                                        vec![
                                            (ChemicalComponent::ChromiumOxide, None),
                                            (
                                                ChemicalComponent::ChromiumChloride,
                                                Some(ChemicalComponent::Chlorine),
                                            ),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Argon,
                                        vec![(ChemicalComponent::Argon, None)],
                                    ),
                                    (
                                        ChemicalComponent::Helium,
                                        vec![(ChemicalComponent::Helium, None)],
                                    ),
                                    (
                                        ChemicalComponent::Neon,
                                        vec![(ChemicalComponent::Neon, None)],
                                    ),
                                    // Ice Planet Elements
                                    (
                                        ChemicalComponent::Water,
                                        vec![(ChemicalComponent::Water, None)],
                                    ),
                                    (
                                        ChemicalComponent::CarbonDioxide,
                                        vec![(ChemicalComponent::CarbonDioxide, None)],
                                    ),
                                    (
                                        ChemicalComponent::Methane,
                                        vec![
                                            (ChemicalComponent::Methane, None),
                                            (ChemicalComponent::Ethane, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Ammonia,
                                        vec![
                                            (ChemicalComponent::NitricOxide, None),
                                            (ChemicalComponent::NitrogenDioxide, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::CarbonMonoxide,
                                        vec![
                                            (ChemicalComponent::CarbonDioxide, None),
                                            (ChemicalComponent::Methane, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Hydrogen,
                                        vec![
                                            (ChemicalComponent::HydrogenSulfide, None),
                                            (ChemicalComponent::Water, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Nitrogen,
                                        vec![
                                            (ChemicalComponent::NitrogenDioxide, None),
                                            (
                                                ChemicalComponent::NitricAcid,
                                                Some(ChemicalComponent::Water),
                                            ),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::SulfurDioxide,
                                        vec![
                                            (ChemicalComponent::SulfurDioxide, None),
                                            (ChemicalComponent::SulfuricAcid, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::HydrogenSulfide,
                                        vec![
                                            (ChemicalComponent::SulfurDioxide, None),
                                            (ChemicalComponent::SulfuricAcid, None),
                                        ],
                                    ),
                                    (
                                        ChemicalComponent::Methanol,
                                        vec![
                                            (ChemicalComponent::CarbonDioxide, None),
                                            (ChemicalComponent::Water, None),
                                            (ChemicalComponent::Methane, None),
                                            (ChemicalComponent::Methanol, None),
                                        ],
                                    ),
                                ];
                                for component_and_produced in &possible_components_produced {
                                    if component_present == component_and_produced.0 {
                                        add_one_of_those_possible_components =
                                            Some(component_and_produced.1.clone());
                                    }
                                }
                                if add_one_of_those_possible_components.is_none() {
                                    for component_and_produced in &possible_components_produced {
                                        if component_present
                                            .is_related_element(&component_and_produced.0)
                                        {
                                            add_one_of_those_possible_components =
                                                Some(component_and_produced.1.clone());
                                        }
                                    }
                                }

                                if let Some(components) = add_one_of_those_possible_components {
                                    ejected_by_volcanism.push((components, presence));
                                }
                            }
                        }
                    }

                    // Sorting by ChemicalComponentPresence value (biggest ones first)
                    ejected_by_volcanism.sort_by(|a, b| a.1.cmp(&b.1));
                    let presence = ChemicalComponentPresence::Dominant;

                    // Add default compounds ejected by volcanism if the list was empty
                    if ejected_by_volcanism.len() < 1 {
                        if body_type == TelluricBodyComposition::Icy
                            && rng.roll(1, 3, 0) < 3
                            && has_element_in_normal_amount_or_more(
                                &special_traits,
                                ChemicalComponent::Water,
                            )
                        {
                            ejected_by_volcanism
                                .push((vec![(ChemicalComponent::Water, None)], presence));
                        } else if rng.roll(1, 3, 0) < 3
                            && tidal_heating > 3
                            && has_element_in_normal_amount_or_more(
                                &special_traits,
                                ChemicalComponent::Sulfur,
                            )
                        {
                            ejected_by_volcanism.push((
                                vec![
                                    (ChemicalComponent::SulfurDioxide, None),
                                    (ChemicalComponent::HydrogenSulfide, None),
                                ],
                                presence,
                            ));
                        } else if has_element_in_normal_amount_or_more(
                            &special_traits,
                            ChemicalComponent::CarbonDioxide,
                        ) {
                            ejected_by_volcanism
                                .push((vec![(ChemicalComponent::CarbonDioxide, None)], presence));
                        }
                    }

                    for components_and_presence in ejected_by_volcanism {
                        let mut presence = components_and_presence.1;
                        for component_to_add in components_and_presence.0 {
                            // If there is no element presence condition, or the needed element is found
                            if component_to_add.1.map_or(true, |needed| {
                                has_element_in_normal_amount_or_more(&special_traits, needed)
                            }) {
                                Self::add_gas_as(
                                    component_to_add.0,
                                    presence,
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                );
                                // Reduce the presence for the next turn
                                presence = match presence {
                                    ChemicalComponentPresence::Dominant => {
                                        ChemicalComponentPresence::Notable
                                    }
                                    ChemicalComponentPresence::Significant => {
                                        ChemicalComponentPresence::Minor
                                    }
                                    _ => ChemicalComponentPresence::Traces,
                                };
                            }
                        }
                    }
                }

                let modifier = if mass > 1.0 {
                    (mass * 5.0) as i32
                } else if mass != 0.0 {
                    -(1.0 / mass) as i32
                } else {
                    0
                };
                let roll = rng.roll(1, 100, modifier);

                let mut add_other_flavor_components = false;
                if carbon_system {
                    if roll <= 10 {
                        // Negligible
                    } else if roll <= 11 {
                        // Carbon dioxide with oxygen
                        Self::add_gas_carbon_dioxide_and_oxygen(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 12 {
                        // Carbon dioxide
                        Self::add_gas_carbon_dioxide(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 15 {
                        if (discriminant(star_type) == discriminant(&StarSpectralType::M(0))
                            || discriminant(star_type) == discriminant(&StarSpectralType::L(0))
                            || discriminant(star_type) == discriminant(&StarSpectralType::T(0))
                            || discriminant(star_type) == discriminant(&StarSpectralType::Y(0)))
                            && rng.roll(1, 3, 0) != 3
                        {
                            // Methane and oxygen
                            Self::add_gas_methane_and_oxygen(
                                blackbody_temperature,
                                atmospheric_pressure,
                                adjusted_magnetic_field,
                                &mut guess_composition,
                                &mut rng,
                                &mut add_other_flavor_components,
                            );
                        } else {
                            // Carbon dioxide and nitrogen
                            Self::add_gas_carbon_dioxide_and_nitrogen(
                                blackbody_temperature,
                                atmospheric_pressure,
                                adjusted_magnetic_field,
                                &mut guess_composition,
                                &mut rng,
                                &mut add_other_flavor_components,
                            );
                        }
                    } else if roll <= 16 {
                        if (discriminant(star_type) == discriminant(&StarSpectralType::M(0))
                            || discriminant(star_type) == discriminant(&StarSpectralType::L(0))
                            || discriminant(star_type) == discriminant(&StarSpectralType::T(0))
                            || discriminant(star_type) == discriminant(&StarSpectralType::Y(0)))
                            && rng.roll(1, 3, 0) != 3
                        {
                            // Methane and oxygen
                            Self::add_gas_methane_and_oxygen(
                                blackbody_temperature,
                                atmospheric_pressure,
                                adjusted_magnetic_field,
                                &mut guess_composition,
                                &mut rng,
                                &mut add_other_flavor_components,
                            );
                        } else {
                            // Carbon dioxide, water and nitrogen
                            Self::add_gas_carbon_dioxide_and_water_and_nitrogen(
                                blackbody_temperature,
                                atmospheric_pressure,
                                adjusted_magnetic_field,
                                &mut guess_composition,
                                &mut rng,
                                &mut add_other_flavor_components,
                            );
                        }
                    } else if roll <= 17 {
                        // Water with oxygen
                        Self::add_gas_water_and_oxygen(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 18 {
                        // Water, carbon dioxide, nitrogen
                        Self::add_gas_water_and_carbon_dioxide_and_nitrogen(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 19 {
                        // Nitrogen with water
                        Self::add_gas_nitrogen_and_water(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 39 {
                        // Nitrogen
                        Self::add_gas_nitrogen(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 59 {
                        // Nitrogen with carbon monoxide
                        Self::add_gas_nitrogen_and_carbon_monoxide(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 79 {
                        // Carbon monoxide
                        Self::add_gas_carbon_monoxide(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 84 {
                        // Neon
                        Self::add_gas_neon(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else if roll <= 94 {
                        // Helium
                        Self::add_gas_helium(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            &mut rng,
                            &mut add_other_flavor_components,
                        );
                    } else {
                        // Hydrogen and helium
                        Self::add_gas_hydrogen_and_helium(
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                            rng,
                            &mut add_other_flavor_components,
                        );
                    }
                } else {
                    match body_type {
                        TelluricBodyComposition::Metallic => {
                            if roll <= 4 {
                                // Negligible
                            } else if roll <= 14 {
                                // Carbon dioxide with oxygen
                                Self::add_gas_carbon_dioxide_and_oxygen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 39 {
                                // Carbon dioxide
                                Self::add_gas_carbon_dioxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 59 {
                                if (discriminant(star_type)
                                    == discriminant(&StarSpectralType::M(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::L(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::T(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::Y(0)))
                                    && rng.roll(1, 2, 0) != 2
                                {
                                    // Methane and oxygen
                                    Self::add_gas_methane_and_oxygen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                } else {
                                    // Carbon dioxide and nitrogen
                                    Self::add_gas_carbon_dioxide_and_nitrogen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                }
                            } else if roll <= 62 {
                                if (discriminant(star_type)
                                    == discriminant(&StarSpectralType::M(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::L(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::T(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::Y(0)))
                                    && rng.roll(1, 2, 0) != 2
                                {
                                    // Methane and oxygen
                                    Self::add_gas_methane_and_oxygen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                } else {
                                    // Carbon dioxide, water and nitrogen
                                    Self::add_gas_carbon_dioxide_and_water_and_nitrogen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                }
                            } else if roll <= 63 {
                                // Water with oxygen
                                Self::add_gas_water_and_oxygen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 64 {
                                // Water, carbon dioxide, nitrogen
                                Self::add_gas_water_and_carbon_dioxide_and_nitrogen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 69 {
                                // Nitrogen with water
                                Self::add_gas_nitrogen_and_water(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 89 {
                                // Nitrogen
                                Self::add_gas_nitrogen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 92 {
                                // Nitrogen with carbon monoxide
                                Self::add_gas_nitrogen_and_carbon_monoxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 94 {
                                // Carbon monoxide
                                Self::add_gas_carbon_monoxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 95 {
                                // Neon
                                Self::add_gas_neon(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 99 {
                                // Helium
                                Self::add_gas_helium(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else {
                                // Hydrogen and helium
                                Self::add_gas_hydrogen_and_helium(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    rng,
                                    &mut add_other_flavor_components,
                                );
                            }
                        }
                        TelluricBodyComposition::Rocky => {
                            if roll <= 9 {
                                // Negligible
                            } else if roll <= 14 {
                                // Carbon dioxide with oxygen
                                Self::add_gas_carbon_dioxide_and_oxygen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 44 {
                                // Carbon dioxide
                                Self::add_gas_carbon_dioxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 54 {
                                if (discriminant(star_type)
                                    == discriminant(&StarSpectralType::M(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::L(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::T(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::Y(0)))
                                    && rng.roll(1, 2, 0) != 2
                                {
                                    // Methane and oxygen
                                    Self::add_gas_methane_and_oxygen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                } else {
                                    // Carbon dioxide and nitrogen
                                    Self::add_gas_carbon_dioxide_and_nitrogen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                }
                            } else if roll <= 59 {
                                if (discriminant(star_type)
                                    == discriminant(&StarSpectralType::M(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::L(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::T(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::Y(0)))
                                    && rng.roll(1, 2, 0) != 2
                                {
                                    // Methane and oxygen
                                    Self::add_gas_methane_and_oxygen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                } else {
                                    // Carbon dioxide, water and nitrogen
                                    Self::add_gas_carbon_dioxide_and_water_and_nitrogen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                }
                            } else if roll <= 64 {
                                // Water with oxygen
                                Self::add_gas_water_and_oxygen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 69 {
                                // Water, carbon dioxide, nitrogen
                                Self::add_gas_water_and_carbon_dioxide_and_nitrogen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 74 {
                                // Nitrogen with water
                                Self::add_gas_nitrogen_and_water(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 84 {
                                // Nitrogen
                                Self::add_gas_nitrogen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 87 {
                                // Nitrogen with carbon monoxide
                                Self::add_gas_nitrogen_and_carbon_monoxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 89 {
                                // Carbon monoxide
                                Self::add_gas_carbon_monoxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 90 {
                                // Neon
                                Self::add_gas_neon(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 94 {
                                // Helium
                                Self::add_gas_helium(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else {
                                // Hydrogen and helium
                                Self::add_gas_hydrogen_and_helium(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    rng,
                                    &mut add_other_flavor_components,
                                );
                            }
                        }
                        TelluricBodyComposition::Icy => {
                            if roll <= 1 {
                                // Negligible
                            } else if roll <= 5 {
                                // Carbon dioxide with oxygen
                                Self::add_gas_carbon_dioxide_and_oxygen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 9 {
                                // Carbon dioxide
                                Self::add_gas_carbon_dioxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 14 {
                                if (discriminant(star_type)
                                    == discriminant(&StarSpectralType::M(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::L(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::T(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::Y(0)))
                                    && rng.roll(1, 2, 0) != 2
                                {
                                    // Methane and oxygen
                                    Self::add_gas_methane_and_oxygen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                } else {
                                    // Carbon dioxide and nitrogen
                                    Self::add_gas_carbon_dioxide_and_nitrogen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                }
                            } else if roll <= 19 {
                                if (discriminant(star_type)
                                    == discriminant(&StarSpectralType::M(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::L(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::T(0))
                                    || discriminant(star_type)
                                        == discriminant(&StarSpectralType::Y(0)))
                                    && rng.roll(1, 2, 0) != 2
                                {
                                    // Methane and oxygen
                                    Self::add_gas_methane_and_oxygen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                } else {
                                    // Carbon dioxide, water and nitrogen
                                    Self::add_gas_carbon_dioxide_and_water_and_nitrogen(
                                        blackbody_temperature,
                                        atmospheric_pressure,
                                        adjusted_magnetic_field,
                                        &mut guess_composition,
                                        &mut rng,
                                        &mut add_other_flavor_components,
                                    );
                                }
                            } else if roll <= 29 {
                                // Water with oxygen
                                Self::add_gas_water_and_oxygen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 39 {
                                // Water, carbon dioxide, nitrogen
                                Self::add_gas_water_and_carbon_dioxide_and_nitrogen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 49 {
                                // Nitrogen with water
                                Self::add_gas_nitrogen_and_water(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 64 {
                                // Nitrogen
                                Self::add_gas_nitrogen(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 72 {
                                // Nitrogen with carbon monoxide
                                Self::add_gas_nitrogen_and_carbon_monoxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 80 {
                                // Carbon monoxide
                                Self::add_gas_carbon_monoxide(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 85 {
                                // Neon
                                Self::add_gas_neon(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else if roll <= 89 {
                                // Helium
                                Self::add_gas_helium(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    &mut rng,
                                    &mut add_other_flavor_components,
                                );
                            } else {
                                // Hydrogen and helium
                                Self::add_gas_hydrogen_and_helium(
                                    blackbody_temperature,
                                    atmospheric_pressure,
                                    adjusted_magnetic_field,
                                    &mut guess_composition,
                                    rng,
                                    &mut add_other_flavor_components,
                                );
                            }
                        }
                    }
                }

                // Flavor components
                if add_other_flavor_components {
                    let mut rng = basics.dice("atcmp_flavor");
                    let number_of_elements = rng.roll(1, 3, 0);
                    for _number_of_element in 0..number_of_elements {
                        let picked_element = MOST_COMMON_ELEMENTS
                            [rng.roll(1, MOST_COMMON_ELEMENTS.len() as u32, -1) as usize];
                        let picked_presence = {
                            let result = rng.roll(1, 2, 0);
                            match result {
                                1 => ChemicalComponentPresence::Minor,
                                _ => ChemicalComponentPresence::Traces,
                            }
                        };
                        Self::add_gas_as(
                            picked_element,
                            picked_presence,
                            blackbody_temperature,
                            atmospheric_pressure,
                            adjusted_magnetic_field,
                            &mut guess_composition,
                        );
                    }
                }
            }

            // The liquid of oceans and lakes evaporates into the atmosphere, if the world has one
            let mut surface_volatiles: Vec<(ChemicalComponent, f32)> = Vec::new();
            for special_trait in special_traits.clone() {
                if let CelestialBodySpecialTrait::Oceans(peculiar_component)
                | CelestialBodySpecialTrait::Lakes(peculiar_component)
                | CelestialBodySpecialTrait::SubSurfaceOceans(peculiar_component) = special_trait
                {
                    match special_trait {
                        CelestialBodySpecialTrait::SubSurfaceOceans(_) => {
                            surface_volatiles.push((peculiar_component, 10.0));
                        }
                        CelestialBodySpecialTrait::Oceans(_)
                        | CelestialBodySpecialTrait::Lakes(_) => {
                            surface_volatiles.push((peculiar_component, hydrosphere));
                        }
                        _ => {}
                    }
                }
            }
            if atmospheric_pressure <= 0.0 {
                surface_volatiles.clear();
            }
            surface_volatiles.iter().for_each(|entry| {
                Self::add_gas_as(
                    entry.0,
                    if entry.1 < 50.0 {
                        ChemicalComponentPresence::Traces
                    } else {
                        ChemicalComponentPresence::Minor
                    },
                    blackbody_temperature,
                    atmospheric_pressure,
                    magnetic_field,
                    &mut guess_composition,
                );
                guess_composition.push((ChemicalComponentPresence::Traces, entry.0));
            });

            // TODO: If ice, might add the components into shallow atmospheres from sublimation

            // Consolidate duplicate entries
            let mut counts: HashMap<ChemicalComponent, usize> = HashMap::new();
            // Iterate over components to find the counts of each ChemicalComponent
            for &(_, component) in &guess_composition {
                *counts.entry(component).or_insert(0) += 1;
            }

            // Iterate over the counts and increase the presence for duplicates
            let mut index = 0;
            while index < guess_composition.len() {
                let (_presence, component) = guess_composition[index];

                if let Some(&count) = counts.get(&component) {
                    if count > 1 {
                        // Increase the presence and remove the duplicate
                        if let Some(already_present) =
                            guess_composition.iter().position(|e| e.1 == component)
                        {
                            if already_present != index {
                                let updated_presence = match guess_composition[already_present].0 {
                                    ChemicalComponentPresence::Traces => {
                                        ChemicalComponentPresence::Minor
                                    }
                                    ChemicalComponentPresence::Minor => {
                                        ChemicalComponentPresence::Notable
                                    }
                                    ChemicalComponentPresence::Notable => {
                                        ChemicalComponentPresence::Significant
                                    }
                                    _ => ChemicalComponentPresence::Dominant,
                                };

                                guess_composition[already_present] = (updated_presence, component);
                                guess_composition.remove(index);
                                // Reduce index since we removed an element
                                if index > 0 {
                                    index -= 1;
                                }
                                continue;
                            }
                        }
                    }
                }

                index += 1;
            }

            let mut rng = basics.dice("atcmp_perct");

            guess_composition.sort_by(|a, b| a.0.cmp(&b.0));
            let mut rolled_composition: Vec<(f32, ChemicalComponent)> = vec![];

            guess_composition.iter().for_each(|composition| {
                let percentage = match composition.0 {
                    ChemicalComponentPresence::Dominant => rng.roll(1, 3010, 4000) as f32 / 100.0,
                    ChemicalComponentPresence::Significant => {
                        rng.roll(1, 2010, 1000) as f32 / 100.0
                    }
                    ChemicalComponentPresence::Notable => rng.roll(1, 910, 100) as f32 / 100.0,
                    ChemicalComponentPresence::Minor => rng.roll(1, 100, 10) as f32 / 100.0,
                    ChemicalComponentPresence::Traces => rng.roll(1, 15, 0) as f32 / 100.0,
                };

                rolled_composition.push((percentage, composition.1));
            });

            // Calculate the total rolled percentage sum
            let total_sum: f32 = rolled_composition.iter().map(|(p, _)| *p).sum();

            // Scale percentages to make the total sum 100.0
            let scaling_factor = 99.99 / total_sum;

            let mut final_composition: Vec<(f32, ChemicalComponent)> = rolled_composition
                .iter()
                .map(|(p, component)| (p * scaling_factor, *component))
                .collect();

            // Sort by descending percentage
            final_composition.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));

            final_composition
        };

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

    fn add_gas_methane_and_oxygen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Methane,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Oxygen,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 4 && roll <= 7 {
            Self::add_gas_as(
                ChemicalComponent::Water,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 8 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Water,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
            Self::add_gas_as(
                ChemicalComponent::Ammonia,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_carbon_dioxide_and_oxygen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::CarbonDioxide,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Oxygen,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll <= 2 {
            Self::add_gas_as(
                ChemicalComponent::SulfurDioxide,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_carbon_dioxide(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::CarbonDioxide,
            ChemicalComponentPresence::Dominant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll <= 4 {
            Self::add_gas_as(
                ChemicalComponent::SulfurDioxide,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_carbon_dioxide_and_nitrogen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::CarbonDioxide,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Nitrogen,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 8 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Methane,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_carbon_dioxide_and_water_and_nitrogen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::CarbonDioxide,
            if rng.roll(1, 4, 0) == 1 {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Water,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Nitrogen,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 5 && roll <= 6 {
            Self::add_gas_as(
                ChemicalComponent::Methane,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 7 && roll <= 8 {
            Self::add_gas_as(
                ChemicalComponent::Ammonia,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll == 9 {
            Self::add_gas_as(
                ChemicalComponent::Methane,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
            Self::add_gas_as(
                ChemicalComponent::Ammonia,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_water_and_oxygen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Water,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Oxygen,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 7 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Nitrogen,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_water_and_carbon_dioxide_and_nitrogen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Water,
            if rng.roll(1, 4, 0) == 1 {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::CarbonDioxide,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Nitrogen,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 8 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Methane,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_nitrogen_and_water(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Nitrogen,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Water,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 7 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Ammonia,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_nitrogen(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Nitrogen,
            ChemicalComponentPresence::Dominant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 4 && roll <= 7 {
            Self::add_gas_as(
                ChemicalComponent::Water,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 8 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Water,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
            Self::add_gas_as(
                ChemicalComponent::Ammonia,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_nitrogen_and_carbon_monoxide(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Nitrogen,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::CarbonMonoxide,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 8 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Methane,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_carbon_monoxide(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::CarbonMonoxide,
            ChemicalComponentPresence::Dominant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 8 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Methane,
                ChemicalComponentPresence::Minor,
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_neon(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Neon,
            ChemicalComponentPresence::Dominant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 2 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Helium,
                if rng.gen_bool() {
                    ChemicalComponentPresence::Notable
                } else {
                    ChemicalComponentPresence::Significant
                },
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
            Self::add_gas_as(
                ChemicalComponent::Hydrogen,
                if rng.gen_bool() {
                    ChemicalComponentPresence::Notable
                } else {
                    ChemicalComponentPresence::Significant
                },
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_helium(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        rng: &mut SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Helium,
            ChemicalComponentPresence::Dominant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        let roll = rng.roll(1, 10, 0);
        if roll >= 2 && roll <= 9 {
            Self::add_gas_as(
                ChemicalComponent::Hydrogen,
                if rng.gen_bool() {
                    ChemicalComponentPresence::Notable
                } else {
                    ChemicalComponentPresence::Significant
                },
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
                &mut composition,
            );
        } else if roll >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_hydrogen_and_helium(
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        mut composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
        mut rng: SeededDiceRoller,
        add_other: &mut bool,
    ) {
        Self::add_gas_as(
            ChemicalComponent::Hydrogen,
            if rng.gen_bool() {
                ChemicalComponentPresence::Dominant
            } else {
                ChemicalComponentPresence::Significant
            },
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );
        Self::add_gas_as(
            ChemicalComponent::Helium,
            ChemicalComponentPresence::Significant,
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
            &mut composition,
        );

        if rng.roll(1, 10, 0) >= 10 {
            *add_other = true;
        }
    }

    fn add_gas_as(
        gas: ChemicalComponent,
        presence: ChemicalComponentPresence,
        blackbody_temperature: u32,
        atmospheric_pressure: f32,
        magnetic_field: MagneticFieldStrength,
        composition: &mut Vec<(ChemicalComponentPresence, ChemicalComponent)>,
    ) {
        let presence = if let Some(existing_index) = composition.iter().position(|c| c.1 == gas) {
            // If entry already exists, increase its presence
            match composition.remove(existing_index).0 {
                ChemicalComponentPresence::Traces => ChemicalComponentPresence::Minor,
                ChemicalComponentPresence::Minor => ChemicalComponentPresence::Notable,
                ChemicalComponentPresence::Notable => ChemicalComponentPresence::Significant,
                _ => ChemicalComponentPresence::Dominant,
            }
        } else if presence == ChemicalComponentPresence::Dominant
            && composition
                .iter()
                .find(|c| c.0 == ChemicalComponentPresence::Dominant)
                .is_some()
        {
            // Otherwise if there is already a dominant element, downgrade the presence level
            ChemicalComponentPresence::Significant
        } else {
            presence
        };

        if gas.can_be_retained_as_atmospheric_gas(
            blackbody_temperature,
            atmospheric_pressure,
            magnetic_field,
        ) {
            // If the element itself can exist as gas, add it
            composition.push((presence, gas));
        } else if gas.dissociation_products().iter().any(|c| {
            c.can_be_retained_as_atmospheric_gas(
                blackbody_temperature,
                atmospheric_pressure,
                magnetic_field,
            )
        }) {
            // Otherwise if its byproducts can exist as gas, add them
            let new_presence = match presence {
                ChemicalComponentPresence::Dominant => ChemicalComponentPresence::Notable,
                ChemicalComponentPresence::Significant => ChemicalComponentPresence::Minor,
                _ => ChemicalComponentPresence::Traces,
            };
            for new_gas in gas.dissociation_products() {
                Self::add_gas_as(
                    new_gas,
                    new_presence,
                    blackbody_temperature,
                    atmospheric_pressure,
                    magnetic_field,
                    composition,
                );
            }
        }
    }
}

fn generate_atmospheric_pressure(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    volcanism_and_tectonics: f32,
    hydrosphere: f32,
) -> f32 {
    let &WorldBasics {
        ctx,
        own_orbit,
        size,
        mass,
        body_type,
        is_moon,
        ..
    } = basics;
    let star_age = ctx.star_age;
    let mut atmospheric_mass_modifier = 0;
    atmospheric_mass_modifier += if own_orbit.average_distance <= 0.2 {
        -2
    } else if own_orbit.average_distance <= 2.0 {
        -1
    } else {
        0
    };
    atmospheric_mass_modifier += if mass >= 20.0 {
        5
    } else if mass >= 10.0 {
        4
    } else if mass >= 6.0 {
        3
    } else if mass >= 3.0 {
        2
    } else if mass >= 1.0 {
        1
    } else if mass < 0.1 {
        -1
    } else {
        0
    };
    atmospheric_mass_modifier += if star_age <= 0.1 {
        1
    } else if star_age >= 10.0 {
        -2
    } else if star_age >= 5.0 {
        -1
    } else {
        0
    };
    atmospheric_mass_modifier += if body_type == TelluricBodyComposition::Icy {
        2
    } else {
        0
    };
    atmospheric_mass_modifier += if size == CelestialBodySize::Tiny {
        -4
    } else if size == CelestialBodySize::Small {
        -2
    } else {
        0
    };
    atmospheric_mass_modifier += if volcanism_and_tectonics < 10.0 {
        -1
    } else if volcanism_and_tectonics < 20.0 {
        0
    } else if volcanism_and_tectonics < 50.0 {
        1
    } else if volcanism_and_tectonics < 100.0 {
        2
    } else {
        5
    };
    atmospheric_mass_modifier += match ctx.star_type {
        StarSpectralType::WR(_) => -5,
        StarSpectralType::O(_) => -4,
        StarSpectralType::B(_) => -3,
        _ => 0,
    };
    atmospheric_mass_modifier += match ctx.star_class {
        StarLuminosityClass::O => -5,
        StarLuminosityClass::Ia => -5,
        StarLuminosityClass::Ib => -5,
        StarLuminosityClass::II => -4,
        StarLuminosityClass::III => -3,
        StarLuminosityClass::XNS => -5,
        _ => 0,
    };
    atmospheric_mass_modifier += if world_type == CelestialBodyWorldType::Chthonian {
        -5
    } else {
        0
    };
    atmospheric_mass_modifier += if is_moon { -2 } else { 0 };
    // The peculiarities of a star add up. However low the modifier gets, the roll below stays inside
    // the table.
    for peculiarity in &ctx.star_traits {
        atmospheric_mass_modifier +=
            if let StarPeculiarity::UnusualMetallicity(metallicity_difference) = peculiarity {
                if discriminant(metallicity_difference)
                    == discriminant(&StarMetallicityDifference::MuchHigher)
                {
                    2
                } else if discriminant(metallicity_difference)
                    == discriminant(&StarMetallicityDifference::Higher)
                {
                    1
                } else if discriminant(metallicity_difference)
                    == discriminant(&StarMetallicityDifference::Lower)
                {
                    -1
                } else {
                    -2
                }
            } else if discriminant(peculiarity)
                == discriminant(&StarPeculiarity::ExcessiveRadiation)
                || discriminant(peculiarity) == discriminant(&StarPeculiarity::PowerfulStellarWinds)
                || discriminant(peculiarity) == discriminant(&StarPeculiarity::StrongMagneticField)
            {
                -2
            } else {
                0
            };
    }
    let mut rng = basics.dice("atmo");
    let mut atmospheric_pressure = if size == CelestialBodySize::Puny {
        0.0
    } else if hydrosphere > 0.1 && world_type != CelestialBodyWorldType::Greenhouse {
        -1.0
    } else {
        match world_type {
            CelestialBodyWorldType::Ice
            | CelestialBodyWorldType::DirtySnowball
            | CelestialBodyWorldType::GeoActive => {
                if size == CelestialBodySize::Tiny && volcanism_and_tectonics < 10.0 {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Rock => {
                if (size == CelestialBodySize::Tiny || size == CelestialBodySize::Small)
                    && volcanism_and_tectonics < 10.0
                {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Hadean => {
                if (size == CelestialBodySize::Tiny
                    || size == CelestialBodySize::Small
                    || size == CelestialBodySize::Standard)
                    && volcanism_and_tectonics < 10.0
                {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Chthonian => {
                if volcanism_and_tectonics < 10.0 {
                    0.0
                } else {
                    -1.0
                }
            }
            CelestialBodyWorldType::Greenhouse => rng.gen_range(1.5..300.0),
            _ => -1.0,
        }
    };
    if atmospheric_pressure < 0.0 {
        let random_pressure_table = [
            (0.0, 0.01),
            (0.0, 0.01),
            (0.01, 0.5),
            (0.01, 0.5),
            (0.01, 0.5),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.8, 1.2),
            (0.8, 1.2),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.5, 10.0),
            (1.5, 10.0),
            (10.0, 300.0),
        ];
        let generic_pressure_table = [
            (0.01, 0.5),
            (0.01, 0.5),
            (0.01, 0.5),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.5, 10.0),
            (1.5, 10.0),
        ];
        let terrestrial_pressure_table = [
            (0.5, 0.8),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.5, 0.8),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (0.8, 1.2),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
            (1.2, 1.5),
        ];
        let atmospheric_pressure_bracket: (f32, f32) = (match world_type {
            CelestialBodyWorldType::GeoActive | CelestialBodyWorldType::Ammonia => {
                generic_pressure_table
            }
            CelestialBodyWorldType::Ocean | CelestialBodyWorldType::Terrestrial => {
                terrestrial_pressure_table
            }
            _ => random_pressure_table,
        })[rng.roll(1, 10, atmospheric_mass_modifier).min(14).max(0) as usize];
        atmospheric_pressure =
            rng.gen_range(atmospheric_pressure_bracket.0..atmospheric_pressure_bracket.1);
    }
    atmospheric_pressure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::celestial_body::world::basics::with_ordinary_world;

    #[test]
    fn each_peculiarity_of_a_star_strips_away_some_air() {
        let pressure = |star_traits| {
            with_ordinary_world(star_traits, |basics| {
                let heavy_world = WorldBasics {
                    mass: 25.0,
                    body_type: TelluricBodyComposition::Icy,
                    ..*basics
                };
                let (volcanism_and_tectonics, hydrosphere) = (150.0, 0.0);
                generate_atmospheric_pressure(
                    &heavy_world,
                    CelestialBodyWorldType::Terrestrial,
                    volcanism_and_tectonics,
                    hydrosphere,
                )
            })
        };

        // A heavy, icy world with this much volcanism has the thickest air a terrestrial world can
        // have, whatever it rolls.
        let around_a_quiet_star = pressure(Vec::new());
        assert!(
            (1.2..1.5).contains(&around_a_quiet_star),
            "{around_a_quiet_star}"
        );

        // One peculiarity takes 2 off the roll. Eleven of them always give the thinnest air.
        let around_a_violent_star = pressure(vec![StarPeculiarity::ExcessiveRadiation; 11]);
        assert!(
            (0.5..0.8).contains(&around_a_violent_star),
            "{around_a_violent_star}"
        );
    }

    #[test]
    fn methane_rarely_comes_with_ammonia() {
        let mut rng = SeededDiceRoller::new("methane-and-ammonia", "air");
        let airs_with_both = (0..1000)
            .filter(|_| {
                let mut composition = Vec::new();
                WorldGenerator::add_gas_carbon_dioxide_and_water_and_nitrogen(
                    300,
                    1.0,
                    MagneticFieldStrength::VeryStrong,
                    &mut composition,
                    &mut rng,
                    &mut false,
                );
                [ChemicalComponent::Methane, ChemicalComponent::Ammonia]
                    .iter()
                    .all(|gas| composition.iter().any(|(_, present)| present == gas))
            })
            .count();

        // One roll out of ten gives both.
        assert!((50..150).contains(&airs_with_both), "{airs_with_both}");
    }
}
