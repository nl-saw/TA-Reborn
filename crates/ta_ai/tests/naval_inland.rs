//! The Naval computer player on a map whose starts sit inland (skipped without a TA install).
//!
//! Shore to Shore's starts are all near a hundred cells from the nearest water, so a shipyard
//! site search that stops at a fixed distance from home finds nothing and the persona never
//! takes to the sea. The Naval persona searches as far as an eighth of the map's diagonal and
//! takes the yard wherever its builders can put one up; the Balanced persona, which builds yards
//! only where warships can get within gun range of an enemy base, still builds none here.

use ta_ai::soak::{Battle, Setup};
use ta_ai::Persona;
use ta_sim::{Locomotion, Sim};

/// A shipyard standing: a unit finished, alive, and building naval units.
fn shipyard_stands(sim: &Sim) -> bool {
    sim.units().any(|u| {
        !u.dead
            && u.is_complete()
            && sim
                .unit_type(u)
                .ai_build_options
                .iter()
                .any(|&o| sim.types.get(o).locomotion == Locomotion::Naval)
    })
}

/// Plays `persona` against itself on Shore to Shore for the full battle and tells the minute
/// (of the battle) a shipyard first stands, if ever.
fn yard_minute(install: &ta_vfs::install::TaInstall, persona: Persona) -> Option<u64> {
    let mounted = ta_vfs::mods::mount(Some(&install.root), ta_vfs::builtin_dir().as_deref(), &[], &|m| m.manifest.id.clone());
    mounted.install.unwrap();
    mounted.mods.unwrap();
    let minutes = 12;
    let setup = Setup {
        map: "Shore to Shore".into(),
        persona: [persona, persona],
        ..Setup::default()
    };
    let mut print = |line: &str| println!("{line}");
    let mut battle = Battle::new(&mounted.vfs, setup, &mut print).unwrap_or_else(|e| panic!("{e}"));
    let mut first = None;
    while battle.tick(&mut print) {
        if first.is_none() && shipyard_stands(battle.sim()) {
            first = Some(battle.now() / 1800);
        }
    }
    assert!(battle.now() + 10 >= minutes * 1800, "the battle should run its course");
    let _ = battle.finish(&mut print);
    first
}

#[test]
fn naval_takes_the_sea_from_an_inland_start() {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    let Some(minute) = yard_minute(&install, Persona::Naval) else {
        panic!("the Naval persona builds a shipyard on Shore to Shore, whose starts sit near a hundred cells inland");
    };
    assert!(minute <= 10, "the yard should stand well inside the battle (minute {minute})");
}

#[test]
fn balanced_stays_ashore() {
    let Ok(install) = ta_vfs::install::discover(None) else {
        eprintln!("TA install not found; skipping");
        return;
    };
    assert!(yard_minute(&install, Persona::Balanced).is_none(), "the Balanced persona builds no yard where no warship can reach an enemy base");
}
