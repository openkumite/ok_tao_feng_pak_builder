//! What a fighter can do: the disc's scripts, played through once to a table of ticks. Only the moment and the place a
//! blow lands are measured, on its motion.
use crate::{Fighter, model::Model};
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Vec2, Vec3};
use serde::Deserialize;

const TICK: f32 = 1000. / 60.;

/// The builder's words for a script's instructions: milliseconds, thousandths of a speed, millimetres a second.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Play(usize, f32),
    Speed(f32, f32, f32),
    /// Sideways, from, to, for how long (0: until `Stop`).
    Slide(bool, f32, f32, f32),
    Stop,
    Blow,
    Hit(f32),
    Limb(String, bool),
    /// The strength where it is guarded.
    Guarded(f32),
    /// Off the floor, and the pull back to it.
    Rise(f32),
    Pull(f32),
    /// A stage of what is seen of a chi attack.
    Chi(u32),
    /// A sound, by the disc's number of the event.
    Cue(u32),
    Next,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Blow {
    /// Where its part of the motion begins.
    pub from: u32,
    /// When the limb is farthest ahead, how far and how high it is then.
    pub tick: u32,
    pub reach: f32,
    pub height: f32,
    pub power: f32,
    /// Its strength where it is guarded.
    pub guarded: f32,
    pub fells: bool,
    pub foot: bool,
    pub left: bool,
    pub limb: String,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// The clip and its second at each tick.
    pub frames: Vec<(usize, f32)>,
    /// Where the hip is over the floor at each tick: ahead is +y.
    pub root: Vec<Vec2>,
    pub blows: Vec<Blow>,
    /// Where a chain ends unless its button was pressed again.
    pub nexts: Vec<u32>,
    pub swishes: Vec<u32>,
    /// What is heard and when, by the disc's numbers.
    pub cues: Vec<(u32, u32)>,
    /// When it leaves the floor and at how many metres a second, and when it is pulled back and how much.
    pub rises: Vec<(u32, f32)>,
    pub pulls: Vec<(u32, f32)>,
    /// When its first blow begins: a chi attack leaves the hands.
    pub release: Option<u32>,
    /// What is seen of a chi attack: when each of its stages begins, by the disc's numbers.
    pub stages: Vec<(u32, u32)>,
    /// How a fall ends: the face up, and the way from the hip to the head.
    pub lies: (bool, f32),
}

impl Motion {
    pub fn ticks(&self) -> u32 {
        self.frames.len() as u32
    }
    fn at<T: Copy + Default>(list: &[T], tick: u32) -> T {
        list.get(tick as usize).or(list.last()).copied().unwrap_or_default()
    }
    pub fn frame(&self, tick: u32) -> (usize, f32) {
        Self::at(&self.frames, tick)
    }
    pub fn root(&self, tick: u32) -> Vec2 {
        Self::at(&self.root, tick)
    }
}

/// Heights a blow comes at, and is guarded at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    High,
    Mid,
    Low,
}

impl Blow {
    /// Against somebody this tall.
    pub fn level(&self, tall: f32) -> Level {
        match self.height / tall {
            h if h >= 0.78 => Level::High,
            h if h >= 0.58 => Level::Mid,
            _ => Level::Low,
        }
    }
}

/// The grab, then both halves of the throw: the other's plays by the clock of the thrower's.
#[derive(Clone, Debug, Default)]
pub struct Throw {
    pub grab: Motion,
    pub throw: Motion,
    pub thrown: Motion,
    /// How far apart the two halves were made to stand.
    pub gap: f32,
}

/// Every motion a fighter uses.
#[derive(Clone, Debug, Default)]
pub struct Kit {
    /// Height of the head in the stance.
    pub tall: f32,
    pub stand: Motion,
    /// Ahead, back, left, right, and the run.
    pub walk: [Motion; 5],
    /// By button, then by the held direction: none, ahead, down, back.
    pub strikes: [[Motion; 4]; 4],
    pub rush: Motion,
    pub chi: [Motion; 3],
    pub throws: [Throw; 3],
    /// High and low.
    pub guard: [Motion; 2],
    /// By level.
    pub block: [Motion; 3],
    /// By level, then from the front, from the left, from the right.
    pub hurt: [[Motion; 3]; 3],
    /// Straight back, spun by a left and a right limb, swept.
    pub fall: [Motion; 4],
    /// Face up and face down.
    pub down: [Motion; 2],
    pub rise: [Motion; 2],
    pub intro: Motion,
    pub win: Motion,
}

/// All that scripts strike with.
const LIMBS: [&str; 8] =
    ["L_Wrist", "R_Wrist", "L_Ankle", "R_Ankle", "L_LowerArm", "R_LowerArm", "L_Sword_Tip", "R_Sword_Tip"];

const STRIKES: [[&str; 4]; 4] = [
    ["JabLeft", "PunchLead_Fwd", "CrouchPunch", "PunchLead_Bwd"],
    ["JabRight", "PunchTrail_Fwd", "AlternatePunch1", "PunchTrail_Bwd"],
    ["KickLeft", "KickLead_Fwd", "KickLead_Fwd_Down", "KickLead_Bwd"],
    ["KickRight", "KickTrail_Fwd", "KickTrail_Fwd_Down", "KickTrail_Bwd"],
];

pub struct Player<'a> {
    m: &'a Model,
    out: Motion,
    clip: Option<usize>,
    ms: f32,
    /// Ahead and sideways: from, to, for how long, since when.
    slides: [Option<(f32, f32, f32, f32)>; 2],
    at: Vec2,
}

impl<'a> Player<'a> {
    pub fn new(m: &'a Model) -> Self {
        Self { m, out: Motion::default(), clip: None, ms: 0., slides: [None; 2], at: Vec2::ZERO }
    }
    fn now(&self) -> u32 {
        self.out.ticks()
    }
    /// Goes to a time of the clip in one tick.
    fn tick(&mut self, ms: f32) -> Result<()> {
        let Some(clip) = self.clip else { return Ok(()) };
        let before = self.m.root(clip, self.ms / 1000.)?;
        self.ms = ms;
        let after = self.m.root(clip, ms / 1000.)?;
        // a throw's halves count from the place they share
        self.at += if self.out.frames.is_empty() { after } else { after - before };
        for (axis, slide) in self.slides.iter_mut().enumerate() {
            let Some((from, to, long, since)) = slide else { continue };
            let speed = if *long > 0. { *from + (*to - *from) * (*since / *long) } else { *from };
            let way = if axis == 0 { Vec2::Y } else { Vec2::NEG_X }; // the converter mirrors x
            self.at += way * speed / 1000. / 60.;
            *since += TICK;
            // shortcut: some strikes never stop their slide, so none goes on for long. Until what ends it is known.
            if *since >= if *long > 0. { *long } else { 400. } {
                *slide = None;
            }
        }
        self.out.frames.push((clip, ms / 1000.));
        self.out.root.push(self.at);
        Ok(())
    }
    fn speed(&mut self, from: f32, to: f32, until: f32) -> Result<()> {
        let (start, long) = (self.ms, until - self.ms);
        // a script's loop starts with a time already past
        while (until - self.ms) * long > 0. && self.now() < 1200 {
            let v = from + (to - from) * (self.ms - start) / long;
            if v * long <= 0. && from * long <= 0. {
                break;
            }
            // some slow down to nothing before they get there
            let next = self.ms + long.signum() * v.abs().max(150.) * TICK / 1000.;
            self.tick(if long > 0. { next.min(until) } else { next.max(until) })?;
        }
        Ok(())
    }
    fn step(&mut self, step: &Step) -> Result<()> {
        let now = self.now();
        let blows = &mut self.out.blows;
        match step {
            Step::Play(clip, ms) => {
                let end = self.m.secs(*clip)? * 1000.;
                (self.clip, self.ms) = (Some(*clip), if *ms > end { 0. } else { *ms });
            }
            Step::Speed(from, to, until) => {
                let end = self.clip.map_or(Ok(0.), |c| self.m.secs(c))? * 1000.;
                self.speed(*from, *to, until.min(end))?;
            }
            Step::Slide(side, from, to, long) => self.slides[usize::from(*side)] = Some((*from, *to, *long, 0.)),
            Step::Stop => self.slides = [None; 2],
            Step::Blow => {
                self.out.release.get_or_insert(now);
                // Some name the limb just before.
                if blows.last().is_none_or(|b| b.from < now) {
                    blows.push(Blow { from: now, ..Default::default() });
                }
            }
            Step::Hit(power) => {
                if blows.last().is_none_or(|b| b.power > 0.) {
                    blows.push(Blow { from: now, ..Default::default() });
                }
                blows.iter_mut().rev().take(1).for_each(|b| b.power = *power);
            }
            Step::Limb(limb, fells) => {
                if blows.last().is_none_or(|b| !b.limb.is_empty()) {
                    blows.push(Blow { from: now, ..Default::default() });
                }
                for b in blows.iter_mut().rev().take(1) {
                    (b.limb, b.fells) = (limb.clone(), *fells);
                }
            }
            Step::Guarded(power) => blows.iter_mut().rev().take(1).for_each(|b| b.guarded = *power),
            Step::Rise(v) => self.out.rises.push((now, *v / 1000.)),
            Step::Pull(v) => self.out.pulls.push((now, *v / 1000.)),
            Step::Chi(stage) => self.out.stages.push((now, *stage)),
            Step::Cue(event) => {
                if (10003..10005).contains(event) {
                    self.out.swishes.push(now);
                }
                self.out.cues.push((now, *event));
            }
            Step::Next => self.out.nexts.push(now),
        }
        Ok(())
    }
    pub fn play(mut self, steps: &[Step]) -> Result<Motion> {
        for step in steps {
            self.step(step)?;
        }
        if self.now() == 0 {
            // the script only starts it
            let end = self.clip.map_or(Ok(0.), |c| self.m.secs(c))? * 1000.;
            self.speed(1000., 1000., end)?;
        }
        ensure!(self.now() > 0, "nothing moves");
        self.contacts()?;
        // Some scripts end as the blow lands: the limb still has to come back.
        while self.out.blows.last().is_some_and(|b| self.now() < b.tick + 14) {
            let end = self.clip.map_or(Ok(0.), |c| self.m.secs(c))? * 1000.;
            self.tick((self.ms + TICK).min(end))?;
        }
        self.lie()?;
        Ok(self.out)
    }
    fn contacts(&mut self) -> Result<()> {
        self.out.nexts.dedup();
        let hip = self.m.node("Pelvis")?;
        let mut blows = std::mem::take(&mut self.out.blows);
        blows.retain(|b| b.power > 0. || !b.limb.is_empty());
        let mut power = 1000.;
        for i in 0..blows.len() {
            let from = blows[i].from;
            let after = blows.iter().map(|b| b.from).filter(|f| *f > from + 2);
            let end = after.chain(self.out.nexts.iter().copied().filter(|n| *n > from + 2)).min();
            // Where the script names no limb it is the one that goes farthest; no strength means the last one's.
            let find = |named: &str| -> Vec<_> {
                let named = LIMBS.iter().filter(|l| named.is_empty() || named == **l);
                named.filter_map(|l| Some((*l, self.m.node(l).ok()?))).collect() // one has swords
            };
            power = if blows[i].power > 0. { blows[i].power } else { power };
            let mut best = Blow { power, reach: f32::MIN, ..blows[i].clone() };
            let mut limbs = find(&blows[i].limb);
            // Nothing lands at once, though a few scripts begin with the arm out.
            let first = from.max(6).min(self.now() - 1);
            loop {
                for tick in first..end.unwrap_or(self.now()).max(first + 1) {
                    let (clip, secs) = self.out.frame(tick);
                    let world = self.m.world(Mat4::IDENTITY, clip, secs)?;
                    for (name, limb) in &limbs {
                        let (reach, height) = ((world[*limb].w_axis - world[hip].w_axis).z, world[*limb].w_axis.y);
                        if reach > best.reach {
                            best = Blow { tick, reach, height, limb: (*name).into(), ..best };
                        }
                    }
                }
                // One sweep names the foot that stands.
                if best.reach > 0.3 || best.limb != "R_Ankle" {
                    break;
                }
                limbs = find("L_Ankle");
                best = Blow { reach: f32::MIN, ..best };
            }
            (best.foot, best.left) = (best.limb.contains("Ankle"), best.limb.starts_with('L'));
            ensure!(!best.limb.is_empty(), "a blow by {}", blows[i].limb);
            blows[i] = best;
        }
        if blows.iter().any(|b| b.reach > 0.25) {
            blows.retain(|b| b.reach > 0.25); // the others go backwards
        }
        blows.sort_by_key(|b| b.tick);
        self.out.blows = blows;
        Ok(())
    }
    fn lie(&mut self) -> Result<()> {
        let (clip, secs) = self.out.frame(u32::MAX);
        let world = self.m.world(Mat4::IDENTITY, clip, secs)?;
        let way = world[self.m.node("Head")?].w_axis - world[self.m.node("Pelvis")?].w_axis;
        let up = world[self.m.node("UpperTorso")?].transform_vector3(Vec3::Z).y > 0.;
        self.out.lies = (up, way.x.atan2(way.z));
        Ok(())
    }
}

impl Kit {
    /// `foe` is the other's code: each pair has its own throws.
    pub fn new(m: &Model, f: &Fighter, foe_model: &Model, foe: &Fighter) -> Result<Self> {
        let steps = |name: &str| f.scripts.get(name).with_context(|| format!("{} has no {name}", f.name));
        let play = |name: &str| -> Result<Motion> {
            Player::new(m).play(steps(name)?).with_context(|| format!("{}: {name}", f.name))
        };
        let stand = play("Stand")?;
        let mut kit = Kit {
            guard: [play("Block")?, play("CrouchBlock")?],
            block: [play("BlockHighMid")?, play("BlockMidLeft")?, play("BlockLowMid")?],
            fall: [
                play("FallBack")?,
                play("SpinLeftReaction")?,
                play("SpinRightReaction")?,
                play("SweepBackReaction")?,
            ],
            down: [play("IsFallenBack")?, play("IsFallen")?],
            rise: [play("GenericGetupBack")?, play("GenericGetup")?],
            intro: play("WarmupFast")?,
            win: play("Taunt1")?,
            rush: play("RunAttack")?,
            ..Default::default()
        };
        for (strikes, names) in kit.strikes.iter_mut().zip(STRIKES) {
            for (strike, name) in strikes.iter_mut().zip(names) {
                *strike = play(name)?;
            }
        }
        for (hurt, level) in kit.hurt.iter_mut().zip(["Head", "Mid", "Low"]) {
            for (hurt, side) in hurt.iter_mut().zip(["Center", "Left", "Right"]) {
                *hurt = play(&format!("Hit{level}{side}"))?;
            }
        }
        for (k, chi) in kit.chi.iter_mut().enumerate() {
            // Zhao Yen has two
            *chi = play(&format!("ChiAttack{}", k + 1)).or_else(|_| play("ChiAttack2"))?;
        }
        let [left, right] = [play("SideStepLeft")?, play("SideStepRight")?];
        // walks and runs go round their whole clip; how fast one walks is not found in the scripts
        let round = |name: &str, speed: f32, ahead: f32| -> Result<Motion> {
            let clip = steps(name)?.iter().find_map(|s| if let Step::Play(c, _) = s { Some(*c) } else { None });
            let clip = clip.with_context(|| format!("{}: {name} plays nothing", f.name))?;
            let secs = m.secs(clip)?;
            let ticks = (secs / speed * 60.) as usize;
            let part = |k: usize| secs * if ahead < 0. { ticks - k } else { k } as f32 / ticks.max(1) as f32;
            Ok(Motion {
                frames: (0..ticks).map(|k| (clip, part(k))).collect(),
                root: (0..ticks).map(|k| Vec2::new(0., ahead * k as f32 / 60.)).collect(),
                ..Default::default()
            })
        };
        kit.walk = [round("WalkFwd", 1.33, 1.6)?, round("WalkFwd", 1.33, -1.6)?, left, right, round("Run", 0.8, 4.5)?];
        let (clip, secs) = stand.frame(0);
        kit.tall = m.world(Mat4::IDENTITY, clip, secs)?[m.node("Head")?].w_axis.y;
        kit.stand = stand;
        for (k, throw) in kit.throws.iter_mut().enumerate() {
            let steps = steps(&format!("Throw{}", k + 1))?;
            let plays: Vec<usize> = (0..steps.len()).filter(|i| matches!(steps[*i], Step::Play(..))).collect();
            // the first motion reaches out, the next one throws
            let at = *plays.get(1).or(plays.first()).with_context(|| format!("{} cannot throw", f.name))?;
            throw.grab = if plays.len() > 1 { Player::new(m).play(&steps[..at])? } else { Motion::default() };
            throw.throw = Player::new(m).play(&steps[at..])?;
            throw.gap = f.gaps[k].unwrap_or(1.);
            // A few throwers stand about long after.
            let clip = foe_model.clip_named(&format!("{} {}", f.id, k + 1))?;
            let end = foe_model.secs(clip)? + 0.3;
            let long = throw.throw.frames.iter().take_while(|f| f.1 < end).count().max(1);
            throw.throw.frames.truncate(long);
            throw.throw.root.truncate(long);
            throw.thrown =
                thrown(foe_model, clip, &throw.throw).with_context(|| format!("{} thrown by {}", foe.name, f.name))?;
        }
        Ok(kit)
    }
}

/// Steps that go on with the clip where these left it.
pub fn after(m: &Model, before: &[Step], steps: &[Step]) -> Result<Motion> {
    let mut p = Player::new(m);
    for step in before {
        p.step(step)?;
    }
    (p.out, p.slides, p.at) = (Motion::default(), [None; 2], Vec2::ZERO);
    p.play(steps)
}

/// The other half of a throw, at the thrower's times, then to its end.
fn thrown(m: &Model, clip: usize, throw: &Motion) -> Result<Motion> {
    let end = m.secs(clip)? * 1000.;
    let mut p = Player::new(m);
    p.clip = Some(clip);
    for (_, secs) in &throw.frames {
        p.tick((secs * 1000.).min(end))?;
    }
    p.speed(1000., 1000., end)?;
    p.lie()?;
    Ok(p.out)
}
