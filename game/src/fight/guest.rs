//! A fighter of this game in a match with those of others. The one they face is known here only by what a `View` says.
//! The disc's scripts say how each move goes, what it is worth, how one jumps, and what is heard; which buttons call a
//! move, what a throw takes and how a chi attack looks are this pak's own.
use super::{HP, around, towards, turned};
use crate::{
    Fighter,
    chi::{self, Go, Look, Place, Show},
    model::{Model, Part, Read},
    moves::{self, Blow, Kit, Level, Motion},
};
use anyhow::{Context, Result};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use kumite_sdk::scene::{Filter, Vertex};
use ok_pak_common::{
    input::Pad,
    rig::{Joint, Rig},
    versus::{Attack, Contact, Grab, Impulse, Level as Height, Phase, Sweep, View},
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

/// A match's health for one of this game's.
const EACH: f32 = 10000. / HP as f32;
/// What a full meter has: one chi attack, or a limb healed.
const FULL: u32 = 100;
/// What an arm or a leg takes on the guard, or from blows, before it breaks.
const LIMB: i32 = 2400;
const THROW: i32 = 1600;
/// Ticks for the second button of two; until up is a jump, and until down is a crouch and no step.
const TOGETHER: u32 = 4;
const TAP: u32 = 8;
const BLEND: f32 = 7.;
/// Metres of a step to the side at most.
const ASIDE: f32 = 1.3;
const PULL: f32 = -20.;

/// A sound and how loud it is.
pub type Call = (String, f32);

const PUNCH: u8 = 1 | 2;
const KICK: u8 = 4 | 8;
const THROWS: [u8; 3] = [1 | 4, 2 | 8, 4 | 8];
const GRABS: [&str; 3] = ["Grab1", "Grab2", "Grab3"];
const THROWN: [(&str, &str); 3] = [("Throw1", "Thrown1"), ("Throw2", "Thrown2"), ("Throw3", "Thrown3")];
const CHI: [&str; 3] = ["ChiAttack1", "ChiAttack2", "ChiAttack3"];
/// By button, then by the held direction: none, ahead, back, down, down and ahead.
const STRIKES: [[&str; 5]; 4] = [
    ["JabLeft", "PunchLead_Fwd", "PunchLead_Bwd", "CrouchPunch", "Lunge"],
    ["JabRight", "PunchTrail_Fwd", "PunchTrail_Bwd", "CrouchPunch", "PunchTrail_Fwd"],
    ["KickLeft", "KickLead_Fwd", "KickLead_Bwd", "CrouchKick", "KickLead_Fwd_Down"],
    ["KickRight", "KickTrail_Fwd", "KickTrail_Bwd", "CrouchKick", "KickTrail_Fwd_Down"],
];
/// What another button makes of a chain.
const SHORT: [(&str, &str); 4] = [
    ("JabLeft", "JabLeftMiniCombo1"),
    ("JabRight", "JabRightMiniCombo1"),
    ("KickLeft", "KickLeftMiniCombo1"),
    ("KickRight", "KickRightMiniCombo1"),
];
/// The chains that go on where an attack in the air lands.
const LANDS: [(&str, &str); 4] = [
    ("AirPunch1", "AirPunch1Land"),
    ("AirKick1", "AirKick1Land"),
    ("RunJumpPunch", "RunJumpPunchLand"),
    ("RunJumpKick", "RunJumpKickLand"),
];
const HURT: [[&str; 3]; 3] = [
    ["HitHeadCenter", "HitHeadLeft", "HitHeadRight"],
    ["HitMidCenter", "HitMidLeft", "HitMidRight"],
    ["HitLowCenter", "HitLowLeft", "HitLowRight"],
];
/// The others that are played as the disc says.
const MORE: [&str; 44] = [
    "Stand",
    "StandLimbDamage",
    "SideStepLeft",
    "SideStepRight",
    "LungeBack",
    "Block",
    "CrouchBlock",
    "BlockHighMid",
    "BlockMidLeft",
    "BlockLowMid",
    "JustCrouch",
    "JumpUp",
    "JumpUpFwd",
    "JumpUpBwd",
    "JumpUpStay",
    "Land",
    "RunJumpContinue",
    "RunJumpLand",
    "RunAttack",
    "AlternateStance1",
    "AlternateStance2",
    "GotoStance1",
    "GotoStance2",
    "AlternatePunch1",
    "AlternatePunch2",
    "AlternateKick1",
    "AlternateKick2",
    "GetupAttackBack",
    "GetupAttackFront",
    "GroundAttackPunch",
    "GroundAttackKick",
    "WallAttack",
    "ChiAttack3Land",
    "FallBack",
    "FallBackLimbDamage",
    "SpinLeftReaction",
    "SpinRightReaction",
    "SweepBackReaction",
    "HittoJuggleToBack",
    "HitUpInAirToBack",
    "GroundHitReactBack",
    "GroundHitReactFront",
    "Taunt1",
    "Taunt2",
];
/// Contacts are heard where they happen, not in the script of who was hit.
const CONTACTS: std::ops::RangeInclusive<u32> = 10013..=10017;

/// How large the body is around these: from one bone to the next, and whether others bump into it.
const BODY: [(&str, &str, f32, bool); 12] = [
    ("Pelvis", "MidTorso", 0.17, true),
    ("MidTorso", "UpperTorso", 0.17, true),
    ("Neck", "Head", 0.13, true),
    ("L_UpperArm", "L_LowerArm", 0.08, false),
    ("L_LowerArm", "L_Wrist", 0.07, false),
    ("R_UpperArm", "R_LowerArm", 0.08, false),
    ("R_LowerArm", "R_Wrist", 0.07, false),
    ("L_Thigh", "L_LowLeg", 0.11, true),
    ("L_LowLeg", "L_Ankle", 0.09, false),
    ("R_Thigh", "R_LowLeg", 0.11, true),
    ("R_LowLeg", "R_Ankle", 0.09, false),
    ("Head", "Head", 0.14, true),
];
/// What strikes: from the joint before it, to it.
const STRIKING: [(&str, &str); 8] = [
    ("L_Wrist", "L_LowerArm"),
    ("R_Wrist", "R_LowerArm"),
    ("L_Ankle", "L_LowLeg"),
    ("R_Ankle", "R_LowLeg"),
    ("L_LowerArm", "L_UpperArm"),
    ("R_LowerArm", "R_UpperArm"),
    ("L_Sword_Tip", "L_Wrist"),
    ("R_Sword_Tip", "R_Wrist"),
];

struct Data {
    model: Model,
    moves: HashMap<&'static str, Motion>,
    gaps: [f32; 3],
    tall: f32,
    code: String,
    rig: Rig,
    pelvis: usize,
    /// The neck, and all that is on it.
    neck: usize,
    head: usize,
    over: Vec<usize>,
    body: Vec<(usize, usize, f32, bool)>,
    strikes: Vec<(&'static str, usize, usize)>,
    bones: HashMap<String, usize>,
    cues: BTreeMap<u32, Vec<Vec<String>>>,
    /// The pictures of the chi attacks, by the names without a number.
    frames: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Stand,
    /// In one of the two other stances, or on the way there.
    Stance(u8),
    /// Ahead, and as fast as they can.
    Walk(bool),
    Run,
    Guard(bool),
    Crouch,
    Step,
    Up,
    Air,
    Strike,
    AirStrike,
    Chi(usize),
    Grab(usize),
    Throw(usize),
    Block(bool),
    Hurt,
    Fall,
    /// Face up.
    Down(bool),
    Rise,
    Pose,
}

/// Something of a chi attack that is out.
#[derive(Clone, Copy)]
struct Live {
    chi: usize,
    show: usize,
    age: u32,
    at: Vec3,
    before: Vec3,
    /// Where the fighter looked then.
    turn: f32,
    spent: bool,
}

#[derive(Clone, Copy)]
struct Pair {
    had: i32,
    taken: i32,
    k: usize,
    base: Vec2,
    turn: f32,
}

/// Where a blow landed.
#[derive(Clone, Copy)]
struct Spark {
    at: Vec3,
    age: u32,
    blocked: bool,
    heavy: bool,
}

#[derive(Clone)]
pub struct Guest {
    data: Arc<Data>,
    act: Act,
    motion: &'static str,
    tick: u32,
    base: Vec2,
    turn: f32,
    /// The other is on the right of the screen.
    right: bool,
    floor: f32,
    /// Off the floor, and how fast.
    lift: f32,
    climb: f32,
    pull: f32,
    push: Vec2,
    health: i32,
    chi: u32,
    /// What the arms and the legs have taken; from `LIMB` on they are broken.
    limbs: [i32; 2],
    done: usize,
    connected: bool,
    button: u8,
    press: Option<(u8, Pad, u32)>,
    held: Pad,
    /// The last direction ahead or back that began, and how long ago; how long up and down are held.
    dash: Option<(bool, u32)>,
    long: [u32; 2],
    stun: u32,
    lives: Vec<Live>,
    spark: Option<Spark>,
    /// Ticks in which a wall is behind.
    wall: u32,
    pair: Option<Pair>,
    seed: u32,
    cpu: Option<(Pad, u32)>,
    foe: Vec2,
    foe_head: Option<Vec3>,
    gaze: Vec2,
    /// Every node as it is shown, of the guest, and of whom they throw; and what they blend from, seen from their place.
    shown: [Vec<Mat4>; 2],
    from: Vec<Mat4>,
    previous: Vec<Mat4>,
    calls: Vec<Call>,
}

/// What to draw of a fighter.
pub struct Looks {
    pub parts: Vec<Part>,
    pub pictures: Vec<image::RgbaImage>,
    pub skins: Vec<Vec<(usize, Mat4)>>,
    /// The meshes and pictures of their chi attacks.
    pub meshes: HashMap<String, Vec<Vertex>>,
    pub effects: HashMap<String, image::RgbaImage>,
}

/// A part of an effect in the match's place.
pub struct Effect {
    pub picture: String,
    pub shape: Shape,
    pub color: [f32; 4],
    pub solid: bool,
}
pub enum Shape {
    Mesh(&'static str, Mat4),
    /// Its middle, half its width and its height; it stands towards the eye.
    Card(Vec3, Vec2),
    /// From one end to the other, half as wide.
    Beam(Vec3, Vec3, f32),
}

fn on(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
/// The alpha of some pictures is their shine, and no hole.
fn whole((mut picture, filter): (image::RgbaImage, Filter)) -> image::RgbaImage {
    if filter == Filter::Gloss {
        picture.pixels_mut().for_each(|p| p.0[3] = 255);
    }
    picture
}
/// The joints of this game that others have too. Theirs calls left what is at -X where a fighter looks along +Z.
fn kind(name: &str) -> Option<Joint> {
    use Joint::*;
    Some(match name {
        "Pelvis" => Hips,
        "LowerTorso" => Waist,
        "UpperTorso" => Chest,
        "Head" => Head,
        "R_Clavicle" => CollarL,
        "R_UpperArm" => ArmL,
        "R_LowerArm" => ElbowL,
        "R_Wrist" => HandL,
        "L_Clavicle" => CollarR,
        "L_UpperArm" => ArmR,
        "L_LowerArm" => ElbowR,
        "L_Wrist" => HandR,
        "R_Thigh" => ThighL,
        "R_LowLeg" => KneeL,
        "R_Ankle" => FootL,
        "R_Toe" => ToeL,
        "L_Thigh" => ThighR,
        "L_LowLeg" => KneeR,
        "L_Ankle" => FootR,
        "L_Toe" => ToeR,
        _ => return None,
    })
}

impl Data {
    fn new(model: Model, f: &Fighter) -> Result<Self> {
        // (who is thrown is one of this game too: the other's bones follow theirs)
        let kit = Kit::new(&model, f, &model, f)?;
        let mut moves = HashMap::new();
        let gaps = [0, 1, 2].map(|k| kit.throws[k].gap);
        let tall = kit.tall;
        for (k, t) in kit.throws.into_iter().enumerate() {
            moves.extend([(GRABS[k], t.grab), (THROWN[k].0, t.throw), (THROWN[k].1, t.thrown)]);
        }
        let [ahead, back, _, _, run] = kit.walk;
        let [up, front] = kit.down;
        let [rise, turn] = kit.rise;
        moves.extend([
            ("Walk", ahead),
            ("Back", back),
            ("Run", run),
            ("Win", kit.win.clone()),
            ("Intro", kit.intro.clone()),
        ]);
        // some throw without reaching out first
        let reach =
            GRABS.iter().find_map(|g| moves.get(g).filter(|m: &&Motion| m.ticks() > 0)).context("no grab")?.clone();
        moves.values_mut().filter(|m| m.ticks() == 0).for_each(|m| *m = reach.clone());
        moves.extend([("DownBack", up), ("DownFront", front), ("RiseBack", rise), ("RiseFront", turn)]);
        let names = STRIKES.iter().flatten().chain(HURT.iter().flatten()).chain(&MORE).chain(&CHI).copied();
        for name in names.chain(SHORT.iter().chain(&LANDS).flat_map(|p| [p.0, p.1])) {
            // some have no such move
            if let Some(steps) = f.scripts.get(name).filter(|s| !s.is_empty())
                && !moves.contains_key(name)
            {
                let motion = if name.starts_with("JumpUp") && name != "JumpUp" {
                    // these go on from where the leap left off
                    let leap = f.scripts.get("JumpUp").context("no leap")?;
                    moves::after(&model, leap, steps)?
                } else {
                    moves::Player::new(&model).play(steps).with_context(|| name)?
                };
                moves.insert(name, motion);
            }
        }
        for name in ["SideStepLeft", "SideStepRight"] {
            // some go four metres to the side, where a match's camera cannot follow
            let step = moves.get_mut(name).context("no step")?;
            let part = (ASIDE / step.root(u32::MAX).x.abs()).min(1.);
            step.root.iter_mut().for_each(|r| r.x *= part);
        }
        let nodes = model.rest_world();
        let rigid = |m: &Mat4| {
            let (_, turn, at) = m.to_scale_rotation_translation();
            Mat4::from_rotation_translation(turn, at)
        };
        let parents = model.parents();
        let named = model.node_names();
        let rig = Rig::new(
            nodes.iter().map(rigid).collect(),
            parents.clone(),
            named.iter().map(|n| kind(n)).collect(),
            1.,
            None,
        );
        let bones: HashMap<_, _> = named.into_iter().enumerate().map(|(i, n)| (n, i)).collect();
        let find = |n: &str| bones.get(n).copied().with_context(|| format!("no {n}"));
        let neck = find("Neck")?;
        let under = |node: usize| std::iter::successors(Some(node), |n| parents[*n]).any(|n| n == neck);
        let mut frames: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for name in f.chi.pictures.keys() {
            frames.entry(name.trim_end_matches(|c: char| c.is_ascii_digit()).into()).or_default().push(name.clone());
        }
        Ok(Self {
            moves,
            gaps,
            tall,
            code: f.id.clone(),
            rig,
            pelvis: find("Pelvis")?,
            neck,
            head: find("Head")?,
            over: (0..nodes.len()).filter(|n| under(*n)).collect(),
            body: BODY.iter().map(|(a, b, r, solid)| Ok((find(a)?, find(b)?, *r, *solid))).collect::<Result<_>>()?,
            strikes: STRIKING
                .iter()
                .filter_map(|(limb, from)| Some((*limb, find(limb).ok()?, find(from).ok()?)))
                .collect(),
            bones,
            cues: f.cues.clone(),
            frames,
            model,
        })
    }
    fn motion(&self, name: &str) -> &Motion {
        // what one does not have stands still
        self.moves.get(name).unwrap_or_else(|| &self.moves["Stand"])
    }
    fn has(&self, name: &str) -> bool {
        self.moves.contains_key(name)
    }
    fn stages(&self, motion: &Motion) -> Vec<u32> {
        if motion.stages.is_empty() { vec![0] } else { motion.stages.iter().map(|s| s.0).collect() }
    }
}

impl Guest {
    /// The guest and what to draw. `read`: the files of the pak.
    pub fn load(read: Read, f: &Fighter, costume: usize) -> Result<(Self, Looks)> {
        let look = f.models.get(costume).context("no such costume")?;
        let mut model = Model::fighter(read, &look.file, &f.motions, &look.damage)?;
        let looks = Looks {
            parts: std::mem::take(&mut model.parts),
            pictures: std::mem::take(&mut model.pictures).into_iter().map(whole).collect(),
            skins: std::mem::take(&mut model.skins),
            meshes: f
                .chi
                .meshes
                .iter()
                .map(|(n, m)| Ok((n.clone(), crate::model::corners(read, m)?)))
                .collect::<Result<_>>()?,
            effects: f
                .chi
                .pictures
                .iter()
                .map(|(n, p)| Ok((n.clone(), crate::png(&read(p)?)?)))
                .collect::<Result<_>>()?,
        };
        let data = Data::new(model, f)?;
        let mut guest = Self {
            data: Arc::new(data),
            act: Act::Stand,
            motion: "Stand",
            tick: 0,
            base: Vec2::ZERO,
            turn: 0.,
            right: true,
            floor: 0.,
            lift: 0.,
            climb: 0.,
            pull: PULL,
            push: Vec2::ZERO,
            health: 10000,
            chi: FULL / 2,
            limbs: [0; 2],
            done: 0,
            connected: false,
            button: 0,
            press: None,
            held: Pad::default(),
            dash: None,
            long: [0; 2],
            stun: 0,
            lives: vec![],
            spark: None,
            wall: 0,
            pair: None,
            seed: 9029,
            cpu: None,
            foe: Vec2::Y,
            foe_head: None,
            gaze: Vec2::ZERO,
            shown: Default::default(),
            from: vec![],
            previous: vec![],
            calls: vec![],
        };
        guest.reset(Vec3::ZERO, Vec3::Z);
        Ok((guest, looks))
    }

    pub fn rig(&self) -> Rig {
        self.data.rig.clone()
    }
    fn now(&self) -> &Motion {
        self.data.motion(self.motion)
    }
    fn pos(&self) -> Vec2 {
        self.base + turned(self.now().root(self.tick), self.turn)
    }
    pub fn position(&self) -> Vec3 {
        on(self.pos(), self.floor + self.lift)
    }
    pub fn motion(&self) -> String {
        format!("taofeng_{}", self.motion)
    }
    /// How much of their clothes and skin is torn, 0 to 3.
    pub fn damage(&self) -> usize {
        (3 - (self.health * 4 - 1).max(0) / 10000).clamp(0, 3) as usize
    }
    pub fn checksum(&self) -> u64 {
        let p = self.position();
        [p.x, p.y, p.z, self.turn, self.climb]
            .into_iter()
            .map(f32::to_bits)
            .chain([self.health as u32, self.tick, self.chi, self.seed, self.limbs[0] as u32, self.limbs[1] as u32])
            .fold(self.motion.len() as u64, |h, v| {
                (h.rotate_left(5) ^ u64::from(v)).wrapping_mul(0x517c_c1b7_2722_0a95)
            })
    }
    pub fn set_cpu(&mut self, on: bool) {
        if on && self.cpu.is_none() {
            // two of them in one match do not think alike
            self.seed = 9029 ^ (self.pos().x * 1000.) as i32 as u32;
            self.cpu = Some((Pad::default(), 0));
        } else if !on {
            self.cpu = None;
        }
    }
    fn ready(&self) -> bool {
        matches!(self.act, Act::Stand | Act::Stance(_) | Act::Walk(_) | Act::Run | Act::Guard(_) | Act::Crouch)
    }
    /// They stand and may do as they please.
    pub fn free(&self) -> bool {
        self.health > 0 && self.stun == 0 && self.ready()
    }
    pub fn shift(&mut self, d: Vec3) {
        // nothing else pushes one who goes back ahead
        if matches!(self.act, Act::Walk(false) | Act::Guard(_) | Act::Block(_))
            && d.xz().dot(turned(Vec2::Y, self.turn)) > 0.002
        {
            self.wall = 12;
        }
        self.base += d.xz();
        self.foe += d.xz();
        if let Some(p) = &mut self.pair {
            p.base += d.xz();
        }
        for l in &mut self.lives {
            l.at += d;
            l.before += d;
        }
        if let Some(s) = &mut self.spark {
            s.at += d;
        }
        self.shown.iter_mut().chain([&mut self.previous]).flatten().for_each(|m| m.w_axis += d.extend(0.));
        self.floor += d.y;
    }
    pub fn set_floor(&mut self, y: f32) {
        self.shift(Vec3::Y * (y - self.floor));
    }

    /// Starts a motion where the last one left off.
    fn go(&mut self, act: Act, name: &'static str, turn: f32) {
        let at = self.pos();
        let data = Arc::clone(&self.data);
        let motion = data.motion(name);
        self.from = self.seen_from();
        (self.act, self.motion, self.turn) = (act, name, turn);
        self.base = at - turned(motion.root(0), turn);
        (self.tick, self.done, self.connected) = (0, 0, false);
        self.sing();
    }
    /// The nodes as shown, from where they are.
    fn seen_from(&self) -> Vec<Mat4> {
        let back = self.place().inverse();
        self.shown[0].iter().map(|m| back * *m).collect()
    }
    fn place(&self) -> Mat4 {
        Mat4::from_translation(self.position()) * Mat4::from_rotation_y(self.turn)
    }
    fn face(&mut self, turn: f32, most: f32) {
        let at = self.pos();
        self.turn += around(turn - self.turn).clamp(-most, most);
        self.base += at - self.pos();
    }
    fn towards_foe(&self) -> f32 {
        towards(self.foe - self.pos())
    }
    fn stand(&mut self) {
        let hurt = self.limbs.iter().any(|l| *l >= LIMB) && self.data.has("StandLimbDamage");
        self.go(Act::Stand, if hurt { "StandLimbDamage" } else { "Stand" }, self.turn);
    }

    pub fn pose(&mut self, at: Vec3, forward: Vec3) {
        (self.act, self.motion, self.tick) = (Act::Stand, "Stand", 0);
        self.turn = towards(forward.xz().normalize_or(Vec2::X));
        self.base = at.xz() - turned(self.now().root(0), self.turn);
        self.foe = at.xz() + forward.xz().normalize_or(Vec2::X) * 2.;
        (self.floor, self.lift, self.climb, self.push) = (at.y, 0., 0., Vec2::ZERO);
        (self.done, self.connected, self.press, self.dash, self.stun) = (0, false, None, None, 0);
        (self.pair, self.spark, self.wall, self.foe_head) = (None, None, 0, None);
        (self.held, self.long, self.gaze) = (Pad::default(), [0; 2], Vec2::ZERO);
        self.lives.clear();
        self.calls.clear();
        self.from.clear();
        self.settle();
        self.previous.clone_from(&self.shown[0]);
    }
    /// How long it takes, in ticks.
    pub fn win(&mut self, at: Vec3, forward: Vec3) -> u32 {
        self.pose(at, forward);
        (self.act, self.motion) = (Act::Pose, "Win");
        self.sing();
        self.settle();
        self.now().ticks() + 60
    }
    /// The same before the first round.
    pub fn enter(&mut self, at: Vec3, forward: Vec3) -> u32 {
        self.pose(at, forward);
        (self.act, self.motion) = (Act::Pose, "Intro");
        self.sing();
        self.settle();
        self.now().ticks()
    }
    pub fn reset(&mut self, at: Vec3, other: Vec3) {
        (self.health, self.chi, self.limbs) = (10000, FULL / 2, [0; 2]);
        if let Some(c) = &mut self.cpu {
            *c = (Pad::default(), 0);
        }
        self.pose(at, other - at);
    }

    /// Takes the picture of this tick.
    fn settle(&mut self) {
        let data = Arc::clone(&self.data);
        let (clip, secs) = self.now().frame(self.tick);
        // (a clip that was played once cannot fail)
        let Ok(mut now) = data.model.world(Mat4::IDENTITY, clip, secs) else { return };
        let mix = (self.tick as f32 + 1.) / BLEND;
        if mix < 1. {
            for (w, from) in now.iter_mut().zip(&self.from) {
                *w = *from * (1. - mix) + *w * mix;
            }
        }
        let place = self.place();
        now.iter_mut().for_each(|m| *m = place * *m);
        let head = now[data.neck].w_axis.truncate();
        let ahead = on(turned(Vec2::Y, self.turn), 0.);
        let looks =
            matches!(self.act, Act::Stand | Act::Stance(_) | Act::Walk(_) | Act::Guard(_) | Act::Crouch | Act::Step);
        let wish = self.foe_head.filter(|_| looks && self.stun == 0).map_or(Vec2::ZERO, |foe| {
            let aim = |way: Vec3| {
                let side = -ahead.xz().perp_dot(way.xz()).atan2(way.xz().dot(ahead.xz()));
                Vec2::new(side, way.y.atan2(way.xz().length().max(0.3)))
            };
            // (the motions bow the head and turn it aside)
            let own = (now[data.head] * data.rig.bind[data.head].inverse()).transform_vector3(Vec3::Z);
            let turn = aim(foe - Vec3::Y * 0.1 - head) - aim(own);
            Vec2::new(turn.x.clamp(-0.9, 0.9), turn.y.clamp(-0.6, 0.6))
        });
        self.gaze += (wish - self.gaze) * 0.15;
        let turn = Quat::from_rotation_y(self.gaze.x) * Quat::from_axis_angle(ahead.cross(Vec3::Y), self.gaze.y);
        let turn = Mat4::from_translation(head) * Mat4::from_quat(turn) * Mat4::from_translation(-head);
        data.over.iter().for_each(|n| now[*n] = turn * now[*n]);
        self.shown[0] = now;
        if let Some(p) = self.pair {
            let motion = data.motion(THROWN[p.k].1);
            let (clip, secs) = motion.frame(self.pair_tick());
            let at = p.base + turned(motion.root(self.pair_tick()), p.turn);
            let place = Mat4::from_translation(on(at, self.floor)) * Mat4::from_rotation_y(p.turn);
            if let Ok(world) = data.model.world(place, clip, secs) {
                self.shown[1] = world;
            }
        }
    }
    /// How long the other is in the throw: they lie long after the thrower stands.
    fn pair_tick(&self) -> u32 {
        self.stun
    }
    pub fn matrices(&self) -> Vec<Mat4> {
        self.shown[0].clone()
    }
    pub fn partner_pose(&self) -> Vec<Mat4> {
        self.shown[1].clone()
    }
    fn at(&self, node: usize) -> Vec3 {
        self.shown[0][node].w_axis.truncate()
    }
    fn head(&self, i: usize) -> Option<Vec3> {
        let node = *self.data.bones.get("Head")?;
        Some(self.shown[i].get(node)?.w_axis.truncate() + Vec3::Y * 0.08)
    }

    fn roll(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed >> 16
    }
    /// Makes no sound, for whoever does not step now.
    pub fn hush(&mut self) {
        self.calls.clear();
    }
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }
    fn cue(&mut self, event: u32, volume: f32) {
        let data = Arc::clone(&self.data);
        if let Some(choices) = data.cues.get(&event).filter(|c| !c.is_empty()) {
            let one = &choices[self.roll() as usize % choices.len()];
            self.calls.extend(one.iter().map(|f| (f.trim_end_matches(".wav").to_owned(), volume)));
        }
    }
    /// What the script lets be heard in this tick.
    fn sing(&mut self) {
        let tick = self.tick;
        let data = Arc::clone(&self.data);
        for (_, event) in data.motion(self.motion).cues.iter().filter(|c| c.0 == tick) {
            if !CONTACTS.contains(event) {
                self.cue(*event, 0.7);
            }
        }
    }

    pub fn step(&mut self, pad: Pad, other: &View, axis: Vec3, phase: Phase) {
        self.previous.clone_from(&self.shown[0]);
        self.calls.clear();
        self.pair = None;
        self.foe = other.position.xz();
        self.foe_head = Some(other.head.unwrap_or(other.position + Vec3::Y * 1.6));
        self.wall = self.wall.saturating_sub(1);
        self.spark = self.spark.map(|s| Spark { age: s.age + 1, ..s }).filter(|s| s.age < 16);
        let fights = phase == Phase::Fight && self.health > 0;
        let right = turned(Vec2::Y, self.turn).dot(axis.xz()) >= 0.;
        self.right = right;
        let pad = match self.cpu {
            _ if !fights => Pad::default(),
            Some(_) => self.think(other, right),
            None => pad,
        };
        self.read(pad, right);
        if self.stun > 0 {
            self.stun -= 1;
        }
        if fights {
            self.control(other, right);
        } else {
            self.press = None;
            if self.health > 0 && matches!(self.act, Act::Walk(_) | Act::Run | Act::Guard(_) | Act::Crouch) {
                self.stand();
            }
        }
        if self.motion.starts_with("SideStep") {
            // it goes round the other
            self.face(self.towards_foe(), 0.2);
        }
        self.advance(other);
        self.drift(other);
        self.settle();
    }

    fn read(&mut self, pad: Pad, right: bool) {
        let new = pad.buttons & !self.held.buttons & 15;
        self.press = match self.press {
            // the second of two buttons
            Some((b, h, n)) if new != 0 && n < TOGETHER => Some((b | new, h, n + 1)),
            _ if new != 0 => Some((new, pad, 0)),
            old => old.map(|(b, h, n)| (b, h, n + 1)).filter(|p| p.2 < 14),
        };
        let ways = |p: Pad| if right { [p.right, p.left] } else { [p.left, p.right] };
        let (now, old) = (ways(pad), ways(self.held));
        self.dash = self.dash.map(|d| (d.0, d.1 + 1)).filter(|d| d.1 < 14);
        if self.ready() && !pad.up && !pad.down {
            for (k, ahead) in [(0, true), (1, false)] {
                if now[k] && !old[k] && !now[1 - k] {
                    if self.dash.take().is_some_and(|d| d.0 == ahead) {
                        if ahead {
                            self.go(Act::Run, "Run", self.turn);
                        } else {
                            self.go(Act::Step, "LungeBack", self.turn);
                        }
                    } else {
                        self.dash = Some((ahead, 0));
                    }
                }
            }
        }
        for (k, (now, old)) in [(pad.up, self.held.up), (pad.down, self.held.down)].into_iter().enumerate() {
            // let go soon it is a step to the side
            // (unless it goes with a button)
            if old && !now && self.long[k] < TAP && self.ready() && self.press.is_none() {
                // the screen's far side is on the left of who looks to the right
                let left = (k == 0) == right;
                self.go(Act::Step, if left { "SideStepLeft" } else { "SideStepRight" }, self.towards_foe());
            }
            self.long[k] = if now { self.long[k] + 1 } else { 0 };
        }
        self.held = pad;
    }

    fn control(&mut self, other: &View, right: bool) {
        let turn = self.towards_foe();
        let gap = self.foe.distance(self.pos());
        // a new one may still become two buttons
        let early = self.act == Act::Strike && self.tick < TOGETHER + 1 && self.button != 0;
        if self.stun > 0 {
            return;
        }
        if self.ready() || early {
            self.face(turn, 0.15);
        }
        let pad = self.held;
        let ways = |p: Pad| if right { (p.right, p.left) } else { (p.left, p.right) };
        if let Some((buttons, then, age)) = self.press {
            let (ahead, back) = ways(then);
            match self.act {
                Act::Air if self.lift > 0.05 => {
                    let far = self.motion == "RunJumpContinue";
                    let name = match (buttons & PUNCH != 0, far) {
                        (true, false) => "AirPunch1",
                        (false, false) => "AirKick1",
                        (true, true) => "RunJumpPunch",
                        (false, true) => "RunJumpKick",
                    };
                    self.press = None;
                    self.button = buttons;
                    self.go(Act::AirStrike, name, self.turn);
                    return;
                }
                Act::Down(up) if self.tick > 10 => {
                    self.press = None;
                    self.button = 0;
                    self.go(Act::Strike, if up { "GetupAttackBack" } else { "GetupAttackFront" }, turn);
                    return;
                }
                _ if !self.ready() && !early => return,
                _ => {}
            }
            let all = buttons | pad.buttons & 15;
            let throw = THROWS.iter().position(|t| all & t == *t);
            if all & PUNCH == PUNCH {
                let k = if then.down { 2 } else { usize::from(ahead) };
                let k = if self.data.has(CHI[k]) { k } else { 1 }; // one has only two
                let limb = usize::from(self.limbs[1] > self.limbs[0]);
                if self.chi < FULL {
                    // (alone each is a punch)
                } else if back && self.limbs[limb] > 0 {
                    self.press = None;
                    (self.chi, self.limbs[limb]) = (0, 0);
                    self.cue(10295, 0.8);
                    self.go(Act::Pose, "Taunt2", turn);
                    return;
                } else {
                    self.press = None;
                    self.chi = 0;
                    self.lives.clear();
                    self.go(Act::Chi(k), CHI[k], turn);
                    return;
                }
            } else if let Some(k) = throw {
                self.press = None;
                self.go(Act::Grab(k), GRABS[k], turn);
                return;
            } else if all & (2 | 4) == 2 | 4 {
                self.press = None;
                if self.wall > 0 {
                    self.button = 0;
                    return self.go(Act::Strike, "WallAttack", turn);
                }
                return match self.act {
                    Act::Stance(1) => self.go(Act::Stance(2), "GotoStance2", turn),
                    Act::Stance(_) => self.stand(),
                    _ => self.go(Act::Stance(1), "GotoStance1", turn),
                };
            } else if all & (1 | 8) == 1 | 8 {
                self.press = None;
                return self.go(Act::Pose, if back { "Taunt2" } else { "Taunt1" }, turn);
            }
            if early || age < 1 {
                return;
            }
            self.press = None;
            let one = 1 << buttons.trailing_zeros().min(3);
            self.button = one;
            let kick = one & KICK != 0;
            let name = match self.act {
                Act::Run => {
                    self.button = 0;
                    "RunAttack"
                }
                Act::Stance(1) if !(ahead || back || then.down) => {
                    ["AlternatePunch1", "AlternateKick1"][usize::from(kick)]
                }
                Act::Stance(_) if !(ahead || back || then.down) => {
                    ["AlternatePunch2", "AlternateKick2"][usize::from(kick)]
                }
                _ if other.down && then.down && gap < 1.6 => {
                    self.button = 0;
                    // some have only one of the two
                    let both = if kick {
                        ["GroundAttackKick", "GroundAttackPunch"]
                    } else {
                        ["GroundAttackPunch", "GroundAttackKick"]
                    };
                    if self.data.has(both[0]) { both[0] } else { both[1] }
                }
                _ => {
                    let way = match () {
                        _ if then.down && ahead => 4,
                        _ if then.down => 3,
                        _ if ahead => 1,
                        _ if back => 2,
                        _ => 0,
                    };
                    STRIKES[one.trailing_zeros() as usize][way]
                }
            };
            self.go(if name == "Lunge" { Act::Step } else { Act::Strike }, name, turn);
            return;
        }
        if !self.ready() {
            return;
        }
        let (ahead, back) = ways(pad);
        if self.long[0] == TAP {
            if self.act == Act::Run {
                return self.leap("RunJumpContinue", 4.5);
            }
            return self.go(Act::Up, "JumpUp", turn);
        }
        let threat = other.attacking && gap < 2.8;
        let (act, name) = match () {
            _ if pad.up => return,
            _ if back && pad.down => (Act::Guard(true), "CrouchBlock"),
            _ if pad.down => (Act::Crouch, "JustCrouch"),
            _ if back && threat => (Act::Guard(false), "Block"),
            _ if back => (Act::Walk(false), "Back"),
            _ if ahead && self.act == Act::Run && gap > 0.9 => return,
            _ if ahead => (Act::Walk(true), "Walk"),
            _ if matches!(self.act, Act::Stand | Act::Stance(_)) => return,
            _ => return self.stand(),
        };
        if act != self.act {
            self.go(act, name, self.turn);
        }
    }

    fn leap(&mut self, name: &'static str, ahead: f32) {
        self.go(Act::Air, name, self.turn);
        // the script has only the way back's speed; ahead is as fast
        self.push = turned(Vec2::Y, self.turn) * ahead / 60.;
        self.rise();
        if self.climb <= 0. {
            (self.climb, self.pull) = (4.5, -18.);
        }
        self.lift = self.lift.max(0.001);
    }
    /// Leaves the floor where the script says so.
    fn rise(&mut self) {
        let (motion, tick) = (self.data.motion(self.motion), self.tick);
        let at = |list: &[(u32, f32)]| list.iter().rfind(|r| r.0 == tick).map(|r| r.1).filter(|v| *v != 0.);
        let (rise, pull) = (at(&motion.rises).filter(|v| *v > 0. && tick < motion.ticks()), at(&motion.pulls));
        if let Some(v) = rise {
            (self.climb, self.pull) = (v, PULL);
            self.lift = self.lift.max(0.001);
        }
        self.pull = pull.unwrap_or(self.pull);
    }

    /// Moves the motion on a tick, and to the next where it ends.
    fn advance(&mut self, other: &View) {
        self.tick += 1;
        let ticks = self.now().ticks();
        if self.tick < ticks {
            self.sing();
        }
        if self.act != Act::Fall {
            self.rise();
        }
        if self.lift > 0. {
            self.lift += self.climb / 60.;
            self.climb += self.pull / 60.;
            if self.lift <= 0. {
                (self.lift, self.climb) = (0., 0.);
                self.land();
            }
        } else if !matches!(self.act, Act::Air) {
            self.push *= 0.82;
        }
        self.base += self.push;
        // what was not hit by now is missed
        let late = |b: &Blow| self.tick > b.tick + 3;
        if self.now().blows.get(self.done).is_some_and(|b| late(b) || self.connected && self.tick > b.tick) {
            self.done += 1;
            self.connected = false;
        }
        if self.act == Act::Strike
            && self.button != 0
            && self.now().nexts.contains(&self.tick)
            && self.tick < self.now().ticks()
        {
            let other = self.press.map(|p| p.0);
            let short = SHORT.iter().find(|s| s.0 == self.motion).map(|s| s.1).filter(|s| self.data.has(s));
            match (other, short) {
                (Some(b), _) if b & self.button != 0 => self.press = None,
                (Some(b), Some(short)) if self.done > 0 && !THROWS.contains(&b) => {
                    self.press = None;
                    self.go(Act::Strike, short, self.turn);
                    self.button = 0;
                    return;
                }
                _ => return self.stand(),
            }
        }
        if let Act::Chi(k) = self.act {
            let data = Arc::clone(&self.data);
            let stages = data.stages(data.motion(self.motion));
            if self.tick < stages.first().copied().unwrap_or(0) + 12 {
                self.face(self.towards_foe(), 0.1);
            }
            let shows = if self.motion == "ChiAttack3Land" { &[] } else { chi::shows(&data.code, k) };
            // Vapor goes through the dark to whom they face
            let there = shows.iter().find(|s| s.hit.is_some()).map(|s| s.wait);
            if data.code == "va" && k > 0 && there == Some(self.tick + 2) {
                self.base += other.position.xz() - turned(Vec2::Y, self.turn) * 0.8 - self.pos();
            }
            for (show, s) in shows.iter().enumerate() {
                if stages.get(s.stage).is_some_and(|t| (t + s.wait).max(1) == self.tick) {
                    let at = self.spot(s, other);
                    self.lives.push(Live { chi: k, show, age: 0, at, before: at, turn: self.turn, spent: false });
                }
            }
        }
        let long = match self.act {
            Act::Hurt | Act::Block(_) => {
                if self.stun == 0 {
                    self.stand();
                }
                return;
            }
            Act::Down(_) if self.health <= 0 => {
                self.tick = self.tick.min(ticks);
                return;
            }
            Act::Down(up) => {
                if self.tick > 40 {
                    self.go(Act::Rise, if up { "RiseBack" } else { "RiseFront" }, self.turn);
                }
                return;
            }
            // (once over, the arms were too short)
            _ => ticks,
        };
        if self.tick < long {
            return;
        }
        match self.act {
            Act::Stand | Act::Walk(_) | Act::Run => {
                self.base = self.pos() - turned(self.now().root(0), self.turn);
                self.tick = 0;
            }
            Act::Stance(n) => {
                self.base = self.pos() - turned(self.now().root(0), self.turn);
                if self.motion.starts_with("Goto") {
                    self.go(Act::Stance(n), if n == 1 { "AlternateStance1" } else { "AlternateStance2" }, self.turn);
                }
                self.tick = 0;
            }
            Act::Guard(_) | Act::Crouch | Act::Air => self.tick = ticks,
            Act::Up => {
                let (ahead, back) = self.held_ways();
                match () {
                    _ if ahead => self.leap("JumpUpFwd", 1.25 * 1.6),
                    _ if back => self.leap("JumpUpBwd", 0.),
                    _ => self.leap("JumpUpStay", 0.),
                }
            }
            // it lasts until the floor
            Act::AirStrike | Act::Fall if self.lift > 0. => self.tick = ticks,
            Act::AirStrike => self.stand(),
            Act::Fall => {
                let (up, way) = self.now().lies;
                let down = if up { "DownBack" } else { "DownFront" };
                // it lies on as it fell
                let turn = self.turn + way - self.data.motion(down).lies.1;
                self.go(Act::Down(up), down, turn);
            }
            Act::Pose if self.motion == "Win" => self.tick = ticks,
            Act::Chi(2) if self.motion != "ChiAttack3Land" && self.data.has("ChiAttack3Land") => {
                (self.lift, self.climb) = (0., 0.);
                self.go(Act::Chi(2), "ChiAttack3Land", self.turn);
            }
            _ => self.stand(),
        }
    }
    /// Whether they hold ahead and back.
    fn held_ways(&self) -> (bool, bool) {
        if self.right { (self.held.right, self.held.left) } else { (self.held.left, self.held.right) }
    }
    fn land(&mut self) {
        self.push = Vec2::ZERO;
        match self.act {
            Act::Air => {
                self.go(Act::Step, if self.motion == "RunJumpContinue" { "RunJumpLand" } else { "Land" }, self.turn)
            }
            Act::AirStrike => {
                let chain = LANDS.iter().find(|l| l.0 == self.motion).map(|l| l.1);
                match (self.press.take(), chain.filter(|c| self.data.has(c))) {
                    (Some((b, ..)), Some(chain)) => {
                        self.go(Act::Strike, chain, self.turn);
                        self.button = b;
                    }
                    _ => self.go(Act::Step, "Land", self.turn),
                }
            }
            Act::Fall => self.cue(10025, 0.8),
            _ => {}
        }
    }

    fn spot(&self, s: &Show, other: &View) -> Vec3 {
        let ahead = turned(Vec2::Y, self.turn);
        match s.place {
            Place::Front(far, up) => on(self.pos() + ahead * far, self.floor + up),
            Place::Bone(bone) => self.data.bones.get(bone).map_or(self.position(), |n| self.at(*n)),
            Place::Foe(up) => on(other.position.xz(), self.floor + up),
        }
    }
    /// What is out of the chi attacks goes on.
    fn drift(&mut self, other: &View) {
        let mut lives = std::mem::take(&mut self.lives);
        let code = self.data.code.clone();
        lives.retain_mut(|l| {
            let s = &chi::shows(&code, l.chi)[l.show];
            // who is hit lets go of what they held
            let on_them = s.go == Go::With && !matches!(self.act, Act::Chi(_));
            l.age += 1;
            l.before = l.at;
            match s.go {
                Go::Stay => {}
                Go::With => l.at = self.spot(s, other),
                Go::Fly(v) => l.at += on(turned(Vec2::Y, l.turn), 0.) * v / 60.,
                Go::Fall(v) => l.at.y = (l.at.y - v / 60.).max(self.floor + 0.15),
                Go::Track(v) => {
                    let way = other.position + Vec3::Y * 1.05 - l.at;
                    l.at += way.normalize_or_zero() * (v / 60.).min(way.length());
                }
            }
            l.age < s.long && !on_them && !(l.spent && matches!(s.go, Go::Track(_)))
        });
        self.lives = lives;
    }
    fn show_of(&self, l: &Live) -> &'static Show {
        &chi::shows(&self.data.code, l.chi)[l.show]
    }

    fn balls(&self, only: bool) -> impl Iterator<Item = Sweep> {
        self.data.body.iter().filter(move |b| b.3 || !only).map(move |&(a, b, radius, _)| {
            let old = &self.previous;
            let mid = |pose: &[Mat4]| pose[a].w_axis.truncate().midpoint(pose[b].w_axis.truncate());
            Sweep { from: mid(old), to: mid(&self.shown[0]), radius }
        })
    }
    pub fn body(&self) -> Vec<Sweep> {
        if self.lost() {
            return vec![];
        }
        self.balls(true).map(|s| Sweep { from: s.to, ..s }).collect()
    }
    /// Under the floor, on the way of a teleport.
    fn lost(&self) -> bool {
        matches!(self.act, Act::Chi(_)) && self.at(self.data.pelvis).y < self.floor + 0.35
    }

    /// The blow of the motion that is out.
    fn blow(&self) -> Option<&Blow> {
        let strikes = matches!(self.act, Act::Strike | Act::AirStrike);
        let blow = self.now().blows.get(self.done).filter(|_| strikes && !self.connected)?;
        // a limb that comes around passes the other before it is farthest ahead
        let from = blow.tick.saturating_sub(8).max(blow.from + 3).min(blow.tick.saturating_sub(2));
        (from..=blow.tick + 3).contains(&self.tick).then_some(blow)
    }
    fn limb(&self, blow: &Blow) -> Vec<Sweep> {
        let Some(&(_, tip, root)) = self.data.strikes.iter().find(|s| s.0 == blow.limb) else { return vec![] };
        let at = |pose: &[Mat4], k: f32| pose[root].w_axis.truncate().lerp(pose[tip].w_axis.truncate(), k);
        // over the hand and the foot too, which go on after the last joint
        let more = if blow.limb.ends_with("Tip") { &[0.2, 0.35, 0.65][..] } else { &[] };
        let ball = |k: &f32| Sweep { from: at(&self.previous, *k), to: at(&self.shown[0], *k), radius: 0.19 };
        let mut all: Vec<_> = [0.5, 0.8, 1.15].iter().chain(more).map(ball).collect();
        if blow.reach < 0.4 {
            // the whole body goes against the other
            let (from, to) = (&self.previous, &self.shown[0]);
            let chest = |pose: &[Mat4]| pose[self.data.body[1].1].w_axis.truncate();
            all.push(Sweep { from: chest(from), to: chest(to), radius: 0.35 });
        }
        all
    }
    /// How many of the match's a blow of this strength takes.
    fn worth(&self, power: f32, limb: Option<usize>) -> i32 {
        let broken = limb.is_some_and(|l| self.limbs[l] >= LIMB);
        (power * 0.045 * EACH * if broken { 0.5 } else { 1. }) as i32
    }
    fn strike(&self, blow: &Blow, volumes: Vec<Sweep>) -> Attack {
        let motion = self.now();
        let heavy = blow.fells || blow.power > 1500.;
        // the rest of a chain goes on into who was hit
        let next = motion.blows.get(self.done + 1).map(|n| n.tick - blow.tick + 8).filter(|n| *n < 60);
        let stun = next.unwrap_or(0).max(if heavy { 30 } else { 22 });
        let slide = |travel: f32| Impulse { speed: travel / 6., travel };
        let hit = slide(if heavy { 0.5 } else { 0.22 });
        let damage = self.worth(blow.power, Some(usize::from(blow.foot)));
        let ground = self.motion.starts_with("Ground");
        Attack {
            name: self.motion(),
            level: match blow.level(self.data.tall) {
                _ if ground => Height::Ground,
                Level::High => Height::High,
                Level::Mid => Height::Mid,
                Level::Low => Height::Low,
            },
            damage,
            native_damage: (blow.power * 0.045) as i32,
            impulses: Some([hit, hit, slide(if heavy { 0.35 } else { 0.2 })]),
            turn: None,
            limb: LIMBS.iter().position(|l| *l == blow.limb).unwrap_or(0) as u32,
            kick: Some(blow.foot),
            stun,
            knockdown: blow.fells,
            counter_knockdown: blow.fells,
            rise: None,
            counter_stun: stun,
            guard_stun: next.map_or(16, |n| (n - 4).clamp(14, 26)),
            counter_damage: damage * 12 / 10,
            unblockable: false,
            volumes,
        }
    }
    /// What a chi attack does: it can be guarded, as the game itself teaches.
    fn burn(&self, i: usize, power: f32, volumes: Vec<Sweep>) -> Attack {
        let damage = self.worth(power, None);
        // only the last of its parts fells
        let shows = chi::shows(&self.data.code, self.lives[i].chi);
        let begun = |show: usize| self.lives.iter().any(|l| l.show == show && l.spent);
        let last = !(0..shows.len()).any(|k| k > self.lives[i].show && shows[k].hit.is_some() && !begun(k));
        let push = if last { Impulse { speed: 0.14, travel: 1.1 } } else { Impulse { speed: 0.02, travel: 0.08 } };
        Attack {
            name: "taofeng_chi".into(),
            level: Height::Mid,
            damage,
            native_damage: (power * 0.045) as i32,
            impulses: Some([push, push, Impulse { speed: 0.08, travel: 0.4 }]),
            turn: None,
            limb: 0,
            kick: None,
            stun: 40,
            knockdown: last,
            counter_knockdown: last,
            rise: last.then_some(0.8),
            counter_stun: 40,
            guard_stun: 24,
            counter_damage: damage,
            unblockable: false,
            volumes,
        }
    }
    /// Which of the chi attack's parts hits now, the nearest first.
    fn fire(&self) -> Option<(usize, f32, Vec<Sweep>)> {
        let near = |l: &Live| l.at.xz().distance(self.foe);
        let out = self.lives.iter().enumerate().filter(|(_, l)| !l.spent);
        let out = out.filter_map(|(i, l)| Some((i, l, self.show_of(l).hit?))).filter(|(_, l, h)| l.age >= h.2);
        let (i, l, (power, radius, _)) = out.min_by(|a, b| near(a.1).total_cmp(&near(b.1)))?;
        let s = self.show_of(l);
        let ball = |by: Vec3| Sweep { from: l.before + by, to: l.at + by, radius };
        let volumes = match s.look {
            // as high as it stands, and as far as it goes
            Look::Column(_) => (0..5).map(|k| ball(Vec3::Y * (0.3 + 0.4 * k as f32))).collect(),
            Look::Ray(_) => (0..7).map(|k| ball(on(turned(Vec2::Y, l.turn), 0.) * 0.4 * k as f32)).collect(),
            // what lies on the floor reaches up to the hips
            _ if l.at.y < self.floor + 0.3 => vec![ball(Vec3::Y * 0.1), ball(Vec3::Y * 0.8)],
            _ => vec![ball(Vec3::ZERO)],
        };
        Some((i, power, volumes))
    }

    pub fn view(&self) -> View {
        let blow = self.blow().map(|b| self.strike(b, self.limb(b)));
        let fire = self.fire().map(|(i, power, volumes)| self.burn(i, power, volumes));
        let strikes = matches!(self.act, Act::Strike | Act::AirStrike | Act::Chi(_));
        let next = self.now().blows.get(self.done).filter(|b| strikes && b.tick > self.tick + 2);
        let low = matches!(self.act, Act::Crouch | Act::Guard(true) | Act::Block(true))
            || matches!(self.motion, "CrouchPunch" | "CrouchKick");
        let (_, back) = self.held_ways();
        let air = self.lift > 0.05;
        View {
            position: self.position(),
            forward: on(turned(Vec2::Y, self.turn), 0.),
            health: self.health,
            crouch: low,
            guard: (self.ready() || matches!(self.act, Act::Block(_))) && back,
            down: self.health == 0 && !air || matches!(self.act, Act::Down(_)),
            air,
            attacking: strikes,
            invulnerable: self.act == Act::Rise
                || self.act == Act::Pose && self.motion == "Win"
                || self.act == Act::Fall && !air
                || self.lost(),
            head: self.head(0),
            hurt: self.balls(false).collect(),
            attack: blow.or(fire),
            windup: next.map(|b| (self.strike(b, vec![]), b.tick - 2 - self.tick)),
        }
    }

    pub fn connected(&mut self, h: &Contact) {
        let heavy = h.attack.knockdown || h.attack.native_damage > 67;
        self.spark = Some(Spark { at: h.point, age: 0, blocked: h.blocked, heavy });
        self.cue(
            match h.attack.level {
                _ if h.blocked => 10032,
                _ if heavy => 10017,
                Height::High => 10013,
                _ => 10015,
            },
            0.9,
        );
        if self.blow().is_some() {
            self.connected = true;
            if !h.blocked {
                self.chi = (self.chi + 10).min(FULL);
            }
        } else if let Some(i) = self.fire().map(|f| f.0) {
            self.lives[i].spent = true;
        }
    }

    pub fn hit(&mut self, h: &Contact, source: &View) {
        let at = self.pos();
        let turn = towards(source.position.xz() - at);
        let level = match h.attack.level {
            Height::High => 0,
            Height::Mid => 1,
            _ => 2,
        };
        let which = if h.blocked { 2 } else { usize::from(h.counter) };
        let travel = h.attack.impulses.map_or(0.25, |i| i[which].travel).clamp(0., 2.5);
        let away = turned(Vec2::NEG_Y, turn);
        // a guard costs the limbs that hold it
        let limb = usize::from(level == 2);
        let before = self.limbs[limb];
        self.limbs[limb] += if h.blocked { h.attack.damage } else { h.attack.damage / 3 };
        let breaks = before < LIMB && self.limbs[limb] >= LIMB;
        let was = self.act;
        self.press = None;
        self.dash = None;
        if h.blocked {
            let low = matches!(was, Act::Guard(true) | Act::Block(true) | Act::Crouch);
            let name = if low { "BlockLowMid" } else { ["BlockHighMid", "BlockMidLeft", "BlockLowMid"][level] };
            self.go(Act::Block(low), name, turn);
            self.stun = h.attack.guard_stun.clamp(3, 40);
            self.push = away * travel * 0.18;
            if breaks {
                self.broken(limb, turn);
            }
            return;
        }
        self.health = (self.health - h.attack.damage).max(0);
        self.chi = (self.chi + 6).min(FULL);
        self.push = away * travel * 0.18;
        if let Act::Down(up) = was {
            if self.health > 0 {
                self.go(was, if up { "GroundHitReactBack" } else { "GroundHitReactFront" }, self.turn);
            }
            return;
        }
        let falls = h.attack.knockdown || h.counter && h.attack.counter_knockdown || self.health == 0;
        // a left limb comes from the other's right
        let side = match h.attack.volumes.first() {
            Some(s) if h.attack.stun >= 26 => {
                let across = (s.to - s.from).xz().perp_dot(away);
                if across.abs() < 0.01 { 0 } else { 1 + usize::from(across > 0.) }
            }
            _ => 0,
        };
        let airborne = self.lift > 0.05 || matches!(was, Act::Fall);
        if airborne || falls {
            let rise = h.attack.rise.unwrap_or(if airborne { 0.4 } else { 0. });
            let (name, up) = match () {
                _ if airborne => ("HitUpInAirToBack", 4.),
                _ if rise > 0.45 => ("HittoJuggleToBack", (2. * 16. * rise * 0.95f32).sqrt().min(7.5)),
                _ if level == 2 => ("SweepBackReaction", 0.),
                _ => (["FallBack", "SpinLeftReaction", "SpinRightReaction"][side], 0.),
            };
            self.go(Act::Fall, name, turn);
            (self.stun, self.pull) = (0, -16.);
            if up > 0. {
                self.lift = self.lift.max(0.02);
                self.climb = up;
                self.push = away * travel / (2. * up / 16. * 60.);
            } else {
                // the motion itself goes a metre back
                self.push *= if name == "FallBack" { 0.3 } else { 1. };
            }
        } else if breaks {
            self.broken(limb, turn);
        } else {
            self.go(Act::Hurt, HURT[level][side], turn);
            self.stun = h.attack.stun.clamp(3, 75);
        }
    }
    /// They fall, and hold what hurts.
    fn broken(&mut self, limb: usize, turn: f32) {
        self.stun = 0;
        self.go(Act::Fall, "FallBackLimbDamage", turn);
        self.cue([10293, 10294][limb], 0.8);
    }

    /// Goes on by themselves, after another game had them.
    pub fn release(&mut self, v: &View) {
        let (chi, limbs) = (self.chi, self.limbs);
        self.health = v.health;
        self.pose(v.position, v.forward);
        (self.chi, self.limbs) = (chi, limbs);
        if v.health <= 0 || v.down {
            (self.act, self.motion) = (Act::Down(true), "DownBack");
            self.settle();
        }
        self.previous.clone_from(&self.shown[0]);
    }

    pub fn grab(&self, other: &View) -> Option<Grab> {
        let Act::Grab(k) = self.act else { return None };
        let ticks = self.now().ticks();
        // the arms close at the end of the reach
        let due = (ticks / 2..ticks).contains(&self.tick);
        let near = self.foe.distance(self.pos()) < self.data.gaps[k].clamp(1., 1.4) + 0.35;
        let at = other.hurt.first()?.to;
        (due && near).then(|| Grab {
            name: format!("taofeng_throw{}", k + 1),
            low: false,
            volumes: vec![Sweep { from: at, to: at, radius: 0.3 }],
        })
    }
    pub fn begin_grab(&mut self, other: &View) {
        let Act::Grab(k) = self.act else { return };
        self.calls.clear();
        self.foe = other.position.xz();
        let turn = self.towards_foe();
        self.go(Act::Throw(k), THROWN[k].0, turn);
        let base = self.base + turned(Vec2::Y * self.data.gaps[k], turn);
        self.pair = Some(Pair { had: other.health, taken: 0, k, base, turn: turn + std::f32::consts::PI });
        self.stun = 0;
        self.settle();
    }
    /// `escape`: the other presses what breaks a throw. True when it is over: the other lies, or got away.
    pub fn step_grab(&mut self, escape: bool) -> bool {
        self.calls.clear();
        self.previous.clone_from(&self.shown[0]);
        let Some(mut pair) = self.pair else { return true };
        let data = Arc::clone(&self.data);
        self.stun += 1; // counts the other's motion
        let throws = matches!(self.act, Act::Throw(_));
        self.tick += 1;
        if escape && self.stun < 20 {
            self.stun = 0;
            self.stand();
            self.settle();
            return true;
        }
        if self.tick < self.now().ticks() {
            self.sing();
        } else if throws {
            self.stand();
        } else {
            self.tick = 0;
        }
        let throw = data.motion(THROWN[pair.k].0);
        let mut blows: Vec<u32> = throw.blows.iter().map(|b| b.tick.max(1)).collect();
        if blows.is_empty() {
            blows.push(throw.ticks() * 3 / 4);
        }
        if blows.contains(&self.stun) {
            pair.taken += THROW / blows.len() as i32;
            self.cue(10015, 0.9);
        }
        let over = self.stun >= data.motion(THROWN[pair.k].1).ticks();
        if over {
            pair.taken = THROW;
        }
        self.pair = Some(pair);
        self.settle();
        if over {
            self.stun = 0;
        }
        over
    }
    pub fn victim(&self) -> View {
        let Some(p) = self.pair else { return View::default() };
        let motion = self.data.motion(THROWN[p.k].1);
        let (up, way) = motion.lies;
        let over = self.stun == 0 && p.taken == THROW;
        let at = p.base + turned(motion.root(if over { u32::MAX } else { self.stun }), p.turn);
        // who lies looks away from their feet
        let turn = p.turn + if over { way + if up { std::f32::consts::PI } else { 0. } } else { 0. };
        View {
            health: (p.had - p.taken).max(0),
            position: on(at, self.floor),
            forward: on(turned(Vec2::Y, turn), 0.),
            down: over,
            head: self.head(1),
            ..View::default()
        }
    }

    /// The effects of this tick.
    pub fn effects(&self) -> Vec<Effect> {
        let mut out = vec![];
        for l in &self.lives {
            let s = self.show_of(l);
            let part = l.age as f32 / s.long as f32;
            let size = s.size[0] + (s.size[1] - s.size[0]) * part;
            let fade = ((s.long - l.age) as f32 / 8.).min(l.age as f32 / 3.).clamp(0., 1.);
            let (Look::Mesh(_, name) | Look::Card(name) | Look::Floor(name) | Look::Column(name) | Look::Ray(name)) =
                s.look;
            // the frames of a moving picture, four ticks each; a crack's go on from first to last
            let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
            let picture = match self.data.frames.get(stem) {
                Some(all) if stem == name => {
                    let n = if s.go == Go::Stay && s.solid {
                        (part * all.len() as f32) as usize
                    } else {
                        l.age as usize / 4 % all.len()
                    };
                    all[n.min(all.len() - 1)].clone()
                }
                _ => name.to_owned(),
            };
            let turn = Mat4::from_rotation_y(l.turn + s.spin * l.age as f32);
            let shape = match s.look {
                Look::Mesh(mesh, _) => {
                    Shape::Mesh(mesh, Mat4::from_translation(l.at) * turn * Mat4::from_scale(Vec3::splat(size)))
                }
                Look::Floor(_) => {
                    Shape::Mesh("", Mat4::from_translation(l.at) * turn * Mat4::from_scale(Vec3::splat(size)))
                }
                Look::Card(_) => Shape::Card(l.at, Vec2::splat(size)),
                Look::Column(_) => Shape::Beam(l.at, l.at + Vec3::Y * 4., size),
                Look::Ray(_) => Shape::Beam(l.at, l.at + on(turned(Vec2::Y, l.turn), 0.) * 3., size),
            };
            out.push(Effect { picture, shape, color: s.color.extend(fade).into(), solid: s.solid });
        }
        if let Some(s) = self.spark {
            let color = if s.blocked { Vec3::new(0.35, 0.55, 1.) } else { Vec3::new(1., 0.8, 0.35) };
            let size = if s.heavy { 0.55 } else { 0.35 } * (0.6 + s.age as f32 / 12.);
            let fade = 1. - s.age as f32 / 16.;
            out.push(Effect {
                picture: String::new(),
                shape: Shape::Card(s.at, Vec2::splat(size)),
                color: color.extend(fade).into(),
                solid: false,
            });
        }
        out
    }

    /// The computer's pad: it decides a few times a second and presses what a player would.
    fn think(&mut self, other: &View, right: bool) -> Pad {
        let Some((hold, wait)) = self.cpu else { return Pad::default() };
        if wait > 0 {
            // a button is let go again
            self.cpu = Some((hold, wait - 1));
            return Pad { buttons: 0, ..hold };
        }
        let way = |ahead: bool, back: bool| Pad {
            right: if right { ahead } else { back },
            left: if right { back } else { ahead },
            ..Pad::default()
        };
        let gap = other.position.xz().distance(self.pos());
        let roll = self.roll() % 100;
        let button = 1u8 << (self.roll() % 4);
        let low = other.attack.as_ref().or(other.windup.as_ref().map(|w| &w.0)).is_some_and(|a| a.level == Height::Low);
        let (pad, wait) = match () {
            // it sees a strike coming about half the time
            _ if other.attacking && gap < 2.4 && self.ready() && roll < 50 => {
                (Pad { down: low, ..way(false, true) }, 14)
            }
            _ if self.act == Act::Strike && self.button != 0 => (
                Pad {
                    buttons: if roll < 60 {
                        self.button
                    } else if roll < 75 {
                        button
                    } else {
                        0
                    },
                    ..Pad::default()
                },
                3,
            ),
            _ if matches!(self.act, Act::Air) => (Pad { buttons: button, ..Pad::default() }, 6),
            _ if other.down && gap < 1.4 && roll < 45 => (Pad { buttons: button, down: true, ..Pad::default() }, 20),
            _ if other.down => (way(false, gap < 1.4), 10),
            _ if self.chi >= FULL && gap < 3. && roll < 35 => {
                (Pad { buttons: 3, down: roll.is_multiple_of(3), ..way(roll % 3 == 1, false) }, 30)
            }
            _ if gap < 1. && roll < 12 => (Pad { buttons: THROWS[roll as usize % 3], ..Pad::default() }, 20),
            _ if gap < 1.5 && roll < 78 => {
                let k = self.roll() % 6;
                (Pad { buttons: button, down: k == 3, ..way(k == 1 || k == 4, k == 2) }, 6)
            }
            _ if gap < 2.4 && roll > 94 => (Pad { up: true, ..way(true, false) }, 24),
            _ if gap < 2. && roll > 88 => {
                (Pad { up: roll.is_multiple_of(2), down: roll % 2 == 1, ..Pad::default() }, 3)
            }
            _ if gap > 1.2 => (way(true, false), 10),
            _ => (Pad::default(), 6),
        };
        self.cpu = Some((pad, wait));
        pad
    }
}

const LIMBS: [&str; 8] =
    ["L_Wrist", "R_Wrist", "L_Ankle", "R_Ankle", "L_LowerArm", "R_LowerArm", "L_Sword_Tip", "R_Sword_Tip"];

#[cfg(test)]
mod tests {
    use super::*;
    use ok_pak_common::versus;

    fn step(g: &mut [Guest; 2], pads: [Pad; 2]) {
        let v = [g[0].view(), g[1].view()];
        for i in 0..2 {
            g[i].step(pads[i], &v[1 - i], Vec3::X, Phase::Fight);
        }
        let v = [g[0].view(), g[1].view()];
        for h in versus::contacts([&v[0], &v[1]]) {
            let i = h.attacker;
            g[i].connected(&h);
            g[1 - i].hit(&h, &v[i]);
        }
        let by = Vec3::X * versus::body_overlap(&g[0].body(), &g[1].body(), Vec3::X) / 2.;
        g[0].shift(-by);
        g[1].shift(by);
        assert!(g.iter().all(|g| g.matrices().iter().all(|m| m.is_finite())), "{}", g[0].motion);
    }
    fn place(g: &mut [Guest; 2], apart: f32) {
        let at = [Vec3::X * -apart / 2., Vec3::X * apart / 2.];
        (0..2).for_each(|i| g[i].reset(at[i], at[1 - i]));
    }
    fn pad(buttons: u8) -> Pad {
        Pad { buttons, ..Pad::default() }
    }

    /// `OK_TAO_FENG_ASSETS`: the unpacked files of the pak. Everybody stands, strikes, jumps, throws, falls and wins.
    #[test]
    fn everybody_fights_as_a_guest() {
        let Some(root) = std::env::var_os("OK_TAO_FENG_ASSETS") else { return };
        let root = std::path::PathBuf::from(root);
        let index: crate::Index = crate::Index::parse(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        std::thread::scope(|scope| {
            for part in 0..5 {
                let (root, index) = (&root, &index);
                scope.spawn(move || {
                    let read = |f: &str| std::fs::read(root.join(f)).with_context(|| f.to_owned());
                    for f in index.fighters.iter().skip(part).step_by(5) {
                        let two = [0, 1].map(|costume| Guest::load(&read, f, costume).unwrap());
                        fights(two, &f.name);
                    }
                });
            }
        });
    }

    fn fights([(me, looks), (other, _)]: [(Guest, Looks); 2], who: &str) {
        let data = Arc::clone(&me.data);
        let rig = me.rig();
        let bone = |j| rig.bind[rig.slot(j).unwrap()].w_axis.truncate();
        assert!(bone(Joint::HandL).x < -0.3 && bone(Joint::HandR).x > 0.3, "{who}: hands");
        assert!(bone(Joint::ToeL).z > bone(Joint::FootL).z, "{who}: looks backwards");
        for (k, name) in CHI.iter().enumerate() {
            let stages = data.stages(data.motion(name)).len();
            for s in chi::shows(&data.code, k) {
                assert!(s.stage < stages, "{who}: {name} has {stages} stages");
                let (mesh, picture) = match s.look {
                    Look::Mesh(m, p) => (Some(m), p),
                    Look::Card(p) | Look::Floor(p) | Look::Column(p) | Look::Ray(p) => (None, p),
                };
                assert!(mesh.is_none_or(|m| looks.meshes.contains_key(m)), "{who}: no mesh {mesh:?}");
                let there = looks.effects.contains_key(picture) || data.frames.contains_key(picture);
                assert!(there, "{who}: no picture {picture}");
                assert!(!matches!(s.place, Place::Bone(b) if !data.bones.contains_key(b)), "{who}: {s:?}");
            }
        }
        let mut g = [me, other];
        place(&mut g, 2.4);
        (0..40).for_each(|_| step(&mut g, [pad(0); 2]));
        let feet = [Joint::FootL, Joint::FootR].map(|j| g[0].matrices()[rig.slot(j).unwrap()].w_axis.y);
        assert!(feet.iter().all(|y| (0. ..0.45).contains(y)), "{who}: feet at {feet:?}");
        assert!(g[0].view().forward.x > 0.99 && g[1].view().forward.x < -0.99, "{who}");
        // each button with each direction, from near; and against a guard
        let ways = [
            (false, false, false),
            (true, false, false),
            (false, true, false),
            (false, false, true),
            (true, false, true),
        ];
        let mut missed = vec![];
        let mut held = 0;
        for i in 0..40 {
            let (guard, button, n) = (i >= 20, i / 5 % 4, i % 5);
            let (way, name) = (ways[n], STRIKES[button][n]);
            // a few reach only who is close
            let hit = [0.95, 0.7].iter().any(|gap| {
                place(&mut g, *gap);
                let away = Pad { right: guard, ..pad(0) };
                step(&mut g, [Pad { right: way.0, left: way.1, down: way.2, ..pad(1 << button) }, away]);
                (0..90).for_each(|_| step(&mut g, [pad(0), away]));
                g[1].health < 10000
            });
            // (standing, no low one is guarded; a lunge only gets there)
            let low = |b: &Blow| b.level(data.tall) == Level::Low;
            assert!(!guard || !hit || data.motion(name).blows.iter().any(low), "{who}: {name} goes through a guard");
            held += usize::from(guard && !hit);
            if !guard && !hit && name != "Lunge" {
                missed.push(name);
            }
        }
        assert!(missed.is_empty(), "{who}: {missed:?} hit nobody");
        // the same button goes on with a chain
        place(&mut g, 0.95);
        let mut last = 0;
        for t in 0..150 {
            step(&mut g, [pad(u8::from(t % 6 < 2)), pad(0)]);
            if g[0].motion == "JabLeft" {
                last = last.max(g[0].done);
            }
        }
        // up and away, and a kick in the air
        let mut high = [0f32; 2];
        for (k, high) in high.iter_mut().enumerate() {
            place(&mut g, 1.6);
            for t in 0..140 {
                let kick = if k == 1 && g[0].act == Act::Air { 4 } else { 0 };
                step(&mut g, [Pad { up: t < 12, right: t < 30, ..pad(kick) }, pad(0)]);
                *high = high.max(g[0].lift);
            }
            assert!(g[0].lift == 0. && g[0].ready(), "{who}: is still {:?}", g[0].act);
        }
        assert!(high[0] > 0.3, "{who} jumps {high:?}");
        // a throw ends on the floor, or is broken
        let left = [0, 1, 2, 3].map(|k| {
            place(&mut g, 0.8);
            let caught = (0..60).any(|t| {
                step(&mut g, [pad(if t < 2 { THROWS[k % 3] } else { 0 }), pad(0)]);
                let other = g[1].view();
                g[0].grab(&other).is_some_and(|grab| grab.touches(&other))
            });
            assert!(caught, "{who} grabs nobody with {k}");
            let other = g[1].view();
            g[0].begin_grab(&other);
            let long = (0..900).find(|_| {
                let over = g[0].step_grab(k == 3);
                assert!(g[0].partner_pose().iter().chain(&g[0].matrices()).all(|m| m.is_finite()), "{who}");
                over
            });
            assert!(long.is_some(), "{who}: a throw without an end");
            let v = g[0].victim();
            g[1].release(&v);
            (v.health, v.down)
        });
        assert!(left[..3].iter().all(|l| *l == (10000 - THROW, true)) && left[3] == (10000, false), "{who}: {left:?}");
        // a full meter's three attacks, from near and from far
        let chi = [0, 1, 2].map(|k| {
            [1., 2.].map(|gap| {
                place(&mut g, gap);
                g[0].chi = FULL;
                let go = Pad { right: k == 1, down: k == 2, ..pad(3) };
                step(&mut g, [go, pad(0)]);
                (0..420).for_each(|_| step(&mut g, [pad(0); 2]));
                assert!(g[0].lives.is_empty() && g[0].ready(), "{who}: chi {k} goes on in {}", g[0].motion);
                10000 - g[1].health
            })
        });
        // the computer finishes the other
        place(&mut g, 2.);
        g[0].set_cpu(true);
        let end = (0..60 * 90).find(|_| {
            step(&mut g, [pad(0); 2]);
            g[1].health == 0
        });
        g[0].set_cpu(false);
        println!("{who}: held {held}, chain {last}, high {high:.1?}, chi {chi:?}, cpu {end:?}");
        assert!(end.is_some(), "{who} cannot win");
        (0..200).for_each(|_| step(&mut g, [pad(0); 2]));
        assert!(g[1].view().down, "{who} still stands");
        let ticks = g[0].enter(Vec3::ZERO, Vec3::Z);
        let (first, mut moved, mut heard) = (g[0].matrices(), 0., 0);
        for _ in 0..ticks {
            step(&mut g, [pad(0); 2]);
            heard += g[0].calls().len();
            moved = first.iter().zip(g[0].matrices()).map(|(a, b)| a.w_axis.distance(b.w_axis)).fold(moved, f32::max);
        }
        println!("{who} enters in {ticks} ticks with {heard} sounds, moves by {moved:.1}");
        assert!(ticks > 0 && moved > 0.1, "{who} enters like a statue");
        assert!(g[0].win(Vec3::ZERO, Vec3::Z) > 60);
        (0..30).for_each(|_| step(&mut g, [pad(0); 2]));
    }
}
