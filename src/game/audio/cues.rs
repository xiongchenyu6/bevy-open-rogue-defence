//! Everything that can be heard, and by which rules: the table is the whole mix.
//!
//! The loader measures how loud a file is; what is written here is how loud it is played. So a new recording never needs
//! a new number, and the numbers of all cues can be compared with each other.
use crate::game::{HeroKind, bonds::DamageElement, content::Rarity};

/// What stands back together when something more important is to be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bus {
    /// Weapons, blows and cries: hundreds a minute.
    Crowd,
    Skills,
    /// What the player has to notice: the gate, the commander, the great enemies.
    Key,
    Pages,
    /// The place itself.
    Air,
    Music,
}

pub const BUSES: usize = 6;

impl Bus {
    pub const ALL: [Self; BUSES] = [
        Self::Crowd,
        Self::Skills,
        Self::Key,
        Self::Pages,
        Self::Air,
        Self::Music,
    ];
    #[cfg_attr(not(feature = "dev-tools"), allow(dead_code))]
    pub const NAMES: [&str; BUSES] = ["crowd", "skills", "key", "pages", "air", "music"];

    /// Who gives up a voice first when there are too many.
    pub const fn expendable(self) -> u8 {
        match self {
            Self::Crowd => 2,
            Self::Skills => 1,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Music and crowd make room for it for a moment.
    Alarm,
    /// Its end leads into its beginning.
    Round,
}

#[derive(Debug)]
pub struct Sheet {
    /// Below `assets/audio`, without its ending.
    pub file: &'static str,
    pub takes: usize,
    /// LUFS of its loudest 0.4 seconds; of the whole, if it is round.
    pub loud: f32,
    /// By how much its pitch differs from one time to the next, as a share.
    pub spread: f32,
    /// How many of it may be heard at once.
    pub most: usize,
    /// Seconds between two of it.
    pub gap: f32,
    pub bus: Bus,
    pub mark: Option<Mark>,
}

impl Sheet {
    pub fn round(&self) -> bool {
        self.mark == Some(Mark::Round)
    }
}

macro_rules! cues {
    ($($cue:ident = $file:literal, $takes:literal, $loud:literal, $spread:literal, $most:literal, $gap:literal, $bus:ident $($mark:ident)?;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Cue { $($cue),* }

        impl Cue {
            pub const ALL: &[Self] = &[$(Self::$cue),*];
            pub const COUNT: usize = Self::ALL.len();
        }

        static SHEETS: [Sheet; Cue::COUNT] = [$(Sheet {
            file: $file,
            takes: $takes,
            loud: $loud,
            spread: $spread,
            most: $most,
            gap: $gap,
            bus: Bus::$bus,
            mark: marked!($($mark)?),
        }),*];
    };
}

macro_rules! marked {
    () => {
        None
    };
    ($mark:ident) => {
        Some(Mark::$mark)
    };
}

cues! {
    // name = file, takes, LUFS, pitch, at once, gap, bus
    SwordStone = "weapons/sword_stone", 4, -26.0, 0.04, 3, 0.07, Crowd;
    SwordSun = "weapons/sword_sun", 4, -26.0, 0.04, 3, 0.07, Crowd;
    DaggersTide = "weapons/daggers_tide", 4, -27.0, 0.05, 3, 0.06, Crowd;
    DaggersRift = "weapons/daggers_rift", 4, -27.0, 0.05, 3, 0.06, Crowd;
    AxeIron = "weapons/axe_iron", 4, -25.0, 0.04, 3, 0.08, Crowd;
    AxeVoid = "weapons/axe_void", 4, -25.0, 0.04, 3, 0.08, Crowd;
    BowEmber = "weapons/bow_ember", 4, -26.0, 0.04, 3, 0.06, Crowd;
    BowGrove = "weapons/bow_grove", 4, -26.0, 0.04, 3, 0.06, Crowd;
    Spark = "weapons/spark", 4, -27.0, 0.05, 3, 0.06, Crowd;
    OrbSpirit = "weapons/orb_spirit", 4, -27.0, 0.05, 3, 0.06, Crowd;
    Card = "weapons/card", 4, -27.0, 0.05, 3, 0.06, Crowd;
    Shard = "weapons/shard", 4, -27.0, 0.05, 3, 0.06, Crowd;

    HitFlesh = "hits/flesh", 4, -25.0, 0.07, 4, 0.045, Crowd;
    HitArmour = "hits/armour", 4, -26.0, 0.06, 3, 0.06, Crowd;
    HitStone = "hits/stone", 4, -26.0, 0.06, 3, 0.06, Crowd;
    HitFire = "hits/fire", 3, -27.0, 0.06, 3, 0.06, Crowd;
    HitFrost = "hits/frost", 3, -28.0, 0.06, 3, 0.07, Crowd;
    HitStorm = "hits/storm", 3, -28.0, 0.06, 3, 0.07, Crowd;
    HitTide = "hits/tide", 3, -27.0, 0.06, 3, 0.07, Crowd;
    HitArcane = "hits/arcane", 3, -28.0, 0.06, 3, 0.07, Crowd;
    HitLight = "hits/light", 3, -28.0, 0.06, 3, 0.07, Crowd;
    Crit = "hits/crit", 3, -21.0, 0.05, 2, 0.1, Crowd;

    BlastFire = "skills/blast_fire", 3, -20.0, 0.05, 3, 0.09, Skills;
    BlastFrost = "skills/blast_frost", 3, -21.0, 0.05, 3, 0.09, Skills;
    BlastStorm = "skills/blast_storm", 3, -20.0, 0.05, 3, 0.09, Skills;
    BlastTide = "skills/blast_tide", 3, -20.0, 0.05, 3, 0.09, Skills;
    BlastStone = "skills/blast_stone", 3, -20.0, 0.05, 3, 0.09, Skills;
    BlastArcane = "skills/blast_arcane", 3, -21.0, 0.05, 3, 0.09, Skills;
    BlastLight = "skills/blast_light", 3, -20.0, 0.05, 3, 0.09, Skills;
    ArcChain = "skills/arc_chain", 3, -21.0, 0.04, 2, 0.12, Skills;
    EmberArrow = "skills/ember_arrow", 2, -23.0, 0.04, 2, 0.12, Skills;
    FrostLance = "skills/frost_lance", 2, -22.0, 0.04, 2, 0.12, Skills;
    TidalFan = "skills/tidal_fan", 2, -20.0, 0.04, 2, 0.2, Skills;
    Volley = "skills/volley", 2, -23.0, 0.04, 2, 0.12, Skills;
    ArcaneStar = "skills/arcane_star", 2, -21.0, 0.04, 2, 0.15, Skills;
    GroundPulse = "skills/ground_pulse", 2, -19.0, 0.04, 2, 0.2, Skills;
    Seal = "skills/seal", 2, -24.0, 0.05, 2, 0.2, Skills;
    MeteorFall = "skills/meteor_fall", 2, -22.0, 0.02, 2, 0.2, Skills;
    Meteor = "skills/meteor", 2, -16.0, 0.04, 2, 0.2, Skills;
    StormOpen = "skills/storm_open", 1, -19.0, 0.04, 2, 0.3, Skills;
    GlacierOpen = "skills/glacier_open", 1, -19.0, 0.04, 2, 0.3, Skills;
    VortexOpen = "skills/vortex_open", 1, -19.0, 0.04, 2, 0.3, Skills;
    Brand = "skills/brand", 2, -22.0, 0.04, 2, 0.2, Skills;
    Execution = "skills/execution", 2, -18.0, 0.04, 2, 0.2, Skills;
    Swords = "skills/swords", 3, -22.0, 0.04, 2, 0.12, Skills;
    Echo = "skills/echo", 2, -23.0, 0.04, 2, 0.2, Skills;
    Banner = "skills/banner", 1, -20.0, 0.02, 1, 0.5, Skills;
    Transmute = "skills/transmute", 2, -21.0, 0.04, 2, 0.2, Skills;
    Judgment = "skills/judgment", 2, -17.0, 0.04, 2, 0.4, Skills;
    Rebirth = "skills/rebirth", 1, -15.0, 0.0, 1, 1.0, Key Alarm;
    Mine = "skills/mine", 2, -24.0, 0.04, 2, 0.2, Skills;
    RayOpen = "skills/ray_open", 1, -20.0, 0.04, 1, 0.4, Skills;
    Triune = "skills/triune", 2, -25.0, 0.02, 1, 1.0, Skills;
    Dice = "skills/dice", 2, -21.0, 0.04, 1, 0.5, Skills;
    Heal = "skills/heal", 2, -25.0, 0.04, 2, 0.4, Skills;
    Sentry = "skills/sentry", 1, -21.0, 0.04, 2, 0.3, Skills;
    Hound = "skills/hound", 1, -21.0, 0.05, 2, 0.3, Skills;
    Elemental = "skills/elemental", 1, -21.0, 0.04, 1, 0.3, Skills;
    Turret = "skills/turret", 1, -21.0, 0.04, 1, 0.3, Skills;
    Wyrm = "skills/wyrm", 1, -18.0, 0.03, 1, 0.5, Skills;
    Colossus = "skills/colossus", 1, -17.0, 0.03, 1, 0.5, Skills;
    Depart = "skills/depart", 2, -27.0, 0.05, 2, 0.3, Skills;
    BoneShot = "skills/bone_shot", 3, -28.0, 0.06, 2, 0.1, Crowd;
    Bite = "skills/bite", 3, -27.0, 0.06, 2, 0.1, Crowd;
    Wave = "skills/wave", 2, -26.0, 0.05, 2, 0.15, Crowd;
    Bolt = "skills/bolt", 3, -26.0, 0.05, 2, 0.1, Crowd;
    WyrmBreath = "skills/wyrm_breath", 2, -22.0, 0.04, 1, 0.3, Skills;
    Slam = "skills/slam", 2, -18.0, 0.04, 1, 0.3, Skills;
    StormLoop = "skills/storm_loop", 1, -27.0, 0.0, 1, 0.0, Skills Round;
    GlacierLoop = "skills/glacier_loop", 1, -28.0, 0.0, 1, 0.0, Skills Round;
    VortexLoop = "skills/vortex_loop", 1, -27.0, 0.0, 1, 0.0, Skills Round;
    RayLoop = "skills/ray_loop", 1, -24.0, 0.0, 1, 0.0, Skills Round;
    AuraLoop = "skills/aura_loop", 1, -36.0, 0.0, 1, 0.0, Skills Round;
    BladesLoop = "skills/blades_loop", 1, -37.0, 0.0, 1, 0.0, Skills Round;
    WheelLoop = "skills/wheel_loop", 1, -26.0, 0.0, 1, 0.0, Skills Round;

    UltimateStorm = "ultimates/storm", 1, -13.5, 0.0, 1, 0.5, Key Alarm;
    UltimateEmber = "ultimates/ember", 1, -14.0, 0.0, 1, 0.5, Key Alarm;
    UltimateStone = "ultimates/stone", 1, -13.5, 0.0, 1, 0.5, Key Alarm;
    UltimateSpirit = "ultimates/spirit", 1, -14.5, 0.0, 1, 0.5, Key Alarm;
    UltimateTide = "ultimates/tide", 1, -14.0, 0.0, 1, 0.5, Key Alarm;
    UltimateStar = "ultimates/star", 1, -14.5, 0.0, 1, 0.5, Key Alarm;
    UltimateFrost = "ultimates/frost", 1, -14.0, 0.0, 1, 0.5, Key Alarm;
    UltimateIron = "ultimates/iron", 1, -14.0, 0.0, 1, 0.5, Key Alarm;
    UltimateRift = "ultimates/rift", 1, -14.5, 0.0, 1, 0.5, Key Alarm;
    UltimateGrove = "ultimates/grove", 1, -14.5, 0.0, 1, 0.5, Key Alarm;
    UltimateSun = "ultimates/sun", 1, -13.5, 0.0, 1, 0.5, Key Alarm;
    UltimateVoid = "ultimates/void", 1, -13.5, 0.0, 1, 0.5, Key Alarm;
    PulseEmber = "ultimates/ember_pulse", 3, -21.0, 0.04, 2, 0.15, Skills;
    PulseStone = "ultimates/stone_pulse", 2, -19.0, 0.04, 2, 0.3, Skills;
    PulseTide = "ultimates/tide_pulse", 3, -18.0, 0.04, 2, 0.2, Skills;
    PulseIron = "ultimates/iron_pulse", 3, -20.0, 0.04, 2, 0.15, Skills;
    PulseRift = "ultimates/rift_pulse", 4, -21.0, 0.05, 3, 0.1, Skills;
    PulseGrove = "ultimates/grove_pulse", 3, -18.0, 0.04, 2, 0.3, Skills;
    PulseVoid = "ultimates/void_pulse", 3, -18.0, 0.04, 2, 0.2, Skills;

    ReadyImp = "foes/ready_imp", 4, -32.0, 0.08, 2, 0.35, Crowd;
    ReadyBeast = "foes/ready_beast", 4, -31.0, 0.08, 2, 0.35, Crowd;
    ReadyStalker = "foes/ready_stalker", 3, -30.0, 0.08, 1, 0.4, Crowd;
    ReadyArmour = "foes/ready_armour", 3, -32.0, 0.06, 2, 0.35, Crowd;
    ReadyCult = "foes/ready_cult", 3, -32.0, 0.06, 1, 0.5, Crowd;
    ReadyBrute = "foes/ready_brute", 3, -29.0, 0.06, 1, 0.4, Crowd;
    ReadyStone = "foes/ready_stone", 3, -29.0, 0.06, 1, 0.4, Crowd;
    ReadySpore = "foes/ready_spore", 2, -32.0, 0.08, 1, 0.5, Crowd;
    ReadyEye = "foes/ready_eye", 2, -30.0, 0.05, 1, 0.5, Crowd;
    Claw = "foes/claw", 4, -28.0, 0.07, 3, 0.09, Crowd;
    Smash = "foes/smash", 3, -23.0, 0.05, 2, 0.15, Crowd;
    FoeBow = "foes/bow", 3, -28.0, 0.05, 2, 0.12, Crowd;
    FoeOrb = "foes/orb", 3, -28.0, 0.05, 2, 0.12, Crowd;
    Lob = "foes/lob", 3, -25.0, 0.05, 2, 0.2, Crowd;
    Whistle = "foes/whistle", 2, -26.0, 0.03, 2, 0.3, Crowd;
    ArrowLands = "foes/arrow_lands", 3, -27.0, 0.06, 2, 0.08, Crowd;
    OrbLands = "foes/orb_lands", 3, -26.0, 0.06, 2, 0.08, Crowd;
    Beam = "foes/beam", 2, -24.0, 0.04, 2, 0.2, Crowd;
    Mend = "foes/mend", 2, -30.0, 0.05, 1, 0.5, Crowd;
    Drum = "foes/drum", 3, -28.0, 0.03, 1, 0.4, Crowd;
    DigLoop = "foes/dig_loop", 1, -33.0, 0.0, 1, 0.0, Crowd Round;
    BurstOut = "foes/burst_out", 2, -22.0, 0.05, 2, 0.2, Crowd;
    EndImp = "foes/end_imp", 4, -26.0, 0.1, 2, 0.1, Crowd;
    EndBeast = "foes/end_beast", 4, -26.0, 0.09, 2, 0.1, Crowd;
    EndArmour = "foes/end_armour", 3, -25.0, 0.06, 2, 0.12, Crowd;
    EndCult = "foes/end_cult", 3, -26.0, 0.06, 2, 0.12, Crowd;
    EndBrute = "foes/end_brute", 3, -23.0, 0.06, 2, 0.15, Crowd;
    EndStone = "foes/end_stone", 3, -23.0, 0.06, 2, 0.15, Crowd;
    EndSpore = "foes/end_spore", 2, -25.0, 0.08, 2, 0.12, Crowd;
    EndEye = "foes/end_eye", 2, -25.0, 0.05, 2, 0.12, Crowd;
    EndElite = "foes/end_elite", 2, -19.0, 0.04, 2, 0.25, Skills;
    Horde = "foes/horde", 2, -20.0, 0.03, 1, 2.0, Key;

    CinderArrive = "bosses/cinder_arrive", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    CinderReady = "bosses/cinder_ready", 1, -17.0, 0.02, 1, 0.5, Key Alarm;
    CinderFall = "bosses/cinder_fall", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    LeviathanArrive = "bosses/leviathan_arrive", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    LeviathanReady = "bosses/leviathan_ready", 1, -17.0, 0.02, 1, 0.5, Key Alarm;
    LeviathanFall = "bosses/leviathan_fall", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    VeilArrive = "bosses/veil_arrive", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    VeilReady = "bosses/veil_ready", 1, -17.0, 0.02, 1, 0.5, Key Alarm;
    VeilFall = "bosses/veil_fall", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    MagusArrive = "bosses/magus_arrive", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    MagusReady = "bosses/magus_ready", 1, -17.0, 0.02, 1, 0.5, Key Alarm;
    MagusFall = "bosses/magus_fall", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    RegentArrive = "bosses/regent_arrive", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    RegentReady = "bosses/regent_ready", 1, -17.0, 0.02, 1, 0.5, Key Alarm;
    RegentFall = "bosses/regent_fall", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    AlphaArrive = "bosses/alpha_arrive", 1, -14.5, 0.0, 1, 1.0, Key Alarm;
    AlphaReady = "bosses/alpha_ready", 1, -18.0, 0.02, 1, 0.5, Key Alarm;
    AlphaFall = "bosses/alpha_fall", 1, -14.5, 0.0, 1, 1.0, Key Alarm;
    TidehornArrive = "bosses/tidehorn_arrive", 1, -14.5, 0.0, 1, 1.0, Key Alarm;
    TidehornReady = "bosses/tidehorn_ready", 1, -18.0, 0.02, 1, 0.5, Key Alarm;
    TidehornFall = "bosses/tidehorn_fall", 1, -14.5, 0.0, 1, 1.0, Key Alarm;
    PlaguejawArrive = "bosses/plaguejaw_arrive", 1, -14.5, 0.0, 1, 1.0, Key Alarm;
    PlaguejawReady = "bosses/plaguejaw_ready", 1, -18.0, 0.02, 1, 0.5, Key Alarm;
    PlaguejawFall = "bosses/plaguejaw_fall", 1, -14.5, 0.0, 1, 1.0, Key Alarm;
    Weight = "bosses/weight", 3, -15.0, 0.03, 2, 0.25, Key Alarm;

    Hurt = "hero/hurt", 4, -18.0, 0.04, 1, 0.35, Key Alarm;
    Dodge = "hero/dodge", 3, -26.0, 0.04, 1, 0.2, Key;
    HeroFall = "hero/fall", 1, -15.0, 0.0, 1, 1.0, Key Alarm;
    LastFall = "hero/last_fall", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    Rise = "hero/rise", 1, -17.0, 0.0, 1, 1.0, Key Alarm;
    Level = "hero/level", 1, -21.0, 0.0, 1, 0.8, Key;
    Step = "hero/step", 6, -38.0, 0.06, 2, 0.15, Crowd;
    HeartLoop = "hero/heart_loop", 1, -31.0, 0.0, 1, 0.0, Key Round;
    GateBlow = "gate/blow", 4, -22.0, 0.05, 2, 0.12, Key;
    GateHeavy = "gate/heavy", 3, -17.0, 0.04, 2, 0.2, Key Alarm;
    GateCrack1 = "gate/crack_1", 1, -15.0, 0.0, 1, 1.0, Key Alarm;
    GateCrack2 = "gate/crack_2", 1, -14.0, 0.0, 1, 1.0, Key Alarm;
    GateFall = "gate/fall", 1, -12.5, 0.0, 1, 1.0, Key Alarm;
    GateRebuild = "gate/rebuild", 1, -17.0, 0.0, 1, 1.0, Key Alarm;

    Coin = "pages/coin", 5, -31.0, 0.05, 3, 0.05, Pages;
    Wood = "pages/wood", 4, -30.0, 0.05, 1, 0.5, Pages;
    Deal = "pages/deal", 4, -27.0, 0.04, 4, 0.03, Pages;
    PickR = "pages/pick_r", 1, -23.0, 0.0, 1, 0.1, Pages;
    PickSr = "pages/pick_sr", 1, -22.0, 0.0, 1, 0.1, Pages;
    PickSsr = "pages/pick_ssr", 1, -20.0, 0.0, 1, 0.1, Pages;
    PickUr = "pages/pick_ur", 1, -18.0, 0.0, 1, 0.1, Pages Alarm;
    Bond = "pages/bond", 1, -18.0, 0.0, 1, 0.5, Pages Alarm;
    Recruit = "pages/recruit", 1, -18.0, 0.0, 1, 0.5, Pages Alarm;
    Forge = "pages/forge", 2, -19.0, 0.02, 1, 0.3, Pages;
    Buy = "pages/buy", 2, -23.0, 0.03, 2, 0.1, Pages;
    Deny = "pages/deny", 2, -28.0, 0.02, 1, 0.2, Pages;
    Tap = "pages/tap", 4, -32.0, 0.03, 2, 0.04, Pages;
    TapGold = "pages/tap_gold", 3, -28.0, 0.02, 2, 0.06, Pages;
    Open = "pages/open", 2, -28.0, 0.03, 1, 0.1, Pages;
    Close = "pages/close", 2, -29.0, 0.03, 1, 0.1, Pages;
    WaveCall = "pages/wave", 1, -23.0, 0.0, 1, 1.0, Key;
    RaidCall = "pages/raid", 1, -17.0, 0.0, 1, 1.0, Key Alarm;
    BossCall = "pages/boss", 1, -16.0, 0.0, 1, 1.0, Key Alarm;
    Done = "pages/done", 2, -19.0, 0.0, 1, 0.5, Key;
}

impl Cue {
    pub fn sheet(self) -> &'static Sheet {
        &SHEETS[self as usize]
    }

    /// The cue whose takes lie in this file. Music and places are none.
    pub fn of_path(path: &str) -> Option<Self> {
        let file = path.strip_prefix("audio/")?.strip_suffix(".ogg")?;
        Self::ALL
            .iter()
            .copied()
            .find(|cue| cue.sheet().file == file)
    }

    pub fn weapon(kind: HeroKind) -> Self {
        match kind {
            HeroKind::StormSavant => Self::Spark,
            HeroKind::EmberRanger => Self::BowEmber,
            HeroKind::StoneWarden => Self::SwordStone,
            HeroKind::SpiritKeeper => Self::OrbSpirit,
            HeroKind::TideWalker => Self::DaggersTide,
            HeroKind::StarWagerer => Self::Card,
            HeroKind::FrostOracle => Self::Shard,
            HeroKind::IronBerserker => Self::AxeIron,
            HeroKind::RiftDancer => Self::DaggersRift,
            HeroKind::GroveArtificer => Self::BowGrove,
            HeroKind::SolarVanguard => Self::SwordSun,
            HeroKind::VoidReaper => Self::AxeVoid,
        }
    }

    pub fn ultimate(kind: HeroKind) -> Self {
        match kind {
            HeroKind::StormSavant => Self::UltimateStorm,
            HeroKind::EmberRanger => Self::UltimateEmber,
            HeroKind::StoneWarden => Self::UltimateStone,
            HeroKind::SpiritKeeper => Self::UltimateSpirit,
            HeroKind::TideWalker => Self::UltimateTide,
            HeroKind::StarWagerer => Self::UltimateStar,
            HeroKind::FrostOracle => Self::UltimateFrost,
            HeroKind::IronBerserker => Self::UltimateIron,
            HeroKind::RiftDancer => Self::UltimateRift,
            HeroKind::GroveArtificer => Self::UltimateGrove,
            HeroKind::SolarVanguard => Self::UltimateSun,
            HeroKind::VoidReaper => Self::UltimateVoid,
        }
    }

    /// One beat of an ultimate. The others blast, and that is heard anyway.
    pub fn pulse(kind: HeroKind) -> Option<Self> {
        Some(match kind {
            HeroKind::EmberRanger => Self::PulseEmber,
            HeroKind::StoneWarden => Self::PulseStone,
            HeroKind::TideWalker => Self::PulseTide,
            HeroKind::IronBerserker => Self::PulseIron,
            HeroKind::RiftDancer => Self::PulseRift,
            HeroKind::GroveArtificer => Self::PulseGrove,
            HeroKind::VoidReaper => Self::PulseVoid,
            HeroKind::StormSavant
            | HeroKind::SpiritKeeper
            | HeroKind::StarWagerer
            | HeroKind::FrostOracle
            | HeroKind::SolarVanguard => return None,
        })
    }

    pub fn blast(element: DamageElement) -> Self {
        match element {
            DamageElement::Physical => Self::BlastStone,
            DamageElement::Flame => Self::BlastFire,
            DamageElement::Frost => Self::BlastFrost,
            DamageElement::Storm => Self::BlastStorm,
            DamageElement::Tide => Self::BlastTide,
            DamageElement::Arcane => Self::BlastArcane,
            DamageElement::Pure => Self::BlastLight,
        }
    }

    /// A spell at the moment it is cast, by its number. What is not here is heard where it lands or for as long as it lasts.
    pub fn spell(skill: usize) -> Option<Self> {
        Some(match skill {
            0 => Self::ArcChain,
            2 => Self::FrostLance,
            3 => Self::TidalFan,
            8 => Self::ArcaneStar,
            9 => Self::GroundPulse,
            12 => Self::StormOpen,
            13 => Self::MeteorFall,
            14 => Self::GlacierOpen,
            15 => Self::VortexOpen,
            19 => Self::Swords,
            22 => Self::Transmute,
            30 => Self::RayOpen,
            31 => Self::Mine,
            _ => return None,
        })
    }

    /// Somebody who answers the call of a skill.
    pub fn called(skill: usize) -> Self {
        match skill {
            4 => Self::Sentry,
            5 | 29 => Self::Hound,
            16 => Self::Elemental,
            17 => Self::Turret,
            21 => Self::Banner,
            26 => Self::Wyrm,
            _ => Self::Colossus,
        }
    }

    pub fn picked(rarity: Rarity) -> Self {
        match rarity {
            Rarity::R => Self::PickR,
            Rarity::Sr => Self::PickSr,
            Rarity::Ssr => Self::PickSsr,
            Rarity::Ur => Self::PickUr,
        }
    }
}
