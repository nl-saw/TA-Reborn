//! End-to-end reading of the retail AI profiles (`ai/*.txt`), when an install is available.
//!
//! The install is located through `TA_REBORN_GAME_DIR` or the usual folders; when none is found
//! the test only prints a note. Every profile the game ships must be found at the path a battle
//! reads it from (`ai/<name>.txt`, the name lowercased), must parse without giving up, and must
//! resolve against the install's own units to tables of the shape the computer player takes:
//! one weight and one limit per unit, weights in 0..=100, limits at −1 or above, and every name
//! the profile speaks of but the install has no unit for said so, once. No value a profile holds
//! is asserted here: what the profiles say is the game's, read at run time, never written down.

use ta_data::ai_profile::{AiDifficulty, AiProfile, ProfileUnits};

const GAME_DIR_ENV: &str = "TA_REBORN_GAME_DIR";

/// The AI profiles the game ships, as the battle reads them (lowercase: the VFS is by the
/// install's own file names, and a map's `aiprofile` is read case-insensitively against them).
const PROFILES: [&str; 10] = [
    "acid",
    "airbattle",
    "default",
    "hover",
    "krogoth",
    "missions",
    "metal",
    "seabattle",
    "urban",
    "waterwrld",
];

#[test]
fn retail_ai_profiles_resolve_against_the_install() {
    let install = match ta_vfs::install::discover(None) {
        Ok(install) => install,
        Err(e) => {
            eprintln!("no Total Annihilation install found ({e}); set {GAME_DIR_ENV} to its folder; skipping");
            return;
        }
    };
    let mut vfs = ta_vfs::Vfs::new();
    vfs.mount_game_dir(&install.root, "install").expect("the install mounts");
    let data = ta_data::GameData::load(&vfs);
    let units = ProfileUnits {
        names: data.units.iter().map(|u| u.name.as_str()).collect(),
        categories: data.units.iter().map(|u| u.category.as_str()).collect(),
    };
    assert!(!units.names.is_empty(), "the install has no units to resolve profiles against");

    let mut unknown_total = 0usize;
    for name in PROFILES {
        let bytes = vfs
            .read_opt(&format!("ai/{name}.txt"))
            .unwrap_or_else(|| panic!("ai/{name}.txt is not in the install at {}", install.root.display()));
        let text = String::from_utf8(bytes).unwrap_or_else(|e| panic!("ai/{name}.txt is not text: {e}"));
        let profile = AiProfile::parse(&text);
        assert!(!profile.directives().is_empty(), "ai/{name}.txt holds no directives");
        let lower = text.to_lowercase();
        for difficulty in [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard] {
            let tables = profile.tables(difficulty, &units);
            assert_eq!(tables.weights.len(), units.names.len(), "ai/{name}.txt: a weight per unit");
            assert_eq!(tables.limits.len(), units.names.len(), "ai/{name}.txt: a limit per unit");
            assert!(tables.weights.iter().all(|&w| w <= 100), "ai/{name}.txt: a weight of at most 100");
            assert!(tables.limits.iter().all(|&l| l >= -1), "ai/{name}.txt: limits of −1 or above");
            for unknown in &tables.unknown {
                // (A name said unknown must be one the profile speaks of, and must truly resolve
                // to nothing: no unit is named it, and no unit's category carries it.)
                assert!(lower.contains(&unknown.to_lowercase()), "ai/{name}.txt: unknown '{unknown}' was never read");
                let unresolvable = !units.names.iter().any(|u| u.eq_ignore_ascii_case(unknown))
                    && !units.categories.iter().any(|c| c.split_whitespace().any(|w| w.eq_ignore_ascii_case(unknown)));
                assert!(unresolvable, "ai/{name}.txt: '{unknown}' was said unknown but a unit is or carries it");
                unknown_total += 1;
            }
        }
        // (A profile that changes nothing anywhere would be a file for nothing: every one the
        // game ships weighs or limits at least something, on at least one difficulty.)
        let acts = [AiDifficulty::Easy, AiDifficulty::Medium, AiDifficulty::Hard]
            .iter()
            .any(|&d| {
                let t = profile.tables(d, &units);
                t.weights.iter().any(|&w| w != 100) || t.limits.iter().any(|&l| l != -1)
            });
        assert!(acts, "ai/{name}.txt changes nothing on any difficulty");
    }
    // (The profiles and the units ship together, but not hand in hand: Cavedog's profiles carry
    // a few names no unit is or carries — lines retail's resolver no-ops past, and a battle here
    // says so of. How many there are is the game's, not fixed here; that each is reported, and
    // truly unresolvable, is what this test holds to.)
    eprintln!("{} names the profiles speak of no unit is or carries (retail no-ops them; a battle warns)", unknown_total);
}