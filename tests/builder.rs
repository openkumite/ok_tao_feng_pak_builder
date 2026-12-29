//! The CLI calls the same builder as the installable module.
use anyhow::Result;
use kumite_pak::Pak;
use ok_pak_common::{
    builder::{Files, InputKind, PakBuilder, Source, Sources},
    cli::build_file,
};
use ok_tao_feng_pak_builder::{GAME, TaoFeng};
use serde_json::Value;
use std::{
    fs::{self, File},
    io::BufReader,
    path::Path,
    sync::atomic::AtomicU64,
};

fn build(game: &str, disc: Option<&Path>, out: &Path, stop: bool, music: bool) -> Result<()> {
    let mut from = Sources::new();
    if let Some(image) = disc {
        let skip = if music { vec![] } else { vec!["music".into()] };
        from.insert("tao_feng".into(), Source { files: Files::at(image, InputKind::Image)?, skip });
    }
    build_file(&TaoFeng, game, &from, out, &|_| {}, &|| stop, &AtomicU64::default())
}

#[test]
fn one_disc_and_a_playable_module() {
    let [game] = TaoFeng.games() else { panic!("one game") };
    let [disc] = game.inputs else { panic!("one input") };
    assert_eq!((game.id, disc.id, disc.required, disc.kind), ("tao_feng", "tao_feng", true, InputKind::Image));
    assert_eq!(game.version, env!("CARGO_PKG_VERSION"));
    assert_eq!(game.data, 1);
    assert_eq!(disc.optional.iter().map(|p| p.id).collect::<Vec<_>>(), ["music"]);
    let wasm = TaoFeng.logic();
    assert!(wasm.starts_with(b"\0asm"));
    for name in ["kumite_api", "kumite_start", "kumite_tick", "kumite_draw"] {
        assert!(wasm.windows(name.len()).any(|w| w == name.as_bytes()));
    }
}

#[test]
fn failed_build_preserves_the_old_pak() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("game.pak");
    let image = dir.path().join("one.cue");
    fs::write(&out, b"previous pak")?;
    fs::write(dir.path().join("disk.bin"), [0; 2352 * 20])?;
    fs::write(&image, "FILE \"disk.bin\" BINARY\n TRACK 01 MODE2/2352\n INDEX 01 00:00:00\n")?;
    for (id, disc, stop, why) in [
        ("other", None, false, "no game"),
        (GAME.id, None, false, "disc is missing"),
        (GAME.id, Some(image.as_path()), true, "cancelled"),
        (GAME.id, Some(image.as_path()), false, "not an Xbox disc image"),
    ] {
        let err = build(id, disc, &out, stop, true).unwrap_err();
        assert!(format!("{err:#}").contains(why), "{err:#}");
        assert_eq!(fs::read(&out)?, b"previous pak");
        assert!(!out.with_extension("part").exists() && !out.with_extension("work").exists());
    }
    Ok(())
}

fn verify(file: &Path, music: bool) -> Result<()> {
    let mut pak = Pak::open(BufReader::new(File::open(file)?))?;
    pak.verify()?;
    let m = pak.manifest();
    assert_eq!((m.id.as_str(), m.version.as_str(), m.data), (GAME.id, GAME.version, GAME.data));
    assert_eq!(pak.logic()?, TaoFeng.logic());
    let index: Value = serde_json::from_slice(&pak.read("assets/index.json")?)?;
    let names = pak.names()?;
    let rows = |name: &str| index[name].as_array().unwrap();
    assert_eq!((rows("fighters").len(), rows("arenas").len()), (13, 13));
    let mut check = |file: &str, magic: &[u8]| -> Result<()> {
        assert_eq!(pak.read_part(&format!("assets/{file}"), 0, 4)?, magic, "{file}");
        Ok(())
    };
    for f in rows("fighters") {
        check(f["motions"].as_str().unwrap(), b"glTF")?;
        check(f["called"].as_str().unwrap(), b"fLaC")?;
        for side in 0..2 {
            check(&format!("pictures/{}_{side}.png", f["id"].as_str().unwrap()), b"\x89PNG")?;
        }
        for look in f["models"].as_array().unwrap() {
            check(look["file"].as_str().unwrap(), b"glTF")?;
            for stage in look["damage"].as_array().unwrap() {
                assert!(!stage.as_object().unwrap().is_empty(), "{} wears no damage", f["name"]);
                stage.as_object().unwrap().values().try_for_each(|p| check(p.as_str().unwrap(), b"\x89PNG"))?;
            }
        }
        for kind in ["kiya", "ow", "fchit", "scream"] {
            let files = f["shouts"][kind].as_array().map_or(&[][..], |a| a);
            assert!(!files.is_empty(), "{} has no {kind}", f["name"]);
            files.iter().try_for_each(|p| check(p.as_str().unwrap(), b"fLaC"))?;
        }
    }
    for a in rows("arenas") {
        check(a["file"].as_str().unwrap(), b"glTF")?;
        check(a["picture"].as_str().unwrap(), b"\x89PNG")?;
        let song = format!("assets/music/{}.flac", a["song"].as_str().unwrap());
        assert_eq!(names.contains(&song), music, "{song}");
    }
    for n in [
        "swish01",
        "swish05",
        "smack1",
        "smack7",
        "block1",
        "block9",
        "fall1",
        "fall2",
        "woodcrack1",
        "nafight",
        "chi_fp_firefoot",
        "cursorselect",
        "cursorright",
    ] {
        check(&format!("sfx/{n}.flac"), b"fLaC")?;
    }
    assert_eq!(names.iter().filter(|n| n.starts_with("assets/music/")).count(), if music { 14 } else { 0 });
    Ok(())
}

#[test]
fn full_disc_and_without_music() -> Result<()> {
    let Some(disc) = std::env::var_os("TAO_FENG_DISC") else { return Ok(()) };
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("game.pak");
    for music in [true, false] {
        build(GAME.id, Some(Path::new(&disc)), &out, false, music)?;
        verify(&out, music)?;
    }
    Ok(())
}

/// Down twice to PRACTICE, both fighters, the arena.
const FIGHT: &str = "32,0,32,0,1,0,1,0,1,0,1,0,0,0,0";

#[test]
fn openkumite_can_draw_the_game() -> Result<()> {
    let (Some(engine), Some(pak)) = (std::env::var_os("OPENKUMITE"), std::env::var_os("OK_TAO_FENG_PAK")) else {
        return Ok(());
    };
    let dir = tempfile::tempdir()?;
    let render = |ticks: &str, pads: &str| -> Result<Vec<u8>> {
        let path = dir.path().join(format!("{ticks}.png"));
        let result = std::process::Command::new(&engine)
            .arg(&pak)
            .args(["--size", "960x540", "--frames", ticks, "--pads", pads, "--shot"])
            .arg(&path)
            .env("OPENKUMITE_SAVE_DIR", dir.path())
            .output()?;
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let bytes = fs::read(path)?;
        assert!(bytes.starts_with(b"\x89PNG") && bytes.len() > 10000);
        Ok(bytes)
    };
    let title = render("16", "0")?;
    let battle = render("900", FIGHT)?;
    let pause = render("961", &format!("{FIGHT},256"))?;
    assert!(title != battle && battle != pause);
    Ok(())
}
