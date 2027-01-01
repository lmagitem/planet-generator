use crate::system::celestial_disk::belt::types::CelestialBeltType;
use crate::system::celestial_disk::belt::CelestialBeltDetails;
use crate::system::celestial_disk::types::CelestialDiskType;
use crate::system::celestial_disk::CelestialDisk;
use crate::system::contents::utils::calculate_blackbody_temperature;
use crate::system::orbital_point::types::{AstronomicalObject, Orbit};
use crate::system::orbital_point::OrbitalPoint;
use crate::system::star::types::StarGenContext;
use crate::utils::string::StringUtils;
use seeded_dice_roller::SeededDiceRoller;
use std::fmt::Write as _;
use std::rc::Rc;

/// A place on an orbit where a planet, a moon or a belt forms.
pub(crate) struct BodyPlace<'a> {
    pub ctx: &'a StarGenContext<'a>,
    /// The id of the orbital point and of what forms there.
    pub id: u32,
    /// Counts the orbits of the star that hold something. It gives a planet its letter.
    pub populated_orbit_index: u32,
    pub own_orbit: Option<Orbit>,
    /// The distance from the star in AU. A moon is as far from it as its planet.
    pub distance: f64,
    /// How warm a body without air gets here, in Kelvin.
    pub blackbody_temperature: u32,
    /// The orbits that revolve around this place.
    pub orbits: Vec<Orbit>,
}

impl<'a> BodyPlace<'a> {
    pub fn new(
        ctx: &'a StarGenContext<'a>,
        id: u32,
        populated_orbit_index: u32,
        own_orbit: Option<Orbit>,
        distance: f64,
        orbits: Vec<Orbit>,
    ) -> Self {
        Self {
            ctx,
            id,
            populated_orbit_index,
            own_orbit,
            distance,
            blackbody_temperature: calculate_blackbody_temperature(ctx.star_luminosity, distance),
            orbits,
        }
    }

    /// The dice that decide which rocky, metallic or icy body forms here.
    pub fn dice(&self) -> SeededDiceRoller {
        let system = self.ctx.system;
        system.with_step(&system.settings.seed, |step| {
            let _ = write!(
                step,
                "sys_{}_{}_str_{}_bdy{}",
                system.coord, system.system_index, self.ctx.star_id, self.id
            );
        })
    }

    /// The name of the star followed by the letter of this orbit.
    pub fn name(&self) -> Rc<str> {
        let letter = StringUtils::number_to_lowercase_letter(self.populated_orbit_index as u8 + 1);
        format!("{}{letter}", self.ctx.star_name).into()
    }

    /// Puts a belt here.
    pub fn into_belt(self, belt_type: CelestialBeltType) -> OrbitalPoint {
        use CelestialBeltType::{
            Ash, Asteroid, Comet, Debris, Dust, Frost, GasBelt, Meteoroid, Ore,
        };

        let to_object = match belt_type {
            Dust | Meteoroid | Ore | Debris | Asteroid | Ash => AstronomicalObject::TelluricDisk,
            Frost | Comet => AstronomicalObject::IcyDisk,
            GasBelt => AstronomicalObject::GaseousDisk,
        };
        let details = CelestialDiskType::Belt(CelestialBeltDetails::new(belt_type));
        self.into_disk(details, to_object)
    }

    /// Puts a cloud of comets here, which surrounds the star on all sides.
    pub fn into_comet_cloud(self) -> OrbitalPoint {
        self.into_disk(CelestialDiskType::Shell, AstronomicalObject::IcyDisk)
    }

    fn into_disk(
        self,
        details: CelestialDiskType,
        to_object: fn(CelestialDisk) -> AstronomicalObject,
    ) -> OrbitalPoint {
        let disk = CelestialDisk::new(
            None, // No need to fill it inside the object, a call to update_existing_orbits will be made at the end of the generation
            self.id,
            self.name(),
            details,
        );
        OrbitalPoint::new(self.id, self.own_orbit, to_object(disk), self.orbits)
    }
}
