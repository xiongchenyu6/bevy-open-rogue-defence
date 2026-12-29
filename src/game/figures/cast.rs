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
    /// The files in `assets/figures` that it is drawn from.
    pub body: &'static str,
    /// Colour that the skin is dyed in, and how strongly.
    pub dye: [f32; 4],
}

const FALLS: &[&str] = &["fall_a", "fall_b", "fall_c"];

impl Look {
    /// Has the bones and the moves of a human.
    pub fn person(&self) -> bool {
        self.falls == FALLS
    }

    /// Kin of somebody else: the same body in another size and other colours.
    const fn kin(mut self, body: &'static str, dye: [f32; 4]) -> Self {
        self.body = body;
        self.dye = dye;
        self
    }
}

const UNDYED: [f32; 4] = [0.0; 4];
/// What the hero calls is made of this light.
const SPIRIT: [f32; 4] = [0.42, 0.95, 1.0, 0.85];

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
        body: name,
        dye: UNDYED,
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
        body: name,
        dye: UNDYED,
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
        body: name,
        dye: UNDYED,
    }
}

const CALM: [&str; 3] = ["idle", "walk", "run"];
const LIGHT: [&str; 3] = ["idle_easy", "walk", "run_light"];
const ARMED: [&str; 3] = ["sword_ready", "walk", "run"];
const LONG: [&str; 3] = ["staff_ready", "walk", "run"];
const SAVAGE: [&str; 3] = ["lurch", "shamble", "run"];
const HEAVY: [&str; 3] = ["lurch", "stride", "run"];
const BOW: [&str; 3] = ["bow_ready", "bow_walk", "bow_run"];
const SHIELD: [&str; 3] = ["shield_ready", "walk", "run"];

pub const CAST: &[Look] = &[
    // heroes
    person("storm_savant", 2.45, LONG, &["thrust", "sweep"], "burst"),
    person("ember_ranger", 2.35, BOW, &["shoot"], "burst"),
    person("stone_warden", 2.6, ARMED, &["swing", "slam"], "pound"),
    person("spirit_keeper", 2.4, CALM, &["flick", "hurl"], "burst"),
    person(
        "tide_walker",
        2.4,
        ARMED,
        &["dual_cross", "dual_combo"],
        "staff_spin",
    ),
    person("star_wagerer", 2.4, LIGHT, &["flick", "throw"], "burst"),
    person("frost_oracle", 2.35, CALM, &["hurl", "flick"], "burst"),
    person("iron_berserker", 2.55, ARMED, &["swing", "slam"], "roar"),
    person(
        "rift_dancer",
        2.3,
        LIGHT,
        &["dual_cross", "dual_combo"],
        "spin_kick",
    ),
    person("grove_artificer", 2.2, BOW, &["shoot"], "throw"),
    person(
        "solar_vanguard",
        2.5,
        SHIELD,
        &["slash_a", "slash_b"],
        "burst",
    ),
    person("void_reaper", 2.5, LONG, &["swing", "staff_spin"], "burst"),
    // the horde
    person("rift_sapper", 1.75, SAVAGE, &["claw", "jab"], "roar"),
    beast("gnawling", 1.15, 12.0),
    person("shell_guard", 2.1, CALM, &["hook", "cross"], "roar"),
    person("void_caster", 2.15, CALM, &["throw"], "roar"),
    beast("core_rusher", 1.7, 7.0),
    person("chanting_acolyte", 2.1, LONG, &["sweep"], "sing"),
    person("iron_colossus", 3.0, HEAVY, &["slam", "swing"], "pound"),
    beast("burrow_stalker", 1.5, 9.0),
    person("field_mender", 2.05, CALM, &["flick"], "cast")
        .kin("chanting_acolyte", [0.95, 0.80, 0.72, 0.8]),
    person("split_spore", 1.95, SAVAGE, &["claw"], "roar"),
    beast("null_eye", 1.9, 6.0),
    person("siege_lobber", 2.8, HEAVY, &["throw"], "roar"),
    // lords of the rift
    person("cinder_colossus", 4.6, HEAVY, &["slam", "swing"], "pound"),
    beast("abyssal_leviathan", 4.4, 4.0),
    person(
        "dread_veil",
        4.2,
        ["float", "float", "float"],
        &["claw", "hurl"],
        "burst",
    ),
    person("sun_crown_magus", 4.2, LONG, &["sweep", "thrust"], "burst"),
    person("green_regent", 4.7, HEAVY, &["slam", "swing"], "pound"),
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
    beast("spirit_hound", 1.45, 12.0).kin("gnawling", SPIRIT),
    person("tide_elemental", 2.3, CALM, &["hurl", "throw"], "burst").kin("tide_walker", SPIRIT),
    person("ancestor_colossus", 3.6, HEAVY, &["slam", "swing"], "pound")
        .kin("stone_warden", SPIRIT),
    beast("frost_wyrm", 2.3, 6.0),
    prop("bolt_turret", 1.9, &["shoot"]),
    prop("oath_banner", 3.4, &["wave"]),
];

/// Looks whose own body is not finished yet, and whose they wear until then.
const BORROWED: &[(&str, &str)] = &[
    ("tide_walker", "frost_oracle"),
    ("star_wagerer", "spirit_keeper"),
    ("rift_dancer", "stone_warden"),
    ("grove_artificer", "spirit_keeper"),
    ("solar_vanguard", "stone_warden"),
    ("void_reaper", "stone_warden"),
    ("core_rusher", "rift_sapper"),
    ("iron_colossus", "rift_sapper"),
    ("burrow_stalker", "rift_sapper"),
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
    ("frost_wyrm", "frost_oracle"),
];

/// The body that a look has for now.
pub fn body(look: &Look) -> &'static str {
    BORROWED
        .iter()
        .find(|(name, _)| *name == look.body)
        .map_or(look.body, |(_, body)| body)
}

pub fn look(name: &str) -> &'static Look {
    CAST.iter()
        .find(|look| look.name == name)
        .unwrap_or_else(|| panic!("nobody is called {name}"))
}
