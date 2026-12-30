//! The native CLI and OpenKumite's WASI builder share one conversion.
mod room;

use anyhow::{Context, Result, ensure};
use ok_converter_common::disc::Disc;
use ok_converter_common::io::Vfs;
use ok_converter_common::psx::flac;
use ok_pak_common::builder::{Game, Input, InputKind, Job, Out, Pak, PakBuilder, Part, Sources};
use ok_tao_feng_converter::convert::{self, ARENAS, Pictures, stem};
use ok_tao_feng_converter::cues::Cues;
use ok_tao_feng_converter::disc::Wad;
use ok_tao_feng_converter::motion::{self, Motion};
use ok_tao_feng_converter::moves::Moves;
use ok_tao_feng_converter::{sound, xpr};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

const LOGIC: &[u8] = include_bytes!("../logic/tao_feng.wasm");
const MUSIC: &str = "music";

pub const GAME: Game = Game {
    id: "tao_feng",
    name: "Tao Feng: Fist of the Lotus",
    version: env!("CARGO_PKG_VERSION"),
    data: 1,
    stage: Some("ALPHA"),
    inputs: &[Input {
        id: "tao_feng",
        name: "Tao Feng: Fist of the Lotus",
        about: "Xbox, Europe. Versus CPU, local versus, practice and motion gallery.",
        choose: "Choose an ISO, or a ZIP or 7z of the disc (it needs 8 GB for a while).",
        required: true,
        kind: InputKind::Image,
        types: &[],
        bytes: 694_000_000,
        optional: &[Part { id: MUSIC, name: "Music", bytes: 256_000_000 }],
    }],
};

/// The scripts the game plays, by the disc's names.
const SCRIPTS: [&str; 110] = [
    "LimbDamageWalkFwd",
    "RunJumpContinue",
    "WallAttack",
    "PushAwayToBack",
    "LungeBack",
    "ChiAttack3Land",
    "StandLimbDamage",
    "FallBackLimbDamage",
    "Deflect1",
    "HitUpInAirToFront",
    "Stand",
    "Run",
    "SideStepLeft",
    "SideStepRight",
    "Block",
    "CrouchBlock",
    "BlockHighMid",
    "BlockMidLeft",
    "BlockLowMid",
    "HitHeadCenter",
    "HitHeadLeft",
    "HitHeadRight",
    "HitMidCenter",
    "HitMidLeft",
    "HitMidRight",
    "HitLowCenter",
    "HitLowLeft",
    "HitLowRight",
    "FallBack",
    "SpinLeftReaction",
    "SpinRightReaction",
    "SweepBackReaction",
    "IsFallenBack",
    "IsFallen",
    "GenericGetupBack",
    "GenericGetup",
    "WarmupFast",
    "Taunt1",
    "WalkFwd",
    "JabLeft",
    "JabRight",
    "KickLeft",
    "KickRight",
    "PunchLead_Fwd",
    "PunchTrail_Fwd",
    "KickLead_Fwd",
    "KickTrail_Fwd",
    "CrouchPunch",
    "AlternatePunch1",
    "KickLead_Fwd_Down",
    "KickTrail_Fwd_Down",
    "PunchLead_Bwd",
    "PunchTrail_Bwd",
    "KickLead_Bwd",
    "KickTrail_Bwd",
    "RunAttack",
    "ChiAttack1",
    "ChiAttack2",
    "ChiAttack3",
    "Throw1",
    "Throw2",
    "Throw3",
    "CrouchKick",
    "AlternatePunch2",
    "AlternateKick1",
    "AlternateKick2",
    "AlternateStance1",
    "AlternateStance2",
    "GotoStance1",
    "GotoStance2",
    "JabLeftMiniCombo1",
    "JabRightMiniCombo1",
    "KickLeftMiniCombo1",
    "KickRightMiniCombo1",
    "JumpUp",
    "JumpUpFwd",
    "JumpUpBwd",
    "JumpUpStay",
    "Land",
    "AirPunch1",
    "AirKick1",
    "AirPunch1Land",
    "AirKick1Land",
    "RunJump",
    "RunJumpLand",
    "RunJumpPunch",
    "RunJumpPunchLand",
    "RunJumpKick",
    "RunJumpKickLand",
    "StartCrouch",
    "StopCrouch",
    "JustCrouch",
    "CrouchWalkTowards",
    "CrouchWalkAway",
    "GetupAttackBack",
    "GetupAttackFront",
    "GroundAttackPunch",
    "GroundAttackKick",
    "HittoJuggleToBack",
    "HitUpInAirToBack",
    "LandOnBack",
    "Stun",
    "Stumble",
    "DamageCrouch",
    "FallStomach",
    "GroundHitReactBack",
    "GroundHitReactFront",
    "Taunt2",
    "ChiCounter",
    "Lunge",
];

/// The arenas' songs by their files' names, and their loading pictures.
const SONGS: [(&str, &str, &str); ARENAS.len()] = [
    ("pi_z01", "dmpier", "pi01load"),
    ("pi_z02", "fighterxtwelve", "pi02load"),
    ("mc_z01", "dm_anarctic_dig", "mc01load"),
    ("mc_z03", "streetalt", "mc02load"),
    ("mu_z01", "museumloc1", "mu01load"),
    ("mu_z02", "museumloc2", "mu02load"),
    ("ar_z01", "shipwreck", "ar01load"),
    ("ar_z02", "dm_anarctic_dig", "ar02load"),
    ("ms_z01", "trainingroom", "ns01load"),
    ("ms_z02", "courtyard", "ns02load"),
    ("yl_z01", "penthouse", "yl01load"),
    ("yl_z02", "lobby", "yl02load"),
    ("bs_01", "bosslevel", "bs01load"),
];
const MENU_SONG: &str = "dm_fightsongx02";

/// What the game says of a fighter: the narrator's word in its file's name, and the folder of their voice.
fn voice(code: &str, long: &'static str) -> (String, &'static str) {
    match code {
        "fa" => ("nathefatalist".into(), long),
        "zy" => (format!("na{long}"), "zhouyen"),
        "fp" => (format!("na{long}"), "male_voice"), // has words, but no shouts of their own
        _ => (format!("na{long}"), long),
    }
}

/// The kind of a fighter's shout the game uses, from its file's name: `dfkiya3` is a `kiya`.
fn shout(name: &str) -> Option<&'static str> {
    let end = name.trim_end_matches(|c: char| c.is_ascii_digit());
    (end.len() < name.len()).then(|| ["kiya", "ow", "fchit", "scream"].into_iter().find(|k| end.ends_with(k)))?
}

/// The sounds that are the same for everyone, by their names' beginnings before a number.
fn effect(name: &str) -> bool {
    let end = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let hits = ["swish", "smack", "block", "fall", "woodcrack"];
    hits.contains(&end) || ["nafight", "chi_fp_firefoot", "cursorselect", "cursorright"].contains(&name)
}

/// What is heard besides the events of a fighter's own scripts, by the disc's numbers: hands that hit a head, a body and
/// at last, a guard, a fall, a shout, pain, a scream, a broken arm and leg, and a healed one.
const HEARD: [u32; 11] = [10013, 10015, 10017, 10032, 10025, 10061, 10083, 10110, 10293, 10294, 10295];

/// Of the disc's common pictures, those of a hit and of a guard. Cross-fight draws them.
const SPARKS: [&str; 6] =
    ["corona_white_02", "spark02a", "explosiona_sparks", "blue_star_corona_02", "blue_sparks", "explosiona_cloud"];

struct Make<'a> {
    game: &'a convert::Game,
    out: &'a dyn Vfs,
    cues: Cues,
}

impl Make<'_> {
    fn picture(&self, from: &Pictures, name: &str, file: &str) -> Result<()> {
        let p = from.get(name).with_context(|| format!("no picture {name}"))?;
        self.out.write(file, &xpr::png(&p.texture)?)
    }

    fn fighter(&self, (code, name, long): (&str, &str, &'static str), loads: &Pictures) -> Result<Value> {
        let m = Moves::read(self.game, code)?;
        let (mut models, mut skeleton) = (vec![], None);
        for costume in 0..2 {
            let wad = self.game.disc.wad(&format!("media/{code}{costume}.jwad"))?;
            let id = format!("{code}_{costume}");
            let model = convert::parse_model(&self.game.find(&wad, &format!("/{id}_c0.ptmf"))?)?;
            let file = format!("fighters/{id}.glb");
            self.out.write(&file, &convert::fighter(&model, &self.game.pictures(&wad)?, &[])?.0)?;
            let mut damage = vec![];
            for (stage, pictures) in self.game.damage(code, long, costume)?.iter().enumerate() {
                let mut files = Map::new();
                for name in pictures.keys().filter(|n| !n.starts_with("ab_")) {
                    let file = format!("damage/{id}_{stage}/{name}.png");
                    self.picture(pictures, name, &file)?;
                    files.insert(name.clone(), json!(file));
                }
                damage.push(files);
            }
            models.push(json!({"file": file, "damage": damage}));
            skeleton = Some(model); // the second has all bones of the first
        }
        let victim = m.victim(self.game, code)?;
        let own = m.names.iter().cloned().zip(&m.motions);
        let all: Vec<(String, &Motion)> = own.chain(victim.iter().map(|(n, m)| (n.clone(), m))).collect();
        let motions = format!("fighters/{code}.glb");
        self.out.write(&motions, &convert::motions(&skeleton.context("no model")?, &all))?;
        let scripts: Map<_, _> = SCRIPTS.iter().map(|s| ((*s).to_owned(), json!(m.steps(code, s)))).collect();
        let called = scripts.values().filter_map(Value::as_array).flatten();
        let events = called.filter_map(|s| s["cue"].as_u64()).map(|e| e as u32).chain(HEARD).collect::<BTreeSet<_>>();
        let cues = events.into_iter().map(|e| (e.to_string(), self.cues.choices(code, e)));
        let cues: BTreeMap<_, _> = cues.filter(|c| !c.1.is_empty()).collect();
        let gap = |k| {
            let script = m.scripts.get(&format!("scr{}Throw{k}", code.to_ascii_uppercase()))?;
            Some(motion::throw(script)?.2 as f32 / 1000.)
        };
        let gaps: Vec<Option<f32>> = (1..=3).map(gap).collect();
        for (side, end) in ["", "2"].iter().enumerate() {
            self.picture(loads, &format!("{code}load{end}"), &format!("pictures/{code}_{side}.png"))?;
        }
        Ok(json!({"id": code, "name": name, "models": models, "motions": motions, "scripts": scripts, "gaps": gaps,
            "called": format!("sfx/{}.flac", voice(code, long).0), "shouts": {},
            "cues": cues, "chi": self.chi(code)?}))
    }

    /// The meshes and pictures of the chi attacks, by the disc's names.
    fn chi(&self, code: &str) -> Result<Value> {
        // Zhao Yen does what Exile does, and has no pictures of their own
        let name = format!("media/{}chi.jwad", if code == "zy" { "ex" } else { code });
        let wad = self.game.disc.wad(&name)?;
        let (mut meshes, mut pictures) = (Map::new(), Map::new());
        for (path, e) in &wad {
            let data = || self.game.disc.unpack(e).with_context(|| path.clone());
            let corners = match path.rsplit('.').next() {
                Some("act") => convert::act(&data()?)?.0,
                Some("bst") => convert::bst(&data()?)?,
                _ => continue,
            };
            let file = format!("chi/{code}/{}.glb", stem(path));
            self.out.write(&file, &convert::effect(Some(&corners), stem(path), None, json!({}))?.0)?;
            meshes.insert(stem(path).to_owned(), json!(file));
        }
        let all = self.game.pictures(&wad)?;
        for name in all.keys() {
            let file = format!("chi/{code}/{name}.png");
            self.picture(&all, name, &file)?;
            pictures.insert(name.clone(), json!(file));
        }
        Ok(json!({"meshes": meshes, "pictures": pictures}))
    }

    fn arena(&self, id: &str, name: &str, loads: &Pictures) -> Result<Value> {
        let wad = self.game.disc.wad(&format!("media/{id}_n.jwad"))?;
        let arena = convert::parse_arena(&self.game.find(&wad, ".cbk")?)?;
        let file = format!("arenas/{id}.glb");
        self.out.write(&file, &convert::arena(&arena, &self.game.pictures(&wad)?)?.0)?;
        let settings = String::from_utf8_lossy(&self.game.find(&wad, ".scp")?).into_owned();
        let start = |k: &str| -> Result<f32> {
            let line = settings.lines().find_map(|l| l.trim().strip_prefix(k)).with_context(|| format!("no {k}"))?;
            Ok(line.trim().parse()?)
        };
        // the converter mirrors x
        let start = [-start("STARTPOSX")?, start("STARTPOSY")?, start("STARTPOSZ")?];
        let solid = room::solid(&self.game.find(&wad, ".bsp")?)?;
        let room = room::roomy(&solid, &room::shown(&arena), start).with_context(|| format!("no floor in {id}"))?;
        let (_, song, load) = SONGS.iter().find(|s| s.0 == id).context("no loading picture")?;
        let picture = format!("pictures/{id}.png");
        self.picture(loads, load, &picture)?;
        Ok(
            json!({"name": name, "file": file, "picture": picture, "song": song, "middle": room.middle, "walk": room.walk,
            "sight": room.sight}),
        )
    }

    /// A sound's FLAC, under a name if it is one the game plays.
    fn sound(&self, wad: &Wad, path: &str, file: &str) -> Result<()> {
        let pcm = sound::wav(&self.game.disc.unpack(&wad[path])?).with_context(|| path.to_owned())?;
        self.out.write(file, &flac(&pcm)?)
    }
}

pub struct TaoFeng;

impl PakBuilder for TaoFeng {
    fn games(&self) -> &'static [Game] {
        &[GAME]
    }
    fn logic(&self) -> &'static [u8] {
        LOGIC
    }
    fn build(&self, game: &str, from: &Sources, job: &Job, out: &mut dyn Out) -> Result<()> {
        ensure!(game == GAME.id, "no game {game}");
        job.go()?;
        let disc = job.disc(from, game)?;
        let music = !from.get(game).is_some_and(|s| s.skip.iter().any(|p| p == MUSIC));
        let pak = Pak::new(&GAME, LOGIC, job, out)?;
        convert(&disc, job, &pak, music)?;
        pak.finish()
    }
}

/// Everything the game reads, from its disc.
pub fn convert(disc: &Disc, job: &Job, out: &dyn Vfs, music: bool) -> Result<()> {
    let game_files = convert::Game::open(disc.data()?)?;
    let make = Make { game: &game_files, out, cues: Cues::read(&game_files.disc)? };
    let step = |text: &str| {
        (job.log)(&format!("[tao_feng] {text}"));
        job.go()
    };
    let init = game_files.disc.wad("media/lang/english/init.jwad")?;
    let sounds = game_files.disc.wad("media/lang/english/sounds.jwad")?;
    let part = |wad: &Wad, end: &str| -> Wad {
        wad.iter().filter(|(p, _)| p.ends_with(end)).map(|(p, e)| (p.clone(), *e)).collect()
    };
    step("Pictures")?;
    let title = game_files.pictures(&part(&init, "/introtitle.xpr"))?;
    make.picture(&title, "introtitle_background", "pictures/title.png")?;
    make.picture(&title, "introtitle_logo", "pictures/logo.png")?;
    for file in ["/ptextures.xpr", "/corona_white_02.xpr"] {
        let common = game_files.pictures(&part(&init, file))?;
        for name in SPARKS.iter().filter(|n| common.contains_key(**n)) {
            make.picture(&common, name, &format!("sparks/{name}.png"))?;
        }
    }
    let loads = game_files.pictures(&part(&sounds, "load.xpr"))?;
    let more = game_files.pictures(&part(&sounds, "load2.xpr"))?;
    let loads: Pictures = loads.into_iter().chain(more).collect();
    let mut cast = vec![];
    for f in convert::FIGHTERS {
        step(f.1)?;
        cast.push(make.fighter(f, &loads).with_context(|| f.1)?);
    }
    let mut arenas = vec![];
    for (id, name) in ARENAS {
        step(name)?;
        arenas.push(make.arena(id, name, &loads).with_context(|| name)?);
    }
    step("Sounds")?;
    let cues = cast.iter().filter_map(|f| f["cues"].as_object()).flat_map(Map::values);
    let files = cues.filter_map(Value::as_array).flatten().filter_map(Value::as_array).flatten();
    let heard: BTreeSet<String> = files.filter_map(Value::as_str).map(str::to_owned).collect();
    for file in &heard {
        let end = format!("/{file}");
        let path = sounds.keys().find(|p| p.ends_with(&end));
        // (a few of the table's are not on the disc)
        if let Some(path) = path {
            make.sound(&sounds, path, &format!("cues/{}.flac", stem(file)))?;
        }
    }
    let said: Vec<_> = convert::FIGHTERS.iter().map(|f| voice(f.0, f.2)).collect();
    for path in sounds.keys().filter(|p| p.ends_with(".wav")) {
        let name = stem(path);
        let who = said.iter().position(|v| path.contains(&format!("/character/{}/", v.1)));
        if let Some((who, kind)) = who.zip(shout(name)) {
            let list = &mut cast[who]["shouts"][kind];
            let k = list.as_array().map_or(0, Vec::len);
            let file = format!("shouts/{}/{kind}{k}.flac", convert::FIGHTERS[who].0);
            make.sound(&sounds, path, &file)?;
            list.as_array_mut().map(|l| l.push(json!(file))).unwrap_or_else(|| *list = json!([file]));
        } else if effect(name) || said.iter().any(|v| v.0 == name) {
            make.sound(&sounds, path, &format!("sfx/{name}.flac"))?;
        }
    }
    if music {
        step("Music")?;
        for name in [MENU_SONG].into_iter().chain(SONGS.map(|s| s.1)) {
            let end = format!("/{name}.wav");
            let of = |wad: &Wad| wad.keys().find(|p| p.ends_with(&end)).cloned();
            let file = format!("music/{name}.flac");
            match of(&sounds) {
                Some(path) => make.sound(&sounds, &path, &file)?,
                None => make.sound(&init, &of(&init).with_context(|| format!("no song {name}"))?, &file)?,
            }
        }
    }
    let index = json!({"format": 1, "fighters": cast, "arenas": arenas});
    out.write("index.json", index.to_string().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sounds_the_game_plays() {
        assert_eq!(shout("dfkiya3"), Some("kiya"));
        assert_eq!(shout("wg_ow0"), Some("ow"));
        assert_eq!((shout("dfkiyalong0"), shout("dfkiya")), (None, None));
        assert!(effect("smack7") && effect("nafight"));
        assert!(!effect("mblock1") && !effect("nafighterx"));
    }

    #[test]
    fn every_arena_has_a_song() {
        assert_eq!(SONGS.map(|s| s.0), ARENAS.map(|a| a.0));
    }
}
