//! The arena and two fighters, and the camera on them.
use crate::{
    Arena, Fighter,
    fight::{Fight, Phase, Player, reach},
    model::Model,
};
use anyhow::{Context, Result};
use glam::{Mat4, Vec2, Vec3};
use kumite_sdk::scene::{self, Filter, Light, Scene, Shadow, Vertex};

const SPARK: u32 = 9000; // its texture, past the models' numbers
const BLEND: f32 = 7.;

/// A fighter's nodes as last shown, blended into the next motion.
#[derive(Default)]
struct Last {
    serial: u32,
    from: Vec<Mat4>,
    shown: Vec<Mat4>,
}

#[derive(Default)]
pub struct View {
    arena: Option<Model>,
    /// How far the arena can be seen into, each way from its middle.
    sight: Vec<f32>,
    pub fighters: [Option<Model>; 2],
    last: [Last; 2],
    /// Middle, side, gap: eased.
    camera: Option<(Vec2, Vec2, f32)>,
}

fn on(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

impl View {
    pub fn open() -> Result<Self> {
        // A round glow: the light of blows and of energy.
        let glow = (0..64 * 64).flat_map(|i| {
            let at = Vec2::new((i % 64) as f32 - 31.5, (i / 64) as f32 - 31.5).length() / 31.5;
            [((1. - at).max(0.).powf(1.5) * 255.) as u8; 4]
        });
        scene::material(SPARK, [64, 64], Filter::Smooth, &glow.collect::<Vec<u8>>());
        Ok(Self::default())
    }
    pub fn load(&mut self, side: usize, f: &Fighter, look: usize) -> Result<()> {
        let look = f.models.get(look).context("no such model")?;
        let entry = &mut self.fighters[side];
        if entry.as_ref().is_none_or(|m| m.file != look.file) {
            *entry = None; // first: its meshes leave the engine
            *entry = Some(Model::fighter(&crate::read, &look.file, &f.motions, &look.damage)?.upload(1 + side as u32)?);
        }
        (self.last, self.camera) = (Default::default(), None);
        entry.as_mut().context("no fighter")?.hurt(0)
    }
    pub fn stage(&mut self, arena: &Arena) -> Result<()> {
        // Read again for each match: the last one may have broken things.
        self.arena = None;
        self.arena = Some(Model::arena(&crate::read, &arena.file, arena.middle)?.upload(0)?);
        self.sight.clone_from(&arena.sight);
        Ok(())
    }
    /// A heavy fall here; whether it broke something.
    pub fn smash(&mut self, at: Vec2) -> bool {
        self.arena.as_mut().is_some_and(|a| a.smash(at, 1.7))
    }

    #[cfg(test)]
    pub fn breakable(&self) -> usize {
        self.arena.as_ref().map_or(0, |a| a.breaks.len())
    }

    fn fighter(&mut self, i: usize, p: &Player) -> Result<()> {
        let m = self.fighters[i].as_mut().context("no fighter")?;
        m.hurt(p.damage())?;
        let (clip, secs) = p.motion.frame(p.tick);
        let mut world = m.world(Mat4::from_translation(on(p.pos(), 0.)) * Mat4::from_rotation_y(p.turn), clip, secs)?;
        let last = &mut self.last[i];
        if last.serial != p.serial {
            last.serial = p.serial;
            last.from = std::mem::take(&mut last.shown);
        }
        let mix = (p.tick as f32 + 1.) / BLEND;
        if mix < 1. {
            for (w, from) in world.iter_mut().zip(&last.from) {
                *w = *from * (1. - mix) + *w * mix;
            }
        }
        m.show(&world)?;
        last.shown = world;
        Ok(())
    }

    fn scene(&self, eye: Vec3, aim: Vec3, fov: f32, actors: &[Vec2]) -> Scene {
        let mut s = Scene::new(eye.into(), aim.into(), fov);
        s.clip = [0.1, 1500.];
        s.background = Some([120, 160, 170]); // seen in the gap between a floor and its sky
        s.ambient = [0.66, 0.66, 0.7];
        s.fill = [0.1, 0.1, 0.1];
        let toward = [0.3, 0.85, 0.42];
        s.lights[0] = Light { toward, color: [0.55, 0.51, 0.46] };
        s.lights[1] = Light { toward: [-0.6, 0.4, -0.66], color: [0.24, 0.27, 0.36] };
        if let [a, .., b] | [a @ b] = actors {
            s.shadow = Some(Shadow { toward, floor: 0., alpha: 0.55, around: [on(*a, 0.).into(), on(*b, 0.).into()] });
        }
        s.meshes = self
            .arena
            .iter()
            .chain(self.fighters.iter().take(actors.len()).flatten())
            .flat_map(|m| m.meshes())
            .collect();
        s
    }

    pub fn battle(&mut self, f: &Fight, aspect: f32) -> Result<()> {
        for (i, p) in f.players.iter().enumerate() {
            self.fighter(i, p)?;
        }
        let at = [0, 1].map(|i| f.players[i].pos());
        let axis = (at[1] - at[0]).normalize_or(Vec2::X);
        let (now, wide) = ((at[0] + at[1]) / 2., at[0].distance(at[1]));
        // Half the height it must show, for both fighters to fit across.
        let height = |gap: f32| (1.35f32).max((gap / 2. + 0.9) / aspect);
        let across = axis.perp();
        let (mid, side, gap) = match self.camera {
            Some((mid, side, gap)) if f.phase != Phase::Ready(0) => {
                (mid.lerp(now, 0.12), side.lerp(across, 0.06).normalize_or(across), gap + (wide - gap) * 0.08)
            }
            _ => (now, across, wide),
        };
        let half = height(gap);
        self.camera = Some((mid, side, gap));
        // It stays in front of the walls, and looks wider there.
        let wish = mid + side * (half / 0.31);
        let eye = wish.clamp_length_max(reach(&self.sight, wish));
        let far = eye.distance(mid).max(1.5);
        let mut s = self.scene(on(eye, 1.5), on(mid, 1.05), (2. * (half / far).atan()).min(1.5), &at);
        let eye = on(eye, 1.5);
        let out = (eye - Vec3::from(s.target)).normalize();
        let right = Vec3::Y.cross(out).normalize();
        let up = out.cross(right);
        let mut points = vec![];
        let mut glow = |at: Vec3, size: f32, color: Vec3, fade: f32| {
            let v = |x: f32, y: f32| Vertex {
                pos: (at + out * 0.35 + (right * x + up * y) * size).into(),
                uv: [0.5 + x * 0.5, 0.5 - y * 0.5],
                color: (color * fade).extend(1.).into(),
                ..Default::default()
            };
            let [a, b, c, d] = [v(-1., -1.), v(1., -1.), v(1., 1.), v(-1., 1.)];
            points.extend([a, b, c, a, c, d]);
        };
        for (p, color) in f.players.iter().zip([[0.35, 0.75, 1.], [1., 0.6, 0.25]]) {
            if let Some(ball) = p.ball {
                glow(on(ball.at, ball.height), 0.42, color.into(), 1.);
                glow(on(ball.at, ball.height), 0.2, Vec3::ONE, 1.);
            }
        }
        if let Some(hit) = f.impact {
            let color = Vec3::from(if hit.blocked { [0.35, 0.55, 1.] } else { [1., 0.8, 0.35] });
            let fade = 1. - hit.age as f32 / 16.;
            let size = if hit.heavy { 0.9 } else { 0.55 } * (0.6 + hit.age as f32 / 12.);
            glow(on(hit.at, hit.height), size, color, fade);
            s.flash = Some(((color * fade * fade * 1.4).into(), on(hit.at, hit.height).into()));
        }
        if !points.is_empty() {
            s.sparks = Some((SPARK, bytemuck::cast_slice(&points).to_vec()));
        }
        scene::show(Some(s));
        Ok(())
    }

    /// The first fighter at a clip's time, seen from around.
    pub fn show(&mut self, clip: (usize, f32), yaw: f32, far: f32) -> Result<()> {
        let m = self.fighters[0].as_mut().context("no fighter")?;
        let world = m.world(Mat4::IDENTITY, clip.0, clip.1)?;
        m.show(&world)?;
        let at = Vec2::ZERO;
        let wish = Vec2::from_angle(yaw) * far;
        let eye = on(wish.clamp_length_max(reach(&self.sight, wish)), 1.5);
        scene::show(Some(self.scene(eye, on(at, 1.), 0.64, &[at])));
        Ok(())
    }
}
