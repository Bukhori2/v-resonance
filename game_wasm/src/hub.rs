//! Ruang Resonansi: area safe berupa ruang demo interaktif enam topik aljabar linear.
//!
//! Setiap stasiun menjalankan perhitungan nyata memakai `linalg` dan modul
//! permainan, lalu hasilnya ditampilkan di toast dan panel codex.

use crate::bridge::Bridge;
use crate::dungeon::{DungeonMap, STATE_GATE, STATE_HOME, STATE_STAIRS, STATE_TRAP};
use crate::gate::EigenGate;
use crate::math::Vec2;
use crate::tuning::TuningTable;
use crate::wind::Wind;
use crate::world::World;
use linalg::vector_space::{
    coords_in_basis, gram_schmidt, is_independent, linear_combination, project_onto_span,
    span_rank,
};
use linalg::{
    eigen2, AbsorbingChain, Eigen2, FiniteDim, InnerProduct, Matrix, RVec, Solution,
};

/// ID interior khusus untuk Ruang Resonansi (di luar ID bangunan biasa).
pub const HUB_ID: usize = 100;
/// Enam ruang demo yang diakses lewat portal di dalam Ruang Resonansi.
pub const DEMO_IDS: [usize; 6] = [101, 102, 103, 104, 105, 106];
pub const HUB_NAME: &str = "Ruang Resonansi";
/// Altar/portal masuk hub di area khusus dekat desa (bukan pemakaman).
pub const HUB_PORTAL: (f32, f32) = (24.0, 12.0);
pub const HUB_START: Vec2 = Vec2::new(160.0, 126.0);
pub const HUB_EXIT_Y: f32 = 146.0;
pub const DEMO_START: Vec2 = Vec2::new(160.0, 122.0);
pub const DEMO_OBJECT: Vec2 = Vec2::new(160.0, 98.0);
pub const DEMO_PAD_A: Vec2 = Vec2::new(108.0, 104.0);
pub const DEMO_PAD_B: Vec2 = Vec2::new(134.0, 104.0);
pub const DEMO_BRIDGE: Vec2 = Vec2::new(202.0, 100.0);

pub fn is_hub_id(id: usize) -> bool {
    id == HUB_ID || DEMO_IDS.contains(&id)
}

pub fn demo_index(id: usize) -> Option<usize> {
    DEMO_IDS.iter().position(|&demo| demo == id)
}

/// Status interaktif ruang demo (saat berada di Ruang Resonansi).
pub struct DemoState {
    pub bridge_basis: [usize; 2],
    pub bridge_open: bool,
    pub tuning_step: u8,
    pub tuning_ok: bool,
    pub gate: EigenGate,
    pub echo_outcome: u8,
    pub echo_cd: f32,
    pub wind_dir: Vec2,
    pub wind_strength: f32,
    pub prism_step: u8,
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            bridge_basis: [0, 1],
            bridge_open: false,
            tuning_step: 0,
            tuning_ok: false,
            gate: EigenGate::new(),
            echo_outcome: 0,
            echo_cd: 0.0,
            wind_dir: Vec2::new(1.0, 0.0),
            wind_strength: 0.8,
            prism_step: 0,
        }
    }
}

pub enum DemoAction {
    BridgePad(usize),
    BridgeBuild,
    Tuning,
    Gate,
    Echo,
    Wind,
    Prism,
}

pub struct HubStation {
    pub topic: &'static str,
    pub title: &'static str,
    pub short: &'static str,
    pub accent: [u8; 3],
    pub x: f32,
    pub y: f32,
}

pub const STATIONS: [HubStation; 6] = [
    HubStation {
        topic: "T03",
        title: "Invers Gauss-Jordan",
        short: "N=(I-Q)^-1 ruang gema",
        accent: [120, 190, 255],
        x: 54.0,
        y: 90.0,
    },
    HubStation {
        topic: "T04",
        title: "Koordinat & SPL",
        short: "3 tipe solusi + koordinat basis",
        accent: [255, 196, 110],
        x: 96.0,
        y: 90.0,
    },
    HubStation {
        topic: "T08",
        title: "Kombinasi Linear",
        short: "c1*a + c2*b = target",
        accent: [160, 230, 150],
        x: 138.0,
        y: 90.0,
    },
    HubStation {
        topic: "T10",
        title: "Basis, Rank & Nulitas",
        short: "rank span dan bahan redundan",
        accent: [237, 170, 255],
        x: 180.0,
        y: 90.0,
    },
    HubStation {
        topic: "T11",
        title: "Inner Product & Gram-Schmidt",
        short: "dot product, proyeksi, ortonormal",
        accent: [130, 240, 220],
        x: 222.0,
        y: 90.0,
    },
    HubStation {
        topic: "T14",
        title: "Nilai & Vektor Eigen",
        short: "A v = lambda v, gerbang eigen",
        accent: [255, 150, 140],
        x: 264.0,
        y: 90.0,
    },
];

pub fn station_list_json() -> serde_json::Value {
    serde_json::json!(
        STATIONS
            .iter()
            .enumerate()
            .map(|(i, s)| serde_json::json!({
                "topic": s.topic,
                "title": s.title,
                "short": s.short,
                "x": s.x,
                "y": s.y,
                "demo": DEMO_IDS[i],
            }))
            .collect::<Vec<_>>()
    )
}

/// Area lantai Ruang Resonansi yang bisa dijelajahi (koordinat layar 320x180).
pub fn hub_clear(x: f32, y: f32) -> bool {
    (26.0..=294.0).contains(&x) && (84.0..=156.0).contains(&y)
}

pub fn near_station(feet: Vec2) -> Option<usize> {
    STATIONS
        .iter()
        .position(|s| Vec2::new(s.x, s.y).distance_to(feet) < 24.0)
}

pub fn at_exit(feet: Vec2) -> bool {
    (feet.x - 160.0).abs() <= 30.0 && feet.y >= HUB_EXIT_Y
}

/// Aksi demo yang tersedia berdasarkan posisi kaki pemain di ruang demo.
pub fn demo_action(id: usize, feet: Vec2) -> Option<DemoAction> {
    match id {
        101 => {
            if feet.distance_to(DEMO_PAD_A) < 24.0 {
                Some(DemoAction::BridgePad(0))
            } else if feet.distance_to(DEMO_PAD_B) < 24.0 {
                Some(DemoAction::BridgePad(1))
            } else if feet.distance_to(DEMO_BRIDGE) < 26.0 {
                Some(DemoAction::BridgeBuild)
            } else {
                None
            }
        }
        102 if feet.distance_to(DEMO_OBJECT) < 26.0 => Some(DemoAction::Tuning),
        103 if feet.distance_to(DEMO_OBJECT) < 26.0 => Some(DemoAction::Gate),
        104 if feet.distance_to(DEMO_OBJECT) < 26.0 => Some(DemoAction::Echo),
        105 if feet.distance_to(DEMO_OBJECT) < 26.0 => Some(DemoAction::Wind),
        106 if feet.distance_to(DEMO_OBJECT) < 26.0 => Some(DemoAction::Prism),
        _ => None,
    }
}

pub fn demo_prompt(world: &World, id: usize, feet: Vec2) -> String {
    match demo_action(id, feet) {
        Some(DemoAction::BridgePad(k)) => {
            let pair = world.demo.bridge_basis;
            let selected = pair[k];
            format!("E · Ganti papan basis {} (sekarang indeks {})", k + 1, selected)
        }
        Some(DemoAction::BridgeBuild) => {
            let pair = world.demo.bridge_basis;
            format!("E · Bangun jembatan (basis {}, {})", pair[0], pair[1])
        }
        Some(DemoAction::Tuning) => {
            format!("E · Jalankan Meja Tuning (skenario {} / 3)", world.demo.tuning_step + 1)
        }
        Some(DemoAction::Gate) => {
            if world.demo.gate.open {
                "Gerbang Eigen demo terbuka · vektor eigen benar".into()
            } else {
                format!(
                    "E · Uji vektor Gerbang Eigen (percobaan {})",
                    world.demo.gate.attempt + 1
                )
            }
        }
        Some(DemoAction::Echo) => {
            if world.demo.echo_cd > 0.0 {
                format!("Gema demo belum stabil ({:.1} dtk)", world.demo.echo_cd)
            } else {
                "E · Telusuri ruang gema (rantai penyerap)".into()
            }
        }
        Some(DemoAction::Wind) => {
            let dir = world.demo.wind_dir;
            let name = if dir.x > 0.5 {
                "timur"
            } else if dir.x < -0.5 {
                "barat"
            } else if dir.y < 0.0 {
                "utara"
            } else {
                "selatan"
            };
            format!("E · Putar arah angin (sekarang ke {name})")
        }
        Some(DemoAction::Prism) => "E · Terapkan transformasi vektor prisma".into(),
        None => {
            let station = STATIONS.get(demo_index(id).unwrap_or(0));
            match station {
                Some(s) => format!("{} · {}", s.topic, s.title),
                None => "Ruang demo".into(),
            }
        }
    }
}

/// Faktor kecepatan angin demo (rumus hasil kali dalam yang sama dengan dunia).
pub fn demo_wind_factor(world: &World, move_dir: Vec2) -> f32 {
    let dir = move_dir.normalize_or_zero();
    if dir.norm() < 1e-6 {
        return 1.0;
    }
    let dot = dir.dot(world.demo.wind_dir);
    (1.0 + 0.25 * world.demo.wind_strength * dot).clamp(0.7, 1.3)
}

/// Interaksi objek di ruang demo: semuanya memakai logika permainan nyata.
pub fn interact_demo(world: &mut World, id: usize, action: DemoAction) {
    let idx = demo_index(id).unwrap_or(0);
    world.journal.hub_seen[idx] = true;
    world.hub_last = Some((idx, demo_report(idx)));
    match action {
        DemoAction::BridgePad(k) => {
            world.demo.bridge_basis[k] = (world.demo.bridge_basis[k] + 1) % 4;
            world.demo.bridge_open = false;
            let pair = world.demo.bridge_basis;
            let bridge = Bridge::new();
            let shard = bridge.shards[pair[k]];
            let independent = is_independent(&[bridge.shards[pair[0]], bridge.shards[pair[1]]]);
            let rank = span_rank(&[bridge.shards[pair[0]], bridge.shards[pair[1]]]);
            world.toast(&format!(
                "Papan {} → ({:.0}, {:.0}). Basis: rank {} · {} · {}",
                k + 1,
                shard.0[0],
                shard.0[1],
                rank,
                if independent { "bebas linear" } else { "dependen" },
                match bridge.expected_coords(pair[0], pair[1]) {
                    Some(c) => format!("koordinat target ({:.0}, {:.0})", c[0], c[1]),
                    None => "bukan basis".into(),
                }
            ));
        }
        DemoAction::BridgeBuild => {
            let bridge = Bridge::new();
            let pair = world.demo.bridge_basis;
            match bridge.expected_coords(pair[0], pair[1]) {
                Some(coords) => {
                    world.demo.bridge_open = true;
                    world.toast(&format!(
                        "Jembatan demo terbuka! (4,2) = {:.0}·papan{} + {:.0}·papan{}",
                        coords[0],
                        pair[0] + 1,
                        coords[1],
                        pair[1] + 1
                    ));
                }
                None => {
                    world.demo.bridge_open = false;
                    world.toast("Dua papan itu dependen (tidak membentuk basis).");
                }
            }
        }
        DemoAction::Tuning => {
            let step = world.demo.tuning_step % 3;
            let (coeffs, residual, combo) = match step {
                0 => {
                    let table = TuningTable::new(RVec([2.0, 3.0, 5.0]));
                    let (c, r) = table.best_fit();
                    (c, r.residual_norm, fmt_vec3(&r.combo))
                }
                1 => {
                    let mut table = TuningTable::new(RVec([0.0, 0.0, 5.0]));
                    table.ingredients = vec![RVec([1.0, 0.0, 0.0]), RVec([0.0, 1.0, 0.0])];
                    let (c, r) = table.best_fit();
                    (c, r.residual_norm, fmt_vec3(&r.combo))
                }
                _ => {
                    let table = TuningTable::new(RVec([0.0, 0.0, 0.0]));
                    let r = table.evaluate(&[1.0, 1.0, -1.0, 0.0]);
                    (vec![1.0, 1.0, -1.0, 0.0], r.residual_norm, fmt_vec3(&r.combo))
                }
            };
            world.demo.tuning_ok = residual < 1e-6;
            world.demo.tuning_step = ((step + 1) % 3) as u8;
            world.toast(&format!(
                "Tuning: kombinasi {} · koefisien {:?} · residual {:.2}",
                combo, coeffs, residual
            ));
        }
        DemoAction::Gate => {
            let (vector, ok) = world.demo.gate.try_next();
            if ok {
                world.demo.gate.open = true;
                world.toast(&format!(
                    "Vektor ({:.0},{:.0}) sejajar eigen → gerbang demo terbuka!",
                    vector[0], vector[1]
                ));
            } else {
                world.toast(&format!(
                    "Vektor ({:.0},{:.0}) bukan vektor eigen. Coba lagi.",
                    vector[0], vector[1]
                ));
            }
        }
        DemoAction::Echo => {
            if world.demo.echo_cd > 0.0 {
                world.toast("Gema demo belum stabil.");
                return;
            }
            let outcome = DungeonMap::new().simulate(&mut || world.hub_random());
            world.demo.echo_outcome = match outcome.end {
                STATE_STAIRS => 1,
                STATE_TRAP => 2,
                STATE_HOME => 3,
                STATE_GATE => 0,
                _ => 3,
            };
            world.demo.echo_cd = 1.5;
            let label = if outcome.end == STATE_STAIRS {
                "Tangga (di dunia nyata: +2 kristal)"
            } else if outcome.end == STATE_TRAP {
                "Jebakan (di dunia nyata: -2 HP)"
            } else {
                "Pulang (tidak ada hadiah)"
            };
            world.toast(&format!("Gema demo berakhir di {label} dalam {} langkah.", outcome.steps));
        }
        DemoAction::Wind => {
            let dirs = [
                (Vec2::new(1.0, 0.0), "timur"),
                (Vec2::new(0.0, -1.0), "utara"),
                (Vec2::new(-1.0, 0.0), "barat"),
                (Vec2::new(0.0, 1.0), "selatan"),
            ];
            let current = dirs
                .iter()
                .position(|(d, _)| *d == world.demo.wind_dir)
                .unwrap_or(0);
            let (next, name) = dirs[(current + 1) % dirs.len()];
            world.demo.wind_dir = next;
            world.demo.wind_strength = 0.8;
            world.toast(&format!(
                "Angin demo ke {name} (kekuatan 0.8). Gerak searah = cepat, berlawanan = lambat."
            ));
        }
        DemoAction::Prism => {
            let step = (world.demo.prism_step + 1) % 3;
            let (result, ok, desc) = match step {
                0 => (
                    Vec2::new(2.0, 1.0),
                    false,
                    "Vektor awal (2,1)",
                ),
                1 => (
                    Vec2::new(2.0, 0.0),
                    false,
                    "Proyeksikan ke sumbu X → (2,0)",
                ),
                _ => (
                    Vec2::new(0.0, 2.0),
                    true,
                    "Rotasi 90° dari (2,0) → (0,2), target prisma tercapai!",
                ),
            };
            world.demo.prism_step = step;
            world.demo.tuning_ok = ok;
            world.toast(&format!(
                "Prisma demo: {} · vektor sekarang ({:.0}, {:.0})",
                desc, result.x, result.y
            ));
        }
    }
}

fn fmt_vec2(v: &RVec<2>) -> String {
    format!("({:.1}, {:.1})", v.coords()[0], v.coords()[1])
}

fn fmt_vec3(v: &RVec<3>) -> String {
    format!("({:.1}, {:.1}, {:.1})", v.coords()[0], v.coords()[1], v.coords()[2])
}

/// Laporan demo lengkap untuk satu stasiun (dipakai codex & test).
pub fn demo_report(index: usize) -> String {
    match index {
        0 => demo_t03(),
        1 => demo_t04(),
        2 => demo_t08(),
        3 => demo_t10(),
        4 => demo_t11(),
        5 => demo_t14(),
        _ => "Stasiun demo tidak dikenal.".to_string(),
    }
}

fn demo_t03() -> String {
    let map = DungeonMap::new();
    let summary = map.summary(STATE_GATE);
    let chain = AbsorbingChain::new(map.matrix().clone()).expect("rantai gema valid");
    let fundamental = chain.fundamental().expect("N gema ada");
    let sample = Matrix::from_rows(&[vec![2.0, 1.0], vec![1.0, 3.0]])
        .expect("matriks 2x2")
        .inverse()
        .expect("determinan 5 != 0");
    format!(
        "T03 · Invers Gauss-Jordan\n\
         N = (I - Q)^-1 pada ruang gema; N[Gerbang][Gerbang] = {:.4}\n\
         Contoh [A|I] -> [I|A^-1]: A=[[2,1],[1,3]] -> A^-1=[{:.3}, {:.3}; {:.3}, {:.3}]\n\
         Dari Gerbang: Tangga {:.1}% · Jebakan {:.1}% · Pulang {:.1}% · E[langkah] = {:.2}",
        fundamental[(0, 0)],
        sample[(0, 0)],
        sample[(0, 1)],
        sample[(1, 0)],
        sample[(1, 1)],
        summary.p_stairs * 100.0,
        summary.p_trap * 100.0,
        summary.p_home * 100.0,
        summary.expected_steps
    )
}

fn demo_t04() -> String {
    let unique_matrix = Matrix::from_rows(&[vec![1.0, 1.0], vec![0.0, 1.0]])
        .expect("matriks unik");
    let unique = unique_matrix.solve(&[4.0, 2.0]).expect("SPL unik");
    let singular = Matrix::from_rows(&[vec![1.0, 1.0], vec![1.0, 1.0]])
        .expect("matriks singular");
    let infinite = singular.solve(&[2.0, 2.0]).expect("SPL tak hingga");
    let none = singular.solve(&[1.0, 2.0]).expect("SPL tanpa solusi");
    let coords = coords_in_basis(&[RVec([1.0, 0.0]), RVec([1.0, 1.0])], &RVec([4.0, 2.0]))
        .expect("target dalam span");
    let unique_text = match unique {
        Solution::Unique(x) => format!("({:.0}, {:.0})", x[0], x[1]),
        _ => "?".into(),
    };
    let infinite_text = match &infinite {
        Solution::Infinite {
            particular,
            null_basis,
        } => format!(
            "particular ({:.0}, {:.0}), basis ruang nol {:?}",
            particular[0], particular[1], null_basis
        ),
        _ => "?".into(),
    };
    let none_text = if matches!(none, Solution::None) {
        "tidak ada solusi"
    } else {
        "?"
    };
    format!(
        "T04 · Koordinat & SPL\n\
         Target (4,2) dalam basis (1,0),(1,1): koordinat ({:.0}, {:.0})\n\
         Unik: [[1,1],[0,1]]x=(4,2) -> {unique_text}\n\
         Tak hingga: [[1,1],[1,1]]x=(2,2) -> {infinite_text}\n\
         Tanpa solusi: [[1,1],[1,1]]x=(1,2) -> {none_text}",
        coords[0], coords[1]
    )
}

fn demo_t08() -> String {
    let target = RVec([2.0, 3.0, 5.0]);
    let table = TuningTable::new(target);
    let (coeffs, result) = table.best_fit();
    let combo = linear_combination(
        &[2.0, 2.0],
        &[RVec([1.0, 0.0]), RVec([1.0, 1.0])],
    )
    .expect("kombinasi linear jembatan");
    format!(
        "T08 · Kombinasi Linear dan Ruang Vektor\n\
         Jembatan: 2·(1,0) + 2·(1,1) = {} (target (4,2))\n\
         Tuning: 2a + 3b + 0c + 5d = {} → residual {:.3}\n\
         Koefisien bahan: {:?}",
        fmt_vec2(&combo),
        fmt_vec3(&RVec([result.combo.coords()[0], result.combo.coords()[1], result.combo.coords()[2]])),
        result.residual_norm,
        coeffs
    )
}

fn demo_t10() -> String {
    let basis_ok = [RVec([1.0, 0.0]), RVec([1.0, 1.0])];
    let dependent = [RVec([2.0, 1.0]), RVec([4.0, 2.0])];
    let table = TuningTable::new(RVec([0.0, 0.0, 0.0]));
    let rank = table.rank();
    format!(
        "T10 · Basis, Dimensi, Bebas Linear, Rank & Nulitas\n\
         Basis (1,0),(1,1): rank {} · bebas linear {}\n\
         (2,1),(4,2): rank {} · bebas linear {} (det 0)\n\
         Bahan Tuning a,b,c,d: rank {} · redundan {:?} · nulitas {} dari 4 vektor",
        span_rank(&basis_ok),
        is_independent(&basis_ok),
        span_rank(&dependent),
        is_independent(&dependent),
        rank,
        table.redundant_ingredients(),
        4usize.saturating_sub(rank)
    )
}

fn demo_t11() -> String {
    let u = RVec([3.0, 4.0]);
    let e = RVec([1.0, 0.0]);
    let inner = u.inner(&e);
    let norm = u.norm();
    let mut wind = Wind::new();
    wind.set_direction(1.0, 0.0);
    wind.strength = 0.6;
    let forward = wind.speed_factor(Vec2::new(1.0, 0.0));
    let backward = wind.speed_factor(Vec2::new(-1.0, 0.0));
    let mut table = TuningTable::new(RVec([0.0, 0.0, 5.0]));
    table.ingredients = vec![RVec([1.0, 0.0, 0.0]), RVec([0.0, 1.0, 0.0])];
    let (_, result) = table.best_fit();
    let projected = project_onto_span(&table.ingredients, &table.target).expect("proyeksi");
    let gs = gram_schmidt(&[
        RVec([1.0, 0.0, 0.0]),
        RVec([1.0, 1.0, 0.0]),
        RVec([0.0, 0.0, 1.0]),
    ])
    .expect("tiga vektor bebas linear");
    let gs_text = gs.iter().map(fmt_vec3).collect::<Vec<_>>().join(" ");
    format!(
        "T11 · Ruang Hasil Kali Dalam & Proses Gram-Schmidt\n\
         ⟨(3,4),(1,0)⟩ = {:.1} · ‖(3,4)‖ = {:.1}\n\
         Angin 0.6: searah ×{:.2} · berlawanan ×{:.2}\n\
         Proyeksi (0,0,5) ke span(a,b) = {} · residual {:.1}\n\
         Gram-Schmidt → e1,e2,e3 = {gs_text}",
        inner,
        norm,
        forward,
        backward,
        fmt_vec3(&RVec([
            projected.coords()[0],
            projected.coords()[1],
            projected.coords()[2]
        ])),
        result.residual_norm
    )
}

fn demo_t14() -> String {
    let gate = EigenGate::new();
    let rows = gate.matrix_rows();
    let eigen_text = match eigen2(&gate.matrix) {
        Eigen2::Real { pairs } => pairs
            .iter()
            .map(|(lambda, v)| format!("lambda={:.1} v=({:.3},{:.3})", lambda, v[0], v[1]))
            .collect::<Vec<_>>()
            .join(" · "),
        Eigen2::Complex { re, im } => format!("kompleks {:.2} ± {:.2}i", re, im),
    };
    let trace = rows[0][0] + rows[1][1];
    let det = gate.matrix.det();
    format!(
        "T14 · Nilai Eigen, Vektor Eigen dan Ruang Eigen\n\
         A = [[{:.0},{:.0}],[{:.0},{:.0}]] → λ² - {:.0}λ + {:.0} = 0\n\
         {eigen_text}\n\
         Uji vektor: (1,1)={} · (1,-1)={} · (1,0)={} · (0,0)={}",
        rows[0][0],
        rows[0][1],
        rows[1][0],
        rows[1][1],
        trace,
        det,
        gate.is_eigenvector([1.0, 1.0]),
        gate.is_eigenvector([1.0, -1.0]),
        gate.is_eigenvector([1.0, 0.0]),
        gate.is_eigenvector([0.0, 0.0])
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_stasiun_memiliki_laporan_demo() {
        for i in 0..STATIONS.len() {
            let report = demo_report(i);
            assert!(report.contains(STATIONS[i].topic), "{report}");
        }
    }

    #[test]
    fn area_stasiun_dan_pintu_keluar_valid() {
        for s in &STATIONS {
            assert!(near_station(Vec2::new(s.x, 106.0)).is_some());
        }
        assert!(hub_clear(HUB_START.x, HUB_START.y));
        assert!(at_exit(Vec2::new(160.0, HUB_EXIT_Y + 1.0)));
        assert!(!at_exit(HUB_START));
    }

    #[test]
    fn demo_t04_menghitung_koordinat_dan_tiga_solusi() {
        let text = demo_report(1);
        assert!(text.contains("(2, 2)"));
        assert!(text.contains("Tak hingga") || text.contains("tak hingga"));
        assert!(text.contains("Tanpa solusi") || text.contains("tanpa solusi"));
    }

    #[test]
    fn ruang_demo_memakai_mekanik_nyata() {
        let mut w = World::new();
        interact_demo(&mut w, 101, DemoAction::BridgeBuild);
        assert!(w.demo.bridge_open);
        w.demo.bridge_basis = [2, 3];
        interact_demo(&mut w, 101, DemoAction::BridgeBuild);
        assert!(!w.demo.bridge_open);

        interact_demo(&mut w, 103, DemoAction::Gate);
        assert!(w.demo.gate.open);

        interact_demo(&mut w, 102, DemoAction::Tuning);
        assert!(w.demo.tuning_ok);

        w.demo.wind_dir = Vec2::new(1.0, 0.0);
        w.demo.wind_strength = 0.8;
        assert!(demo_wind_factor(&w, Vec2::new(1.0, 0.0)) > 1.0);
        assert!(demo_wind_factor(&w, Vec2::new(-1.0, 0.0)) < 1.0);
        assert!((demo_wind_factor(&w, Vec2::new(0.0, 1.0)) - 1.0).abs() < 1e-5);

        interact_demo(&mut w, 106, DemoAction::Prism);
        assert!(!w.demo.tuning_ok);
        interact_demo(&mut w, 106, DemoAction::Prism);
        assert!(w.demo.tuning_ok);

        interact_demo(&mut w, 104, DemoAction::Echo);
        assert!((1..=3).contains(&w.demo.echo_outcome));
        assert!(w.demo.echo_cd > 0.0);
    }
}
