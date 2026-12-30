//! What is seen of the chi attacks, and where it hits. The disc has the pictures, the meshes, the sounds and the moment
//! each stage begins; how a stage looks is only in its program, so that is put together here from what they are called
//! and from what the game says of them.
use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub enum Look {
    /// A mesh of the disc's with a picture; its first size is across, the last one too.
    Mesh(&'static str, &'static str),
    /// A picture towards the eye, one flat on the floor, one as a column up from its place, and one from its place ahead.
    Card(&'static str),
    Floor(&'static str),
    Column(&'static str),
    Ray(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// So far ahead of the fighter and over their floor.
    Front(f32, f32),
    Bone(&'static str),
    /// Over the floor where the other is.
    Foe(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Stay,
    /// With its place.
    With,
    /// Ahead, metres a second.
    Fly(f32),
    /// After the other.
    Track(f32),
    Fall(f32),
}

#[derive(Clone, Copy, Debug)]
pub struct Show {
    /// Which of the motion's stages it begins with, and how many ticks later.
    pub stage: usize,
    pub wait: u32,
    pub long: u32,
    pub look: Look,
    pub place: Place,
    pub go: Go,
    /// Metres from its middle to its edge, from first to last (a mesh: how many times its own size).
    pub size: [f32; 2],
    pub color: Vec3,
    /// It covers what is behind, instead of only shining over it.
    pub solid: bool,
    /// Its strength, how far from its middle it hits, and from which of its ticks on.
    pub hit: Option<(f32, f32, u32)>,
    /// Turns by so much a tick around its own upright.
    pub spin: f32,
}

const fn show(stage: usize, wait: u32, long: u32, look: Look, place: Place, size: [f32; 2]) -> Show {
    let go = if matches!(place, Bone(_)) { Go::With } else { Go::Stay };
    Show { stage, wait, long, look, place, go, size, color: Vec3::ONE, solid: false, hit: None, spin: 0. }
}
impl Show {
    const fn go(self, go: Go) -> Self {
        Self { go, ..self }
    }
    const fn hit(self, power: f32, radius: f32, from: u32) -> Self {
        Self { hit: Some((power, radius, from)), ..self }
    }
    const fn solid(self) -> Self {
        Self { solid: true, ..self }
    }
    const fn color(self, r: f32, g: f32, b: f32) -> Self {
        Self { color: Vec3::new(r, g, b), ..self }
    }
    const fn spin(self, spin: f32) -> Self {
        Self { spin, ..self }
    }
}

use Go::*;
use Look::*;
use Place::*;

/// All that one attack takes, however many times it hits.
const ALL: f32 = 5500.;

const DF: [&[Show]; 3] = [
    // Divine Double Fist: both fists gather light, then a ring of it goes out from them
    &[
        show(1, 0, 178, Card("chi_df_corona_01"), Bone("L_Wrist"), [0.15, 0.55]),
        show(1, 0, 178, Card("chi_df_corona_01"), Bone("R_Wrist"), [0.15, 0.55]),
        show(2, 6, 34, Mesh("blastring01", "b_blastloop"), Front(0.7, 1.15), [2., 10.]).go(Fly(7.)).hit(ALL, 0.6, 0),
        show(2, 6, 34, Card("chi_df_corona_01"), Front(0.7, 1.15), [0.5, 0.9]).go(Fly(7.)),
    ],
    // Divine Fist Technique: a pulse with the strike of the fist
    &[
        show(0, 0, 46, Card("chi_df_corona_01"), Bone("R_Wrist"), [0.1, 0.5]),
        show(3, 6, 36, Mesh("chi_df_wave_01", "chi_df_wave_03"), Front(0.7, 1.15), [4., 9.])
            .go(Fly(7.))
            .hit(ALL, 0.55, 0),
        show(3, 14, 36, Mesh("chi_df_wave_01", "chi_df_wave_03"), Front(0.7, 1.15), [3., 7.]).go(Fly(7.)),
        show(3, 22, 36, Mesh("chi_df_wave_01", "chi_df_wave_03"), Front(0.7, 1.15), [2., 5.]).go(Fly(7.)),
    ],
    // Divine Force: what the raised arms took in is pushed out ahead, all around
    &[
        show(0, 0, 40, Card("chi_df_corona_01"), Bone("R_Wrist"), [0.1, 0.5]),
        show(0, 0, 40, Card("chi_df_corona_01"), Bone("L_Wrist"), [0.1, 0.5]),
        show(1, 0, 30, Card("chi_df_corona_01"), Front(0.4, 1.15), [1.6, 0.4]),
        show(2, 0, 30, Mesh("blastring01", "b_blastloop"), Front(0.4, 1.15), [2., 22.]).go(Fly(4.)).hit(ALL, 1.2, 4),
        show(3, 4, 30, Mesh("blastring01", "b_blastloop"), Front(0.4, 1.15), [2., 16.]).go(Fly(4.)),
    ],
];

const DI: [&[Show]; 3] = [
    // Shafts of Light: from the floor under the other, one after the other
    &[
        show(0, 0, 40, Card("chi_dv_corona"), Bone("R_Wrist"), [0.2, 0.6]),
        show(0, 12, 26, Column("chi_dv_glow"), Foe(0.), [0.5, 0.25]).hit(ALL * 0.4, 0.5, 4),
        show(0, 24, 26, Column("chi_dv_glow"), Foe(0.), [0.6, 0.25]).hit(ALL * 0.3, 0.5, 4),
        show(0, 36, 30, Column("chi_dv_glow"), Foe(0.), [0.9, 0.3]).hit(ALL * 0.3, 0.6, 4),
        show(0, 14, 60, Floor("chi_dv_blastdamage"), Foe(0.02), [0.6, 0.9]).solid(),
    ],
    // Heaven's Light: gathers over the raised hand and comes down
    &[
        show(0, 0, 48, Card("chi_dv_corona"), Bone("R_Wrist"), [0.2, 1.1]),
        show(0, 0, 48, Card("chi_dv_glow"), Bone("R_Wrist"), [0.1, 0.4]),
        show(1, 0, 30, Column("chi_dv_glow"), Foe(0.), [1.3, 0.4]).hit(ALL, 0.7, 4),
        show(1, 4, 60, Floor("chi_dv_blastdamage"), Foe(0.02), [0.8, 1.2]).solid(),
    ],
    // Ray of Light: she becomes one, which goes through the other
    &[
        show(1, 0, 54, Card("chi_dv_glow"), Bone("Pelvis"), [0.3, 1.2]),
        show(1, 0, 54, Card("chi_dv_corona"), Bone("Pelvis"), [0.5, 1.6]),
        show(1, 22, 30, Ray("chi_dv_glow"), Front(0.3, 1.15), [0.5, 0.2]).hit(ALL, 0.4, 2),
    ],
];

const EX: [&[Show]; 3] = [
    // Knuckle Rupture: the fist breaks the floor, and the crack runs to the other
    &[
        show(0, 0, 70, Floor("chi_ex_crackhole_"), Front(0.7, 0.02), [0.4, 0.6]).solid(),
        show(0, 0, 30, Mesh("blastring02", "blastloop"), Front(0.7, 0.05), [2., 14.]),
        show(1, 2, 40, Floor("ex_crack_01"), Front(1.1, 0.02), [0.35, 0.45]).solid().go(Fly(5.5)).hit(ALL, 0.55, 0),
        show(1, 2, 40, Mesh("chi_ex_lightbeam_01", "chi_ex_lightbeam_"), Front(1.1, 0.), [1.4, 2.2]).go(Fly(5.5)),
        show(1, 8, 30, Card("smokepuff"), Front(0.9, 0.2), [0.3, 0.8]).solid().color(0.7, 0.65, 0.6),
    ],
    // Force Wave: out of the clapping hands
    &[
        show(0, 0, 34, Mesh("blastring01", "blastloop"), Front(0.7, 1.15), [2., 14.]).go(Fly(6.)).hit(ALL, 0.8, 0),
        show(0, 6, 34, Mesh("blastring01", "blastloop"), Front(0.7, 1.15), [2., 10.]).go(Fly(6.)),
        show(0, 0, 40, Mesh("chi_ex_implodewave_01", "blastloop"), Front(0.7, 0.), [0.5, 1.6]),
    ],
    // Big Stomp Implode: a wave around the feet
    &[
        show(0, 0, 80, Floor("chi_ex_crackhole_"), Front(0.2, 0.02), [0.9, 1.1]).solid(),
        show(0, 0, 26, Mesh("blastring02", "blastloop"), Front(0.2, 0.05), [2., 26.]).hit(ALL, 2.4, 2),
        show(0, 4, 30, Mesh("chi_ex_implodewave_02", "blastloop"), Front(0.2, 0.), [0.6, 1.9]),
        show(0, 0, 42, Card("white_expla"), Front(0.2, 0.7), [0.8, 1.6]).solid(),
    ],
];

const FA: [&[Show]; 3] = [
    // Rune Blade: from the hand that strikes
    &[
        show(0, 0, 40, Card("chi_fa_glow"), Bone("UpperTorso"), [0.1, 0.3]),
        show(1, 0, 22, Card("chi_fa_glow"), Bone("R_Wrist"), [0.15, 0.3]),
        show(2, 0, 16, Ray("chi_fa_lightning"), Front(0.3, 1.2), [0.35, 0.15]).hit(ALL, 0.45, 0),
        show(3, 0, 16, Column("chi_fa_lightning"), Front(1.3, 0.), [0.3, 0.1]),
    ],
    // Rune Fire: the sign lies where the other stood, and burns when the fist comes down
    &[
        show(1, 0, 150, Mesh("chi_fa_runefire_ground_01", "chi_fa_runefire_ground_00"), Foe(0.02), [0.2, 0.75])
            .spin(0.03),
        show(1, 0, 130, Card("chi_fa_glow"), Bone("R_Wrist"), [0.1, 0.35]),
        show(1, 132, 34, Column("chi_fa_lightning"), Foe(0.), [1.3, 0.2]).hit(ALL, 1., 0),
    ],
    // Rune Thrust
    &[
        show(1, 0, 19, Card("chi_fa_glow"), Bone("R_Wrist"), [0.1, 0.5]),
        show(2, 0, 36, Ray("chi_fa_lightning"), Front(0.6, 1.2), [0.45, 0.1]).hit(ALL, 0.45, 2),
        show(2, 0, 36, Card("ms_chi_timestop"), Bone("R_Wrist"), [0.4, 0.8]).color(1., 0.4, 1.),
    ],
];

const FP: [&[Show]; 3] = [
    // Ring of Fire: around the leg that sweeps
    &[
        show(1, 0, 42, Mesh("fp_firering_03", "ff_firewave_reduced"), Front(0., 0.), [0.5, 1.7]).hit(ALL, 1.9, 6),
        show(2, 0, 38, Mesh("fp_firering_03", "ff_firewave_reduced"), Front(0., 0.), [0.4, 1.2]).spin(0.1),
        show(1, 0, 40, Card("ff_sparkleb"), Bone("R_Ankle"), [0.4, 0.4]),
    ],
    // Vertical Ring of Fire: goes on from the feet
    &[
        show(0, 0, 24, Card("ff_sparkleb"), Bone("R_Ankle"), [0.4, 0.4]),
        show(0, 6, 44, Mesh("fp_vertical_fire_01__x", "ff_firewave_reduced"), Front(0.8, 0.), [0.5, 0.9])
            .go(Fly(5.))
            .hit(ALL, 0.7, 2),
    ],
    // Phoenix Fall: fire where the feet come down
    &[
        show(0, 0, 40, Mesh("ff_firewave_01", "ff_firewave_reduced"), Front(0.3, 0.), [0.4, 1.])
            .go(Fly(2.5))
            .hit(ALL, 1.2, 2),
        show(1, 0, 30, Card("ff_sparkleb"), Front(0.6, 0.5), [0.8, 1.4]),
    ],
];

const FT: [&[Show]; 3] = [
    // Trailing Claws: what the claws draw goes on ahead
    &[
        show(0, 0, 18, Card("chi_ft_wristsparks"), Bone("L_Wrist"), [0.3, 0.5]),
        show(0, 0, 18, Card("chi_ft_wristsparks"), Bone("R_Wrist"), [0.3, 0.5]),
        show(1, 0, 36, Card("ft_bluewave_loop_"), Front(0.7, 1.1), [0.6, 0.8]).go(Fly(7.)).hit(ALL * 0.5, 0.5, 0),
        show(2, 0, 36, Card("ft_bluewave_loop_"), Front(0.7, 1.1), [0.7, 0.9]).go(Fly(7.)).hit(ALL * 0.5, 0.5, 0),
    ],
    // Spiral Cage: rings of cuts all around
    &[
        show(0, 0, 115, Mesh("chi_jd_claw_cylinder", "ft_chi_cylinder"), Front(0., 0.4), [0.6, 1.7]).spin(0.35),
        show(0, 0, 115, Mesh("chi_jd_claw_cylinder", "ft_chi_cylinder"), Front(0., 0.9), [0.6, 1.8]).spin(-0.4),
        show(0, 0, 115, Mesh("chi_jd_claw_cylinder", "ft_chi_cylinder"), Front(0., 1.4), [0.6, 1.7]).spin(0.45),
        show(0, 22, 20, Card("ft_bluewave_loop_"), Front(0.8, 1.1), [0.7, 0.8]).hit(ALL * 0.3, 1.1, 0),
        show(0, 48, 20, Card("ft_bluewave_loop_"), Front(0.8, 1.2), [0.7, 0.8]).hit(ALL * 0.3, 1.3, 0),
        show(0, 72, 20, Card("ft_bluewave_loop_"), Front(0.8, 1.1), [0.7, 0.8]).hit(ALL * 0.4, 1.5, 0),
    ],
    // Multiple Swipes: six
    &[
        show(0, 0, 16, Mesh("chi_jd_claw", "ft_chi_cylinder"), Front(0.2, 1.3), [0.9, 1.4]).hit(ALL * 0.15, 0.9, 0),
        show(1, 0, 16, Card("ft_bluewave_loop_"), Front(0.8, 1.1), [0.6, 0.8]).hit(ALL * 0.15, 0.9, 0),
        show(2, 0, 16, Card("ft_bluewave_loop_"), Front(0.8, 1.2), [0.6, 0.8]).hit(ALL * 0.15, 0.9, 0),
        show(3, 0, 16, Mesh("chi_jd_claw", "ft_chi_cylinder"), Front(0.2, 1.), [0.9, 1.4]).hit(ALL * 0.15, 0.9, 0),
        show(4, 0, 16, Card("ft_bluewave_loop_"), Front(0.8, 1.2), [0.6, 0.8]).hit(ALL * 0.15, 0.9, 0),
        show(5, 0, 22, Card("ft_bluewave_loop_"), Front(0.8, 0.9), [0.9, 1.3]).hit(ALL * 0.25, 1.1, 0),
    ],
];

const BLADE: Look = Mesh("chi_gs_blade_01a", "chi_gs_blade");
const GE: [&[Show]; 3] = [
    // Double Blades: thrown from the leap, one from each hand
    &[
        show(1, 4, 50, BLADE, Bone("R_Wrist"), [2., 2.]).solid().go(Track(9.)).hit(ALL * 0.5, 0.35, 0),
        show(1, 4, 50, Card("chi_ft_wristsparks"), Bone("R_Wrist"), [0.4, 0.4]).go(Track(9.)),
        show(3, 4, 50, BLADE, Bone("L_Wrist"), [2., 2.]).solid().go(Track(9.)).hit(ALL * 0.5, 0.35, 0),
        show(3, 4, 50, Card("chi_ft_wristsparks"), Bone("L_Wrist"), [0.4, 0.4]).go(Track(9.)),
    ],
    // Rain of Steel: from above
    &[
        show(0, 0, 60, Card("ms_chi_timestop"), Bone("Head"), [0.2, 0.9]).color(0.6, 0.7, 1.),
        show(1, 0, 40, BLADE, Foe(4.), [2., 2.]).solid().go(Fall(7.)).hit(ALL * 0.25, 0.4, 0),
        show(1, 16, 40, BLADE, Foe(4.), [2., 2.]).solid().go(Fall(7.)).hit(ALL * 0.25, 0.4, 0),
        show(2, 0, 40, BLADE, Foe(4.), [2., 2.]).solid().go(Fall(7.)).hit(ALL * 0.25, 0.4, 0),
        show(3, 4, 40, BLADE, Foe(4.), [3., 3.]).solid().go(Fall(7.)).hit(ALL * 0.25, 0.5, 0),
    ],
    // Searching Blades
    &[
        show(1, 0, 110, BLADE, Bone("R_Wrist"), [2., 2.]).solid().go(Track(3.5)).hit(ALL * 0.35, 0.35, 0).spin(0.5),
        show(2, 0, 100, BLADE, Bone("L_Wrist"), [2., 2.]).solid().go(Track(4.)).hit(ALL * 0.35, 0.35, 0).spin(0.5),
        show(3, 0, 80, BLADE, Bone("R_Wrist"), [2., 2.]).solid().go(Track(4.5)).hit(ALL * 0.3, 0.35, 0).spin(0.5),
    ],
];

const IM: [&[Show]; 3] =
    [
        // the tail turns flat around the head
        &[
            show(0, 0, 40, Floor("im_rotoa"), Bone("Head"), [0.6, 1.4]).hit(ALL * 0.5, 1.4, 4),
            show(0, 34, 40, Floor("im_rotoa"), Bone("Head"), [1.4, 0.8]).hit(ALL * 0.5, 1.4, 4),
        ],
        // and upright
        &[
            show(0, 0, 8, Card("im_roto_start"), Bone("Head"), [0.7, 1.]),
            show(1, 0, 26, Card("im_rotoa"), Bone("Head"), [1., 1.3]).hit(ALL * 0.5, 1.2, 0),
            show(2, 0, 10, Card("im_rotoa"), Front(0.8, 1.), [1.3, 1.3]).hit(ALL * 0.5, 1.2, 0),
            show(3, 0, 26, Card("im_chi_sparks"), Front(0.9, 0.3), [0.5, 1.]),
        ],
        // Double Hair Whip
        &[
            show(0, 0, 60, Card("chi_ft_wristsparks"), Bone("Head"), [0.2, 0.5]),
            show(1, 0, 18, Mesh("chi_im_blade_swipe_clock", "chi_im_blade4"), Front(0.2, 1.1), [1.2, 1.5])
                .spin(0.18)
                .hit(ALL * 0.33, 1.1, 0),
            show(2, 0, 18, Mesh("chi_im_blade_swipe_counter", "chi_im_blade4"), Front(0.2, 0.8), [1.3, 1.7])
                .spin(-0.18)
                .hit(ALL * 0.67, 1.2, 0),
            show(2, 0, 20, Card("im_chi_sparks"), Front(1., 0.8), [0.4, 0.8]),
        ],
    ];

const DRAGON: Look = Mesh("chi_jadedragon_01", "chi_jadedragon_01");
const JD: [&[Show]; 3] = [
    // Dragon Spirit: out of the palm
    &[
        show(0, 0, 37, Card("ms_chi_timestop"), Bone("R_Wrist"), [0.1, 0.5]).color(0.3, 1., 0.4),
        show(1, 0, 44, DRAGON, Front(0.6, 1.1), [1., 3.2]).go(Fly(5.)).hit(ALL, 0.6, 0),
        show(1, 0, 44, Card("chi_jd_symbols"), Front(0.2, 1.3), [0.4, 0.9]),
        show(1, 4, 44, Card("jd_green_chi_puff"), Front(0.4, 1.1), [0.6, 1.2]).go(Fly(4.4)).color(0.3, 1., 0.4),
    ],
    // Dragon Rises
    &[
        show(1, 0, 40, DRAGON, Front(0.9, 0.2), [2., 4.]).go(Fall(-3.5)).hit(ALL, 0.9, 0),
        show(1, 0, 40, Card("jd_green_chi_puff"), Front(0.9, 0.6), [0.7, 1.4]).color(0.3, 1., 0.4),
        show(1, 6, 40, Card("chi_jd_symbols"), Front(0., 1.9), [0.4, 0.8]),
    ],
    // Dragon's Axe: comes down with the heel
    &[
        show(1, 0, 60, Card("chi_jd_symbols"), Front(0., 1.9), [0.4, 0.9]),
        show(1, 28, 34, DRAGON, Foe(3.2), [2.5, 4.]).go(Fall(5.)).hit(ALL, 0.8, 6),
        show(1, 56, 30, Card("smoke_puff_b"), Foe(0.4), [0.6, 1.5]).color(0.2, 0.5, 0.2),
    ],
];

const MS: [&[Show]; 3] = [
    // Chi Warp: around the other
    &[
        show(0, 0, 31, Card("chi_ms_glowball"), Bone("R_Wrist"), [0.1, 0.3]),
        show(1, 0, 60, Card("chi_ms_glowball"), Foe(1.), [0.2, 1.3]).hit(ALL, 0.9, 24),
        show(2, 0, 30, Mesh("blastring01", "b_blastloop"), Foe(1.), [4., 16.]),
    ],
    // Double Chi Collision
    &[
        show(0, 0, 60, Card("chi_ms_glowball"), Bone("L_Wrist"), [0.2, 0.45]).go(Track(6.)).hit(ALL * 0.5, 0.45, 8),
        show(1, 0, 60, Card("chi_ms_glowball"), Bone("R_Wrist"), [0.2, 0.45]).go(Track(5.)).hit(ALL * 0.5, 0.45, 8),
    ],
    // Chi Cage: closes on the other
    &[
        show(0, 0, 40, Card("chi_ms_glowball"), Bone("L_Wrist"), [0.05, 0.35]),
        show(1, 0, 90, Card("chi_ms_glowball"), Front(0.6, 1.1), [0.35, 1.2]).go(Track(3.5)).hit(ALL, 0.6, 0),
        show(3, 0, 40, Mesh("blastring01", "b_blastloop"), Foe(1.), [14., 3.]),
    ],
];

const VA: [&[Show]; 3] = [
    // Teleport Opponent: through the floor, and up behind
    &[
        show(0, 0, 40, Card("chi_vp_vortexa"), Bone("Pelvis"), [0.4, 1.4]),
        show(2, 0, 30, Floor("chi_vp_vortexb"), Front(0., 0.03), [1.4, 0.3]).spin(0.2),
        show(3, 8, 40, Floor("chi_vp_vortexb"), Foe(0.03), [0.4, 1.4]).hit(ALL, 0.8, 8).spin(0.2),
        show(5, 0, 30, Card("chi_vp_vortexa"), Bone("Pelvis"), [1.2, 0.2]),
    ],
    // Teleport Ground Slam
    &[
        show(0, 34, 20, Card("chi_vp_vortexa"), Bone("Pelvis"), [1.4, 0.3]),
        show(0, 58, 22, Card("chi_vp_vortexb"), Bone("L_Ankle"), [0.4, 1.2]).hit(ALL, 0.8, 0),
    ],
    // Teleport Multiple Strike
    &[
        show(0, 40, 20, Card("chi_vp_vortexa"), Bone("Pelvis"), [1.4, 0.3]),
        show(0, 72, 14, Card("chi_vp_vortexb"), Bone("R_Wrist"), [0.3, 0.7]).hit(ALL * 0.25, 0.7, 0),
        show(0, 95, 20, Card("chi_vp_vortexa"), Bone("Pelvis"), [1.4, 0.3]),
        show(0, 118, 14, Card("chi_vp_vortexb"), Foe(1.2), [0.3, 0.7]).hit(ALL * 0.25, 0.5, 0),
        show(0, 150, 14, Card("chi_vp_vortexb"), Foe(1.2), [0.3, 0.7]).hit(ALL * 0.2, 0.5, 0),
        show(0, 184, 14, Card("chi_vp_vortexb"), Foe(1.), [0.3, 0.7]).hit(ALL * 0.3, 0.5, 0),
        show(0, 210, 24, Card("chi_vp_vortexa"), Bone("Pelvis"), [1.4, 0.3]),
    ],
];

const WG: [&[Show]; 3] = [
    // Infinite Swarm: out of the mouth, and around the other
    &[
        show(0, 0, 130, Mesh("chi_wg_swarmball_02", "chi_wg_swarmball_02"), Bone("Head"), [0.2, 1.3])
            .solid()
            .go(Track(3.))
            .spin(0.2)
            .hit(ALL * 0.4, 0.6, 0),
        show(0, 40, 90, Mesh("chi_wg_swarmball_01", "chi_wg_swarmball_02"), Bone("Head"), [0.2, 1.])
            .solid()
            .go(Track(3.2))
            .spin(-0.25)
            .hit(ALL * 0.3, 0.6, 0),
        show(0, 75, 90, Mesh("chi_wg_swarmball_02", "chi_wg_swarmball_02"), Bone("Head"), [0.2, 1.])
            .solid()
            .go(Track(3.4))
            .spin(0.3)
            .hit(ALL * 0.3, 0.6, 0),
    ],
    // Storm of Black Arts: into a black gap in the floor, which opens under the other
    &[
        show(1, 0, 110, Floor("chi_wg_vortex"), Front(0., 0.02), [0.3, 1.1]).solid(),
        show(2, 25, 70, Floor("chi_wg_vortex"), Foe(0.02), [0.2, 1.3]).solid().hit(ALL, 0.9, 20),
        show(2, 40, 60, Card("chi_wg_blackdot"), Foe(1.), [0.3, 1.2]).solid(),
    ],
    // Burning Venom: spat twice
    &[
        show(1, 0, 46, Card("fierya"), Bone("Head"), [0.25, 0.8]).go(Fly(5.)).color(0.35, 0.9, 0.2).hit(
            ALL * 0.5,
            0.45,
            2,
        ),
        show(1, 3, 46, Card("jd_green_chi_puff"), Bone("Head"), [0.3, 1.]).go(Fly(4.5)).color(0.4, 1., 0.2),
        show(2, 0, 46, Card("fierya"), Bone("Head"), [0.25, 0.8]).go(Fly(5.)).color(0.35, 0.9, 0.2).hit(
            ALL * 0.5,
            0.45,
            2,
        ),
        show(2, 3, 46, Card("jd_green_chi_puff"), Bone("Head"), [0.3, 1.]).go(Fly(4.5)).color(0.4, 1., 0.2),
    ],
];

/// `k` from 0.
pub fn shows(code: &str, k: usize) -> &'static [Show] {
    let all = match code {
        "df" => &DF,
        "di" => &DI,
        "ex" => &EX,
        "fa" => &FA,
        "fp" => &FP,
        "ft" => &FT,
        "ge" => &GE,
        "im" => &IM,
        "jd" => &JD,
        "ms" => &MS,
        "va" => &VA,
        "wg" => &WG,
        "zy" => &[EX[0], EX[1], &[]],
        _ => &[&[][..]; 3],
    };
    all[k.min(2)]
}
