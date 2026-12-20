//! Built-in skills adapted from SyphoDev's `roblox-ai-skills` (free licence,
//! https://www.youtube.com/@SyphoDev). The originals target Claude Code with a
//! shell, Python, Rojo and Blender; these are condensed and rewritten for this
//! agent's own tools (`run_luau_probe`, `inspect_live_*`, `web_fetch`, ...).
//! The skills marked "Terminal mode" call the original scripts bundled by `skill_scripts.rs`
//! (env var `RYZEX_SKILLS_DIR`) through `run_command`.
//!
//! Seeded once (settings flag `default_skills_seeded_v5`; v4 installs get the newer ones too) as on-demand skills.
//! Existing skills with the same id are never overwritten, so user edits stay.
//! None of them mention another skill's `<name>.md`, so none auto-link and each
//! `use_skill` call loads only its own text.

pub struct DefaultSkill {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub content: &'static str,
}

pub const DEFAULTS: &[DefaultSkill] = &[
    DefaultSkill {
        id: "skill_default_roblox_code_craft",
        name: "roblox-code-craft",
        description: "Write Luau that survives a real playtest: server authority, remote validation, and the silent-failure traps (remote arity, join races, Humanoid vs velocity, bare pcall). Use before writing or fixing gameplay code.",
        content: include_str!("../skills/default/roblox-code-craft.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_datastores",
        name: "roblox-datastores",
        description: "Save/load code that never loses or duplicates data: single writer, UpdateAsync + session lock, failed-load guard, BindToClose, schema migration, leaderboards.",
        content: include_str!("../skills/default/roblox-datastores.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_purchases",
        name: "roblox-purchases",
        description: "Developer products and game passes: ProcessReceipt that grants exactly once, shop gate, text filtering, simulator economy math.",
        content: include_str!("../skills/default/roblox-purchases.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_performance",
        name: "roblox-performance",
        description: "Lag, stutter, memory growth, mobile slowness: measure-first triage (MicroProfiler, Developer Console, Stats), which side is slow, and the usual fixes.",
        content: include_str!("../skills/default/roblox-performance.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_npc_ai",
        name: "roblox-npc-ai",
        description: "Enemies, pets, guards and bots that stand in for players: FSM brain vs driver, PathfindingService facts, ownership, think budget, perception.",
        content: include_str!("../skills/default/roblox-npc-ai.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_game_feel",
        name: "roblox-game-feel",
        description: "Make combat and controls feel good: hit-stop, shake, FOV punch, one gameplay camera, input as actions (keyboard/gamepad/touch), combat timing windows.",
        content: include_str!("../skills/default/roblox-game-feel.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_map_design",
        name: "roblox-map-design",
        description: "Level and map layout with real jump/gap numbers from gravity and speed, POI spacing, landmarks, cover, greybox-first, and lighting traps (Atmosphere needs a Sky).",
        content: include_str!("../skills/default/roblox-map-design.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_cutscene_direction",
        name: "roblox-cutscene-direction",
        description: "Cinematic cutscenes: lens/FOV table, shot sizes, angles, cutting rules, fight beat map, anime impact toolkit, skippable and safely restored cameras.",
        content: include_str!("../skills/default/roblox-cutscene-direction.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_animation_runtime",
        name: "roblox-animation-runtime",
        description: "Load, play and debug R6/R15 animations: Animator API, priorities, markers, ownership/permission failures, procedural motion.",
        content: include_str!("../skills/default/roblox-animation-runtime.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_sfx",
        name: "roblox-sfx",
        description: "Find, verify (IsLoaded + TimeLength via probe) and wire Creator Store sound effects and music by asset id with a SoundBank and SoundGroups.",
        content: include_str!("../skills/default/roblox-sfx.md"),
    },
    DefaultSkill {
        id: "skill_default_game_feasibility",
        name: "game-feasibility",
        description: "Brutally honest 100-point audit of a game idea (demand, room, first 2 minutes, day-2 hook, cold start, depth, scope, discovery, monetisation, risk) with caps and a plain verdict.",
        content: include_str!("../skills/default/game-feasibility.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_market_research",
        name: "roblox-market-research",
        description: "Has this game idea been done? Live competitor/cohort research with Roblox public endpoints, life-cycle stage, and 'what should I build' idea runs. Never numbers from memory.",
        content: include_str!("../skills/default/roblox-market-research.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_liveops_health",
        name: "roblox-liveops-health",
        description: "Launch a game measured and diagnose a live one: onboarding funnels, pacing wall, tutorials, rating bands for D1/D7/D30, session length, conversion, and what to fix first.",
        content: include_str!("../skills/default/roblox-liveops-health.md"),
    },
    DefaultSkill {
        id: "skill_default_create_roblox_game",
        name: "create-roblox-game",
        description: "Take a Roblox game from genre to published end to end (research, design contract, code, assets, integration, playtest, publish) in six sections, one-shot or one section per session with HANDOFF. Terminal mode.",
        content: include_str!("../skills/default/create-roblox-game.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_3d_model",
        name: "roblox-3d-model",
        description: "Game-ready 3D models for Roblox built headlessly in Blender: shape-class routing (creature, hard surface, foliage, playable character), budgets, upload as Model, traps. Terminal mode.",
        content: include_str!("../skills/default/roblox-3d-model.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_ui",
        name: "roblox-ui",
        description: "Headless Roblox GUI from a JSON spec: HUD, shop, inventory, settings, icon set; one tree emits PNG mockup, Rojo model and Luau, with verify gates. Terminal mode.",
        content: include_str!("../skills/default/roblox-ui.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_vfx",
        name: "roblox-vfx",
        description: "Pro-standard Roblox VFX built headlessly: references first, storyboard, browser sim, generated texture/mesh library, Studio kit export, self-review checklist. Terminal mode.",
        content: include_str!("../skills/default/roblox-vfx.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_texture_gen",
        name: "roblox-texture-gen",
        description: "Reskin MeshParts and make tileable materials with the official Studio MCP (generate_texture, generate_material, upload_image); Decal-vs-Image trap, verify by capture.",
        content: include_str!("../skills/default/roblox-texture-gen.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_build_orchestrator",
        name: "roblox-build-orchestrator",
        description: "Run a Roblox game build as a timed, logged run with a ledger (run_log.py), solo mode in this app, write boundary so only one thread touches Studio. Terminal mode.",
        content: include_str!("../skills/default/roblox-build-orchestrator.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_game_ideas",
        name: "roblox-game-ideas",
        description: "Up-to-date game ideas from live Roblox charts, Steam breakouts and fresh memes, with deep scans, life-cycle stage and feasibility scores; emerging niches only. Terminal mode.",
        content: include_str!("../skills/default/roblox-game-ideas.md"),
    },
    DefaultSkill {
        id: "skill_default_roblox_skills_setup",
        name: "roblox-skills-setup",
        description: "Check which tools are installed (Python, Rojo, Wally, Lune, Selene, StyLua, Blender, Studio MCP) and write each skill's LOCAL.md with the user; never store secrets. Terminal mode.",
        content: include_str!("../skills/default/roblox-skills-setup.md"),
    },
    DefaultSkill {
        id: "skill_default_obsidian_brain",
        name: "obsidian-brain",
        description: "Persistent memory in a Markdown (Obsidian) vault: LOAD at session start, SYNC after confirmed decisions, SEARCH past notes; one canonical note per topic. Terminal mode.",
        content: include_str!("../skills/default/obsidian-brain.md"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn defaults_are_well_formed() {
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for d in DEFAULTS {
            assert!(ids.insert(d.id), "duplicate id {}", d.id);
            assert!(names.insert(d.name), "duplicate name {}", d.name);
            assert!(!d.description.trim().is_empty(), "{} has no description", d.name);
            let len = d.content.chars().count();
            assert!(len > 500 && len < 12_000, "{} has {} chars", d.name, len);
        }
    }

    #[test]
    fn defaults_seed_on_demand_and_do_not_auto_link() {
        let store = crate::store::AppStore::open_in_memory().unwrap();
        let all = store.list_skills().unwrap();
        for d in DEFAULTS {
            let sk = all
                .iter()
                .find(|s| s.id == d.id)
                .unwrap_or_else(|| panic!("{} was not seeded", d.name));
            assert!(sk.enabled && !sk.always_active, "{} must be on-demand", d.name);
            let linked = crate::store::resolve_linked_skills(&[sk.id.clone()], &all);
            assert!(linked.is_empty(), "{} auto-links {} skills", d.name, linked.len());
        }
    }
}
