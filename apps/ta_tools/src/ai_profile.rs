//! `ta-tools ai-profile`: resolve a retail `ai/*.txt` profile against the game's units and show the
//! build weights and limits it gives each, as the game's computer players read it.
//!
//! A map's `aiprofile` names an `ai/<name>.txt`; each computer plays the `plan` block of its
//! difficulty. This resolves the file the way the game does (exact unit names first, else the
//! `Category=` words; weights clamped to 0..=100 from a default of 100; limits defaulting to
//! unlimited) and prints what each unit ends up with, so a profile's effect can be read without
//! running a battle.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use ta_data::ai_profile::{AiDifficulty, AiProfile, ProfileUnits};
use ta_vfs::Vfs;

/// The build weight a unit keeps when the profile says nothing about it.
const DEFAULT_WEIGHT: u8 = 100;
/// The build limit a unit keeps when the profile says nothing about it: no cap.
const DEFAULT_LIMIT: i32 = -1;

/// `ta-tools ai-profile`: list the profiles when `name` is `None`, else resolve `name` and print
/// its table. `unit` narrows the print to one unit; `json` prints the report as JSON instead.
pub fn inspect(vfs: &Vfs, name: Option<&str>, difficulty: AiDifficulty, unit: Option<&str>, json: bool) -> Result<()> {
    let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else {
        return list(vfs);
    };
    let path = format!("ai/{}.txt", name.to_ascii_lowercase());
    let text = match vfs.read_opt(&path) {
        Some(bytes) => String::from_utf8(bytes).with_context(|| format!("{path} is not valid UTF-8"))?,
        None => anyhow::bail!("no such AI profile ({path}); `ta-tools ai-profile` with no name lists the ones there"),
    };
    let profile = AiProfile::parse(&text);
    let data = ta_data::GameData::load(vfs);
    let units = ProfileUnits {
        names: data.units.iter().map(|u| u.name.as_str()).collect(),
        categories: data.units.iter().map(|u| u.category.as_str()).collect(),
    };
    let tables = profile.tables(difficulty, &units);

    // One unit's resolved row, as asked for.
    if let Some(want) = unit {
        let id = data.units.iter().position(|u| u.name.eq_ignore_ascii_case(want))
            .with_context(|| format!("the game's data has no unit named {want}"))?;
        return print_unit(&path, difficulty, &data.units[id], tables.weights[id], tables.limits[id], json);
    }

    let mut histogram: BTreeMap<u8, usize> = BTreeMap::new();
    for &w in &tables.weights {
        *histogram.entry(w).or_default() += 1;
    }
    let capped = tables.limits.iter().filter(|&&l| l > 0).count();
    let banned = tables.limits.iter().filter(|&&l| l == 0).count();
    let unlimited = tables.limits.iter().filter(|&&l| l < 0).count();

    // The units the profile changes: a weight off the default, or a limit given.
    let mut changed: Vec<usize> = (0..data.units.len())
        .filter(|&i| tables.weights[i] != DEFAULT_WEIGHT || tables.limits[i] != DEFAULT_LIMIT)
        .collect();
    changed.sort_by(|&a, &b| tables.weights[a].cmp(&tables.weights[b]).then(data.units[a].name.cmp(&data.units[b].name)));

    if json {
        let weights: serde_json::Map<String, serde_json::Value> =
            histogram.into_iter().map(|(w, n)| (w.to_string(), serde_json::json!(n))).collect();
        let changes: Vec<serde_json::Value> = changed.iter().map(|&i| serde_json::json!({
            "unit": data.units[i].name,
            "weight": tables.weights[i],
            "limit": tables.limits[i],
            "category": data.units[i].category,
        })).collect();
        let report = serde_json::json!({
            "profile": path,
            "plan": difficulty.word(),
            "units": data.units.len(),
            "changed": changed.len(),
            "weights": weights,
            "limits": { "capped": capped, "banned": banned, "unlimited": unlimited },
            "unknown": tables.unknown,
            "changes": changes,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    let played = match difficulty {
        AiDifficulty::Easy => "Easy",
        AiDifficulty::Medium => "Normal",
        AiDifficulty::Hard => "Hard",
    };
    println!("{path} — {} plan (the game's {} difficulty reads it)", difficulty.word(), played);
    println!("  {} units, {} changed by this profile, {} untouched", data.units.len(), changed.len(), data.units.len() - changed.len());
    let weights: Vec<String> = histogram.iter().map(|(w, n)| format!("{w}:{n}")).collect();
    println!("  weights: {}", weights.join("  "));
    println!("  limits:  {capped} capped, {banned} banned (0), {unlimited} unlimited");
    if tables.unknown.is_empty() {
        println!("  unknown names: none");
    } else {
        println!("  unknown names (no unit and no category matches; the game skips them): {}", tables.unknown.join(", "));
    }
    println!();
    println!("  {:>6}  {:>5}  {:<12}  category", "weight", "limit", "unit");
    for &i in &changed {
        let limit = if tables.limits[i] == DEFAULT_LIMIT { "-".to_string() } else { tables.limits[i].to_string() };
        println!("  {:>6}  {:>5}  {:<12}  {}", tables.weights[i], limit, data.units[i].name, data.units[i].category);
    }
    Ok(())
}

/// Prints one unit's resolved weight and limit.
fn print_unit(path: &str, difficulty: AiDifficulty, unit: &ta_data::UnitDef, weight: u8, limit: i32, json: bool) -> Result<()> {
    if json {
        let report = serde_json::json!({
            "profile": path,
            "plan": difficulty.word(),
            "unit": unit.name,
            "weight": weight,
            "limit": limit,
            "category": unit.category,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    let limit = if limit == DEFAULT_LIMIT { "unlimited".to_string() } else if limit == 0 { "banned".to_string() } else { format!("at most {limit}") };
    println!("{} — {} plan", unit.name, difficulty.word());
    println!("  weight: {weight} (default {DEFAULT_WEIGHT})");
    println!("  limit:  {limit}");
    println!("  category: {}", unit.category);
    Ok(())
}

/// Lists the `ai/*.txt` profiles the mounted game has.
fn list(vfs: &Vfs) -> Result<()> {
    let mut names: Vec<String> = vfs.list("ai", Some("txt"), false).into_iter().filter_map(|p| {
        let base = p.rsplit('/').next()?;
        base.strip_suffix(".txt").map(str::to_string)
    }).collect();
    names.sort();
    if names.is_empty() {
        println!("no AI profiles (ai/*.txt) in the mounted game");
        return Ok(());
    }
    println!("AI profiles in ai/ — inspect one with `ta-tools ai-profile <name>`:");
    for name in names {
        println!("  {name}");
    }
    Ok(())
}