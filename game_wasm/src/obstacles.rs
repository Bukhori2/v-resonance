//! Hitbox objek statis di dunia permukaan: rumah/bangunan, pohon, bangku,
//! sumur, gerobak, monumen, dan ornamen besar lainnya.
//!
//! Pemeriksaan memakai lingkaran sederhana (radius + radius pemain) dan hanya
//! berlaku di permukaan (bukan interior/hub/Abyss).

use crate::hub;
use crate::landscape;
use crate::math::Vec2;
use crate::world::{World, HOUSE_X, HOUSE_Z, PORTAL_X, PORTAL_Z, TREE_SPOTS, WORLD_LIMIT};

const PLAYER_RADIUS: f32 = 0.45;

/// Objek statis dengan radius sendiri (koordinat dunia permukaan).
const STATIC_CIRCLES: &[(f32, f32, f32)] = &[
    // Pohon-pohon besar utama.
    (TREE_SPOTS[0].0, TREE_SPOTS[0].1, 1.7),
    (TREE_SPOTS[1].0, TREE_SPOTS[1].1, 1.7),
    (TREE_SPOTS[2].0, TREE_SPOTS[2].1, 1.7),
    (TREE_SPOTS[3].0, TREE_SPOTS[3].1, 1.7),
    (TREE_SPOTS[4].0, TREE_SPOTS[4].1, 1.7),
    (TREE_SPOTS[5].0, TREE_SPOTS[5].1, 1.7),
    (TREE_SPOTS[6].0, TREE_SPOTS[6].1, 1.7),
    (TREE_SPOTS[7].0, TREE_SPOTS[7].1, 1.7),
    (TREE_SPOTS[8].0, TREE_SPOTS[8].1, 1.7),
    (TREE_SPOTS[9].0, TREE_SPOTS[9].1, 1.7),
    // Pohon-pohon tetap di sekitar desa/kebun/bengkel.
    (-10., -1., 1.2),
    (4., 10., 1.4),
    (6., 15., 1.2),
    (-104., 30., 1.2),
    (-90., 16., 1.2),
    (52., 37., 1.2),
    (31., 32., 1.3),
    (49., -32., 1.2),
    (37., -38., 1.1),
    (46., -35., 1.2),
    (3., 242., 1.2),
    // Bangku-bangku tetap.
    (6., 3., 0.8),
    (31., 36., 0.8),
    (34., -26., 0.8),
    (-42., -14., 0.8),
    (-12. - 4.7, 25., 0.8),
    (-12. + 4.7, 25., 0.8),
    // Sumur, gerobak, perlengkapan kebun/bengkel.
    (3., 2.2, 1.0),
    (-8., -18.4, 1.0),
    (-13.5, 1.4, 1.5),
    (24., -18.2, 1.5),
    (35., -33., 0.65),
    (43., -29., 0.65),
    (45., -32., 0.65),
    (42.3, -33.5, 0.6),
    (43., 33., 0.9),
    (46., 33., 1.05),
    (50., 33., 1.1),
    (-99., 19., 0.9),
    (-91., 21., 0.85),
    // Taman Kenangan: prasasti, gerbang, pohon cypress.
    (-12., 13., 1.1),
    (-12. - 1.9, 27., 0.55),
    (-12. + 1.9, 27., 0.55),
    (-12. - 10.8, 12., 0.9),
    (-12. - 10.8, 16., 0.9),
    (-12. - 10.8, 22., 0.9),
    (-12. - 10.8, 26., 0.9),
    (-12. + 10.8, 12., 0.9),
    (-12. + 10.8, 16., 0.9),
    (-12. + 10.8, 22., 0.9),
    (-12. + 10.8, 26., 0.9),
    // Portal/altar Ruang Resonansi.
    (hub::HUB_PORTAL.0, hub::HUB_PORTAL.1, 1.15),
];

fn hit(x: f32, z: f32, cx: f32, cz: f32, radius: f32) -> bool {
    let limit = radius + PLAYER_RADIUS;
    let dx = x - cx;
    let dz = z - cz;
    dx * dx + dz * dz < limit * limit
}

/// Cek tabrakan dengan objek statis di permukaan.
pub fn solid_at(world: &World, x: f32, z: f32) -> bool {
    if world.in_abyss || world.journal.visit.is_some() {
        return false;
    }
    if x.abs() > WORLD_LIMIT + 2.0 || z.abs() > WORLD_LIMIT + 2.0 {
        return true;
    }
    // Bangunan/rumah: footprint tepat di belakang pintu masuk.
    for h in crate::interior::buildings(world.journal.clinic) {
        if hit(x, z, h.door.x, h.door.y - 1.7, 2.0) {
            return true;
        }
    }
    for &(cx, cz, r) in STATIC_CIRCLES {
        if hit(x, z, cx, cz, r) {
            return true;
        }
    }
    // Perabot & pohon di sekitar tiap situs/daerah.
    for (i, &(_, _, sx, sz)) in crate::expedition::SITES.iter().enumerate() {
        // Pohon maple di kanan-kiri jalan masuk situs.
        for s in [-1.0f32, 1.0] {
            if i == 4 && s > 0.0 {
                continue;
            }
            if hit(x, z, sx + 13.3 * s, sz - 6.0, 1.0) {
                return true;
            }
            // Pohon apel situs kebun.
            if i == 2 && hit(x, z, sx + 6.0 * s, sz + 7.0, 0.9) {
                return true;
            }
        }
        // Bangku & tenda situs/kemah.
        let benches: &[(f32, f32)] = match i {
            1 => &[(6., 8.)],
            3 => &[(8., 7.)],
            4 => &[(-9., 1.)],
            5 => &[(-8., 8.), (8., 2.), (8., 7.)],
            _ => &[],
        };
        for &(dx, dz) in benches {
            if hit(x, z, sx + dx, sz + dz, 0.75) {
                return true;
            }
        }
        if i == 0 {
            for dx in [-9.0, 1.0] {
                if hit(x, z, sx + dx, sz + 7.0, 1.4) {
                    return true;
                }
            }
        }
    }
    for &(_, sx, sz) in &landscape::VILLAGE[1..3] {
        for i in 0..4 {
            for s in [-1.0f32, 1.0] {
                let u = sx + s * (4.0 + i as f32 * 2.65);
                if hit(x, z, u, sz - 6.0, 1.0) {
                    return true;
                }
            }
        }
        if hit(x, z, sx - 6.0, sz + 3.0, 0.75)
            || hit(x, z, sx + 6.0, sz + 3.0, 0.75)
            || hit(x, z, sx - 5.0, sz - 2.0, 1.4)
            || hit(x, z, sx + 5.0, sz - 1.0, 0.8)
        {
            return true;
        }
    }
    for (sx, sz) in [
        (-196., -246.),
        (-94., -246.),
        (224., -224.),
        (125., -224.),
        (-196., 245.),
        (-100., 245.),
        (224., 244.),
        (90., 244.),
        (78., -88.),
        (176., 125.),
    ] {
        if hit(x, z, sx - 5.0, sz - 3.0, 1.3)
            || hit(x, z, sx - 6.0, sz - 1.0, 0.6)
            || hit(x, z, sx + 4.0, sz + 4.0, 0.75)
        {
            return true;
        }
    }
    // Rumpun pohon di pinggir peta.
    for &(sx, sz) in &[
        (-260.0, -244.0),
        (-108.0, -252.0),
        (84.0, -252.0),
        (256.0, -228.0),
        (-260.0, 76.0),
        (272.0, 72.0),
        (-256.0, 256.0),
        (-116.0, 256.0),
        (88.0, 260.0),
        (256.0, 248.0),
    ] {
        for &(dx, dz) in &[(-4., 2.), (0., -3.), (3., 1.), (5., 5.), (-2., 6.)] {
            if hit(x, z, sx + dx, sz + dz, 1.5) {
                return true;
            }
        }
    }
    frontier_solid_at(world, x, z)
}

/// Pohon/batu prosedural di frontier; logika reservasi disamakan dengan `scene::draw_frontier`.
fn frontier_solid_at(world: &World, x: f32, z: f32) -> bool {
    const CELL: f32 = 8.0;
    let cx = (x / CELL).floor() as i32;
    let cz = (z / CELL).floor() as i32;
    for iz in cz - 1..=cz + 1 {
        for ix in cx - 1..=cx + 1 {
            let seed = (ix as u32).wrapping_mul(73856093) ^ (iz as u32).wrapping_mul(19349663);
            let fx = (ix as f32 + 0.18 + (seed % 61) as f32 / 100.) * CELL;
            let fz = (iz as f32 + 0.18 + ((seed >> 9) % 61) as f32 / 100.) * CELL;
            if fx.abs().max(fz.abs()) > WORLD_LIMIT - 2. {
                continue;
            }
            if landscape::reserved(fx, fz)
                || crate::interior::buildings(world.journal.clinic)
                    .any(|b| (fx - b.door.x).abs() < 5. && (fz - b.door.y).abs() < 4.)
                || (fx - world.river.center_x).abs() < world.river.half_width + 3.
                || crate::scene::VILLAGE_ROADS
                    .iter()
                    .any(|&(rx, rz, w, h)| (fx - rx).abs() < w + 3. && (fz - rz).abs() < h + 3.)
                || crate::expedition::SITES
                    .iter()
                    .any(|s| (fx - s.2).abs() < 16. && (fz - s.3).abs() < 14.)
                || world
                    .plots
                    .iter()
                    .any(|p| (fx - p.x).abs() < 4. && (fz - p.z).abs() < 4.)
                || Vec2::new(fx, fz).distance_to(Vec2::new(PORTAL_X, PORTAL_Z)) < 12.
                || Vec2::new(fx, fz).distance_to(Vec2::new(HOUSE_X, HOUSE_Z)) < 9.
                || Vec2::new(fx, fz)
                    .distance_to(Vec2::new(hub::HUB_PORTAL.0, hub::HUB_PORTAL.1))
                    < 10.
            {
                continue;
            }
            let feature_radius = if seed % 5 < 3 { 1.0 } else { 0.85 };
            if hit(x, z, fx, fz, feature_radius) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rumah_pohon_bangku_dan_altar_punya_hitbox() {
        let world = World::new();
        assert!(!solid_at(&world, 0.0, 0.0), "spawn tetap bebas");
        assert!(solid_at(&world, HOUSE_X, HOUSE_Z), "rumah menghalangi");
        assert!(solid_at(&world, -104.0, 30.0), "pohon cypress menghalangi");
        assert!(solid_at(&world, 6.0, 3.0), "bangku menghalangi");
        assert!(
            solid_at(&world, hub::HUB_PORTAL.0, hub::HUB_PORTAL.1),
            "altar Ruang Resonansi menghalangi"
        );
    }
}
