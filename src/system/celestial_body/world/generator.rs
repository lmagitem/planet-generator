use crate::diagnostics::types::GenerationError;
use crate::life::types::LifeLevel;
use crate::system::celestial_body::moon::generator::get_major_moons;
use crate::system::celestial_body::telluric::types::TelluricBodyComposition;
use crate::system::celestial_body::telluric::TelluricBodyDetails;
use crate::system::celestial_body::traits::types::TelluricCoreDifference;
use crate::system::celestial_body::traits::types::TelluricGeologicActivity;
use crate::system::celestial_body::traits::types::TelluricMagneticFieldDifference;
use crate::system::celestial_body::traits::types::TelluricVolatileDensityDifference;
use crate::system::celestial_body::traits::types::TideLockTarget;
use crate::system::celestial_body::traits::CelestialBodySpecialTrait;
use crate::system::celestial_body::types::CelestialBodyDetails;
use crate::system::celestial_body::types::CelestialBodySize;
use crate::system::celestial_body::world::basics::WorldBasics;
use crate::system::celestial_body::world::types::CelestialBodyCoreHeat;
use crate::system::celestial_body::world::types::CelestialBodyWorldType;
use crate::system::celestial_body::world::types::MagneticFieldStrength;
use crate::system::celestial_body::world::types::WorldClimateType;
use crate::system::celestial_body::world::types::WorldTemperatureCategory;
use crate::system::celestial_body::world::utils::{
    get_category_from_temperature, has_element_in_normal_amount_or_more,
};
use crate::system::celestial_body::world::WorldGenerator;
use crate::system::celestial_body::CelestialBody;
use crate::system::contents::elements::liquid_majority_composition_likelihood;
use crate::system::contents::elements::ChemicalComponent;
use crate::system::contents::elements::ChemicalComponentPresence;
use crate::system::contents::elements::ElementPresenceOccurrence;
use crate::system::contents::elements::MOST_COMMON_ELEMENTS;
use crate::system::contents::utils::SPACE_TEMPERATURE;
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
use seeded_dice_roller::{
    CopyableRollToProcess, CopyableWeightedResult, PreparedRoll, RollMethod, SeededDiceRoller,
};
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

fn set_as_geoactive_if_extreme(
    world_type: CelestialBodyWorldType,
    volcanism: f32,
    tectonics: f32,
) -> CelestialBodyWorldType {
    if world_type != CelestialBodyWorldType::Ocean
        && world_type != CelestialBodyWorldType::Terrestrial
        && world_type != CelestialBodyWorldType::ProtoWorld
        && (volcanism > 55.0 || tectonics > 55.0)
    {
        CelestialBodyWorldType::GeoActive
    } else {
        world_type
    }
}

fn generate_climate(
    blackbody_temperature: u32,
    world_type: CelestialBodyWorldType,
    is_ribbon_world: bool,
    hydrosphere: f32,
    cryosphere: f32,
    humidity: f32,
    is_moon: bool,
    life_level: LifeLevel,
) -> WorldClimateType {
    let mut climate = None;

    if world_type != CelestialBodyWorldType::Terrestrial
        && world_type != CelestialBodyWorldType::Ocean
    {
        climate = Some(WorldClimateType::Dead)
    }

    if climate.is_none() {
        if is_ribbon_world && !is_moon {
            climate = Some(WorldClimateType::Ribbon);
        }
    }

    if climate.is_none() {
        let humidity_rating = if humidity < 35.0 {
            0 // Low
        } else if humidity < 75.0 {
            2 // Moderate
        } else {
            3 // High
        };
        let hydrosphere_rating = if hydrosphere < 35.0 {
            0 // Low
        } else if hydrosphere < 50.0 {
            1 // Moderate-
        } else if hydrosphere < 75.0 {
            2 // Moderate+
        } else if hydrosphere < 90.0 {
            3 // High
        } else {
            4 // Ocean
        };
        let cryosphere_rating = if cryosphere < 10.0 {
            0 // Low
        } else if cryosphere < 30.0 {
            2 // Moderate
        } else {
            3 // High
        };

        if climate.is_none() && humidity_rating <= 0 {
            // Low humidity
            if hydrosphere_rating <= 0 && cryosphere_rating <= 1 {
                climate = Some(WorldClimateType::Desert);
            }
        }
        if climate.is_none()
            && humidity >= 65.0
            && cryosphere_rating <= 0
            && life_level.as_u8() >= LifeLevel::PlantLike.as_u8()
        {
            // Fairly high humidity, enough for forests between seas
            if hydrosphere_rating == 1 {
                climate = Some(WorldClimateType::Jungle);
            } else if hydrosphere_rating == 2 {
                climate = Some(WorldClimateType::Tropical);
            }
        }
        if climate.is_none() && humidity_rating <= 2 {
            // Moderate humidity
            if climate.is_none() && hydrosphere_rating <= 0 && cryosphere_rating <= 2 {
                if blackbody_temperature < 291 && life_level.as_u8() >= LifeLevel::PlantLike.as_u8()
                {
                    climate = Some(WorldClimateType::Steppe);
                } else if life_level.as_u8() >= LifeLevel::PlantLike.as_u8() {
                    climate = Some(WorldClimateType::Savanna);
                }
            }
            if climate.is_none() && hydrosphere_rating <= 2 {
                if cryosphere_rating <= 2 {
                    climate = Some(WorldClimateType::Terrestrial);
                } else if blackbody_temperature <= 278
                    && life_level.as_u8() >= LifeLevel::PlantLike.as_u8()
                {
                    climate = Some(WorldClimateType::Taiga);
                }
            }
        }
        if climate.is_none() && humidity_rating <= 10 {
            // High humidity
            if climate.is_none() && hydrosphere_rating <= 0 {
                if blackbody_temperature <= 267 {
                    climate = Some(WorldClimateType::Tundra);
                } else {
                    climate = Some(WorldClimateType::MudBall);
                }
            }
            if climate.is_none() && hydrosphere_rating <= 3 {
                if cryosphere_rating <= 1 && life_level.as_u8() >= LifeLevel::PlantLike.as_u8() {
                    climate = Some(WorldClimateType::Rainforest);
                }
            }
            if climate.is_none() && blackbody_temperature <= 263 {
                climate = Some(WorldClimateType::Arctic);
            }
            if climate.is_none() && hydrosphere_rating >= 4 {
                climate = Some(WorldClimateType::Ocean);
            }
            if climate.is_none() && hydrosphere_rating <= 1 {
                climate = Some(WorldClimateType::MudBall);
            }
        }
    }

    climate.unwrap_or_default()
}

fn check_for_volatiles_presence(
    special_traits: &[CelestialBodySpecialTrait],
) -> (bool, bool, bool) {
    let mut is_there_surface_water = false;
    let mut is_there_underground_water = false;
    let mut is_there_something_else_than_water = false;
    for special_trait in special_traits {
        if let CelestialBodySpecialTrait::Oceans(peculiar_component)
        | CelestialBodySpecialTrait::Lakes(peculiar_component)
        | CelestialBodySpecialTrait::SubSurfaceOceans(peculiar_component) = special_trait
        {
            if peculiar_component == &ChemicalComponent::Water {
                if special_trait
                    == &CelestialBodySpecialTrait::SubSurfaceOceans(*peculiar_component)
                {
                    is_there_underground_water = true;
                } else {
                    is_there_surface_water = true;
                }
            } else {
                is_there_something_else_than_water = true;
            }
        }
    }
    (
        is_there_surface_water,
        is_there_underground_water,
        is_there_something_else_than_water,
    )
}

fn set_ocean_as_terrestrial_if_too_little_water(
    world_type: CelestialBodyWorldType,
    hydrosphere: f32,
) -> CelestialBodyWorldType {
    if hydrosphere < 87.5 && world_type == CelestialBodyWorldType::Ocean {
        CelestialBodyWorldType::Terrestrial
    } else {
        world_type
    }
}

fn set_as_ocean_if_too_much_water(
    world_type: CelestialBodyWorldType,
    hydrosphere: f32,
) -> CelestialBodyWorldType {
    if hydrosphere >= 90.0 && world_type == CelestialBodyWorldType::Terrestrial {
        CelestialBodyWorldType::Ocean
    } else {
        world_type
    }
}

fn check_if_ribbon_world(special_traits: &[CelestialBodySpecialTrait]) -> bool {
    let mut is_ribbon_world = false;
    for special_trait in special_traits {
        if let CelestialBodySpecialTrait::TideLocked(target) = special_trait {
            if *target == TideLockTarget::Orbited {
                is_ribbon_world = true;
            }
        }
    }
    is_ribbon_world
}

fn generate_relative_humidity(
    basics: &WorldBasics,
    blackbody_temperature: u32,
    is_there_water: bool,
    is_there_something_else_than_water: bool,
    hydrosphere: f32,
    atmospheric_pressure: f32,
    cryosphere: f32,
    land_area_percentage: f32,
) -> f32 {
    if blackbody_temperature > 223 && atmospheric_pressure > 0.01 {
        let mut rng = basics.dice("hmdt");

        let ocean_humidity = {
            if blackbody_temperature <= 223 {
                80.0
            } else if blackbody_temperature <= 243 {
                75.0
            } else if blackbody_temperature <= 273 {
                80.0
            } else if blackbody_temperature <= 303 {
                75.0
            } else if blackbody_temperature <= 313 {
                70.0
            } else if blackbody_temperature <= 323 {
                65.0
            } else if blackbody_temperature <= 333 {
                60.0
            } else if blackbody_temperature <= 343 {
                55.0
            } else if blackbody_temperature <= 363 {
                45.0
            } else {
                35.0
            }
        };
        let ice_humidity = {
            if blackbody_temperature <= 163 {
                100.0
            } else if blackbody_temperature <= 173 {
                95.0
            } else if blackbody_temperature <= 183 {
                90.0
            } else if blackbody_temperature <= 193 {
                85.0
            } else if blackbody_temperature <= 203 {
                80.0
            } else if blackbody_temperature <= 213 {
                85.0
            } else if blackbody_temperature <= 223 {
                82.5
            } else if blackbody_temperature <= 253 {
                80.0
            } else if blackbody_temperature <= 263 {
                77.5
            } else if blackbody_temperature <= 273 {
                72.5
            } else if blackbody_temperature <= 283 {
                67.5
            } else if blackbody_temperature <= 293 {
                62.5
            } else if blackbody_temperature <= 303 {
                57.5
            } else if blackbody_temperature <= 313 {
                52.5
            } else if blackbody_temperature <= 323 {
                47.5
            } else if blackbody_temperature <= 333 {
                42.5
            } else if blackbody_temperature <= 343 {
                37.5
            } else {
                32.5
            }
        };

        let land_humidity = if hydrosphere >= 0.01 && is_there_water {
            (((rng.roll(1, 1000, 0) as f32 / 10.0) + hydrosphere) / 2.0)
                .min(100.0)
                .max(0.0)
        } else {
            (rng.roll(1, 15000, -10000) as f32 / 10000.0)
                .min(10.0)
                .max(0.0)
        };

        if is_there_water || cryosphere <= 0.01 {
            // The sum of relative humidity everywhere
            ((hydrosphere / 100.0) * ocean_humidity)
                + ((cryosphere / 100.0) * ice_humidity)
                + (land_area_percentage / 100.0) * land_humidity
        } else if is_there_something_else_than_water || cryosphere <= 0.01 {
            let ocean_water_percentage = (rng.roll(1, 1000, -500) as f32 / 100.0).max(0.0);
            let ice_water_percentage = rng.roll(1, 1000, 0) as f32 / 100.0;

            // The sum of relative humidity everywhere, taking into account that oceans aren't primarily made of water, and ice might not be either
            ((ocean_water_percentage / 100.0) * ocean_humidity)
                + ((ice_water_percentage / 100.0) * ice_humidity)
                + (land_area_percentage / 100.0) * land_humidity
        } else {
            let ice_water_percentage = rng.roll(1, 1000, 0) as f32 / 100.0;

            // The sum of relative humidity everywhere, taking into account that ices aren't primarily made of water
            ((ice_water_percentage / 100.0) * ice_humidity) + (land_area_percentage / 100.0) * 0.0
        }
    } else {
        -1.0
    }
}

fn generate_cryosphere_and_adjust_hydrosphere(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    is_ribbon_world: bool,
    was_there_something_else_than_water: bool,
    hydrosphere: f32,
    temperature_category: WorldTemperatureCategory,
) -> (f32, f32, f32) {
    let mut cryosphere;
    let mut ice_over_water = 0.0;
    let ice_over_land;
    let mut hydrosphere = hydrosphere;
    let mut rng = basics.dice("cryo");

    let to_roll = match world_type {
        CelestialBodyWorldType::Greenhouse
        | CelestialBodyWorldType::Chthonian
        | CelestialBodyWorldType::VolatilesGiant
        | CelestialBodyWorldType::ProtoWorld => (0, 0, 0, 0),
        CelestialBodyWorldType::Ice | CelestialBodyWorldType::Hadean => (10000, 7000, 6500, 10000),
        CelestialBodyWorldType::DirtySnowball => (10000, 3000, 2000, 10000),
        CelestialBodyWorldType::GeoActive => match temperature_category {
            WorldTemperatureCategory::Frozen
            | WorldTemperatureCategory::VeryCold
            | WorldTemperatureCategory::Cold
            | WorldTemperatureCategory::Chilly => (20000, -10000, 0, 10000),
            _ => (0, 0, 0, 0),
        },
        CelestialBodyWorldType::Ammonia => match temperature_category {
            WorldTemperatureCategory::Frozen
            | WorldTemperatureCategory::VeryCold
            | WorldTemperatureCategory::Cold
            | WorldTemperatureCategory::Chilly
            | WorldTemperatureCategory::Cool
            | WorldTemperatureCategory::Temperate
            | WorldTemperatureCategory::Warm => (10000, 1000, 0, 10000),
            _ => (0, 0, 0, 0),
        },
        CelestialBodyWorldType::Rock => match temperature_category {
            WorldTemperatureCategory::Frozen
            | WorldTemperatureCategory::VeryCold
            | WorldTemperatureCategory::Cold
            | WorldTemperatureCategory::Chilly => (10000, -5000, 0, 6000),
            _ => (0, 0, 0, 0),
        },
        CelestialBodyWorldType::Ocean | CelestialBodyWorldType::Terrestrial => {
            match temperature_category {
                WorldTemperatureCategory::Frozen => (7000, 7000, 6000, 10000),
                WorldTemperatureCategory::VeryCold => (7500, 3500, 3000, 10000),
                WorldTemperatureCategory::Cold => (5000, 2500, 2000, 9000),
                WorldTemperatureCategory::Chilly => (4000, 1500, 1000, 7000),
                WorldTemperatureCategory::Cool => (3000, 1000, 500, 5000),
                WorldTemperatureCategory::Temperate => (2500, 450, 300, 3000),
                WorldTemperatureCategory::Warm => (1500, 350, 0, 2000),
                WorldTemperatureCategory::Hot => (500, 250, 0, 1000),
                WorldTemperatureCategory::VeryHot => (0, 0, 0, 0),
                WorldTemperatureCategory::Scorching => (0, 0, 0, 0),
                WorldTemperatureCategory::Infernal => (0, 0, 0, 0),
            }
        }
    };
    cryosphere = if to_roll.0 == 0 {
        0.0
    } else {
        rng.roll(1, to_roll.0, to_roll.1)
            .max(to_roll.2)
            .min(to_roll.3) as f32
            / 100.0
    };

    cryosphere -= cryosphere / 2.0;
    cryosphere += cryosphere * (hydrosphere / 75.0);

    if is_ribbon_world && cryosphere <= 30.0 && cryosphere > 0.001 {
        cryosphere += rng.roll(1, 2000, 0) as f32 / 100.0;
    } else if is_ribbon_world && cryosphere >= 50.0 {
        cryosphere -= rng.roll(1, 2000, 0) as f32 / 100.0;
    }

    // Add some digits if round number
    if cryosphere > 0.01 {
        cryosphere += rng.roll(1, 101, -51) as f32 / 100.0;
    }
    cryosphere = cryosphere.min(100.0).max(0.0);

    if was_there_something_else_than_water {
        ice_over_land = cryosphere;
    } else {
        // Remove proportionally from land and oceans to make room for ices
        let land_prop = (100.0 - hydrosphere) / 100.0;
        let water_prop = hydrosphere / 100.0;
        ice_over_land = cryosphere * land_prop;
        ice_over_water = cryosphere * water_prop;
        hydrosphere = hydrosphere - ice_over_water;
    }

    (hydrosphere, ice_over_water, ice_over_land)
}

fn compute_oceans(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    blackbody_temperature: u32,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
    mut hydrosphere: f32,
    mut atmospheric_pressure: f32,
) -> (f32, f32) {
    let star_traits = &basics.ctx.star_traits;
    if hydrosphere > 0.001 {
        let mut chosen_component = None;

        if world_type == CelestialBodyWorldType::Terrestrial
            || world_type == CelestialBodyWorldType::Ocean
        {
            chosen_component = Some(ChemicalComponent::Water);
        } else if let Some(components) =
            ChemicalComponent::components_liquid_at(blackbody_temperature, atmospheric_pressure)
        {
            if !components.is_empty() {
                // Pick the most likely component to be the majority of liquid
                let mut candidates: Vec<(ChemicalComponent, f64)> = vec![];
                for &component in &components {
                    let score = liquid_majority_composition_likelihood(component, star_traits);
                    if score > 0.0 {
                        candidates.push((component, score));
                    }
                }
                candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
                chosen_component = candidates.first().map(|s| s.0);

                if let Some(chosen) = chosen_component {
                    // If only one component was available, and not at the current pressure, modify the current pressure.
                    if !chosen.can_exist_as_liquid(blackbody_temperature, atmospheric_pressure) {
                        if let Some((_, triple_point_pressure)) = chosen.triple_point() {
                            if triple_point_pressure <= 1.0 {
                                let mut rng = basics.dice("ocean");
                                atmospheric_pressure = triple_point_pressure as f32
                                    + rng.roll(1, 200, -1) as f32 / 100.0;
                            } else {
                                chosen_component = None;
                            }
                        }
                    }
                }
            }
        }

        // Then add lakes or oceans to the body
        if let Some(chosen) = chosen_component {
            if hydrosphere > 0.001 && hydrosphere < 50.0 {
                special_traits.push(CelestialBodySpecialTrait::Lakes(chosen));
            } else if hydrosphere >= 50.0 {
                special_traits.push(CelestialBodySpecialTrait::Oceans(chosen));
            }
        }

        if chosen_component.is_none() {
            // Nothing can be liquid so remove the hydrosphere
            hydrosphere = 0.0;
        }
    }
    (hydrosphere, atmospheric_pressure)
}

fn compute_subsurface_oceans(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    core_heat: CelestialBodyCoreHeat,
    special_traits: &mut Vec<CelestialBodySpecialTrait>,
) {
    let &WorldBasics {
        ctx,
        density,
        tidal_heating,
        ..
    } = basics;
    let mut rng = basics.dice("sbocean");

    let mut can_have_water = true;
    let mut random_chance = 1;
    let mut random_chance_for_other_types = 6;
    for peculiarity in &ctx.star_traits {
        if let StarPeculiarity::UnusualElementPresence((peculiar_component, occurrence)) =
            peculiarity
        {
            if *peculiar_component == ChemicalComponent::Water {
                match occurrence {
                    ElementPresenceOccurrence::Absence => {
                        can_have_water = false;
                    }
                    ElementPresenceOccurrence::VeryLow => {
                        random_chance = 3;
                        random_chance_for_other_types = 24;
                    }
                    ElementPresenceOccurrence::Low => {
                        random_chance = 2;
                        random_chance_for_other_types = 12
                    }
                    ElementPresenceOccurrence::Normal => {}
                    ElementPresenceOccurrence::High => {
                        random_chance_for_other_types = 3;
                    }
                    ElementPresenceOccurrence::VeryHigh => {
                        random_chance_for_other_types = 2;
                    }
                    ElementPresenceOccurrence::Omnipresence => {
                        random_chance_for_other_types = 1;
                    }
                }
            }
        }
    }
    if (can_have_water
        && (core_heat == CelestialBodyCoreHeat::ActiveCore
            || core_heat == CelestialBodyCoreHeat::IntenseCore
            || tidal_heating >= 5))
        && ((world_type == CelestialBodyWorldType::Ice && rng.roll(1, random_chance, 0) == 1)
            || ((world_type == CelestialBodyWorldType::Ammonia
                || world_type == CelestialBodyWorldType::Hadean
                || world_type == CelestialBodyWorldType::DirtySnowball)
                && density < 5.0
                && rng.roll(1, random_chance_for_other_types, 0) == 1))
    {
        special_traits.push(CelestialBodySpecialTrait::SubSurfaceOceans(
            ChemicalComponent::Water,
        ));
    }
}

fn adjust_blackbody_temperature(
    basics: &WorldBasics,
    blackbody_temperature: u32,
    world_type: CelestialBodyWorldType,
    hydrosphere: f32,
    atmospheric_pressure: f32,
) -> u32 {
    let &WorldBasics {
        ctx,
        size,
        tidal_heating,
        ..
    } = basics;
    let star_age = ctx.star_age;
    let mut rng = basics.dice("temp");

    if world_type == CelestialBodyWorldType::ProtoWorld {
        return 950 + (rng.roll(2, 600, 0) as f32 / star_age.max(1.0)) as u32 + tidal_heating * 10;
    }

    let absorption_factor = match world_type {
        CelestialBodyWorldType::Ice | CelestialBodyWorldType::DirtySnowball => {
            if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                0.86
            } else if size == CelestialBodySize::Small {
                0.93
            } else {
                0.86
            }
        }
        CelestialBodyWorldType::Ammonia => 0.84,
        CelestialBodyWorldType::GeoActive => 0.77,
        CelestialBodyWorldType::Hadean => 0.67,
        CelestialBodyWorldType::Rock => {
            if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                0.95
            } else if size == CelestialBodySize::Small {
                0.96
            } else {
                0.97
            }
        }
        CelestialBodyWorldType::Ocean | CelestialBodyWorldType::Terrestrial => {
            if hydrosphere <= 20.0 {
                0.95
            } else if hydrosphere <= 50.0 {
                0.92
            } else if hydrosphere <= 90.0 {
                0.88
            } else {
                0.84
            }
        }
        CelestialBodyWorldType::Greenhouse => 0.77,
        CelestialBodyWorldType::Chthonian => 0.97,
        _ => 0.97,
    };
    let greenhouse_factor = if atmospheric_pressure <= 1.0 {
        0.16 * atmospheric_pressure
    } else if atmospheric_pressure < 92.0 {
        0.16 + atmospheric_pressure * 0.0202
    } else {
        0.16 + 92.0 * 0.0202 + (0.001 * (atmospheric_pressure - 92.0))
    };
    let adjusted = blackbody_temperature as f32 * (absorption_factor * (1.0 + greenhouse_factor));
    (adjusted as u32).max(SPACE_TEMPERATURE)
}

fn generate_volcanism(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
    core_heat: CelestialBodyCoreHeat,
) -> f32 {
    let &WorldBasics {
        ctx,
        moons,
        size,
        gravity,
        tidal_heating,
        ..
    } = basics;
    let star_age = ctx.star_age;
    if world_type == CelestialBodyWorldType::ProtoWorld {
        return 100.0;
    }

    let mut rng = basics.dice("vol");

    let mut modifier = if size == CelestialBodySize::Puny {
        -500
    } else {
        (((gravity / star_age) * 20.0) as i32) - 16
    };
    modifier += if core_heat == CelestialBodyCoreHeat::IntenseCore {
        15
    } else if core_heat == CelestialBodyCoreHeat::ActiveCore {
        10
    } else if core_heat == CelestialBodyCoreHeat::WarmCore {
        5
    } else {
        0
    };
    modifier +=
        if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyDead,
        )) || special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyExtinct,
        )) {
            -500
        } else if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyActive,
        )) {
            20
        } else {
            0
        };
    modifier += (tidal_heating * 4) as i32;
    modifier += (get_major_moons(moons).count() * 5) as i32;

    let mut roll = (rng.roll(3, 6, modifier) as f32).max(0.0).min(100.0);
    if roll > 0.01 {
        roll = (roll + (rng.roll(1, 201, -101) as f32) / 100.0)
            .max(0.0)
            .min(100.0);
    }

    roll
}

fn generate_tectonic_activity(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
    core_heat: CelestialBodyCoreHeat,
    hydrosphere: f32,
    volcanism: f32,
) -> f32 {
    let &WorldBasics { moons, size, .. } = basics;
    if world_type == CelestialBodyWorldType::ProtoWorld {
        return 100.0;
    }

    let mut rng = basics.dice("tct");

    let mut modifier = if size == CelestialBodySize::Puny {
        -500
    } else if size == CelestialBodySize::Tiny && core_heat != CelestialBodyCoreHeat::FrozenCore {
        -26
    } else if size == CelestialBodySize::Small && core_heat != CelestialBodyCoreHeat::FrozenCore {
        -18
    } else {
        -6
    };
    modifier +=
        if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyDead,
        )) || special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyExtinct,
        )) {
            -500
        } else if special_traits.contains(&CelestialBodySpecialTrait::SpecificGeologicActivity(
            TelluricGeologicActivity::GeologicallyActive,
        )) {
            5
        } else {
            0
        };
    modifier += if volcanism < 0.01 {
        -8
    } else if volcanism <= 4.0 {
        -4
    } else if volcanism <= 19.0 {
        0
    } else if volcanism <= 54.0 {
        4
    } else {
        8
    };
    modifier += if hydrosphere <= 0.0 {
        -4
    } else if hydrosphere < 50.0 {
        -2
    } else {
        0
    };
    modifier += if get_major_moons(moons).count() > 1 {
        4
    } else if get_major_moons(moons).count() > 0 {
        2
    } else {
        0
    };

    let mut roll = (rng.roll(3, 6, modifier) as f32 * 4.0).max(0.0).min(100.0);
    if roll > 0.01 {
        roll = (roll + (rng.roll(1, 801, -401) as f32) / 100.0)
            .max(0.0)
            .min(100.0);
    }

    roll
}

fn generate_hydrosphere(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
    magnetic_field: MagneticFieldStrength,
) -> f32 {
    let &WorldBasics {
        size,
        density,
        tidal_heating,
        ..
    } = basics;
    let mut rng = basics.dice("hydr");

    let mut hydrosphere = {
        let mut modifier = match magnetic_field {
            MagneticFieldStrength::None => -3000,
            MagneticFieldStrength::Weak => -1500,
            MagneticFieldStrength::Moderate => 0,
            MagneticFieldStrength::Strong => 1000,
            MagneticFieldStrength::VeryStrong => 2000,
            MagneticFieldStrength::Extreme => 3000,
        };
        modifier += if special_traits.contains(&CelestialBodySpecialTrait::UnusualVolatileDensity(
            TelluricVolatileDensityDifference::Poor,
        )) {
            -2000
        } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualVolatileDensity(
            TelluricVolatileDensityDifference::Rich,
        )) {
            2000
        } else {
            0
        };
        modifier += if tidal_heating < 1 {
            -1000
        } else if tidal_heating < 3 {
            0
        } else if tidal_heating < 5 {
            1000
        } else {
            2000
        };
        match world_type {
            CelestialBodyWorldType::Ice => {
                if size == CelestialBodySize::Small {
                    (rng.roll(1, 6000, 2499 + modifier) as f32 / 100.0)
                        .min(85.0)
                        .max(0.0)
                } else if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                    (rng.roll(2, 6000, -10000 + modifier) as f32 / 100.0)
                        .min(20.0)
                        .max(0.0)
                } else {
                    0.0
                }
            }
            CelestialBodyWorldType::Greenhouse => {
                if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                    (rng.roll(2, 6000, -7000 + modifier) as f32 / 100.0)
                        .min(50.0)
                        .max(0.0)
                } else {
                    0.0
                }
            }
            CelestialBodyWorldType::Ammonia => {
                if size == CelestialBodySize::Standard || size == CelestialBodySize::Large {
                    (rng.roll(2, 5001, 1998 + modifier) as f32 / 100.0)
                        .min(100.0)
                        .max(20.0)
                } else {
                    0.0
                }
            }
            CelestialBodyWorldType::Ocean => (rng.roll(1, 2250, 8249 + modifier) as f32 / 100.0)
                .min(100.0)
                .max(if density < 1.5 {
                    97.5
                } else if density < 1.9 {
                    95.0
                } else if density < 2.5 {
                    90.0
                } else {
                    87.5
                }),
            CelestialBodyWorldType::Terrestrial => (rng.roll(1, 9001, 99 + modifier) as f32
                / 100.0)
                .min(if density < 1.9 {
                    100.0
                } else if density < 2.5 {
                    95.0
                } else {
                    90.0
                })
                .max(if density < 1.5 {
                    95.0
                } else if density < 1.9 {
                    70.0
                } else if density < 2.5 {
                    50.5
                } else {
                    9.8
                }),
            _ => 0.0,
        }
    };

    if hydrosphere > 0.01 {
        hydrosphere += rng.roll(1, 101, -51) as f32 / 100.0;
    }

    hydrosphere.min(100.0).max(0.0)
}

fn generate_magnetic_field(
    basics: &WorldBasics,
    special_traits: &[CelestialBodySpecialTrait],
    core_heat: CelestialBodyCoreHeat,
) -> MagneticFieldStrength {
    let &WorldBasics {
        own_orbit,
        density,
        size,
        ..
    } = basics;
    let mut rng = basics.dice("mag");

    let mut modifier = if size == CelestialBodySize::Puny {
        -12
    } else if size == CelestialBodySize::Tiny {
        -6
    } else if size == CelestialBodySize::Small {
        -3
    } else if size == CelestialBodySize::Standard {
        0
    } else if size == CelestialBodySize::Large {
        3
    } else {
        18
    };
    modifier += if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::MuchStronger,
    )) {
        12
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::Stronger,
    )) {
        6
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::Weaker,
    )) {
        -6
    } else if special_traits.contains(&CelestialBodySpecialTrait::UnusualMagneticField(
        TelluricMagneticFieldDifference::MuchWeaker,
    )) {
        -12
    } else {
        0
    };
    modifier += get_rotation_modifier(own_orbit);
    modifier += if density >= 10.0 {
        5
    } else if density >= 7.0 {
        3
    } else if density >= 5.0 {
        1
    } else {
        0
    };
    modifier += if core_heat == CelestialBodyCoreHeat::IntenseCore {
        9
    } else if core_heat == CelestialBodyCoreHeat::ActiveCore {
        3
    } else if core_heat == CelestialBodyCoreHeat::WarmCore {
        0
    } else {
        -6
    };
    let roll = rng.roll(3, 6, modifier);

    let magnetic_field;
    if roll <= 2 {
        magnetic_field = MagneticFieldStrength::None;
    } else if roll <= 8 {
        magnetic_field = MagneticFieldStrength::Weak;
    } else if roll <= 16 {
        magnetic_field = MagneticFieldStrength::Moderate;
    } else {
        magnetic_field = MagneticFieldStrength::Strong;
    }

    magnetic_field
}

/// The faster a world turns, the more it stirs its core. The rotation is given in days, and is
/// negative for a world that turns backwards.
fn get_rotation_modifier(own_orbit: &Orbit) -> i32 {
    let days_per_turn = own_orbit.rotation.abs();
    if days_per_turn <= 0.3 {
        5
    } else if days_per_turn <= 0.7 {
        3
    } else if days_per_turn <= 1.1 {
        1
    } else {
        0
    }
}

fn generate_core_heat(
    basics: &WorldBasics,
    world_type: CelestialBodyWorldType,
    special_traits: &[CelestialBodySpecialTrait],
) -> CelestialBodyCoreHeat {
    let &WorldBasics {
        ctx,
        own_orbit,
        distance_from_star,
        size,
        density,
        body_type,
        tidal_heating,
        ..
    } = basics;
    let star_age = ctx.star_age;
    if size == CelestialBodySize::Tiny {
        CelestialBodyCoreHeat::FrozenCore
    } else if world_type == CelestialBodyWorldType::ProtoWorld {
        CelestialBodyCoreHeat::IntenseCore
    } else {
        let mut rng = basics.dice("core");
        let mut core_heat_modifier = 0;
        core_heat_modifier += if size == CelestialBodySize::Puny {
            -100
        } else if size == CelestialBodySize::Tiny {
            -5
        } else if size == CelestialBodySize::Small {
            -2
        } else if size == CelestialBodySize::Standard {
            2
        } else if size == CelestialBodySize::Large {
            3
        } else {
            5
        };
        core_heat_modifier += if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Coreless)
            )
        }) {
            -100
        } else if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Smaller)
            )
        }) {
            -2
        } else if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::UnusualCore(TelluricCoreDifference::Larger)
            )
        }) {
            2
        } else {
            0
        };
        core_heat_modifier += if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::SpecificGeologicActivity(
                    TelluricGeologicActivity::GeologicallyExtinct
                ) | CelestialBodySpecialTrait::SpecificGeologicActivity(
                    TelluricGeologicActivity::GeologicallyDead
                )
            )
        }) {
            -100
        } else if special_traits.iter().any(|x| {
            matches!(
                x,
                CelestialBodySpecialTrait::SpecificGeologicActivity(
                    TelluricGeologicActivity::GeologicallyActive
                )
            )
        }) {
            5
        } else {
            0
        };
        core_heat_modifier += if star_age < 0.703 {
            5
        } else if star_age < 1.251 {
            3
        } else if star_age < 1.6 {
            1
        } else if star_age < 2.0 {
            0
        } else if star_age < 5.730 {
            -1
        } else if star_age < 7.0 {
            -2
        } else if star_age < 10.0 {
            -3
        } else if star_age < 14.05 {
            -4
        } else if star_age < 20.0 {
            -5
        } else if star_age < 25.0 {
            -6
        } else if star_age < 30.0 {
            -7
        } else if star_age < 35.0 {
            -8
        } else {
            -9
        };
        core_heat_modifier += if body_type == TelluricBodyComposition::Metallic {
            1
        } else if body_type == TelluricBodyComposition::Rocky {
            0
        } else {
            -1
        };
        core_heat_modifier += if density < 3.0 {
            -1
        } else if density > 5.0 {
            1
        } else {
            0
        };
        core_heat_modifier += if distance_from_star <= 0.1 {
            2
        } else if distance_from_star <= 0.5 {
            1
        } else if distance_from_star <= 1.5 {
            0
        } else if distance_from_star <= 5.0 {
            -1
        } else {
            -2
        };
        core_heat_modifier += get_rotation_modifier(own_orbit);
        core_heat_modifier += if own_orbit.eccentricity > 0.3 {
            2
        } else if own_orbit.eccentricity >= 0.1 {
            1
        } else {
            0
        };
        core_heat_modifier += (tidal_heating / 5) as i32;
        // TODO: Lower the results, not enough active cores in systems as old as ours
        let table = CopyableRollToProcess::new(
            vec![
                CopyableWeightedResult::new(CelestialBodyCoreHeat::FrozenCore, 1),
                CopyableWeightedResult::new(CelestialBodyCoreHeat::WarmCore, 4),
                CopyableWeightedResult::new(CelestialBodyCoreHeat::ActiveCore, 6),
                CopyableWeightedResult::new(CelestialBodyCoreHeat::IntenseCore, 1),
            ],
            RollMethod::PreparedRoll(PreparedRoll::new(2, 6, core_heat_modifier)),
        );
        // Unreachable fallback (hardcoded non-empty table): first entry.
        rng.get_result(&table)
            .unwrap_or(table.possible_results[0].result)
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
    fn a_larger_core_is_hotter() {
        let core_heats =
            |special_traits: &[CelestialBodySpecialTrait]| -> Vec<CelestialBodyCoreHeat> {
                with_ordinary_world(Vec::new(), |basics| {
                    (0..50)
                        .map(|id| {
                            let small_world = WorldBasics {
                                id,
                                size: CelestialBodySize::Small,
                                density: 4.0,
                                ..*basics
                            };
                            generate_core_heat(
                                &small_world,
                                CelestialBodyWorldType::Rock,
                                special_traits,
                            )
                        })
                        .collect()
                })
            };

        let ordinary = core_heats(&[]);
        let larger = core_heats(&[CelestialBodySpecialTrait::UnusualCore(
            TelluricCoreDifference::Larger,
        )]);

        assert!(larger.iter().zip(&ordinary).all(|(l, o)| l >= o));
        assert!(larger.iter().zip(&ordinary).any(|(l, o)| l > o));
    }

    #[test]
    fn tides_only_melt_an_ocean_under_the_ice_if_there_is_water() {
        let has_subsurface_ocean = |star_traits| {
            with_ordinary_world(star_traits, |basics| {
                let kneaded_world = WorldBasics {
                    tidal_heating: 5,
                    density: 3.0,
                    ..*basics
                };
                let mut special_traits = Vec::new();
                compute_subsurface_oceans(
                    &kneaded_world,
                    CelestialBodyWorldType::Ice,
                    CelestialBodyCoreHeat::FrozenCore,
                    &mut special_traits,
                );
                special_traits.contains(&CelestialBodySpecialTrait::SubSurfaceOceans(
                    ChemicalComponent::Water,
                ))
            })
        };
        let no_water = StarPeculiarity::UnusualElementPresence((
            ChemicalComponent::Water,
            ElementPresenceOccurrence::Absence,
        ));

        assert!(has_subsurface_ocean(Vec::new()));
        assert!(!has_subsurface_ocean(vec![no_water]));
    }

    /// Other liquids than water still hold a little water, which evaporates like that of an ocean
    /// and not like ice.
    #[test]
    fn oceans_of_other_liquids_are_as_humid_as_their_share_of_water() {
        with_ordinary_world(Vec::new(), |basics| {
            let (hydrosphere, atmospheric_pressure, cryosphere, land) = (50.0, 1.0, 20.0, 30.0);
            let humidity = generate_relative_humidity(
                basics,
                300,
                false,
                true,
                hydrosphere,
                atmospheric_pressure,
                cryosphere,
                land,
            );

            let mut rng = basics.dice("hmdt");
            let land_humidity = (rng.roll(1, 15000, -10000) as f32 / 10000.0).clamp(0.0, 10.0);
            let water_in_oceans = (rng.roll(1, 1000, -500) as f32 / 100.0).max(0.0);
            let water_in_ice = rng.roll(1, 1000, 0) as f32 / 100.0;
            // At 300 K, the air above an ocean has a humidity of 75 %, above ice of 57.5 %.
            let expected = water_in_oceans / 100.0 * 75.0
                + water_in_ice / 100.0 * 57.5
                + land / 100.0 * land_humidity;

            assert!((humidity - expected).abs() < 1e-4, "{humidity}, {expected}");
        });
    }

    #[test]
    fn jungles_and_tropical_worlds_need_a_fairly_high_humidity() {
        let climate = |humidity, hydrosphere, cryosphere, life_level| {
            generate_climate(
                300,
                CelestialBodyWorldType::Terrestrial,
                false,
                hydrosphere,
                cryosphere,
                humidity,
                false,
                life_level,
            )
        };
        let plants = LifeLevel::PlantLike;

        assert_eq!(
            climate(64.0, 40.0, 0.0, plants),
            WorldClimateType::Terrestrial
        );
        assert_eq!(climate(65.0, 40.0, 0.0, plants), WorldClimateType::Jungle);
        assert_eq!(climate(65.0, 60.0, 0.0, plants), WorldClimateType::Tropical);
        assert_eq!(climate(90.0, 60.0, 0.0, plants), WorldClimateType::Tropical);
        assert_eq!(
            climate(90.0, 80.0, 0.0, plants),
            WorldClimateType::Rainforest
        );
        // Ice or a lack of plants leave a temperate world.
        assert_eq!(
            climate(70.0, 60.0, 20.0, plants),
            WorldClimateType::Terrestrial
        );
        assert_eq!(
            climate(70.0, 60.0, 0.0, LifeLevel::UniCellular),
            WorldClimateType::Terrestrial
        );
    }

    /// The humidity of 200 worlds of 300 K that only differ by their dice.
    fn humidities(is_there_water: bool, hydrosphere: f32, cryosphere: f32, land: f32) -> Vec<f32> {
        with_ordinary_world(Vec::new(), |basics| {
            (0..200)
                .map(|id| {
                    generate_relative_humidity(
                        &WorldBasics { id, ..*basics },
                        300,
                        is_there_water,
                        !is_there_water,
                        hydrosphere,
                        1.0,
                        cryosphere,
                        land,
                    )
                })
                .collect()
        })
    }

    #[test]
    fn land_can_be_dry_or_humid_near_water() {
        // With hardly any water, a world is half as humid as its roll says.
        let humidities = humidities(true, 0.01, 0.0, 99.99);

        assert!(humidities.iter().all(|h| (0.0..=50.1).contains(h)));
        assert!(humidities.iter().any(|h| *h < 5.0));
        assert!(humidities.iter().any(|h| *h > 45.0));
    }

    #[test]
    fn oceans_without_much_water_never_give_a_negative_humidity() {
        let humidities = humidities(false, 50.0, 20.0, 30.0);

        assert!(humidities.iter().all(|h| *h >= 0.0));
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

    #[test]
    fn more_volcanism_means_more_tectonics() {
        let average_tectonics = |volcanism| {
            with_ordinary_world(Vec::new(), |basics| {
                let total: f32 = (0..200)
                    .map(|id| {
                        generate_tectonic_activity(
                            &WorldBasics { id, ..*basics },
                            CelestialBodyWorldType::Rock,
                            &[],
                            CelestialBodyCoreHeat::ActiveCore,
                            50.0,
                            volcanism,
                        )
                    })
                    .sum();
                total / 200.0
            })
        };

        let averages = [0.0, 2.0, 10.0, 30.0, 60.0].map(average_tectonics);

        assert!(averages.windows(2).all(|w| w[0] < w[1]), "{averages:?}");
    }

    #[test]
    fn fast_worlds_have_hotter_cores_and_stronger_fields() {
        let count_strong_fields_and_intense_cores = |rotation| {
            let own_orbit = &Orbit {
                rotation,
                ..Default::default()
            };
            with_ordinary_world(Vec::new(), |basics| {
                let worlds = (0..200).map(|id| WorldBasics {
                    id,
                    own_orbit,
                    ..*basics
                });
                let core_heat = CelestialBodyCoreHeat::ActiveCore;
                let strong_fields = worlds
                    .clone()
                    .map(|world| generate_magnetic_field(&world, &[], core_heat))
                    .filter(|field| *field == MagneticFieldStrength::Strong)
                    .count();
                let intense_cores = worlds
                    .map(|world| generate_core_heat(&world, CelestialBodyWorldType::Rock, &[]))
                    .filter(|heat| *heat == CelestialBodyCoreHeat::IntenseCore)
                    .count();
                (strong_fields, intense_cores)
            })
        };

        let fast = count_strong_fields_and_intense_cores(0.25);
        let slow = count_strong_fields_and_intense_cores(200.0);
        let fast_backwards = count_strong_fields_and_intense_cores(-0.25);
        let slow_backwards = count_strong_fields_and_intense_cores(-200.0);

        assert!(fast.0 > slow.0 && fast.1 > slow.1, "{fast:?}, {slow:?}");
        assert_eq!(fast_backwards, fast);
        assert_eq!(slow_backwards, slow);
    }
}
