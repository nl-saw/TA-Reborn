//! The map's AI profile (`ai/*.txt`) as the computers' gate and their scales: with no profile
//! every unit is buildable at full weight and cost; a zero weight bans a unit and reads a
//! hundred times dear to a "cheapest" pick; a limit stops a type once its number stands and a
//! unit below it again; the weights scale the work and the prices the picks weigh; and a banned
//! unit never comes out of a factory.

use super::*;
use ta_data::ai_profile::{AiDifficulty, AiProfile, ProfileUnits};

/// The profile's tables for a battle's units, resolved as the game resolves them: names and
/// category words from the compiled types, at the Medium plan (the game's Normal reads it).
fn tables(sim: &Sim, text: &str) -> ta_data::ai_profile::AiProfileTables {
    let units = ProfileUnits {
        names: sim.types.types.iter().map(|t| t.def.name.as_str()).collect(),
        categories: sim.types.types.iter().map(|t| t.def.category.as_str()).collect(),
    };
    AiProfile::parse(text).tables(AiDifficulty::Medium, &units)
}

/// The fixture's builder given a speed, so its work reads non-zero on both sides.
fn sim_with_moving_builder() -> Sim {
    fixture_edit(|data| {
        let builder = data.unit_id("BUILDER").unwrap();
        data.units[builder].max_velocity = 2.0;
    })
}

#[test]
fn without_a_profile_every_unit_is_buildable_at_full_weight() {
    let sim = sim_with_moving_builder();
    let ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    for o in 0..sim.types.types.len() {
        assert!(ai.build_allowed(&s, o), "{} is buildable with no profile at all", sim.types.get(o).name);
        assert_eq!(ai.weight(o), 100, "{} keeps the full weight", sim.types.get(o).name);
        assert_eq!(ai.effective_cost(o), ai.info[o].cost, "{} costs what it costs", sim.types.get(o).name);
    }
    let builder = sim.types.id("BUILDER").unwrap();
    let work = (ai.info[builder].worker * ai.info[builder].speed).0;
    assert!(work > 0, "the fixture's builder works");
    assert_eq!(ai.weighted_work(builder), work, "the full weight leaves the work as it is");
}

#[test]
fn a_zero_weight_unit_is_not_offered_and_reads_a_hundred_times_dear() {
    let sim = fixture();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    ai.apply_profile(&tables(&sim, "plan any\nWeight BOMBER 0\n"));
    let s = ai.survey(&sim);
    let bomber = sim.types.id("BOMBER").unwrap();
    let tank = sim.types.id("TANK").unwrap();
    assert_eq!(ai.weight(bomber), 0);
    assert!(!ai.build_allowed(&s, bomber), "a zero weight bans the unit, as retail's allocator does not offer it");
    assert_eq!(ai.effective_cost(bomber), ai.info[bomber].cost.saturating_mul(100), "with no weight it reads a hundred times dear, so no 'cheapest' pick takes it");
    assert!(ai.build_allowed(&s, tank), "units the profile does not name keep the full weight and no limit");
}

#[test]
fn a_limit_stops_a_unit_once_its_number_stands() {
    let mut sim = fixture();
    let extractor = sim.types.id("EXTRACTOR").unwrap();
    let mut standing = Vec::new();
    for x in [200, 240, 280] {
        standing.push(sim.spawn_unit(extractor, 0, FxVec3::from_ints(x, 60, 200), 0, true).unwrap());
    }
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let s = ai.survey(&sim);
    assert!(ai.build_allowed(&s, extractor), "with no profile a type stands without end");
    ai.apply_profile(&tables(&sim, "plan any\nLimit EXTRACTOR 2\n"));
    let s = ai.survey(&sim);
    assert!(!ai.build_allowed(&s, extractor), "three stand where the profile allows two");
    sim.remove_unit(standing.pop().unwrap());
    sim.remove_unit(standing.pop().unwrap());
    sim.step(&[]);
    let s = ai.survey(&sim);
    assert!(ai.build_allowed(&s, extractor), "one stands where the profile allows two: a limit caps standing, it does not ban");
}

#[test]
fn the_weights_scale_the_work_and_the_prices_the_picks_weigh() {
    let sim = sim_with_moving_builder();
    let builder = sim.types.id("BUILDER").unwrap();
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Normal);
    let work = (ai.info[builder].worker * ai.info[builder].speed).0;
    assert_eq!(ai.weighted_work(builder), work, "the full weight leaves the work as it is");
    assert_eq!(ai.effective_cost(builder), ai.info[builder].cost);
    ai.apply_profile(&tables(&sim, "plan any\nWeight BUILDER 0.5\n"));
    assert_eq!(ai.weight(builder), 50, "trunc(100 x 0.5), as retail truncates");
    assert_eq!(ai.weighted_work(builder), work.saturating_mul(50) / 100, "half the weight, half the work the profile sees");
    assert_eq!(ai.effective_cost(builder), ai.info[builder].cost.saturating_mul(2), "half the weight reads dearer to a 'cheapest' pick");
}

#[test]
fn a_banned_unit_never_comes_out_of_a_factory() {
    let mut sim = fixture_edit(|data| {
        // (A factory that moves, its menu the one tank: as the mobile factory tests' MOVER.)
        let factory = data.unit_id("FACTORY").unwrap();
        let mut mover = data.units[factory].clone();
        (mover.name, mover.object, mover.mobile_factory, mover.can_move, mover.max_velocity, mover.worker_time) = ("MOVER".into(), "MOVER".into(), true, true, 1.0, 300.0);
        mover.build_options = vec!["TANK".into()];
        data.units.push(mover);
    });
    sim.set_starting_resources(0, fx(1_000), fx(10_000));
    let mover = sim.spawn_unit(sim.types.id("MOVER").unwrap(), 0, FxVec3::from_ints(400, 60, 400), 0, true).unwrap();
    sim.step(&[]);
    let tank = sim.types.id("TANK").unwrap();
    // (The control: with no profile the tank comes out.)
    let mut plain = SkirmishAi::new(0, &sim, Difficulty::Hard);
    let mut out = Vec::new();
    plain.run_mobile_factories(&sim, &plain.survey(&sim), &mut out);
    assert!(out.iter().any(|c| matches!(c, Command::Produce { factory, type_id, .. } if *factory == mover && *type_id == tank)), "the tank comes out of the factory with no profile: {out:?}");
    // (Banned: nothing of the banned kind comes out of the menu.)
    let mut ai = SkirmishAi::new(0, &sim, Difficulty::Hard);
    ai.apply_profile(&tables(&sim, "plan any\nWeight TANK 0\n"));
    out.clear();
    ai.run_mobile_factories(&sim, &ai.survey(&sim), &mut out);
    assert!(!out.iter().any(|c| matches!(c, Command::Produce { type_id, .. } if *type_id == tank)), "the banned tank never comes out: {out:?}");
}