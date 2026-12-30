use crate::galaxy::map::division_level::GalacticMapDivisionLevel;
use crate::generator::types::GenerationSettings;

impl GalacticMapDivisionLevel {
    /// Returns a list of [GalacticMapDivisionLevel], one for each level, using the given settings.
    pub fn generate_division_levels(settings: &GenerationSettings) -> Vec<Self> {
        let sector = settings.sector;
        let sizes = [
            sector.hex_size,
            sector.level_1_size,
            sector.level_2_size,
            sector.level_3_size,
            sector.level_4_size,
            sector.level_5_size,
            sector.level_6_size,
            sector.level_7_size,
            sector.level_8_size,
            sector.level_9_size,
        ];
        (0..)
            .zip(sizes)
            .map(|(level, (x, y, z))| {
                // A flat map is a single hex high. The hex itself (level 0) can span several parsecs, which leaves
                // room for systems above and under the map plane.
                let z = if sector.flat_map && level > 0 { 1 } else { z };
                Self::new(level, x, y, z)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::galaxy::map::types::SectorSettings;

    /// Every size is different, so that a mix-up between two levels shows.
    fn levels(flat_map: bool) -> Vec<(u8, u8, u8, u8)> {
        let settings = GenerationSettings {
            sector: SectorSettings {
                hex_size: (1, 2, 3),
                level_1_size: (11, 12, 13),
                level_2_size: (21, 22, 23),
                level_3_size: (31, 32, 33),
                level_4_size: (41, 42, 43),
                level_5_size: (51, 52, 53),
                level_6_size: (4, 5, 6),
                level_7_size: (7, 8, 9),
                level_8_size: (14, 15, 16),
                level_9_size: (17, 18, 19),
                flat_map,
                ..Default::default()
            },
            ..Default::default()
        };
        GalacticMapDivisionLevel::generate_division_levels(&settings)
            .iter()
            .map(|l| {
                (
                    l.level,
                    l.x_subdivisions,
                    l.y_subdivisions,
                    l.z_subdivisions,
                )
            })
            .collect()
    }

    #[test]
    fn each_level_has_its_own_size() {
        assert_eq!(
            levels(false),
            [
                (0, 1, 2, 3),
                (1, 11, 12, 13),
                (2, 21, 22, 23),
                (3, 31, 32, 33),
                (4, 41, 42, 43),
                (5, 51, 52, 53),
                (6, 4, 5, 6),
                (7, 7, 8, 9),
                (8, 14, 15, 16),
                (9, 17, 18, 19),
            ]
        );
    }

    #[test]
    fn only_hexes_keep_their_height_on_a_flat_map() {
        let heights: Vec<u8> = levels(true).iter().map(|level| level.3).collect();
        assert_eq!(heights, [3, 1, 1, 1, 1, 1, 1, 1, 1, 1]);
    }
}
