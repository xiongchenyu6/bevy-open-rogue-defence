//! The cast: who looks and moves how. Bodies come from `tools/cast`.

/// One kind of figure. All people share one library of moves; creatures bring their own.
#[derive(Debug, PartialEq)]
pub struct Look {
    pub name: &'static str,
    /// Metres on the battlefield; everyone is a third larger than life there.
    pub tall: f32,
    /// Radius of the room it takes up, as a share of its height.
    pub broad: f32,
    pub idle: &'static str,
    pub walk: &'static str,
    pub run: &'static str,
    pub strikes: &'static [&'static str],
    pub cast: &'static str,
    pub falls: &'static [&'static str],
    /// How quickly it turns, per second.
    pub agile: f32,
}

const FALLS: &[&str] = &["fall_a", "fall_b", "fall_c"];

impl Look {
    /// Has the bones and the moves of a human.
    pub fn person(&self) -> bool {
        self.falls == FALLS
    }
}

const fn person(
    name: &'static str,
    tall: f32,
    [idle, walk, run]: [&'static str; 3],
    strikes: &'static [&'static str],
    cast: &'static str,
) -> Look {
    Look {
        name,
        tall,
        broad: 0.2,
        idle,
        walk,
        run,
        strikes,
        cast,
        falls: FALLS,
        agile: 12.0,
    }
}

const fn beast(name: &'static str, tall: f32, agile: f32) -> Look {
    Look {
        name,
        tall,
        broad: 0.42,
        idle: "idle",
        walk: "walk",
        run: "run",
        strikes: &["bite"],
        cast: "roar",
        falls: &["fall"],
        agile,
    }
}

/// Something that was put up and stays where it is.
const fn prop(name: &'static str, tall: f32, strikes: &'static [&'static str]) -> Look {
    Look {
        name,
        tall,
        broad: 0.3,
        idle: "idle",
        walk: "idle",
        run: "idle",
        strikes,
        cast: "rise",
        falls: &["fall"],
        agile: 9.0,
    }
}

const CALM: [&str; 3] = ["idle", "walk", "run"];
const LIGHT: [&str; 3] = ["idle_easy", "walk", "run_light"];
const ARMED: [&str; 3] = ["sword_ready", "walk", "run"];
const LONG: [&str; 3] = ["staff_ready", "walk", "run"];
const SAVAGE: [&str; 3] = ["lurch", "shamble", "run"];

pub const CAST: &[Look] = &[
    // heroes
    person("storm_savant", 2.45, LONG, &["cast", "blast"], "burst"),
    person("ember_ranger", 2.35, LIGHT, &["shoot"], "power_up"),
    person("stone_warden", 2.6, ARMED, &["swing", "slam"], "pound"),
    person("spirit_keeper", 2.4, CALM, &["cast", "blast"], "burst"),
    person(
        "tide_walker",
        2.4,
        ARMED,
        &["dual_cross", "dual_combo"],
        "blast",
    ),
    person("star_wagerer", 2.4, LIGHT, &["throw", "cast"], "power_up"),
    person("frost_oracle", 2.35, CALM, &["cast", "blast"], "burst"),
    person(
        "iron_berserker",
        2.55,
        ARMED,
        &["swing", "slam"],
        "power_up",
    ),
    person(
        "rift_dancer",
        2.3,
        LIGHT,
        &["dual_cross", "dual_combo"],
        "spin_kick",
    ),
    person("grove_artificer", 2.2, CALM, &["shoot"], "throw"),
    person(
        "solar_vanguard",
        2.5,
        ARMED,
        &["slash_a", "slash_b"],
        "power_up",
    ),
    person("void_reaper", 2.5, LONG, &["swing", "staff_spin"], "burst"),
    // the horde
    person("rift_sapper", 1.75, SAVAGE, &["claw", "jab"], "roar"),
    beast("gnawling", 1.15, 12.0),
    person("shell_guard", 2.1, CALM, &["cross", "claw"], "roar"),
    person("void_caster", 2.15, CALM, &["shoot"], "roar"),
    beast("core_rusher", 1.7, 7.0),
    person("chanting_acolyte", 2.1, CALM, &["drum"], "drum"),
    person("iron_colossus", 3.0, SAVAGE, &["slam", "swing"], "pound"),
    beast("burrow_stalker", 1.5, 9.0),
    person("field_mender", 2.05, CALM, &["cast"], "cast"),
    person("split_spore", 1.95, SAVAGE, &["claw"], "roar"),
    beast("null_eye", 1.9, 6.0),
    person("siege_lobber", 2.8, SAVAGE, &["throw"], "roar"),
    // lords of the rift
    person("cinder_colossus", 4.6, SAVAGE, &["slam", "swing"], "pound"),
    beast("abyssal_leviathan", 4.4, 4.0),
    person(
        "dread_veil",
        4.2,
        ["float", "float", "float"],
        &["claw", "blast"],
        "burst",
    ),
    person("sun_crown_magus", 4.2, LONG, &["cast", "blast"], "burst"),
    person("green_regent", 4.7, SAVAGE, &["slam", "swing"], "pound"),
    // sleepers of the camps
    beast("embermaw", 2.7, 8.0),
    beast("tidehorn", 2.9, 5.0),
    beast("plaguejaw", 2.9, 5.0),
    // called to the wall
    person(
        "bone_sentry",
        2.15,
        ARMED,
        &["slash_a", "slash_b", "slash_c"],
        "roar",
    ),
    beast("spirit_hound", 1.45, 12.0),
    person("tide_elemental", 2.3, CALM, &["blast", "cast"], "burst"),
    person("ancestor_colossus", 3.6, CALM, &["slam", "swing"], "pound"),
    beast("frost_wyrm", 2.3, 6.0),
    prop("bolt_turret", 1.9, &["shoot"]),
    prop("oath_banner", 3.4, &["wave"]),
];

/// Looks whose own body is not finished yet, and whose they wear until then.
const BORROWED: &[(&str, &str)] = &[
    ("storm_savant", "frost_oracle"),
    ("ember_ranger", "stone_warden"),
    ("tide_walker", "frost_oracle"),
    ("star_wagerer", "spirit_keeper"),
    ("iron_berserker", "stone_warden"),
    ("rift_dancer", "stone_warden"),
    ("grove_artificer", "spirit_keeper"),
    ("solar_vanguard", "stone_warden"),
    ("void_reaper", "stone_warden"),
    ("gnawling", "rift_sapper"),
    ("shell_guard", "rift_sapper"),
    ("void_caster", "rift_sapper"),
    ("core_rusher", "rift_sapper"),
    ("chanting_acolyte", "rift_sapper"),
    ("iron_colossus", "rift_sapper"),
    ("burrow_stalker", "rift_sapper"),
    ("field_mender", "rift_sapper"),
    ("split_spore", "rift_sapper"),
    ("null_eye", "rift_sapper"),
    ("siege_lobber", "rift_sapper"),
    ("cinder_colossus", "rift_sapper"),
    ("abyssal_leviathan", "rift_sapper"),
    ("dread_veil", "rift_sapper"),
    ("sun_crown_magus", "frost_oracle"),
    ("green_regent", "spirit_keeper"),
    ("embermaw", "rift_sapper"),
    ("tidehorn", "rift_sapper"),
    ("plaguejaw", "rift_sapper"),
    ("bone_sentry", "rift_sapper"),
    ("spirit_hound", "spirit_keeper"),
    ("tide_elemental", "frost_oracle"),
    ("ancestor_colossus", "stone_warden"),
    ("frost_wyrm", "frost_oracle"),
    ("bolt_turret", "stone_warden"),
    ("oath_banner", "stone_warden"),
];

/// Name of the files in `assets/figures` that a look is drawn from.
pub fn body(look: &Look) -> &'static str {
    BORROWED
        .iter()
        .find(|(name, _)| *name == look.name)
        .map_or(look.name, |(_, body)| body)
}

pub fn look(name: &str) -> &'static Look {
    CAST.iter()
        .find(|look| look.name == name)
        .unwrap_or_else(|| panic!("nobody is called {name}"))
}
