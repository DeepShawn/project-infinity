//! The chart is a set of tiles of the actual planet. Stations at 3 m
//! intervals land at vertices including the detour around the bridge.
use super::{Land, METRES, Shore};
use inf_core::mesh::Prop;
use inf_universe::planet::{GRID, Tile, TileId};

pub const SIZE: u8 = 8;
pub const BATCH: usize = 4;
pub const CACHE: u64 = 0x0071_dece_1123;
pub type Coords = (u8, u8);

pub fn id((x, y): Coords) -> TileId {
    TileId {
        face: 0,
        level: 3,
        x: x.into(),
        y: y.into(),
    }
}

pub fn tiles(land: &Land, ids: &[Coords]) -> Option<Vec<(Tile, Vec<Prop>)>> {
    if ids.len() > BATCH || ids.iter().any(|&(x, y)| x >= SIZE || y >= SIZE) {
        return None;
    }
    let shore = Shore::new(land.radius);
    let offset = |x: u8| (i32::from(x) - i32::from(SIZE / 2)) * GRID as i32;
    Some(
        ids.iter()
            .map(|&(x, y)| {
                let grid = |i, j| {
                    shore.dir(
                        f64::from(offset(x) + i) * METRES,
                        f64::from(offset(y) + j) * METRES,
                    )
                };
                (land.survey(id((x, y)), METRES, grid), Vec::new())
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tide::*;
    use inf_universe::planet::VERTS;

    #[test]
    fn stations_and_detour_match_water_and_seabed_including_seams() {
        let c = Coast::new().unwrap();
        assert!(tiles(&c.land, &[(0, SIZE)]).is_none());
        assert!(tiles(&c.land, &[(3, 3); BATCH + 1]).is_none());
        let mut seen = [[0usize; SAMPLES]; 2];
        for x in 2..6 {
            let map = tiles(&c.land, &[(x, 3), (x, 4)]).unwrap();
            for (tile, _) in map {
                assert_eq!(tile.verts.len(), VERTS);
                for i in 0..SAMPLES {
                    for (route, outside) in [false, true].into_iter().enumerate() {
                        let dx = i as i32 - LENS as i32 - (i32::from(x) - 4) * GRID as i32;
                        let y = if outside {
                            -(i.min(PIER - i).min(14) as i32)
                        } else {
                            0
                        };
                        let dy = y - (tile.id.y as i32 - 4) * GRID as i32;
                        if !(0..=GRID as i32).contains(&dx) || !(0..=GRID as i32).contains(&dy) {
                            continue;
                        }
                        seen[route][i] += 1;
                        let v = tile.verts[dy as usize * (GRID + 1) + dx as usize];
                        assert_eq!(v.nrm[3], 127);
                        let p = tile.center + v3(v.pos[0] as f64, v.pos[1] as f64, v.pos[2] as f64);
                        for t in [FIRST * STEPS, 11 * 60 * STEPS, LAST * STEPS] {
                            let obs = c.on_route(t, i, outside);
                            let deep = f64::from(v.deep);
                            let water = c.at(t).tide.height(p.norm());
                            let height =
                                p.len() - c.land.radius + (water + deep).max(0.) - deep.max(0.);
                            assert!((water + deep - obs.depth()).abs() < 0.00001);
                            assert!((height - obs.top()).abs() < 0.00001);
                        }
                    }
                }
            }
        }
        assert!(seen[0].iter().all(|&n| n >= 2));
        assert!(seen[1].iter().all(|&n| n >= 1));
    }
}
