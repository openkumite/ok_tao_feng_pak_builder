//! The menus and the fight's display, on a 960 x 540 page in the middle of the screen.
use crate::{
    GALLERY, MODES, PAUSE, PLAYER, PRACTICE, Page, TaoFeng, WATCH,
    fight::{CHI, Fight, GOAL, HP, Phase},
};
use kumite_sdk::{Align, Draw, Row};

type Color = [u8; 4];
const WHITE: Color = [245, 240, 228, 255];
const GOLD: Color = [255, 205, 84, 255];
const RED: Color = [196, 28, 24, 255];
const FAINT: Color = [172, 160, 146, 255];
const SHADE: Color = [12, 8, 8, 205];
/// Behind the menus' text.
const DIM: Color = [90, 80, 80, 255];

pub const TITLE: u32 = 1;
pub const LOGO: u32 = 2;
/// The two fighters' pictures, then the arena's.
pub const PICKS: u32 = 3;
/// The parts of their textures the pictures fill: 640 x 480 of the title's, 640 x 256 of the others'.
const FULL: [f32; 2] = [0.625, 0.9375];
const STRIP: [f32; 4] = [0., 0., 0.625, 1.];

struct Canvas {
    scale: f32,
    x: f32,
    y: f32,
    list: Vec<Draw>,
}

impl Canvas {
    fn at(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        [self.x + x * self.scale, self.y + y * self.scale, w * self.scale, h * self.scale]
    }
    fn rect(&mut self, at: [f32; 4], color: Color) {
        self.list.push(Draw::Rect { at: self.at(at), round: 0., color });
    }
    fn image(&mut self, texture: u32, at: [f32; 4], from: [f32; 4], tint: Color) {
        self.list.push(Draw::Image { texture, at: self.at(at), from, tint });
    }
    fn text(&mut self, x: f32, y: f32, size: f32, text: &str, color: Color, align: Align) {
        let at = [self.x + x * self.scale, self.y + y * self.scale];
        let size = size * self.scale;
        self.list.push(Draw::Text { text: text.into(), at, size, align, row: Row::Middle, mono: false, color });
    }
    fn center(&mut self, y: f32, size: f32, text: &str, color: Color) {
        self.text(480., y, size, text, color, Align::Center);
    }
    /// The whole screen, in the page's units.
    fn all(&self) -> [f32; 4] {
        let (x, y) = (self.x / self.scale, self.y / self.scale);
        [-x, -y, 960. + 2. * x, 540. + 2. * y]
    }
    /// A picture over the whole screen, cut to its shape.
    fn back(&mut self, texture: u32, tint: Color) {
        let all = self.all();
        let tall = (all[3] / all[2] * 4. / 3.).min(1.);
        self.image(texture, all, [0., (1. - tall) / 2. * FULL[1], FULL[0], tall * FULL[1]], tint);
    }
    fn call(&mut self, text: &str) {
        self.center(223., 64., text, [20, 10, 0, 255]);
        self.center(220., 64., text, GOLD);
    }
    fn footer(&mut self, text: &str) {
        let [x, _, w, _] = self.all();
        self.rect([x, 500., w, 28.], SHADE);
        self.center(514., 15., text, WHITE);
    }
}

pub fn draw(g: &TaoFeng, [w, h]: [f32; 2]) -> Vec<Draw> {
    let scale = (w / 960.).min(h / 540.).max(0.01);
    let mut c = Canvas { scale, x: (w - 960. * scale) / 2., y: (h - 540. * scale) / 2., list: vec![] };
    match g.page {
        Page::Title => title(&mut c, g),
        Page::Select => select(&mut c, g),
        Page::Arena => arena(&mut c, g),
        Page::Loading => {
            c.rect(c.all(), [0, 0, 0, 255]);
            c.image(PICKS + 2, [255., 180., 450., 180.], STRIP, [255; 4]);
            for i in 0..if g.mode == GALLERY { 1 } else { 2 } {
                c.image(PICKS + i, [450. * i as f32 + 30., 360. * i as f32, 450., 180.], STRIP, [255; 4]);
            }
            c.footer(&format!("{}     LOADING", g.index.arenas[g.arena].name.to_uppercase()));
        }
        Page::Battle => {
            if let Some(f) = &g.fight {
                battle(&mut c, g, f);
            }
        }
        Page::Gallery => {
            let names = g.view.fighters[0].as_ref().map_or(&[][..], |m| &m.names);
            c.rect([0., 14., 960., 34.], SHADE);
            c.text(20., 31., 19., &g.fighter(0).name.to_uppercase(), GOLD, Align::Left);
            let name = names.get(g.clip).map_or("", |n| n);
            c.text(940., 31., 17., &format!("{name}   {} / {}", g.clip + 1, names.len()), WHITE, Align::Right);
            c.footer("U / I  Motion     J  Pause     Arrows  Turn and zoom     Enter  Back");
        }
    }
    c.list
}

fn title(c: &mut Canvas, g: &TaoFeng) {
    c.back(TITLE, [255; 4]);
    c.image(LOGO, [245., 70., 470., 150.], [0., 0., 313. / 512., 100. / 128.], [255; 4]);
    for (i, name) in MODES.iter().enumerate() {
        let y = 300. + 36. * i as f32;
        let on = i == g.mode;
        c.rect([350., y - 16., 260., 32.], if on { RED } else { SHADE });
        c.center(y, 20., name, if on { WHITE } else { FAINT });
    }
    c.footer("Up / Down  Choose     Enter  Start     Esc  Quit");
}

fn select(c: &mut Canvas, g: &TaoFeng) {
    c.back(TITLE, DIM);
    c.center(34., 26., "SELECT YOUR FIGHTER", GOLD);
    let sides = if g.mode == GALLERY { 1 } else { 2 };
    for i in 0..sides {
        let y = 62. + 218. * i as f32;
        let turn = g.mode == PLAYER || i == usize::from(g.locked[0]);
        let edge = if g.locked[i] {
            GOLD
        } else if turn {
            RED
        } else {
            [70, 60, 56, 255]
        };
        c.rect([252., y - 3., 456., 186.], edge);
        c.rect([255., y, 450., 180.], [24, 18, 18, 255]);
        if g.shown[i].is_some() {
            c.image(PICKS + i as u32, [255., y, 450., 180.], STRIP, [255; 4]);
        }
        let (f, pick) = (g.fighter(i), g.picks[i]);
        let name = f.name.to_uppercase();
        c.text(255., y + 199., 22., &name, if turn { WHITE } else { FAINT }, Align::Left);
        let model = format!("COSTUME {} / {}", pick.model + 1, f.models.len());
        let who = match (g.locked[i], g.mode) {
            (true, _) => "READY",
            (_, WATCH) => "CPU",
            (_, 0 | PRACTICE) if i == 1 => "CPU",
            _ => ["1P", "2P"][i],
        };
        c.text(705., y + 199., 15., &format!("{who}     {model}"), FAINT, Align::Right);
    }
    c.footer("Left / Right  Fighter     Up / Down  Costume     J or Enter  Choose     Esc  Back");
}

fn arena(c: &mut Canvas, g: &TaoFeng) {
    c.back(TITLE, DIM);
    c.center(34., 26., "SELECT THE ARENA", GOLD);
    c.rect([77., 73., 806., 326.], RED);
    c.rect([80., 76., 800., 320.], [24, 18, 18, 255]);
    if g.shown[2].is_some() {
        c.image(PICKS + 2, [80., 76., 800., 320.], STRIP, [255; 4]);
    }
    c.center(430., 24., &g.index.arenas[g.arena].name.to_uppercase(), WHITE);
    c.center(458., 14., &format!("{} / {}", g.arena + 1, g.index.arenas.len()), FAINT);
    c.footer("Left / Right  Arena     Enter  Fight     Esc  Back");
}

fn battle(c: &mut Canvas, g: &TaoFeng, f: &Fight) {
    for (i, p) in f.players.iter().enumerate() {
        let left = i == 0;
        let (x, align) = if left { (40., Align::Left) } else { (520., Align::Right) };
        let bar = |hp: i32| 400. * hp as f32 / HP as f32;
        c.rect([x - 3., 25., 406., 22.], [10, 8, 8, 230]);
        for (hp, color) in [(p.trail, RED), (p.hp, if p.hp > HP / 4 { GOLD } else { [255, 120, 50, 255] })] {
            // It empties away from the middle.
            c.rect([if left { x + 400. - bar(hp) } else { x }, 28., bar(hp), 16.], color);
        }
        let name = g.fighter(i).name.to_uppercase();
        let wide = 24. + 11. * name.len() as f32;
        c.rect([if left { x - 3. } else { x + 403. - wide }, 49., wide, 22.], SHADE);
        c.text(if left { x } else { x + 400. }, 60., 17., &name, WHITE, align);
        let chi = 200. * p.chi as f32 / CHI as f32;
        let at = if left { x + 200. } else { x };
        c.rect([at - 2., 71., 204., 9.], [10, 8, 8, 230]);
        c.rect([if left { at + 200. - chi } else { at }, 73., chi, 5.], [90, 190, 255, 255]);
        for k in 0..GOAL {
            let at = if left { x + 384. - 22. * f32::from(k) } else { x + 22. * f32::from(k) };
            c.rect([at, 53., 16., 12.], if k < f.wins[i] { GOLD } else { [60, 50, 48, 220] });
        }
        if p.combo > 1 {
            let at = if left { 920. } else { 40. };
            let align = if left { Align::Right } else { Align::Left };
            c.text(at, 110., 24., &format!("{} HITS", p.combo), GOLD, align);
        }
    }
    let time = if f.practice { "--".into() } else { format!("{:02}", f.time.div_ceil(60)) };
    c.rect([448., 18., 64., 38.], [10, 8, 8, 230]);
    c.center(37., 32., &time, WHITE);

    match f.phase {
        Phase::Ready(n) if n < 60 => c.call(&format!("ROUND {}", f.round)),
        Phase::Ready(_) => c.call("FIGHT!"),
        Phase::Over(n) => {
            let word = match f.winner() {
                None => "DRAW",
                Some(_) if f.players.iter().all(|p| p.hp > 0) => "TIME UP",
                _ => "K.O.",
            };
            if n < 110 {
                c.call(word);
            } else if let Some(w) = f.winner() {
                c.rect([240., 196., 480., 48.], SHADE);
                c.center(220., 28., &format!("{} WINS", g.fighter(w).name.to_uppercase()), GOLD);
            }
            if f.finished() && n > 150 && g.mode != WATCH {
                c.footer("Enter  Again     Esc  Select fighters");
            }
        }
        _ => {}
    }
    if let Some(row) = g.paused {
        c.rect(c.all(), [0, 0, 0, 165]);
        for (i, name) in PAUSE.iter().enumerate() {
            let y = 130. + 38. * i as f32;
            c.rect([350., y - 16., 260., 32.], if i == row { RED } else { SHADE });
            c.center(y, 20., name, if i == row { WHITE } else { FAINT });
        }
        let help = [
            "U  left punch     I  right punch     J  left kick     K  right kick",
            "Forward, Down or Back with a button: other strikes     the same again: its chain",
            "U + J, I + K, J + K: throws     U + I: chi attack     while running: a rush",
            "Back: guard     Down + Back: low guard     Up / Down: sidestep",
        ];
        for (i, line) in help.iter().enumerate() {
            c.center(290. + 30. * i as f32, 16., line, WHITE);
        }
        if g.mode == PLAYER {
            c.center(420., 16., "One keyboard:   1P  WASD, F G V B       2P  arrows, ; ' . /", GOLD);
        }
    }
}
