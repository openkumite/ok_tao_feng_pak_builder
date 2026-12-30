//! The fight, 60 ticks a second: made of the disc's scripts, with rules of this pak's own.
pub mod guest;

use crate::moves::{Blow, Kit, Level, Motion};
use glam::Vec2;
use kumite_sdk::button::{DOWN, LEFT, RIGHT, UP};
use std::f32::consts::{PI, TAU};

pub const HP: i32 = 1000;
pub const CHI: u32 = 300;
/// What a chi attack takes.
pub const COST: u32 = 100;
pub const GOAL: u8 = 2;
const SECONDS: u32 = 60;
const BODY: f32 = 0.75;
const FLIGHT: f32 = 0.15;
/// Attack buttons pressed together: left and right punch are 1 and 2, the kicks 4 and 8.
pub const CHI_ATTACK: u16 = 1 | 2;
pub const THROWS: [u16; 3] = [1 | 4, 2 | 8, 4 | 8];
/// Ticks for the second button of two.
const TOGETHER: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Stand,
    Walk(usize),
    Guard(usize),
    /// The attack button that goes on with it: none does for the rush.
    Strike(u16),
    Chi,
    Grab(usize),
    Throw(usize),
    Thrown,
    Block,
    Hurt,
    Fall,
    /// Face up.
    Down(bool),
    Rise,
    Pose,
}

/// What is heard, and whose voice it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Swing,
    Kiya(usize),
    Hit {
        who: usize,
        heavy: bool,
    },
    Chi(usize),
    Block,
    /// Somebody falls here.
    Slam(Vec2),
    Fight,
    Over(Option<usize>),
}

#[derive(Clone, Copy)]
pub struct Impact {
    pub at: Vec2,
    pub height: f32,
    pub age: u32,
    pub blocked: bool,
    pub heavy: bool,
}

/// Chi on its way to the other fighter.
#[derive(Clone, Copy)]
pub struct Ball {
    pub at: Vec2,
    pub height: f32,
    way: Vec2,
    age: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Intro,
    Ready(u32),
    Fight,
    Over(u32),
}

#[derive(Clone)]
pub struct Player {
    pub act: Act,
    pub motion: Motion,
    pub tick: u32,
    /// Counts the motions, to blend each into the next.
    pub serial: u32,
    pub base: Vec2,
    pub turn: f32,
    pub hp: i32,
    /// Where the health bar was, falling to `hp`.
    pub trail: i32,
    pub chi: u32,
    /// Hits taken in a row.
    pub combo: u32,
    /// The motion's blows so far that hit or were guarded, or came too late.
    done: usize,
    struck: bool,
    /// Strikes since the stance.
    chain: u32,
    held: u16,
    /// The attack buttons last pressed, what was held then, and how long ago.
    press: Option<(u16, u16, u32)>,
    pub ball: Option<Ball>,
}

/// A place in the space of a fighter's motion, in the arena.
pub fn turned(v: Vec2, turn: f32) -> Vec2 {
    let (s, c) = turn.sin_cos();
    Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s)
}
fn towards(v: Vec2) -> f32 {
    v.x.atan2(v.y)
}
fn around(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
/// How far a room goes this way, its measures equally far apart around the middle.
pub fn reach(room: &[f32], way: Vec2) -> f32 {
    let at = towards(way).rem_euclid(TAU) / TAU * room.len() as f32;
    let i = at as usize;
    [i, i + 1].map(|i| room[i % room.len()]).into_iter().fold(f32::MAX, f32::min)
}
fn damage(blow: &Blow) -> i32 {
    (blow.power * 0.045) as i32
}

impl Player {
    fn new(at: Vec2, turn: f32, stand: &Motion, chi: u32) -> Self {
        Self {
            act: Act::Stand,
            motion: stand.clone(),
            tick: 0,
            serial: 0,
            base: at - turned(stand.root(0), turn),
            turn,
            hp: HP,
            trail: HP,
            chi,
            combo: 0,
            done: 0,
            struck: false,
            chain: 0,
            held: 0,
            press: None,
            ball: None,
        }
    }
    pub fn pos(&self) -> Vec2 {
        self.base + turned(self.motion.root(self.tick), self.turn)
    }
    /// 0 to 3.
    pub fn damage(&self) -> usize {
        (3 - (self.hp * 4 - 1).max(0) / HP).clamp(0, 3) as usize
    }
    fn free(&self) -> bool {
        matches!(self.act, Act::Stand | Act::Walk(_) | Act::Guard(_))
    }
    /// Starts a motion where the last one left off.
    fn go(&mut self, act: Act, motion: &Motion, turn: f32) {
        let at = self.pos();
        self.enter(act, motion, at - turned(motion.root(0), turn), turn);
    }
    fn enter(&mut self, act: Act, motion: &Motion, base: Vec2, turn: f32) {
        (self.act, self.motion, self.base, self.turn) = (act, motion.clone(), base, turn);
        (self.tick, self.done, self.struck) = (0, 0, false);
        self.serial += 1;
    }
    /// Turns on the spot.
    fn face(&mut self, turn: f32, most: f32) {
        let at = self.pos();
        self.turn += around(turn - self.turn).clamp(-most, most);
        self.base += at - self.pos();
    }
    /// How high the next blow comes against somebody this tall, and how soon.
    pub fn threat(&self, tall: f32) -> Option<(Level, u32)> {
        let blows = matches!(self.act, Act::Strike(_)).then_some(&self.motion.blows)?;
        blows.get(self.done).map(|b| (b.level(tall), b.tick.saturating_sub(self.tick)))
    }
    fn open(&self) -> bool {
        !matches!(self.act, Act::Fall | Act::Down(_) | Act::Rise | Act::Pose | Act::Throw(_) | Act::Thrown)
    }
}

pub struct Fight {
    pub players: [Player; 2],
    pub kits: [Kit; 2],
    room: Vec<f32>,
    pub wins: [u8; 2],
    pub round: u8,
    pub time: u32,
    pub phase: Phase,
    pub impact: Option<Impact>,
    pub events: Vec<Event>,
    pub practice: bool,
    pub ticks: u32,
    stop: u32,
}

impl Fight {
    pub fn new(kits: [Kit; 2], room: Vec<f32>, practice: bool) -> Self {
        let players = [0, 1].map(|i| Player::new(Vec2::ZERO, 0., &kits[i].stand, COST));
        let mut f = Self {
            players,
            kits,
            room,
            wins: [0; 2],
            round: 0,
            time: 0,
            phase: Phase::Intro,
            impact: None,
            events: vec![],
            practice,
            ticks: 0,
            stop: 0,
        };
        f.start();
        for (p, kit) in f.players.iter_mut().zip(&f.kits).filter(|_| !practice) {
            p.go(Act::Pose, &kit.intro, p.turn);
        }
        f.phase = if practice { Phase::Fight } else { Phase::Intro };
        f
    }
    fn start(&mut self) {
        self.round += 1;
        self.time = SECONDS * 60;
        for i in 0..2 {
            let side = if i == 0 { -1. } else { 1. };
            let at = Vec2::new(side * 1.3, 0.);
            let serial = self.players[i].serial + 1;
            self.players[i] = Player::new(at, towards(-at), &self.kits[i].stand, self.players[i].chi);
            self.players[i].serial = serial;
        }
        self.phase = Phase::Ready(0);
    }
    pub fn winner(&self) -> Option<usize> {
        let [a, b] = [0, 1].map(|i| self.players[i].hp);
        (a != b).then_some(usize::from(b > a))
    }
    pub fn finished(&self) -> bool {
        self.wins.iter().any(|w| *w >= GOAL)
    }
    pub fn gap(&self) -> f32 {
        self.players[0].pos().distance(self.players[1].pos())
    }

    pub fn tick(&mut self, pads: [u16; 2]) {
        self.ticks += 1;
        if let Some(hit) = &mut self.impact {
            hit.age += 1;
        }
        self.impact = self.impact.filter(|i| i.age < 16);
        for (p, pad) in self.players.iter_mut().zip(pads) {
            let new = pad & !p.held & 15;
            p.press = match p.press {
                // the second of two buttons
                Some((b, h, n)) if new != 0 && n < TOGETHER => Some((b | new, h | pad, n + 1)),
                _ if new != 0 => Some((new, pad, 0)),
                old => old.map(|(b, h, n)| (b, h, n + 1)).filter(|x| x.2 < 14),
            };
            p.held = pad;
            p.trail = (p.trail - 8).max(p.hp);
        }
        if self.stop > 0 {
            self.stop -= 1;
            return;
        }
        match self.phase {
            Phase::Intro => {
                if self.players.iter().any(|p| p.press.is_some()) || self.players.iter().all(|p| p.act != Act::Pose) {
                    self.players.iter_mut().for_each(|p| p.press = None);
                    self.round = 0;
                    self.start();
                }
            }
            Phase::Ready(n) => {
                self.phase = if n >= 90 { Phase::Fight } else { Phase::Ready(n + 1) };
                if n == 50 {
                    self.events.push(Event::Fight);
                }
            }
            Phase::Fight => {
                if !self.practice {
                    self.time -= 1;
                }
                for i in 0..2 {
                    self.control(i);
                }
            }
            Phase::Over(n) => {
                self.phase = Phase::Over(n + 1);
                if n == 70
                    && let Some(w) = self.winner()
                    && self.players[w].free()
                {
                    let turn = self.players[w].turn;
                    self.players[w].go(Act::Pose, &self.kits[w].win, turn);
                }
                if n >= 260 && !self.finished() {
                    self.start();
                }
            }
        }
        self.advance();
        if self.phase == Phase::Fight {
            self.contacts();
            self.thrown();
            let out = self.players.iter().any(|p| p.hp <= 0) && !self.players.iter().any(|p| p.act == Act::Thrown);
            if out || self.time == 0 && !self.practice {
                self.over();
            }
        }
        self.apart();
    }

    fn over(&mut self) {
        self.phase = Phase::Over(0);
        self.events.push(Event::Over(self.winner()));
        match self.winner() {
            Some(w) => self.wins[w] += 1,
            None => self.wins = self.wins.map(|w| w + 1),
        }
        if self.wins == [GOAL; 2] {
            self.wins = [GOAL - 1; 2]; // both down in the last round: one more
        }
        for (p, kit) in self.players.iter_mut().zip(&self.kits) {
            p.press = None;
            if p.free() {
                p.go(Act::Stand, &kit.stand, p.turn);
            }
        }
    }

    fn control(&mut self, i: usize) {
        let (gap, foe) = (self.gap(), &self.players[1 - i]);
        let turn = towards(foe.pos() - self.players[i].pos());
        let threat = foe.threat(1.).is_some() && gap < 2.8 || foe.ball.is_some();
        let (p, kit) = (&mut self.players[i], &self.kits[i]);
        let (ahead, back) = if i == 0 { (RIGHT, LEFT) } else { (LEFT, RIGHT) };
        let early = matches!(p.act, Act::Strike(_)) && p.tick < 8;
        if p.free() || early {
            p.face(turn, 0.15);
        }
        if p.free() {
            (p.combo, p.chain) = (0, 0);
        }
        if let Some((buttons, pad, _)) = p.press {
            // One held already counts as pressed with the new one.
            let all = buttons | pad & 15;
            let throw = THROWS.iter().position(|t| all & t == *t);
            let way = [ahead, DOWN, back].iter().position(|b| pad & b != 0).map_or(0, |w| w + 1);
            if all & CHI_ATTACK == CHI_ATTACK && p.chi >= COST && p.ball.is_none() {
                if p.free() || early {
                    p.go(Act::Chi, &kit.chi[way.min(2)], turn);
                    p.chi -= COST;
                    p.press = None;
                    self.events.push(Event::Kiya(i));
                }
            } else if let Some(k) = throw {
                if p.free() || early {
                    p.go(Act::Grab(k), &kit.throws[k].grab, turn);
                    p.press = None;
                }
            } else {
                let button = 1u16 << buttons.trailing_zeros().min(3);
                // The same button goes on with its own chain (`advance`), another one starts its strike.
                let next = p.struck && p.chain < 3 && p.act != Act::Strike(button) && matches!(p.act, Act::Strike(_));
                if p.free() || next {
                    let rush = p.act == Act::Walk(4);
                    let strike = &kit.strikes[button.trailing_zeros() as usize][way];
                    p.go(Act::Strike(if rush { 0 } else { button }), if rush { &kit.rush } else { strike }, turn);
                    p.chain += 1;
                    p.press = None;
                    self.events.push(Event::Kiya(i));
                }
            }
            return;
        }
        if !p.free() {
            return;
        }
        let pad = p.held;
        // The camera sees the first fighter's right side.
        let side = if i == 0 { [2, 3] } else { [3, 2] };
        let run = p.act == Act::Walk(4);
        let (act, motion) = match pad {
            _ if pad & back != 0 && pad & DOWN != 0 => (Act::Guard(1), &kit.guard[1]),
            _ if pad & back != 0 && threat => (Act::Guard(0), &kit.guard[0]),
            _ if pad & back != 0 => (Act::Walk(1), &kit.walk[1]),
            _ if pad & ahead != 0 && (gap > 2.6 || run && gap > 1.3) => (Act::Walk(4), &kit.walk[4]),
            _ if pad & ahead != 0 && gap > BODY + 0.1 => (Act::Walk(0), &kit.walk[0]),
            _ if pad & UP != 0 => (Act::Walk(side[0]), &kit.walk[side[0]]),
            _ if pad & DOWN != 0 => (Act::Walk(side[1]), &kit.walk[side[1]]),
            _ => (Act::Stand, &kit.stand),
        };
        if act != p.act {
            p.go(act, motion, p.turn);
        }
    }

    /// Moves everyone's motion on a tick, and to the next where it ends.
    fn advance(&mut self) {
        for i in 0..2 {
            let turn = towards(self.players[1 - i].pos() - self.players[i].pos());
            let (p, kit) = (&mut self.players[i], &self.kits[i]);
            p.tick += 1;
            if p.act == Act::Fall && p.tick == (p.motion.ticks() * 2 / 5).max(1) {
                self.events.push(Event::Slam(p.pos()));
            }
            if p.motion.swishes.contains(&p.tick) {
                self.events.push(Event::Swing);
            }
            if p.act == Act::Chi && p.tick == p.motion.release.unwrap_or(p.motion.ticks() / 2).max(1) {
                let way = turned(Vec2::Y, p.turn);
                p.ball = Some(Ball { at: p.pos() + way * 0.6, height: kit.tall * 0.8, way, age: 0 });
                self.events.push(Event::Chi(i));
            }
            p.ball = p.ball.map(|b| Ball { at: b.at + b.way * FLIGHT, age: b.age + 1, ..b }).filter(|b| b.age < 90);
            if let Act::Strike(button) = p.act
                && p.motion.nexts.contains(&p.tick)
                && p.tick < p.motion.ticks()
            {
                if p.press.is_some_and(|(b, ..)| b == button) {
                    p.press = None;
                    self.events.push(Event::Kiya(i));
                } else {
                    p.go(Act::Stand, &kit.stand, p.turn);
                    continue;
                }
            }
            let rise = p.hp > 0 && matches!(p.act, Act::Down(_)) && (p.press.is_some() && p.tick > 14 || p.tick > 45);
            let long = match p.act {
                // Most guarded blows are one pose, held.
                Act::Block => 16,
                Act::Hurt => p.motion.ticks().clamp(18, 40),
                _ => p.motion.ticks(),
            };
            if p.tick < long && !rise {
                continue;
            }
            match p.act {
                Act::Guard(_) => p.tick = p.motion.ticks(),
                Act::Stand | Act::Walk(_) => {
                    p.base = p.pos() - turned(p.motion.root(0), p.turn);
                    p.tick = 0;
                }
                Act::Fall | Act::Thrown => {
                    let (up, way) = p.motion.lies;
                    let down = &kit.down[usize::from(!up)];
                    // It lies on as it fell.
                    p.go(Act::Down(up), down, p.turn + way - down.lies.1);
                }
                Act::Down(up) if rise => {
                    p.go(Act::Rise, &kit.rise[usize::from(!up)], p.turn);
                    p.press = None;
                }
                Act::Down(_) => p.tick = p.tick.min(p.motion.ticks()),
                Act::Pose if matches!(self.phase, Phase::Over(_)) => p.tick = p.motion.ticks(),
                Act::Grab(k) => self.grab(i, k),
                _ => {
                    let turn = if p.act == Act::Rise { turn } else { p.turn };
                    p.go(Act::Stand, &kit.stand, turn);
                    (p.combo, p.chain) = (0, 0);
                }
            }
        }
    }

    /// The end of a reach for the other: it holds, or the arms close on nothing.
    fn grab(&mut self, i: usize, k: usize) {
        let gap = self.gap();
        let [a, b] = &mut self.players;
        let (p, foe) = if i == 0 { (a, b) } else { (b, a) };
        let (kit, throw) = (&self.kits[i], &self.kits[i].throws[k]);
        let turn = towards(foe.pos() - p.pos());
        let holds = (foe.free() || matches!(foe.act, Act::Block | Act::Grab(_))) && self.phase == Phase::Fight;
        if gap > throw.gap.max(1.35) || !holds {
            p.go(Act::Stand, &kit.stand, p.turn);
            return;
        }
        p.go(Act::Throw(k), &throw.throw, turn);
        foe.enter(Act::Thrown, &throw.thrown, p.base + turned(Vec2::Y * throw.gap, turn), turn + PI);
        (foe.ball, foe.press) = (None, None);
        self.events.push(Event::Kiya(i));
    }

    /// The blows of a throw land on their own.
    fn thrown(&mut self) {
        for i in 0..2 {
            let (p, foe) = (&self.players[i], &self.players[1 - i]);
            if !matches!(p.act, Act::Throw(_)) || foe.act != Act::Thrown {
                continue;
            }
            let ticks: Vec<u32> = p.motion.blows.iter().map(|b| b.tick.max(1)).collect();
            let ticks = if ticks.is_empty() { vec![p.motion.ticks() * 3 / 4] } else { ticks };
            if !ticks.contains(&p.tick) {
                continue;
            }
            let at = foe.pos();
            self.impact = Some(Impact { at, height: self.kits[1 - i].tall * 0.6, age: 0, blocked: false, heavy: true });
            self.players[1 - i].hp = (self.players[1 - i].hp - 160 / ticks.len() as i32).max(0);
            self.events.push(Event::Hit { who: 1 - i, heavy: true });
        }
    }

    fn contacts(&mut self) {
        let gap = self.gap();
        let at = [0, 1].map(|i| self.players[i].pos());
        // Both are looked at before either is hit, so two blows at once both land.
        let lands = [0, 1].map(|i| {
            let foe = self.players[1 - i].open();
            let p = &mut self.players[i];
            if let Some(b) = p.ball.filter(|b| foe && b.at.distance(at[1 - i]) < 0.45) {
                p.ball = None;
                return Some(Blow { height: b.height * 0.85, power: 2700., fells: true, ..Default::default() });
            }
            let blow = p.motion.blows.get(p.done).filter(|_| matches!(p.act, Act::Strike(_)))?;
            let ahead = around(towards(at[1 - i] - at[i]) - p.turn).abs() < 0.8;
            let hits = p.tick + 1 >= blow.tick && foe && ahead && gap <= blow.reach + 0.35;
            let blow = blow.clone();
            p.done += usize::from(hits || p.tick > blow.tick + 3);
            hits.then_some(blow)
        });
        for (i, blow) in lands.iter().enumerate() {
            if let Some(blow) = blow {
                self.hit(i, blow, at);
            }
        }
    }

    fn hit(&mut self, i: usize, blow: &Blow, at: [Vec2; 2]) {
        self.players[i].struck = true;
        self.players[i].chi = (self.players[i].chi + 12).min(CHI);
        let (turn, back) = (towards(at[1 - i] - at[i]) + PI, if i == 1 { LEFT } else { RIGHT });
        let (foe, kit) = (&mut self.players[1 - i], &self.kits[1 - i]);
        let level = blow.level(kit.tall);
        let low = foe.held & DOWN != 0;
        let blocked = (foe.free() || foe.act == Act::Block)
            && foe.held & back != 0
            && (level == Level::Mid || low == (level == Level::Low));
        let heavy = blow.fells || blow.power > 1500.;
        let height = blow.height.clamp(0.3, 2.);
        self.impact = Some(Impact { at: at[1 - i].lerp(at[i], 0.25), height, age: 0, blocked, heavy });
        foe.press = None;
        if blocked {
            foe.go(Act::Block, &kit.block[level as usize], turn);
            self.events.push(Event::Block);
            self.stop = 3;
            return;
        }
        let counter = matches!(foe.act, Act::Strike(_) | Act::Chi);
        foe.combo += 1;
        let weaker = 11 - foe.combo.min(6) as i32;
        foe.hp = (foe.hp - damage(blow) * if counter { 12 } else { 10 } * weaker / 100).max(0);
        foe.chi = (foe.chi + 8).min(CHI);
        // A left limb comes from the other's right.
        let side = if blow.left { 2 } else { 1 };
        if foe.hp == 0 || blow.fells || foe.combo >= 7 {
            let fall = match level {
                Level::Low => 3,
                _ if blow.foot => side,
                _ => 0,
            };
            foe.go(Act::Fall, &kit.fall[fall], turn);
        } else {
            foe.go(Act::Hurt, &kit.hurt[level as usize][if heavy { side } else { 0 }], turn);
        }
        self.events.push(Event::Hit { who: 1 - i, heavy: heavy || foe.hp == 0 });
        self.stop = if heavy { 7 } else { 4 };
    }

    /// Bodies do not pass through each other, nor out of the arena.
    fn apart(&mut self) {
        let at = [0, 1].map(|i| self.players[i].pos());
        let through =
            self.players.iter().any(|p| matches!(p.act, Act::Down(_) | Act::Fall | Act::Throw(_) | Act::Thrown));
        let gap = at[0].distance(at[1]);
        if gap < BODY && !through {
            let push = (at[1] - at[0]).normalize_or(Vec2::X) * (BODY - gap) / 2.;
            self.players[0].base -= push;
            self.players[1].base += push;
        }
        // The two halves of a throw stay as they are to each other.
        let throw = self.players.iter().any(|p| p.act == Act::Thrown);
        for i in 0..2 {
            let at = self.players[i].pos();
            let back = at.clamp_length_max(reach(&self.room, at)) - at;
            self.players[i].base += back;
            if throw {
                self.players[1 - i].base += back;
            }
        }
        if self.practice {
            for p in self.players.iter_mut().filter(|p| p.free()) {
                p.hp = (p.hp + 10).min(HP);
                p.trail = p.trail.max(p.hp);
                p.chi = CHI;
            }
        }
    }
}
