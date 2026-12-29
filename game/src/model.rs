//! The converter's GLBs: fighters, posed on the CPU by four weighted joints a vertex, and arenas, drawn at rest. A
//! fighter's looks and motions are in files of their own, their bones the same by name.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Quat, Vec2, Vec3};
use gltf::{Gltf, animation::util::ReadOutputs, material::AlphaMode};
use kumite_sdk::scene::{self, Filter, Surface, Vertex};
use std::collections::{BTreeMap, HashMap, HashSet, hash_map::Entry};

#[derive(Clone, Copy)]
struct Local {
    t: Vec3,
    r: Quat,
    s: Vec3,
}

#[derive(Clone)]
enum Keys {
    Move(Vec<Vec3>),
    Turn(Vec<Quat>),
}

struct Clip(Vec<(usize, Vec<f32>, Keys)>);

struct Part {
    mesh: u32,
    node: usize,
    /// Its texture whole, then by the stage of damage.
    looks: [u32; 4],
    surface: Surface,
    indices: Vec<u32>,
    skin: usize,
    /// Bind pose, and each vertex's joints and weights.
    points: Vec<Vertex>,
    joints: Vec<[(usize, f32); 4]>,
    posed: Vec<Vertex>,
}

/// What breaks in an arena: where, the nodes of the whole one, and the node of the broken one.
pub struct Break {
    at: Vec2,
    whole: Vec<usize>,
    broken: usize,
}

/// Its nodes, clips and what it shows. The clips are read as they are first used: a fighter has about 190.
pub struct Model {
    pub file: String,
    glb: Gltf,
    blob: Vec<u8>,
    rest: Vec<Local>,
    order: Vec<(usize, Option<usize>)>,
    skins: Vec<Vec<(usize, Mat4)>>,
    /// The motions' file, and the node here for each of its nodes.
    moves: Option<(Gltf, Vec<Option<usize>>)>,
    pub names: Vec<String>,
    clips: HashMap<usize, (Clip, f32)>,
    materials: Vec<u32>,
    parts: Vec<Part>,
    pub stage: usize,
    pub breaks: Vec<Break>,
    /// Nodes that are not shown.
    hidden: HashSet<usize>,
}

impl Drop for Model {
    fn drop(&mut self) {
        for p in &self.parts {
            scene::mesh(p.mesh, 0, Surface::Scenery, false, &[], &[]);
        }
        for &id in &self.materials {
            scene::material(id, [0; 2], Filter::Smooth, &[]);
        }
    }
}

const SLOT: u32 = 1000; // mesh and texture numbers of one model

/// A stage of damage: texture name -> picture.
pub type Damage = BTreeMap<String, String>;

fn open(file: &str) -> Result<Gltf> {
    Gltf::from_slice(&crate::read(file)?).with_context(|| file.to_owned())
}

impl Model {
    fn new(file: &str) -> Result<Self> {
        let glb = open(file)?;
        let mut m = Self {
            file: file.to_owned(),
            blob: glb.blob.clone().context("no GLB data")?,
            rest: vec![],
            order: vec![],
            skins: vec![],
            moves: None,
            names: vec![],
            clips: HashMap::new(),
            materials: vec![],
            parts: vec![],
            stage: 0,
            breaks: vec![],
            hidden: HashSet::new(),
            glb,
        };
        m.skeleton()?;
        Ok(m)
    }
    pub fn fighter(file: &str, motions: &str, damage: &[Damage], slot: u32) -> Result<Self> {
        let mut m = Self::new(file)?;
        let moves = open(motions)?;
        let nodes = moves.nodes().map(|n| m.node(n.name()?).ok()).collect();
        m.names = moves.animations().map(|a| a.name().unwrap_or_default().to_owned()).collect();
        m.moves = Some((moves, nodes));
        m.surfaces(slot * SLOT, Mat4::IDENTITY, Some(damage))?;
        Ok(m)
    }
    /// An arena, moved so that its middle is the origin.
    pub fn arena(file: &str, middle: [f32; 3], slot: u32) -> Result<Self> {
        let mut m = Self::new(file)?;
        m.surfaces(slot * SLOT, Mat4::from_translation(-Vec3::from(middle)), None)?;
        for node in m.glb.nodes() {
            #[derive(serde::Deserialize)]
            struct Extras {
                replaces: Option<Vec<usize>>,
            }
            let Some(extras) = node.extras().as_ref().filter(|e| e.get().contains("replaces")) else { continue };
            let whole = serde_json::from_str::<Extras>(extras.get())?.replaces.unwrap_or_default();
            m.hidden.insert(node.index());
            let of = m.parts.iter().filter(|p| p.node == node.index()).flat_map(|p| &p.posed);
            let (sum, n) = of.fold((Vec2::ZERO, 0.), |(s, n), v| (s + Vec2::new(v.pos[0], v.pos[2]), n + 1.));
            if n > 0. && !whole.is_empty() {
                m.breaks.push(Break { at: sum / n, whole, broken: node.index() });
            }
        }
        Ok(m)
    }
    /// Breaks what is this near; whether there was anything.
    pub fn smash(&mut self, at: Vec2, near: f32) -> bool {
        let (hit, rest): (Vec<Break>, _) =
            std::mem::take(&mut self.breaks).into_iter().partition(|b| b.at.distance(at) < near);
        self.breaks = rest;
        for b in &hit {
            self.hidden.extend(&b.whole);
            self.hidden.remove(&b.broken);
        }
        !hit.is_empty()
    }
    /// Shows a stage of damage, 0 to 3.
    pub fn hurt(&mut self, stage: usize) -> Result<()> {
        if self.stage != stage {
            self.stage = stage;
            for p in &self.parts {
                let shown = scene::mesh(p.mesh, p.looks[stage], p.surface, true, &p.posed, &p.indices);
                ensure!(shown, "mesh refused");
            }
        }
        Ok(())
    }

    fn skeleton(&mut self) -> Result<()> {
        let mut parents = vec![None; self.glb.nodes().len()];
        for node in self.glb.nodes() {
            let (t, r, s) = node.transform().decomposed();
            self.rest.push(Local { t: t.into(), r: Quat::from_array(r), s: s.into() });
            for child in node.children() {
                parents[child.index()] = Some(node.index());
            }
        }
        let mut open: Vec<usize> = (0..parents.len()).filter(|&i| parents[i].is_none()).collect();
        while let Some(i) = open.pop() {
            self.order.push((i, parents[i]));
            open.extend(
                self.glb.nodes().nth(i).into_iter().flat_map(|n| n.children().map(|c| c.index()).collect::<Vec<_>>()),
            );
        }
        for skin in self.glb.skins() {
            let binds = skin.reader(|_| Some(&self.blob)).read_inverse_bind_matrices().context("no bind pose")?;
            self.skins.push(skin.joints().zip(binds).map(|(n, m)| (n.index(), Mat4::from_cols_array_2d(&m))).collect());
        }
        Ok(())
    }

    fn texture(&mut self, id: u32, png: &image::RgbaImage, filter: Filter) -> Result<()> {
        ensure!(scene::material(id, [png.width(), png.height()], filter, png), "texture refused");
        self.materials.push(id);
        Ok(())
    }

    fn surfaces(&mut self, base: u32, place: Mat4, damage: Option<&[Damage]>) -> Result<()> {
        let moves = damage.is_some();
        let world = self.places(place, &self.rest);
        let mut textures = HashMap::new();
        let glb = self.glb.clone();
        for node in glb.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            for prim in mesh.primitives() {
                let blob = std::mem::take(&mut self.blob);
                let read = prim.reader(|_| Some(&blob));
                let look = prim.material();
                let picture = look.pbr_metallic_roughness().base_color_texture().map(|t| t.texture().source());
                let opaque = look.alpha_mode() == AlphaMode::Opaque;
                let key = (picture.as_ref().map(|p| p.index()), opaque);
                // the alpha of a body's opaque texture is its shine
                let filter = if opaque && moves { Filter::Gloss } else { Filter::Smooth };
                if let Entry::Vacant(new) = textures.entry(key) {
                    let id = base + self.materials.len() as u32;
                    let mut png = match picture.map(|p| p.source()) {
                        Some(gltf::image::Source::View { view, .. }) => crate::png(
                            blob.get(view.offset()..view.offset() + view.length()).context("texture range")?,
                        )?,
                        _ => image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 255, 255, 0])),
                    };
                    if opaque && !moves {
                        png.pixels_mut().for_each(|p| p.0[3] = 255);
                    }
                    self.texture(id, &png, filter)?;
                    let mut looks = [id; 4];
                    for (stage, files) in damage.unwrap_or_default().iter().enumerate().take(3) {
                        looks[stage + 1] = looks[stage];
                        if let Some(file) = look.name().and_then(|n| files.get(n)) {
                            looks[stage + 1] = base + self.materials.len() as u32;
                            self.texture(looks[stage + 1], &crate::png(&crate::read(file)?)?, filter)?;
                        }
                    }
                    new.insert(looks);
                }
                let additive = look.extras().as_ref().is_some_and(|e| e.get().contains("additive"));
                let surface = match look.alpha_mode() {
                    _ if additive => Surface::Additive,
                    AlphaMode::Blend => Surface::Translucent,
                    _ if moves => Surface::Actor,
                    _ => Surface::Scenery,
                };
                let material = match surface {
                    Surface::Actor if opaque => [0.3, 18., 1., 1.],
                    Surface::Actor => [0., 1., 0., 1.],
                    Surface::Translucent | Surface::Additive => [1.; 4],
                    _ => [0.; 4],
                };
                let tint = look.pbr_metallic_roughness().base_color_factor();
                let mut colors = read.read_colors(0).map(|c| c.into_rgba_f32());
                let mut normals = read.read_normals();
                let mut uvs = read.read_tex_coords(0).map(|u| u.into_f32());
                let mut points = vec![];
                for pos in read.read_positions().context("no positions")? {
                    let [r, g, b, a] = colors.as_mut().and_then(Iterator::next).unwrap_or([1.; 4]);
                    let [x, y, z] = normals.as_mut().and_then(Iterator::next).unwrap_or([0., 1., 0.]);
                    points.push(Vertex {
                        pos,
                        uv: uvs.as_mut().and_then(Iterator::next).unwrap_or_default(),
                        color: [
                            r.powf(1. / 2.2) * tint[0],
                            g.powf(1. / 2.2) * tint[1],
                            b.powf(1. / 2.2) * tint[2],
                            a * tint[3],
                        ],
                        material,
                        normal: [x, y, z, 0.],
                    });
                }
                let mut joints = vec![];
                if let (Some(skin), Some(j), Some(w)) = (node.skin(), read.read_joints(0), read.read_weights(0)) {
                    let count = self.skins[skin.index()].len();
                    for (j, w) in j.into_u16().zip(w.into_f32()) {
                        joints.push([0, 1, 2, 3].map(|k| (usize::from(j[k]), w[k])));
                    }
                    ensure!(
                        joints.len() == points.len() && joints.iter().flatten().all(|j| j.0 < count),
                        "broken skin"
                    );
                }
                let mut skin = node.skin().map_or(0, |s| s.index());
                if moves && joints.is_empty() {
                    // Heads and hands hang on one bone each.
                    skin = self.skins.len();
                    self.skins.push(vec![(node.index(), Mat4::IDENTITY)]);
                    joints = vec![[(0, 1.), (0, 0.), (0, 0.), (0, 0.)]; points.len()];
                }
                let indices: Vec<u32> = read.read_indices().context("no triangles")?.into_u32().collect();
                let looks = textures[&key];
                let (mesh, node) = (base + self.parts.len() as u32, node.index());
                let mut part =
                    Part { mesh, node, looks, surface, indices, skin, posed: points.clone(), points, joints };
                if part.joints.is_empty() {
                    for v in &mut part.posed {
                        v.pos = world[node].transform_point3(v.pos.into()).into();
                    }
                } else {
                    part.pose(&self.skins, &world);
                }
                ensure!(scene::mesh(mesh, looks[0], surface, moves, &part.posed, &part.indices), "mesh refused");
                self.parts.push(part);
                self.blob = blob;
            }
        }
        ensure!(!self.parts.is_empty(), "{} has nothing to show", self.file);
        Ok(())
    }

    pub fn meshes(&self) -> impl Iterator<Item = u32> + '_ {
        self.parts.iter().filter(|p| !self.hidden.contains(&p.node)).map(|p| p.mesh)
    }

    pub fn node(&self, bone: &str) -> Result<usize> {
        let found = self.glb.nodes().position(|n| n.name() == Some(bone));
        found.with_context(|| format!("no {bone} in {}", self.file))
    }

    pub fn clip_named(&self, name: &str) -> Result<usize> {
        self.names.iter().position(|n| n == name).with_context(|| format!("no motion {name} in {}", self.file))
    }

    fn clip(&mut self, i: usize) -> Result<&(Clip, f32)> {
        if !self.clips.contains_key(&i) {
            let (glb, nodes) = self.moves.as_ref().context("no motions")?;
            let clip = glb.animations().nth(i).context("no such clip")?;
            let (mut tracks, mut secs) = (vec![], 0f32);
            for c in clip.channels() {
                let read = c.reader(|_| glb.blob.as_deref());
                let times: Vec<f32> = read.read_inputs().context("no times")?.collect();
                let keys = match read.read_outputs().context("no keys")? {
                    ReadOutputs::Translations(v) => Keys::Move(v.map(Vec3::from).collect()),
                    ReadOutputs::Rotations(v) => Keys::Turn(v.into_f32().map(Quat::from_array).collect()),
                    _ => continue,
                };
                let count = match &keys {
                    Keys::Move(k) => k.len(),
                    Keys::Turn(k) => k.len(),
                };
                ensure!(count == times.len() && count > 0, "broken clip");
                secs = secs.max(times[count - 1]);
                if let Some(node) = nodes[c.target().node().index()] {
                    tracks.push((node, times, keys));
                }
            }
            self.clips.insert(i, (Clip(tracks), secs));
        }
        self.clips.get(&i).context("no such clip")
    }

    pub fn secs(&mut self, clip: usize) -> Result<f32> {
        Ok(self.clip(clip)?.1)
    }

    fn places(&self, place: Mat4, local: &[Local]) -> Vec<Mat4> {
        let mut world = vec![Mat4::IDENTITY; local.len()];
        for &(i, parent) in &self.order {
            let n = local[i];
            world[i] = parent.map_or(place, |p| world[p]) * Mat4::from_scale_rotation_translation(n.s, n.r, n.t);
        }
        world
    }

    /// Every node's place with a clip at this time, the hip kept over `place`.
    pub fn world(&mut self, place: Mat4, clip: usize, time: f32) -> Result<Vec<Mat4>> {
        let mut local = self.rest.clone();
        for (node, times, keys) in &self.clip(clip)?.0.0 {
            let (i, j, f) = between(times, time);
            match keys {
                Keys::Move(k) => local[*node].t = k[i].lerp(k[j], f) * Vec3::Y,
                Keys::Turn(k) => local[*node].r = k[i].lerp(k[j], f),
            }
        }
        Ok(self.places(place, &local))
    }
    /// Where the hip is over the floor then: only the throws' motions go anywhere.
    pub fn root(&mut self, clip: usize, time: f32) -> Result<Vec2> {
        let moved = self.clip(clip)?.0.0.iter().find_map(|(_, times, keys)| match keys {
            Keys::Move(k) => Some((times, k)),
            Keys::Turn(_) => None,
        });
        let (times, k) = moved.context("no way")?;
        let (i, j, f) = between(times, time);
        let at = k[i].lerp(k[j], f);
        Ok(Vec2::new(at.x, at.z))
    }

    pub fn show(&mut self, world: &[Mat4]) -> Result<()> {
        for p in &mut self.parts {
            p.pose(&self.skins, world);
            ensure!(scene::mesh_move(p.mesh, &p.posed), "cannot pose {}", self.file);
        }
        Ok(())
    }
}

/// The keys around a time, and how far it is from the first to the second.
fn between(times: &[f32], time: f32) -> (usize, usize, f32) {
    let j = times.partition_point(|t| *t <= time).min(times.len() - 1);
    let i = j.saturating_sub(1);
    let f = if i == j { 0. } else { ((time - times[i]) / (times[j] - times[i])).clamp(0., 1.) };
    (i, j, f)
}

impl Part {
    fn pose(&mut self, skins: &[Vec<(usize, Mat4)>], world: &[Mat4]) {
        let Some(skin) = skins.get(self.skin) else { return };
        let bones: Vec<Mat4> = skin.iter().map(|(node, bind)| world[*node] * *bind).collect();
        for ((v, joints), out) in self.points.iter().zip(&self.joints).zip(&mut self.posed) {
            let m = joints.iter().filter(|j| j.1 > 0.).fold(Mat4::ZERO, |m, &(j, w)| m + bones[j] * w);
            let [x, y, z, _] = v.normal;
            out.pos = m.transform_point3(v.pos.into()).into();
            out.normal = m.transform_vector3(Vec3::new(x, y, z)).normalize_or_zero().extend(0.).into();
        }
    }
}
