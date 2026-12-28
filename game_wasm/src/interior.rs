//! Stable building IDs keep saved interiors mapped to their original doorway.
use crate::assets::Assets;
use crate::expedition::SITES;
use crate::hub;
use crate::math::Vec2;
use crate::render::{Canvas, Style};
use crate::world::{World, HOUSE_X, HOUSE_Z};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub id: usize,
    pub feet: Vec2,
}

pub struct House {
    pub id: usize,
    pub door: Vec2,
    pub name: &'static str,
    pub style: &'static str,
    pub service: Option<usize>,
}

const STOPS: &[(f32, f32)] = &[
    (4., -1.),
    (64., -15.),
    (188., -15.),
    (-64., -15.),
    (-144., -15.),
    (-240., -15.),
    (20., -90.),
    (20., 85.),
    (20., 156.),
    (-204., -82.),
    (-204., 86.),
    (216., 96.),
    (96., 169.),
    (116., -172.),
    (-128., -155.),
    (-154., 161.),
];

pub fn buildings(clinic: bool) -> impl Iterator<Item = House> {
    let basic = [
        House {
            id: 0,
            door: Vec2::new(HOUSE_X, HOUSE_Z),
            name: "Pondok pemain",
            style: "pondok",
            service: None,
        },
        House {
            id: 1,
            door: Vec2::new(-6., 2.8),
            name: "Kincir desa",
            style: "kincir",
            service: Some(2),
        },
        House {
            id: 2,
            door: Vec2::new(36., 33.),
            name: "Kincir kebun",
            style: "kincir",
            service: Some(2),
        },
        House {
            id: 3,
            door: Vec2::new(-183., 162.),
            name: "Klinik Apotek Barat",
            style: "apotek",
            service: Some(4),
        },
    ];
    let villages = SITES.iter().enumerate().flat_map(|(i, &(name, _, x, z))| {
        let style = [
            "pasar",
            "bengkel",
            "kebun",
            "ekspedisi",
            "herbal",
            "penginapan",
        ][i];
        [
            House {
                id: 4 + 2 * i,
                door: Vec2::new(x - 5., z - 6.5),
                name: "Rumah warga",
                style: "pondok",
                service: None,
            },
            House {
                id: 5 + 2 * i,
                door: Vec2::new(x + 6., z - 7.),
                name,
                style,
                service: Some(i),
            },
        ]
    });
    let inns = STOPS.iter().enumerate().map(|(i, &(x, z))| House {
        id: i + 16,
        door: Vec2::new(x, z),
        name: "Kedai perjalanan",
        style: "kedai",
        service: Some(5),
    });
    basic
        .into_iter()
        .filter(move |h| h.id != 3 || clinic)
        .chain(villages)
        .chain(inns)
}

fn clear(x: f32, y: f32) -> bool {
    (32.0..=288.).contains(&x)
        && (65.0..=150.).contains(&y)
        && !((112.0..=208.).contains(&x) && y < 82.)
        && !(x < 91. && (y < 81. || x < 72. && y < 115. || y > 117.))
        && !(x > 226. && (y < 80. || x > 238. && y > 91.))
}

impl Visit {
    pub fn valid(self, world: &World) -> bool {
        if hub::is_hub_id(self.id) {
            return !world.in_abyss
                && hub::hub_clear(self.feet.x, self.feet.y)
                && world
                    .player
                    .pos
                    .distance_to(Vec2::new(hub::HUB_PORTAL.0, hub::HUB_PORTAL.1))
                    < 3.0;
        }
        !world.in_abyss
            && clear(self.feet.x, self.feet.y)
            && buildings(world.journal.clinic)
                .any(|h| h.id == self.id && h.door.distance_to(world.player.pos) < 2.5)
    }
    fn at_exit(self) -> bool {
        (self.feet.x - 160.).abs() <= 21. && self.feet.y >= 133.
    }
    fn at_counter(self) -> bool {
        (self.feet.x - 160.).abs() <= 42. && self.feet.y <= 97.
    }
    fn walk(&mut self, step: Vec2, hub_mode: bool) {
        let walkable: fn(f32, f32) -> bool = if hub_mode { hub::hub_clear } else { clear };
        if walkable(self.feet.x + step.x, self.feet.y) {
            self.feet.x += step.x
        }
        if walkable(self.feet.x, self.feet.y + step.y) {
            self.feet.y += step.y
        }
    }
}

impl World {
    pub fn room(&self) -> Option<House> {
        let visit = self.journal.visit?;
        buildings(self.journal.clinic).find(|h| h.id == visit.id)
    }

    pub fn doorway(&self) -> Option<House> {
        if self.in_abyss || self.journal.visit.is_some() {
            return None;
        }
        buildings(self.journal.clinic).find(|h| {
            let delta = self.player.pos.sub(h.door);
            delta.x.abs() <= 1.5 && (-0.55..=1.9).contains(&delta.y)
        })
    }

    pub fn room_prompt(&self) -> Option<String> {
        if let Some(h) = self.doorway() {
            return Some(format!("E · Masuk {}", h.name));
        }
        let v = self.journal.visit?;
        if hub::is_hub_id(v.id) {
            if hub::at_exit(v.feet) {
                return Some(if v.id == hub::HUB_ID {
                    "E · Keluar ke desa".into()
                } else {
                    "E · Kembali ke Ruang Resonansi".into()
                });
            }
            if v.id == hub::HUB_ID {
                if let Some(i) = hub::near_station(v.feet) {
                    let s = &hub::STATIONS[i];
                    return Some(format!("E · Portal demo {} · {}", s.topic, s.title));
                }
                return Some(format!("{} · Pilih portal demo di utara", hub::HUB_NAME));
            }
            return Some(hub::demo_prompt(self, v.id, v.feet));
        }
        let h = self.room()?;
        if v.at_exit() {
            return Some("E · Keluar ke desa".into());
        }
        if v.at_counter() {
            return Some(match h.service {
                Some(4) if self.journal.clinic => "E · Beli ramuan · 2 koin".into(),
                Some(i) => format!("E · {}", SITES[i].1),
                None => "E · Baca catatan di meja".into(),
            });
        }
        Some(format!("{} · Meja di utara, pintu di selatan", h.name))
    }

    pub fn use_room(&mut self) -> bool {
        if let Some(v) = self.journal.visit {
            if hub::is_hub_id(v.id) {
                if hub::at_exit(v.feet) {
                    if v.id == hub::HUB_ID {
                        self.journal.visit = None;
                        self.player.pos = Vec2::new(hub::HUB_PORTAL.0, hub::HUB_PORTAL.1 + 3.2);
                        self.player.moving = false;
                        self.toast("Kembali ke desa.");
                    } else {
                        self.journal.visit = Some(Visit {
                            id: hub::HUB_ID,
                            feet: hub::HUB_START,
                        });
                        self.player.moving = false;
                        self.toast("Kembali ke Ruang Resonansi.");
                    }
                } else if v.id == hub::HUB_ID {
                    if let Some(i) = hub::near_station(v.feet) {
                        self.journal.visit = Some(Visit {
                            id: hub::DEMO_IDS[i],
                            feet: hub::DEMO_START,
                        });
                        self.journal.hub_seen[i] = true;
                        let s = &hub::STATIONS[i];
                        self.hub_last = Some((i, hub::demo_report(i)));
                        self.player.moving = false;
                        self.toast(&format!("Portal demo {} · {}", s.topic, s.title));
                    } else {
                        self.toast("Pilih portal demo di dinding utara.");
                    }
                } else if let Some(action) = hub::demo_action(v.id, v.feet) {
                    hub::interact_demo(self, v.id, action);
                } else {
                    self.toast("Dekati objek demo untuk mencoba mekaniknya.");
                }
                return true;
            }
        }
        if let Some(h) = self.doorway() {
            self.player.pos = h.door.add(Vec2::new(0., 1.));
            self.journal.visit = Some(Visit {
                id: h.id,
                feet: Vec2::new(160., 138.),
            });
            self.player.attack_cd = 0.;
            self.dash_left = 0.;
            self.player.moving = false;
            self.toast(h.name);
            return true;
        }
        let Some(v) = self.journal.visit else {
            return false;
        };
        if v.at_exit() {
            self.journal.visit = None;
            self.player.moving = false;
            self.toast("Kembali ke desa.");
        } else if v.at_counter() {
            if let Some(i) = self.room().and_then(|h| h.service) {
                self.district_service(i)
            } else {
                self.toast("Mira menjual benih. Bawa 2 gandum ke Toran untuk kompas ekspedisi.");
            }
        }
        true
    }

    pub fn walk_inside(&mut self, dt: f32) {
        let dir = self.input_direction();
        let wind_factor = if self
            .journal
            .visit
            .is_some_and(|v| v.id == hub::DEMO_IDS[4])
            && dir.norm() > 0.0
        {
            hub::demo_wind_factor(self, dir)
        } else {
            1.0
        };
        if let Some(v) = &mut self.journal.visit {
            if dir.norm() > 0. { self.journal.facing = dir; }
            let hub_mode = hub::is_hub_id(v.id);
            v.walk(dir.scale(dt * 65. * wind_factor), hub_mode);
            self.player.moving = dir.norm() > 0.;
            self.player.anim_timer += dt;
            self.journal.stamina = (self.journal.stamina + 17. * dt).min(100.);
        }
    }
}

pub fn render(world: &World, assets: &Assets, canvas: &mut Canvas) -> bool {
    let Some(visit) = world.journal.visit else {
        return false;
    };
    if hub::is_hub_id(visit.id) {
        render_hub(world, assets, canvas, visit);
        return true;
    }
    let Some(h) = world.room() else { return false };
    let bg = &assets.village[format!("room_{}", h.style).as_str()];
    let (cw, ch) = (canvas.w as f32, canvas.h as f32);
    let scale = (cw / 320.0).max(ch / 180.0);
    let (cx, cy) = (cw / 2.0, ch / 2.0);
    let (bw, bh) = (bg.w as f32, bg.h as f32);
    for y in 0..canvas.h as usize {
        for x in 0..canvas.w as usize {
            let lx = ((x as f32 + 0.5 - cx) / scale + 160.0).clamp(0.0, bw - 0.001);
            let ly = ((y as f32 + 0.5 - cy) / scale + 90.0).clamp(0.0, bh - 0.001);
            let pixel = bg.pixel(lx as u32, ly as u32);
            let out = (y * canvas.w + x) * 4;
            canvas.pixels[out..out + 4].copy_from_slice(&pixel);
        }
    }
    let sprite = assets.lumi.frame(world);
    let sx = (visit.feet.x - 160.0) * scale + cx;
    let sy = (visit.feet.y - 90.0) * scale + cy;
    let ps = scale * crate::lumi::CHARACTER_SCALE;
    canvas.draw_sprite(
        sprite,
        sx,
        sy - crate::lumi::FEET_OFFSET * ps,
        0.,
        ps,
        Style::new(1.),
    );
    true
}

fn fill_rect(room: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, color: [u8; 4]) {
    for y in y0..y1 {
        for x in x0..x1 {
            room.set(x, y, color);
        }
    }
}

fn draw_line_px(room: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, color: [u8; 4]) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        room.blend(
            (x0 + (x1 - x0) * t) as i32,
            (y0 + (y1 - y0) * t) as i32,
            color,
        );
    }
}

fn draw_ring_px(room: &mut Canvas, cx: f32, cy: f32, radius: f32, color: [u8; 4]) {
    let steps = 40;
    for i in 0..steps {
        let a = i as f32 * std::f32::consts::TAU / steps as f32;
        room.blend(
            (cx + a.cos() * radius) as i32,
            (cy + a.sin() * radius) as i32,
            color,
        );
    }
}

fn draw_exit_mat(room: &mut Canvas, accent: [u8; 3]) {
    fill_rect(room, 126, 146, 194, 176, [82, 66, 54, 255]);
    fill_rect(room, 132, 150, 188, 174, [150, 122, 82, 255]);
    fill_rect(
        room,
        134,
        152,
        186,
        154,
        [
            accent[0].saturating_add(30),
            accent[1].saturating_add(30),
            accent[2].saturating_add(30),
            255,
        ],
    );
    for k in 0..5 {
        let y = 156 + k * 3;
        fill_rect(room, 156, y, 164, y + 2, [212, 177, 110, 255]);
    }
}

fn draw_room_shell(room: &mut Canvas, accent: [u8; 3], warm: bool) {
    let wall = if warm {
        [39, 38, 62, 255]
    } else {
        [
            (20 + accent[0] / 10) as u8,
            (22 + accent[1] / 10) as u8,
            (36 + accent[2] / 10) as u8,
            255,
        ]
    };
    fill_rect(room, 0, 0, 320, 80, wall);
    for y in 80..180 {
        for x in 0..320 {
            let tile = ((x / 20) + (y / 20)) & 1 == 0;
            let color = if warm {
                if tile {
                    [74, 72, 98, 255]
                } else {
                    [65, 63, 87, 255]
                }
            } else if tile {
                [
                    (48 + accent[0] / 8) as u8,
                    (46 + accent[1] / 8) as u8,
                    (68 + accent[2] / 8) as u8,
                    255,
                ]
            } else {
                [
                    (42 + accent[0] / 8) as u8,
                    (40 + accent[1] / 8) as u8,
                    (62 + accent[2] / 8) as u8,
                    255,
                ]
            };
            room.set(x, y, color);
        }
    }
    fill_rect(
        room,
        18,
        70,
        302,
        76,
        if warm {
            [120, 104, 155, 255]
        } else {
            [
                accent[0].saturating_add(35),
                accent[1].saturating_add(35),
                accent[2].saturating_add(35),
                255,
            ]
        },
    );
    fill_rect(room, 0, 0, 18, 180, [28, 27, 47, 255]);
    fill_rect(room, 302, 0, 320, 180, [28, 27, 47, 255]);
}

fn blit_room(canvas: &mut Canvas, room: &Canvas, visit: Visit, world: &World, assets: &Assets) {
    let (cw, ch) = (canvas.w as f32, canvas.h as f32);
    let scale = (cw / 320.0).max(ch / 180.0);
    let (cx, cy) = (cw / 2.0, ch / 2.0);
    for y in 0..canvas.h {
        for x in 0..canvas.w {
            let lx = ((x as f32 + 0.5 - cx) / scale + 160.0).clamp(0.0, 319.999) as u32;
            let ly = ((y as f32 + 0.5 - cy) / scale + 90.0).clamp(0.0, 179.999) as u32;
            let src = (ly as usize * room.w + lx as usize) * 4;
            let out = (y * canvas.w + x) * 4;
            canvas.pixels[out..out + 4].copy_from_slice(&room.pixels[src..src + 4]);
        }
    }
    let sprite = assets.lumi.frame(world);
    let sx = (visit.feet.x - 160.0) * scale + cx;
    let sy = (visit.feet.y - 90.0) * scale + cy;
    let ps = scale * crate::lumi::CHARACTER_SCALE;
    canvas.draw_sprite(
        sprite,
        sx,
        sy - crate::lumi::FEET_OFFSET * ps,
        0.0,
        ps,
        Style::new(1.0),
    );
}

/// Ruang demo safe: lantai terang, enam portal demo di dinding utara, dan
/// karpet keluar di selatan.
fn render_hub(world: &World, assets: &Assets, canvas: &mut Canvas, visit: Visit) {
    let mut room = Canvas::new(320, 180);
    if visit.id == hub::HUB_ID {
        draw_room_shell(&mut room, [140, 150, 255], true);
        draw_exit_mat(&mut room, [140, 150, 255]);
        let nearby = hub::near_station(visit.feet);
        for (i, s) in hub::STATIONS.iter().enumerate() {
            let seen = world.journal.hub_seen.get(i).copied().unwrap_or(false);
            let active = nearby == Some(i);
            let accent = if active {
                [
                    s.accent[0].saturating_add(35),
                    s.accent[1].saturating_add(35),
                    s.accent[2].saturating_add(35),
                ]
            } else {
                s.accent
            };
            let x = s.x as i32;
            let y = s.y as i32;
            fill_rect(&mut room, x - 15, y - 8, x + 15, y + 14, [28, 28, 50, 255]);
            fill_rect(
                &mut room,
                x - 13,
                y - 6,
                x + 13,
                y + 10,
                [accent[0], accent[1], accent[2], 255],
            );
            fill_rect(&mut room, x - 13, y + 10, x + 13, y + 14, [22, 21, 38, 255]);
            room.draw_sprite(&assets.portal, s.x, s.y + 1.0, 0.0, 0.48, Style::new(1.0));
            let glow = if active {
                0.85
            } else if seen {
                0.42
            } else {
                0.20
            };
            crate::atmosphere::glow(&mut room, s.x, s.y + 1.0, 20.0, accent, glow);
        }
    } else {
        let idx = hub::demo_index(visit.id).unwrap_or(0);
        let s = &hub::STATIONS[idx];
        draw_room_shell(&mut room, s.accent, false);
        draw_exit_mat(&mut room, s.accent);
        draw_demo_room(world, assets, &mut room, idx, s);
    }
    blit_room(canvas, &room, visit, world, assets);
}

fn draw_demo_room(
    world: &World,
    assets: &Assets,
    room: &mut Canvas,
    idx: usize,
    station: &hub::HubStation,
) {
    let accent = station.accent;
    // Lantai sorot di bawah objek demo.
    fill_rect(
        room,
        110,
        82,
        210,
        136,
        [
            (accent[0] as f32 * 0.22) as u8,
            (accent[1] as f32 * 0.22) as u8,
            (accent[2] as f32 * 0.22) as u8,
            255,
        ],
    );
    match idx {
        0 => {
            // Jembatan: celah air di kanan pads, jembatan terbuka bila basis benar.
            fill_rect(room, 146, 90, 190, 126, [40, 88, 124, 255]);
            for k in 0..4 {
                fill_rect(
                    room,
                    148 + k * 10,
                    94 + k * 8,
                    188,
                    96 + k * 8,
                    [86, 156, 186, 255],
                );
            }
            for (k, pad) in [hub::DEMO_PAD_A, hub::DEMO_PAD_B].iter().enumerate() {
                let chosen = world.demo.bridge_basis[k];
                let shard = crate::bridge::Bridge::new().shards[chosen];
                fill_rect(
                    room,
                    pad.x as i32 - 13,
                    pad.y as i32 - 12,
                    pad.x as i32 + 13,
                    pad.y as i32 + 12,
                    [30, 28, 50, 255],
                );
                fill_rect(
                    room,
                    pad.x as i32 - 11,
                    pad.y as i32 - 10,
                    pad.x as i32 + 11,
                    pad.y as i32 + 10,
                    [accent[0], accent[1], accent[2], 255],
                );
                draw_line_px(
                    room,
                    pad.x,
                    pad.y,
                    pad.x + shard.0[0] as f32 * 5.0,
                    pad.y - shard.0[1] as f32 * 5.0,
                    [24, 24, 40, 255],
                );
            }
            // Target jembatan.
            let tgt = hub::DEMO_BRIDGE;
            draw_ring_px(room, tgt.x, tgt.y, 16.0, [156, 220, 255, 255]);
            if world.demo.bridge_open {
                fill_rect(room, 146, 98, 190, 118, [150, 104, 60, 255]);
                for k in 0..4 {
                    fill_rect(room, 150 + k * 10, 100, 154 + k * 10, 116, [110, 74, 42, 255]);
                }
                crate::atmosphere::glow(room, 168.0, 108.0, 26.0, [255, 220, 140], 0.7);
            }
        }
        1 => {
            // Meja Tuning.
            fill_rect(room, 136, 92, 184, 118, [30, 28, 50, 255]);
            fill_rect(room, 138, 94, 182, 116, [116, 86, 54, 255]);
            room.draw_sprite(
                &assets.village["resonator"],
                160.0,
                102.0,
                0.0,
                0.9,
                Style::new(1.0),
            );
            let col = if world.demo.tuning_ok {
                [130, 245, 170, 255]
            } else {
                [255, 196, 110, 255]
            };
            draw_ring_px(room, 160.0, 80.0, 10.0, col);
            fill_rect(room, 156, 76, 164, 84, col);
            if world.demo.tuning_ok {
                draw_line_px(room, 160.0, 94.0, 160.0, 84.0, [130, 245, 170, 200]);
                crate::atmosphere::glow(room, 160.0, 80.0, 18.0, [130, 245, 170], 0.65);
            }
        }
        2 => {
            // Gerbang Eigen: dua pilar + kristal; terbuka saat vektor eigen benar.
            for side in [-26.0f32, 26.0] {
                room.draw_sprite(
                    &assets.village["gatepost"],
                    160.0 + side,
                    104.0,
                    0.0,
                    1.0,
                    Style::new(1.0),
                );
            }
            let (scale, glow) = if world.demo.gate.open {
                (0.95, 0.85)
            } else {
                (0.7, 0.22)
            };
            room.draw_sprite(&assets.crystal, 160.0, 100.0, 0.0, scale, Style::new(1.0));
            crate::atmosphere::glow(room, 160.0, 96.0, 26.0, accent, glow);
        }
        3 => {
            // Ruang gema: tiga lampu hasil (Tangga/Jebakan/Pulang).
            room.draw_sprite(&assets.portal, 160.0, 104.0, 0.0, 0.6, Style::new(1.0));
            for k in 0..3 {
                let x = 118.0 + k as f32 * 42.0;
                let lit = world.demo.echo_outcome == (k as u8 + 1);
                let col = match k {
                    0 => [140, 255, 220, 255],
                    1 => [255, 120, 130, 255],
                    _ => [140, 170, 255, 255],
                };
                fill_rect(
                    room,
                    x as i32 - 9,
                    108,
                    x as i32 + 9,
                    124,
                    if lit { col } else { [48, 46, 70, 255] },
                );
                if lit {
                    crate::atmosphere::glow(room, x, 116.0, 18.0, [
                        col[0], col[1], col[2],
                    ], 0.75);
                }
            }
        }
        4 => {
            // Angin lembah: garis partikel searah vektor angin + kincir penanda.
            let dir = world.demo.wind_dir;
            for k in 0..14 {
                let base_x = 40.0 + (k as f32 * 37.0 % 240.0);
                let base_y = 90.0 + (k as f32 * 17.0 % 54.0);
                let drift = (world.elapsed * 28.0 + k as f32 * 13.0) % 90.0;
                let x = base_x + dir.x * drift;
                let y = base_y + dir.y * drift;
                draw_line_px(
                    room,
                    x,
                    y,
                    x + dir.x * 7.0,
                    y + dir.y * 7.0,
                    [200, 230, 255, 190],
                );
            }
            room.draw_sprite(
                &assets.village["flag"],
                160.0,
                104.0,
                0.0,
                1.2,
                Style::new(1.0),
            );
            draw_line_px(
                room,
                160.0,
                96.0,
                160.0 + dir.x * 18.0,
                96.0 + dir.y * 18.0,
                [255, 230, 140, 255],
            );
            crate::atmosphere::glow(room, 160.0, 96.0, 24.0, accent, 0.45);
        }
        _ => {
            // Prisma: garis vektor dari pusat ke hasil transformasi + cincin target.
            let center = Vec2::new(160.0, 112.0);
            let (vx, vy, ok) = match world.demo.prism_step % 3 {
                0 => (2.0, 1.0, false),
                1 => (2.0, 0.0, false),
                _ => (0.0, 2.0, true),
            };
            let target = Vec2::new(center.x + 0.0, center.y - 32.0);
            draw_ring_px(room, target.x, target.y, 12.0, [190, 140, 255, 255]);
            let end = Vec2::new(center.x + vx * 16.0, center.y - vy * 16.0);
            draw_line_px(
                room,
                center.x,
                center.y,
                end.x,
                end.y,
                [110, 240, 220, 255],
            );
            room.draw_sprite(&assets.crystal, end.x, end.y, 0.0, 0.42, Style::new(1.0));
            if ok || world.demo.tuning_ok {
                crate::atmosphere::glow(room, target.x, target.y, 18.0, accent, 0.65);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{BTN_DOWN, BTN_UP};
    #[test]
    fn hub_renders_and_can_be_walked() {
        let assets = Assets::load();
        let mut canvas = Canvas::new(320, 180);
        let mut w = World::new();
        w.player.pos = Vec2::new(hub::HUB_PORTAL.0, hub::HUB_PORTAL.1);
        w.interact();
        assert_eq!(w.journal.visit.unwrap().id, hub::HUB_ID);
        assert!(render(&w, &assets, &mut canvas));
        w.set_input(BTN_UP);
        for _ in 0..40 {
            w.update(1.0 / 60.0);
        }
        let feet = w.journal.visit.unwrap().feet;
        assert!(feet.y < hub::HUB_START.y, "pemain bisa berjalan ke arah stasiun");
        w.set_input(0);
    }

    #[test]
    fn all_doors_render_save_and_return_to_the_same_building() {
        let assets = Assets::load();
        let mut canvas = Canvas::new(320, 180);
        assert_eq!(buildings(true).count(), 32);
        for h in buildings(true) {
            let mut w = World::new();
            w.bridge.open = true;
            w.journal.clinic = true;
            w.player.pos = h.door;
            assert!(w.prompt().contains("Masuk"), "{}", h.name);
            w.interact();
            assert_eq!(w.room().unwrap().id, h.id);
            assert!(render(&w, &assets, &mut canvas));
            w.set_input(BTN_UP);
            for _ in 0..65 {
                w.update(1. / 60.)
            }
            assert!(w.journal.visit.unwrap().at_counter());
            assert!(!w.travel(0));
            let mut saved = World::new();
            saved.load(&w.save());
            assert_eq!(saved.room().unwrap().id, h.id);
            saved.set_input(BTN_DOWN);
            for _ in 0..65 {
                saved.update(1. / 60.)
            }
            assert!(saved.prompt().contains("Keluar"));
            saved.interact();
            assert!(saved.room().is_none());
            assert_eq!(saved.doorway().unwrap().id, h.id);
        }
    }
}
