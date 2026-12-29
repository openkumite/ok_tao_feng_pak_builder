//! The rules with made-up motions, then every fighter and arena of a built pak (OK_TAO_FENG_PAK).
use super::*;
use fight::{Act, Phase};
use glam::Vec2;
use kumite_sdk::{Call, button::*};
use moves::{Blow, Level, Motion, Throw};

/// A motion of so many ticks that goes so far ahead.
fn motion(clip: usize, ticks: u32, ahead: f32) -> Motion {
    let part = |k: u32| k as f32 / ticks as f32;
    Motion {
        frames: (0..ticks).map(|k| (clip, part(k))).collect(),
        root: (0..=ticks).map(|k| Vec2::new(0., ahead * part(k))).collect(),
        lies: (true, 0.),
        ..Default::default()
    }
}
fn blow(tick: u32, height: f32, fells: bool) -> Blow {
    Blow { tick, reach: 0.8, height, power: 1000., fells, ..Default::default() }
}
fn kit() -> Kit {
    // A chain of three, the last fells; the button is asked for twice.
    let chain = |clip, height| Motion {
        blows: vec![blow(12, height, false), blow(32, height, false), blow(52, height, true)],
        nexts: vec![20, 40],
        ..motion(clip, 66, 0.2)
    };
    let throw = Throw {
        grab: motion(80, 14, 0.),
        throw: Motion { blows: vec![blow(40, 1., true)], ..motion(81, 60, 0.) },
        thrown: motion(82, 90, 2.),
        gap: 0.8,
    };
    Kit {
        tall: 1.6,
        stand: motion(0, 60, 0.),
        walk: [(1, 0., 1.5), (2, 0., -1.6), (3, 1.2, 0.), (4, -1.2, 0.), (5, 0., 3.)].map(|(c, side, ahead)| Motion {
            root: (0..=48).map(|k| Vec2::new(side, ahead) * k as f32 / 48.).collect(),
            ..motion(c, 48, 0.)
        }),
        strikes: [0, 1, 2, 3].map(|b| [1.4, 1.1, 0.3, 1.4].map(|h| chain(10 + b, h))),
        rush: chain(30, 1.),
        chi: [40, 41, 42].map(|c| motion(c, 50, 0.)),
        throws: [throw.clone(), throw.clone(), throw],
        guard: [motion(50, 20, 0.), motion(51, 20, 0.)],
        block: [52, 53, 54].map(|c| motion(c, 14, 0.)),
        hurt: [55, 56, 57].map(|c| [0, 1, 2].map(|_| motion(c, 24, -0.1))),
        fall: [60, 61, 62, 63].map(|c| motion(c, 50, -1.2)),
        down: [motion(70, 60, 0.), motion(71, 60, 0.)],
        rise: [motion(72, 40, 0.), motion(73, 40, 0.)],
        intro: motion(75, 120, 0.),
        win: motion(76, 120, 0.),
    }
}
const ROOM: f32 = 5.;
fn new(practice: bool) -> Fight {
    Fight::new([kit(), kit()], vec![ROOM; 32], practice)
}
/// A fight with both at arm's length.
fn close() -> Fight {
    let mut f = new(true);
    f.players[0].base.x = -0.45;
    f.players[1].base.x = 0.45;
    f
}
fn run(f: &mut Fight, ticks: u32, pads: [u16; 2]) {
    (0..ticks).for_each(|_| f.tick(pads));
}

#[test]
fn a_strike_lands_and_guards_hold_at_their_height() {
    // Button with direction, the other's pad, whether it is guarded.
    for (strike, pad, guarded) in [
        (1, 0, false),
        (1, RIGHT, true),
        (1, RIGHT | DOWN, false),
        (DOWN | 4, RIGHT, false),
        (DOWN | 4, RIGHT | DOWN, true),
        (RIGHT | 2, RIGHT, true),
        (RIGHT | 2, RIGHT | DOWN, true),
    ] {
        let mut f = close();
        f.tick([strike, pad]);
        run(&mut f, 16, [0, pad]);
        let foe = &f.players[1];
        let want = if guarded { (Act::Block, true) } else { (Act::Hurt, false) };
        assert_eq!((foe.act, foe.hp == fight::HP), want, "{strike} {pad}");
        assert_eq!(f.impact.map(|i| i.blocked), Some(guarded));
    }
    let mut far = new(true);
    far.players[1].base.x = 3.;
    far.tick([1, 0]);
    run(&mut far, 60, [0; 2]);
    assert_eq!((far.players[1].hp, far.players[0].act), (fight::HP, Act::Stand));
}

#[test]
fn the_same_button_goes_on_with_a_chain() {
    for (presses, act) in [(1, Act::Stand), (2, Act::Stand), (3, Act::Down(true))] {
        let mut f = close();
        for k in 0..130 {
            f.tick([u16::from(k % 22 == 0 && k / 22 < presses), 0]);
        }
        assert_eq!(f.players[1].act, act, "{presses} presses");
        run(&mut f, 200, [0; 2]);
        assert!(f.players.iter().all(|p| p.act == Act::Stand && p.combo == 0));
        // They look at each other again.
        let ahead = fight::turned(Vec2::Y, f.players[1].turn);
        assert!(ahead.dot((f.players[0].pos() - f.players[1].pos()).normalize()) > 0.99);
    }
}

#[test]
fn a_throw_holds_a_guard_but_not_from_afar() {
    let mut f = close();
    f.tick([1, RIGHT]);
    f.tick([1 | 4, RIGHT]); // the second button a tick later
    assert_eq!(f.players[0].act, Act::Grab(0));
    run(&mut f, 22, [0, RIGHT]);
    assert_eq!([f.players[0].act, f.players[1].act], [Act::Throw(0), Act::Thrown]);
    assert!((f.gap() - 0.8).abs() < 0.35, "{}", f.gap());
    run(&mut f, 60, [0; 2]);
    assert!(f.players[1].hp < fight::HP);
    run(&mut f, 200, [0; 2]);
    assert!(f.players.iter().all(|p| p.act == Act::Stand));
    let mut f = new(true);
    f.tick([2 | 8, 0]);
    run(&mut f, 20, [0; 2]);
    assert_eq!([f.players[0].act, f.players[1].act], [Act::Stand; 2]);
}

#[test]
fn chi_is_paid_for_and_a_guard_or_a_step_saves() {
    // The other's pad, what comes of it.
    for (pad, act) in [(0, Act::Fall), (RIGHT, Act::Block), (UP, Act::Walk(3))] {
        let mut f = new(false);
        f.tick([1, 0]);
        run(&mut f, 100, [0; 2]);
        f.tick([3, 0]);
        assert_eq!((f.players[0].act, f.players[0].chi), (Act::Chi, 0));
        let mut worst = Act::Stand;
        for _ in 0..60 {
            f.tick([0, pad]);
            if matches!(f.players[1].act, Act::Fall | Act::Block) || f.players[1].act == act {
                worst = f.players[1].act;
            }
        }
        assert_eq!(worst, act, "{pad}");
        run(&mut f, 100, [0; 2]);
        f.players[0].chi = 0;
        f.tick([3, 0]);
        assert_ne!(f.players[0].act, Act::Chi, "nothing left");
    }
}

#[test]
fn the_arena_holds_and_rounds_end() {
    assert_eq!(fight::reach(&[4., 1., 4., 4.], Vec2::new(1., 0.1)), 1.);
    assert_eq!(fight::reach(&[4., 1., 4., 4.], Vec2::new(-1., 0.1)), 4.);
    let mut f = new(false);
    assert_eq!(f.phase, Phase::Intro);
    f.tick([1, 0]);
    run(&mut f, 100, [0; 2]);
    assert_eq!(f.phase, Phase::Fight);
    run(&mut f, 400, [LEFT, RIGHT]);
    let [a, b] = [0, 1].map(|i| f.players[i].pos());
    assert!((a.x + ROOM).abs() < 0.1 && (b.x - ROOM).abs() < 0.1, "stopped at the edge: {a} {b}");
    f.players[1].hp = 400;
    assert_eq!([0, 1].map(|i| f.players[i].damage()), [0, 2]);
    run(&mut f, 62 * 60, [0; 2]);
    assert_eq!(f.wins, [1, 0], "more health at time up");
    assert_eq!((f.round, f.players[1].hp), (2, fight::HP));
}

#[test]
fn the_computer_finishes_a_match() {
    let mut f = new(false);
    finish(&mut f);
}
fn finish(f: &mut Fight) {
    let mut cpu = [Cpu::new(1), Cpu::new(2)];
    for _ in 0..60 * 60 * 6 {
        let pads = [cpu[0].pad(f, 0), cpu[1].pad(f, 1)];
        f.tick(pads);
        assert!(f.players.iter().all(|p| p.pos().is_finite() && p.pos().length() < 9.01));
        if f.finished() {
            return;
        }
    }
    panic!("no winner: {:?}", f.wins);
}

/// The game with the pak's files; nothing is shown.
fn on_pak() -> Option<TaoFeng> {
    let file = std::fs::File::open(std::env::var_os("OK_TAO_FENG_PAK")?).unwrap();
    let mut pak = kumite_pak::Pak::open(std::io::BufReader::new(file)).unwrap();
    sdk::set_handler(move |call| match call {
        Call::FileSize(name) => postcard::to_allocvec(&pak.size(name)?).ok(),
        Call::FileRead { path, from, len } => pak.read_part(path, from, len).ok(),
        Call::MusicFile(m) => pak.exists(m.path).then(Vec::new),
        Call::Mesh { vertices, .. } | Call::MeshMove { vertices, .. } => {
            assert!(vertices.as_chunks::<4>().0.iter().all(|v| f32::from_le_bytes(*v).is_finite()));
            Some(vec![])
        }
        Call::Exit(e) | Call::Log(e) => panic!("{e}"),
        _ => Some(vec![]),
    });
    Some(TaoFeng::open().unwrap())
}

/// A share of the fighters, so the shares run at the same time.
fn fighters(share: usize) {
    let Some(mut g) = on_pak() else { return };
    assert_eq!((g.index.fighters.len(), g.index.arenas.len()), (13, 13));
    for id in (0..13).filter(|i| i % 4 == share) {
        g.picks = [Pick { id, model: 1 }, Pick { id: 12 - id, model: 0 }];
        g.pictures().unwrap();
        for (i, pick) in g.picks.into_iter().enumerate() {
            g.view.load(i, &g.index.fighters[pick.id], pick.model).unwrap();
        }
        let kit = g.kit(0).unwrap();
        let name = &g.index.fighters[id].name;
        println!("{name}: {:.2} m", kit.tall);
        assert!((1.2..2.2).contains(&kit.tall), "{name} is {} m tall", kit.tall);
        for (b, strikes) in kit.strikes.iter().enumerate() {
            for (way, m) in strikes.iter().enumerate() {
                let blows: Vec<_> =
                    m.blows.iter().map(|b| (b.tick, b.reach, b.height, b.level(kit.tall), b.power, b.fells)).collect();
                println!(
                    "  {b}.{way} {} ticks, nexts {:?}, goes {:.2} {blows:.2?}",
                    m.ticks(),
                    m.nexts,
                    m.root(9999).y - m.root(0).y
                );
                assert!(!blows.is_empty(), "{name}'s strike {b}.{way} hits nothing");
                assert!(m.blows[0].reach > 0.3 && m.blows.iter().all(|b| b.reach < 2.5), "{name} {b}.{way} {blows:?}");
                assert!((20..400).contains(&m.ticks()), "{name} {b}.{way} takes {}", m.ticks());
            }
        }
        for (k, t) in kit.throws.iter().enumerate() {
            let blows: Vec<_> = t.throw.blows.iter().map(|b| (b.tick, b.power)).collect();
            println!(
                "  throw {k}: grab {}, throw {}, thrown {}, gap {:.2}, lies {:.2?} {blows:?}",
                t.grab.ticks(),
                t.throw.ticks(),
                t.thrown.ticks(),
                t.gap,
                t.thrown.lies
            );
            assert!(t.thrown.ticks() >= t.throw.ticks() && (0.2..2.5).contains(&t.gap));
        }
        for (what, m) in [
            ("guard", &kit.guard[0]),
            ("block", &kit.block[0]),
            ("hurt", &kit.hurt[0][0]),
            ("back", &kit.fall[0]),
            ("left", &kit.fall[1]),
            ("right", &kit.fall[2]),
            ("sweep", &kit.fall[3]),
            ("down", &kit.down[0]),
            ("down", &kit.down[1]),
            ("rise", &kit.rise[0]),
            ("rise", &kit.rise[1]),
            ("intro", &kit.intro),
            ("win", &kit.win),
            ("chi", &kit.chi[0]),
            ("chi", &kit.chi[1]),
            ("chi", &kit.chi[2]),
            ("rush", &kit.rush),
            ("walk", &kit.walk[0]),
            ("left", &kit.walk[2]),
            ("right", &kit.walk[3]),
            ("run", &kit.walk[4]),
        ] {
            println!(
                "  {what} {} ticks, goes {:.2}, lies {:.2?}, blows {}",
                m.ticks(),
                m.root(9999) - m.root(0),
                m.lies,
                m.blows.len()
            );
        }
        assert!(kit.fall.iter().chain(kit.throws.iter().map(|t| &t.thrown)).all(|m| m.ticks() < 700));
        assert!(kit.blows_have_heights(), "{name} has high, middle and low strikes");
        for clip in 0..g.view.fighters[0].as_ref().unwrap().names.len() {
            let m = g.view.fighters[0].as_mut().unwrap();
            let secs = m.secs(clip).unwrap();
            assert!(m.world(glam::Mat4::IDENTITY, clip, secs / 2.).unwrap().iter().all(|w| w.is_finite()));
        }
    }
}
impl Kit {
    fn blows_have_heights(&self) -> bool {
        let all: Vec<Level> =
            self.strikes.iter().flatten().flat_map(|m| &m.blows).map(|b| b.level(self.tall)).collect();
        [Level::High, Level::Mid, Level::Low].iter().all(|l| all.contains(l))
    }
}
#[test]
fn fighters_1() {
    fighters(0);
}
#[test]
fn fighters_2() {
    fighters(1);
}
#[test]
fn fighters_3() {
    fighters(2);
}
#[test]
fn fighters_4() {
    fighters(3);
}

#[test]
fn a_match_in_every_arena() {
    let Some(mut g) = on_pak() else { return };
    g.mode = WATCH;
    for arena in 0..13 {
        g.arena = arena;
        g.picks = [Pick { id: arena, model: 0 }, Pick { id: 12 - arena, model: 0 }];
        g.go(Page::Loading);
        assert!(g.song.is_some(), "{} has a song", g.index.arenas[arena].name);
        for k in 0..900 {
            g.tick(&Input { pads: [u16::from(k == 5); 4], ..Default::default() }).unwrap();
            if k % 10 == 0 {
                g.draw([960., 540.]).unwrap();
            }
        }
        assert_eq!(g.page, Page::Battle);
        let a = &g.index.arenas[arena];
        let least = |l: &[f32]| l.iter().copied().fold(f32::MAX, f32::min);
        println!("{}: walk {:.1}, sight {:.1}, breaks {}", a.name, least(&a.walk), least(&a.sight), g.view.breakable());
        assert!(least(&a.walk) > 1.9, "{} is too small", a.name);
        finish(g.fight.as_mut().unwrap());
    }
}
