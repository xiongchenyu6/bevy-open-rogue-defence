//! The one look of the interface: ink plates with a bronze edge, buttons, slots, gauges and painted
//! tiles (`tools/ui/kit.py`, `tools/ui/tiles.py`), how a press counts, and the card of words that
//! explains whatever the pointer rests on.
//!
//! A screen spawns nodes with these components; what they look like is decided here.
use super::{
    ControlScheme,
    asset_readiness::Needed,
    content::Rarity,
    controller_input::{ControllerFocused, ControllerInputSet},
    localization::Title,
};
use bevy::{
    ecs::system::SystemParam,
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::{
        CalculatedClip, FocusPolicy, OverrideClip, UiGlobalTransform, UiStack, UiSystems,
        VisualBox, clip_check_recursive,
    },
    window::{CursorIcon, PrimaryWindow, SystemCursorIcon},
};
use std::{borrow::Cow, collections::HashMap, f32::consts::TAU, sync::LazyLock};

pub const PAPER: Color = Color::srgb(0.93, 0.89, 0.80);
pub const SOFT: Color = Color::srgb(0.69, 0.67, 0.62);
pub const GOLD: Color = Color::srgb(1.0, 0.84, 0.53);
pub const RED: Color = Color::srgb(0.98, 0.43, 0.34);
pub const GREEN: Color = Color::srgb(0.56, 0.86, 0.46);
pub const NIGHT: Color = Color::srgba(0.02, 0.03, 0.05, 0.72);
/// Behind small words on the battlefield.
pub const STRIP: Color = Color::srgba(0.03, 0.04, 0.06, 0.92);
/// Fine lines between the parts of a plate.
pub const LINE: Color = Color::srgba(0.8, 0.7, 0.5, 0.22);

/// What the window allows: every screen has a layout for each of these.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Shape {
    /// a monitor, a laptop, a tablet
    #[default]
    Wide,
    /// a phone on its side
    Low,
    /// a phone held upright
    Tall,
}

impl Shape {
    pub fn of(window: Vec2) -> Self {
        if window.y > window.x {
            Self::Tall
        } else if window.y < 520.0 {
            Self::Low
        } else {
            Self::Wide
        }
    }

    /// How large the interface is drawn. Every layout is made for 1280×720, 844×390 or 390×844.
    fn scale(window: Vec2) -> f32 {
        match Self::of(window) {
            Self::Wide => (window.y / 720.0).min(window.x / 1180.0).clamp(0.72, 3.0),
            Self::Low => (window.y / 390.0).clamp(0.8, 1.35),
            Self::Tall => (window.x / 390.0).min(window.y / 844.0).clamp(0.74, 2.0),
        }
    }

    pub fn pick<T>(self, wide: T, low: T, tall: T) -> T {
        match self {
            Self::Wide => wide,
            Self::Low => low,
            Self::Tall => tall,
        }
    }
}

/// The piece of the sheet that lies behind a node.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
#[require(ImageNode)]
pub enum Frame {
    Panel,
    Plain,
    Tooltip,
    Button,
    ButtonOver,
    ButtonDown,
    ButtonOff,
    Gold,
    GoldOver,
    GoldDown,
    Slot,
    SlotReady,
    Round,
    RoundReady,
    SlotBack,
    RoundBack,
    Stick,
    Knob,
    Bar,
    BarFill,
    Ribbon,
    Divider,
    CardR,
    CardSr,
    CardSsr,
    CardUr,
}

impl Frame {
    const fn name(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Plain => "panel_plain",
            Self::Tooltip => "tooltip",
            Self::Button => "button",
            Self::ButtonOver => "button_over",
            Self::ButtonDown => "button_down",
            Self::ButtonOff => "button_off",
            Self::Gold => "gold",
            Self::GoldOver => "gold_over",
            Self::GoldDown => "gold_down",
            Self::Slot => "slot",
            Self::SlotReady => "slot_ready",
            Self::Round => "round",
            Self::RoundReady => "round_ready",
            Self::SlotBack => "slot_back",
            Self::RoundBack => "round_back",
            Self::Stick => "stick",
            Self::Knob => "knob",
            Self::Bar => "bar_frame",
            Self::BarFill => "bar_fill",
            Self::Ribbon => "ribbon",
            Self::Divider => "divider",
            Self::CardR => "card_r",
            Self::CardSr => "card_sr",
            Self::CardSsr => "card_ssr",
            Self::CardUr => "card_ur",
        }
    }

    pub const fn card(rarity: Rarity) -> Self {
        match rarity {
            Rarity::R => Self::CardR,
            Rarity::Sr => Self::CardSr,
            Rarity::Ssr => Self::CardSsr,
            Rarity::Ur => Self::CardUr,
        }
    }

    const fn is_card(self) -> bool {
        matches!(
            self,
            Self::CardR | Self::CardSr | Self::CardSsr | Self::CardUr
        )
    }

    fn piece(self) -> &'static Piece {
        &PIECES[self.name()]
    }

    /// The padding of a plate: its painted edge, and so much air between that and what lies on it,
    /// more where the cut corners need it.
    pub fn room(self, across: f32, down: f32) -> UiRect {
        let (edge, corner) = (self.piece().edge * SHEET, self.piece().corner * SHEET);
        UiRect::axes(px(edge + across), px(edge + down.max(corner - across)))
    }
}

/// A piece of the sheet, measured in its pixels.
#[derive(serde::Deserialize)]
#[serde(from = "[f32; 7]")]
struct Piece {
    rect: Rect,
    /// keeps its shape however large the node is
    border: f32,
    /// how far the painted edge reaches inwards
    edge: f32,
    /// how much of each corner inside the edge it cuts off
    corner: f32,
}

impl From<[f32; 7]> for Piece {
    fn from([x, y, wide, high, border, edge, corner]: [f32; 7]) -> Self {
        Self {
            rect: Rect::new(x, y, x + wide, y + high),
            border,
            edge,
            corner,
        }
    }
}

static PIECES: LazyLock<HashMap<String, Piece>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../assets/ui/kit.json")).expect("assets/ui/kit.json")
});

/// The sheet is drawn at twice its size on screen.
const SHEET: f32 = 0.5;

/// Something to press, and what it looks like. A slot or a ring shows it on its [`Rim`].
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
#[require(Button, Tap, UiTransform)]
pub enum Press {
    Plain,
    Gold,
    Slot,
    Round,
}

impl Press {
    fn frame(self, over: bool, down: bool, asleep: bool) -> Frame {
        match self {
            Self::Plain | Self::Gold if asleep => Frame::ButtonOff,
            Self::Plain if down => Frame::ButtonDown,
            Self::Plain if over => Frame::ButtonOver,
            Self::Plain => Frame::Button,
            Self::Gold if down => Frame::GoldDown,
            Self::Gold if over => Frame::GoldOver,
            Self::Gold => Frame::Gold,
            Self::Slot if (over || down) && !asleep => Frame::SlotReady,
            Self::Slot => Frame::Slot,
            Self::Round if (over || down) && !asleep => Frame::RoundReady,
            Self::Round => Frame::Round,
        }
    }
}

/// True for the one frame in which the press was completed: the pointer went up where it went down,
/// without having dragged and without having called up the card of words.
#[derive(Component, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tap(pub bool);

/// Cannot be pressed now.
#[derive(Component)]
pub struct Asleep;

/// The bronze edge over a picture; shines while `ready`.
#[derive(Component, Default)]
pub struct Rim {
    pub ready: bool,
}

/// A painted picture by its name in `assets/ui/tiles.json`.
#[derive(Component, Clone, PartialEq, Eq, Debug)]
#[require(ImageNode)]
pub struct Icon(pub Cow<'static, str>);

/// What the card of words says while the pointer rests on this, or a finger stays on it.
#[derive(Component, Clone, PartialEq, Eq, Debug, Default)]
pub struct Hint {
    pub title: String,
    pub text: String,
}

impl Hint {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
        }
    }
}

/// Gives the rim of the picture the colour of its rarity.
#[derive(Component, Clone, Copy)]
pub struct Worth(pub Rarity);

/// Chosen among its like: its edge shines.
#[derive(Component)]
pub struct Lit;

/// Leaves the page: B on a controller presses it.
#[derive(Component)]
pub struct Back;

/// Not his yet: the picture lies under a shade.
#[derive(Component)]
pub struct Shaded;

/// A card on the table: it rises under the pointer or while it is `up`, and the others stand back.
#[derive(Component, Default)]
#[require(Button, Tap, UiTransform)]
pub struct Raise {
    pub up: bool,
}

/// A painting that fills its node whatever the shape of that is; the spot `focus` (0..1 from the
/// upper left) stays in view. With `drift` it moves slowly, by that part of its size.
#[derive(Component, Clone, Copy)]
#[require(ImageNode)]
pub struct Cover {
    pub focus: Vec2,
    pub drift: f32,
}

/// One line of a table: what is counted, how much it is if it is anything yet, how much it becomes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fact {
    pub name: &'static str,
    pub now: Option<String>,
    pub then: String,
}

impl Fact {
    pub fn changes(&self) -> bool {
        self.now.as_ref().is_some_and(|now| *now != self.then)
    }
}

/// Its content is higher than itself: the wheel, a finger and a stick move it. The node needs
/// `overflow: Overflow::scroll_y()`.
#[derive(Component, Default)]
#[require(ScrollPosition, super::controller_input::ControllerDetailScroll)]
pub struct Scroll {
    /// logical pixels a second while it glides on after a finger has let go
    speed: f32,
}

/// A shade over the edge of a scrolled page, while something lies beyond it.
#[derive(Component)]
enum Beyond {
    Above,
    Below,
}

/// A number that swells for a moment whenever it changes.
#[derive(Component, Default)]
pub struct Beat(f32);

/// A bar; what it loses stays pale for a moment.
#[derive(Component)]
pub struct Gauge {
    pub value: f32,
    pub colour: Color,
    pale: f32,
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Fill {
    Pale,
    Full,
}

/// A shade that turns away from a picture as the wait passes: 1 covers it, 0 is gone.
#[derive(Component, Default)]
pub struct Wait(pub f32);

/// Rises into its place when it appears, after `wait` seconds.
#[derive(Component)]
pub struct Arrive {
    wait: f32,
    age: f32,
}

impl Arrive {
    pub fn after(wait: f32) -> Self {
        Self { wait, age: 0.0 }
    }
}

pub fn words(text: impl Into<String>, size: f32, colour: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(colour),
        Pickable::IGNORE,
    )
}

pub fn title(text: impl Into<String>, size: f32, colour: Color) -> impl Bundle {
    (Title, words(text, size, colour))
}

/// For words that lie on the battlefield without a plate.
pub fn lifted() -> TextShadow {
    TextShadow {
        offset: Vec2::splat(1.5),
        color: Color::srgba(0.0, 0.01, 0.03, 0.9),
    }
}

pub fn filled() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// A node held by the edges of the one around it.
pub fn at(left: Val, right: Val, top: Val, bottom: Val) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left,
        right,
        top,
        bottom,
        ..default()
    }
}

pub fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}

pub fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    }
}

/// A whole number. A large one is written in groups of three figures.
pub fn whole(amount: f32) -> String {
    let figures = format!("{amount:.0}");
    let long = figures.len() > 4;
    let mut written = String::with_capacity(figures.len() + 3);
    for (i, figure) in figures.chars().enumerate() {
        if long && i > 0 && (figures.len() - i).is_multiple_of(3) {
            written.push(',');
        }
        written.push(figure);
    }
    written
}

/// Explains something in running words; every number stands out.
pub fn prose(parent: &mut ChildSpawnerCommands, text: &str, size: f32, colour: Color) -> Entity {
    parent
        .spawn((words("", size, colour), TextLayout::default()))
        .with_children(|line| {
            for (part, number) in numbers_apart(&held(text)) {
                line.spawn((
                    TextSpan::new(part),
                    TextFont {
                        font_size: FontSize::Px(size),
                        ..default()
                    },
                    TextColor(if number { GOLD } else { colour }),
                ));
            }
        })
        .id()
}

/// A table under a fine line: what each number is, and what it changes to.
pub fn facts(parent: &mut ChildSpawnerCommands, facts: &[Fact], size: f32) {
    if facts.is_empty() {
        return;
    }
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::top(px(6)),
                border: UiRect::top(px(1)),
                flex_shrink: 0.0,
                ..column(1.0)
            },
            BorderColor::all(LINE),
            Pickable::IGNORE,
        ))
        .with_children(|table| {
            for fact in facts {
                table
                    .spawn(Node {
                        width: percent(100),
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: px(8),
                        ..default()
                    })
                    .with_children(|line| {
                        line.spawn(words(fact.name, size, SOFT));
                        worth(line, fact, size);
                    });
            }
        });
}

/// The same side by side, where height is scarce.
pub fn facts_aside(parent: &mut ChildSpawnerCommands, facts: &[Fact], size: f32) {
    if facts.is_empty() {
        return;
    }
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::top(px(5)),
                border: UiRect::top(px(1)),
                flex_wrap: FlexWrap::Wrap,
                flex_shrink: 0.0,
                column_gap: px(18),
                ..default()
            },
            BorderColor::all(LINE),
            Pickable::IGNORE,
        ))
        .with_children(|table| {
            for fact in facts {
                table.spawn(row(6.0)).with_children(|line| {
                    line.spawn(words(fact.name, size, SOFT));
                    worth(line, fact, size);
                });
            }
        });
}

/// The number itself, and what it was before.
fn worth(line: &mut ChildSpawnerCommands, fact: &Fact, size: f32) {
    let changes = fact.changes();
    line.spawn(Node {
        // the name gives way first
        flex_shrink: if changes { 0.0 } else { 1.0 },
        ..row(5.0)
    })
    .with_children(|value| match fact.now.as_ref().filter(|_| changes) {
        Some(now) => {
            value.spawn(words(format!("{now} →"), size, SOFT));
            value.spawn(words(fact.then.clone(), size, GOLD));
        }
        None => {
            value.spawn(words(fact.then.clone(), size, PAPER));
        }
    });
}

/// The number key that takes a card, on its lower edge.
pub fn number_key(card: &mut ChildSpawnerCommands, number: usize) {
    card.spawn((
        Frame::RoundBack,
        Node {
            width: px(26),
            height: px(26),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..at(percent(50), auto(), auto(), px(-10))
        },
        UiTransform::from_translation(Val2::percent(-50.0, 0.0)),
        Pickable::IGNORE,
    ))
    .with_child(title(number.to_string(), 15.0, SOFT));
}

/// The keys that take the first things of a row.
pub const NUMBERS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// The place of the number key that went down.
pub fn number_pressed(keys: &ButtonInput<KeyCode>) -> Option<usize> {
    NUMBERS.iter().position(|key| keys.just_pressed(*key))
}

/// A space at which no line ends. At U+00A0 the engine ends one all the same, where that is the first
/// sign without room. Our faces draw it like any other space (tools/ui/font.py).
pub const TIE: char = '\u{202f}';

/// Holds a sentence together where a line would end badly: between a number and a short word that says
/// what it counts, and before the last short word or the last signs, which would have a line for
/// themselves. A Chinese line may end anywhere, but not within a name in brackets or a short clause.
fn held(text: &str) -> String {
    const JOINER: char = '\u{2060}';
    /// letters of a short word, with the stop behind it
    const WORD: usize = 7;
    /// signs of a Chinese sentence that share its last line
    const TAIL: usize = 5;
    /// how wide a short clause is, in signs; every card has room for it
    const CLAUSE: f32 = 8.0;
    let chinese = |letter: char| letter > '\u{2e7f}';
    let width = |letter: &char| if chinese(*letter) { 1.0 } else { 0.5 };
    let paragraph = |text: &str| {
        let letters: Vec<char> = text.chars().collect();
        let last = letters.iter().rposition(|letter| *letter == ' ');
        let tail = letters.len().saturating_sub(TAIL);
        let mut whole = Vec::with_capacity(letters.len());
        for clause in letters.split_inclusive(|letter| "，。；：！？".contains(*letter)) {
            let short = clause.iter().any(|letter| chinese(*letter))
                && clause.iter().map(width).sum::<f32>() <= CLAUSE;
            let mut name = false;
            for (i, letter) in clause.iter().enumerate() {
                whole.push(i > 0 && (short || name));
                name = *letter == '「' || name && *letter != '」';
            }
        }
        let mut held = String::with_capacity(text.len());
        for (i, &letter) in letters.iter().enumerate() {
            let before = i.checked_sub(1).map_or(' ', |i| letters[i]);
            if letter == ' ' {
                let word = letters[i + 1..]
                    .iter()
                    .take_while(|letter| !letter.is_whitespace() && !chinese(**letter));
                let counted = before.is_ascii_digit() || before == '%';
                let together = word.count() <= WORD && (counted || last == Some(i));
                held.push(if whole[i] || together { TIE } else { letter });
                continue;
            }
            let joined = whole[i] || i > tail;
            if joined && before != ' ' && (chinese(before) || chinese(letter)) {
                held.push(JOINER);
            }
            held.push(letter);
        }
        held
    };
    let paragraphs: Vec<_> = text.split('\n').map(paragraph).collect();
    paragraphs.join("\n")
}

/// Splits a text into numbers with their signs and units, and what stands between them.
fn numbers_apart(text: &str) -> Vec<(String, bool)> {
    let mut parts: Vec<(String, bool)> = Vec::new();
    let characters: Vec<char> = text.chars().collect();
    let digit = |i: usize| characters.get(i).is_some_and(char::is_ascii_digit);
    let mut i = 0;
    while i < characters.len() {
        let sign = matches!(characters[i], '+' | '-' | '−' | '×') && digit(i + 1);
        let from = i;
        if sign || digit(i) {
            i += 1;
            while digit(i) || (matches!(characters.get(i), Some('.' | ',')) && digit(i + 1)) {
                i += 1;
            }
            if matches!(characters.get(i), Some('%' | '×')) {
                i += 1;
            }
            parts.push((characters[from..i].iter().collect(), true));
        } else {
            i += 1;
            match parts.last_mut() {
                Some((part, false)) => part.push(characters[from]),
                _ => parts.push((characters[from].to_string(), false)),
            }
        }
    }
    parts
}

/// A number in the lower right corner of a tile of `size`.
pub fn corner_number(number: u8, size: f32) -> impl Bundle {
    (
        title(number.to_string(), size * 0.34, GOLD),
        lifted(),
        at(auto(), px(size * 0.13), auto(), px(size * 0.06)),
    )
}

/// A painted picture in a bronze slot of `size`; `extra` says what it is.
pub fn tile(
    parent: &mut ChildSpawnerCommands,
    size: f32,
    icon: impl Into<Cow<'static, str>>,
    extra: impl Bundle,
) -> Entity {
    framed(parent, size, icon.into(), false, extra)
}

/// The same in a ring.
pub fn medal(
    parent: &mut ChildSpawnerCommands,
    size: f32,
    icon: impl Into<Cow<'static, str>>,
    extra: impl Bundle,
) -> Entity {
    framed(parent, size, icon.into(), true, extra)
}

fn framed(
    parent: &mut ChildSpawnerCommands,
    size: f32,
    icon: Cow<'static, str>,
    round: bool,
    extra: impl Bundle,
) -> Entity {
    // parts of the slot, so that it can be made larger or smaller afterwards
    let picture = || Node {
        position_type: PositionType::Absolute,
        left: percent(7.5),
        top: percent(7.5),
        width: percent(85),
        height: percent(85),
        border_radius: if round {
            BorderRadius::MAX
        } else {
            BorderRadius::all(percent(10.5))
        },
        ..default()
    };
    parent
        .spawn((
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                ..default()
            },
            extra,
        ))
        .with_children(|tile| {
            tile.spawn((
                if round {
                    Frame::RoundBack
                } else {
                    Frame::SlotBack
                },
                filled(),
                Pickable::IGNORE,
            ));
            if !icon.is_empty() {
                tile.spawn((Icon(icon), picture(), Pickable::IGNORE));
            }
            tile.spawn((Wait::default(), picture(), Pickable::IGNORE));
            tile.spawn((
                Rim::default(),
                if round { Frame::Round } else { Frame::Slot },
                filled(),
                Pickable::IGNORE,
            ));
        })
        .id()
}

/// A bar in its bronze frame.
pub fn gauge(
    parent: &mut ChildSpawnerCommands,
    size: Vec2,
    colour: Color,
    extra: impl Bundle,
) -> Entity {
    let fill = |fill: Fill, color: Color| {
        (
            fill,
            Frame::BarFill,
            ImageNode { color, ..default() },
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                height: percent(100),
                ..default()
            },
            Pickable::IGNORE,
        )
    };
    parent
        .spawn((
            Frame::Bar,
            Gauge {
                value: 1.0,
                colour,
                pale: 1.0,
            },
            Node {
                width: px(size.x),
                height: px(size.y),
                border: UiRect::all(px((size.y * 0.24).clamp(3.0, 5.0))),
                flex_shrink: 0.0,
                ..default()
            },
            extra,
        ))
        .with_children(|bar| {
            bar.spawn(fill(Fill::Pale, Color::srgb(1.0, 0.93, 0.78)));
            bar.spawn(fill(Fill::Full, colour));
        })
        .id()
}

/// A button with a word on it, a picture before the word if `icon` names one. It is as high as a
/// finger needs unless `node` says otherwise.
pub fn button(
    parent: &mut ChildSpawnerCommands,
    press: Press,
    label: impl Into<String>,
    icon: Option<&'static str>,
    node: Node,
    extra: impl Bundle,
) -> Entity {
    let label = label.into();
    parent
        .spawn((
            press,
            press.frame(false, false, false),
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(8),
                min_height: match node.min_height {
                    Val::Auto => px(46),
                    given => given,
                },
                padding: if node.padding == UiRect::ZERO {
                    UiRect::axes(px(18), px(8))
                } else {
                    node.padding
                },
                flex_shrink: 0.0,
                ..node
            },
            extra,
        ))
        .with_children(|button| {
            if let Some(icon) = icon {
                button.spawn((
                    Icon(icon.into()),
                    Node {
                        width: px(26),
                        height: px(26),
                        border_radius: BorderRadius::all(px(4)),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            }
            if !label.is_empty() {
                button.spawn(title(
                    label,
                    // the buttons of a phone on its side are low
                    if matches!(node.min_height, Val::Px(high) if high < 44.0) {
                        16.0
                    } else {
                        18.0
                    },
                    if press == Press::Gold {
                        Color::srgb(1.0, 0.96, 0.86)
                    } else {
                        PAPER
                    },
                ));
            }
        })
        .id()
}

/// A page over the whole window. The HUD steps aside for it.
#[derive(Component)]
pub struct Veil;

/// The whole window, darkened, with whatever is spawned into it in the middle.
pub fn veil(z: i32) -> impl Bundle {
    (
        Veil,
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_direction: FlexDirection::Column,
            ..filled()
        },
        BackgroundColor(NIGHT),
        FocusPolicy::Block,
        GlobalZIndex(z),
        super::controller_input::ControllerScope(z),
    )
}

/// On an upright phone the field ends above the place of the controls, which make way for a page: down
/// there it lies on plain night.
fn dusk(mut commands: Commands, shape: Res<Shape>, veils: Query<(Entity, Ref<Veil>)>) {
    for (veil, new) in &veils {
        if !new.is_added() && !shape.is_changed() {
            continue;
        }
        let mut veil = commands.entity(veil);
        if *shape == Shape::Tall {
            veil.insert(BackgroundGradient::from(LinearGradient::to_bottom(vec![
                ColorStop::percent(NIGHT.with_alpha(0.0), 36.0),
                ColorStop::percent(NIGHT.with_alpha(1.0), 58.0),
            ])));
        } else {
            veil.remove::<BackgroundGradient>();
        }
    }
}

#[derive(Resource)]
struct Sheets {
    frames: Handle<Image>,
    tiles: Handle<Image>,
    places: HashMap<String, Rect>,
}

/// Where each painted picture lies: in rows of sixteen, as `tools/ui/tiles.py` packs them.
fn places() -> HashMap<String, Rect> {
    const SIDE: f32 = 192.0;
    const EDGE: f32 = 4.0;
    let names: Vec<String> = serde_json::from_str(include_str!("../../assets/ui/tiles.json"))
        .expect("assets/ui/tiles.json");
    names
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let at = uvec2(i as u32 % 16, i as u32 / 16).as_vec2() * (SIDE + 2.0 * EDGE) + EDGE;
            (name, Rect::from_corners(at, at + SIDE))
        })
        .collect()
}

impl FromWorld for Sheets {
    fn from_world(world: &mut World) -> Self {
        let assets = world.resource::<AssetServer>();
        let sheets = Self {
            frames: assets.load("ui/kit.webp"),
            tiles: assets.load("ui/tiles.mips.webp"),
            places: places(),
        };
        let files = [&sheets.frames, &sheets.tiles].map(|sheet| sheet.clone().untyped());
        world
            .get_resource_or_init::<Needed>()
            .0
            .insert("interface", files.into());
        sheets
    }
}

/// Presses are counted (`PreUpdate`).
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Taps;

/// Nodes get their look (`PostUpdate`); whatever says what they show comes before.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Look;

pub fn plugin(app: &mut App) {
    app.init_resource::<Shape>()
        .init_resource::<Sheets>()
        .init_resource::<Fingers>()
        .init_resource::<Pressing>()
        .add_systems(Startup, |mut commands: Commands| {
            // a node of its own says how wide the card may be: only so its lines are broken before
            // its height is measured
            commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        align_items: AlignItems::FlexStart,
                        max_width: percent(94),
                        ..default()
                    },
                    CardRoom,
                    Pickable::IGNORE,
                ))
                .with_child((
                    Card::default(),
                    Name::new("Card of words"),
                    Frame::Tooltip,
                    Node {
                        padding: Frame::Tooltip.room(11.0, 8.0),
                        ..column(5.0)
                    },
                    Visibility::Hidden,
                    GlobalZIndex(2000),
                    Pickable::IGNORE,
                ));
        })
        .add_systems(
            PreUpdate,
            (
                fit,
                broaden.run_if(resource_changed::<Shape>),
                fingers,
                taps,
            )
                .chain()
                .in_set(Taps)
                .after(UiSystems::Focus)
                .after(ControllerInputSet),
        )
        .add_systems(
            PostUpdate,
            (
                (
                    (wear, give, tint, stand).chain(),
                    fill,
                    turn.after(stand),
                    (arrive, beat),
                    raise,
                    (scroll, edges).chain(),
                    (hang, cover),
                    (explain, hand, dusk),
                )
                    .in_set(Look)
                    .before(UiSystems::Content),
                dress.after(UiSystems::Layout),
                room.after(UiSystems::PostLayout),
            ),
        );
}

/// A node is rounded to whole pixels after its text was measured. Where that takes the last pixel from
/// a line, the text breaks once more than there is room for: it gets the room.
fn room(
    mut texts: Query<
        (&bevy::text::TextLayoutInfo, &ComputedNode, &mut Node),
        (With<Text>, Changed<bevy::text::TextLayoutInfo>),
    >,
) {
    for (text, node, mut lies) in &mut texts {
        if text.size.y > node.size.y * node.inverse_scale_factor + 2.0 {
            lies.min_height = px(text.size.y.ceil());
        }
    }
}

fn fit(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut shape: ResMut<Shape>,
    mut scale: ResMut<UiScale>,
) {
    if let Ok(window) = windows.single() {
        shape.set_if_neq(Shape::of(window.size()));
        let wanted = Shape::scale(window.size());
        if scale.0 != wanted {
            scale.0 = wanted;
        }
    }
}

/// How wide the card of words may be. A phone has little height to spare around a thumb: there the
/// lines are longer and fewer.
#[derive(Component)]
struct CardRoom;

fn broaden(shape: Res<Shape>, mut rooms: Query<&mut Node, With<CardRoom>>) {
    for mut room in &mut rooms {
        room.width = px(shape.pick(320, 400, 366));
    }
}

/// What every finger on the glass came down on, the topmost thing first.
#[derive(Resource, Default)]
struct Fingers(Vec<(u64, Entity)>);

/// The engine follows one finger only, and while a thumb steers that may be the wrong one. Here
/// every finger presses what it came down on, for as long as it stays.
#[expect(clippy::type_complexity, reason = "a query is its type")]
fn fingers(
    touches: Option<Res<Touches>>,
    stack: Option<Res<UiStack>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut fingers: ResMut<Fingers>,
    mut nodes: Query<(
        Entity,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        &FocusPolicy,
        Option<&mut Interaction>,
    )>,
    clips: Query<(&ComputedNode, &UiGlobalTransform, &Node)>,
    parents: Query<&ChildOf, Without<OverrideClip>>,
) {
    let (Some(touches), Some(stack), Ok(window)) = (touches, stack, windows.single()) else {
        return;
    };
    let touched = touches.iter().next().is_some() || touches.any_just_pressed();
    if !touched && fingers.0.is_empty() {
        return;
    }
    fingers
        .0
        .retain(|(finger, _)| touches.get_pressed(*finger).is_some());
    for touch in touches.iter_just_pressed() {
        let at = touch.position() * window.scale_factor();
        for entity in stack.uinodes.iter().rev() {
            let Ok((_, node, place, seen, policy, interaction)) = nodes.get(*entity) else {
                continue;
            };
            if !seen.get()
                || !node.contains_point(*place, at)
                || !clip_check_recursive(at, *entity, &clips, &parents)
            {
                continue;
            }
            if interaction.is_some() {
                fingers.0.push((touch.id(), *entity));
            }
            if *policy == FocusPolicy::Block {
                break;
            }
        }
    }
    for (entity, .., interaction) in &mut nodes {
        if let Some(mut interaction) = interaction {
            interaction.set_if_neq(if fingers.0.iter().any(|(_, on)| *on == entity) {
                Interaction::Pressed
            } else {
                Interaction::None
            });
        }
    }
}

/// The press that is going on.
#[derive(Resource, Default)]
struct Pressing {
    going: bool,
    /// none: the mouse or a controller
    finger: Option<u64>,
    /// what is pressed when it ends here
    on: Option<Entity>,
    /// what it is asked about when it stays
    asks: Option<Entity>,
    start: Vec2,
    at: Vec2,
    seconds: f32,
    dragged: bool,
}

/// How long a finger stays on something before the card of words opens.
const LINGER: f32 = 0.38;
/// How far a pointer may slip, in logical pixels, and still have pressed.
const SLIP: f32 = 14.0;

impl Pressing {
    /// What a finger rests on to read about it.
    fn asked(&self, scheme: &ControlScheme) -> Option<Entity> {
        self.asks
            .filter(|_| scheme.touch() && !self.dragged && self.seconds >= LINGER)
    }
}

#[expect(clippy::type_complexity, reason = "a query is its type")]
fn taps(
    scheme: Res<ControlScheme>,
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    touches: Option<Res<Touches>>,
    fingers: Res<Fingers>,
    mut press: ResMut<Pressing>,
    mut nodes: Query<(
        Entity,
        &Interaction,
        Option<&mut Tap>,
        Has<Asleep>,
        Has<Hint>,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
) {
    for (_, _, tap, ..) in &mut nodes {
        if let Some(mut tap) = tap {
            tap.set_if_neq(Tap(false));
        }
    }
    let window = windows.single().ok();
    let point = |finger: Option<u64>| match finger {
        Some(finger) => touches
            .as_ref()
            .and_then(|touches| {
                let gone = || touches.get_released(finger);
                touches.get_pressed(finger).or_else(gone)
            })
            .map(|touch| touch.position()),
        None => window.and_then(Window::cursor_position),
    };
    if !press.going {
        let mut down: Vec<_> = nodes
            .iter()
            .filter(|(_, interaction, ..)| **interaction == Interaction::Pressed)
            .map(|(entity, _, tap, _, hint, ..)| (entity, tap.is_some(), hint))
            .collect();
        if down.is_empty() {
            return;
        }
        // the topmost first
        down.sort_by_key(|(entity, ..)| fingers.0.iter().position(|(_, on)| on == entity));
        let finger = fingers.0.first().map(|(finger, _)| *finger);
        let start = point(finger).unwrap_or_default();
        *press = Pressing {
            going: true,
            finger,
            on: down.iter().find(|(_, tap, _)| *tap).map(|down| down.0),
            asks: down.iter().find(|(.., hint)| *hint).map(|down| down.0),
            start,
            at: start,
            ..default()
        };
        return;
    }
    let canceled = |finger| {
        touches
            .as_ref()
            .is_some_and(|touches| touches.just_canceled(finger))
    };
    if press.finger.is_some_and(canceled) {
        *press = default();
        return;
    }
    press.seconds += time.delta_secs();
    if let Some(at) = point(press.finger) {
        press.at = at;
        press.dragged |= at.distance(press.start) > SLIP;
    }
    let held = |entity: Option<Entity>| {
        entity
            .and_then(|entity| nodes.get(entity).ok())
            .is_some_and(|(_, interaction, ..)| *interaction == Interaction::Pressed)
    };
    if held(press.on) || held(press.asks) {
        return;
    }
    let ended = std::mem::take(&mut *press);
    let Some((_, _, Some(mut tap), asleep, _, node, place)) =
        ended.on.and_then(|on| nodes.get_mut(on).ok())
    else {
        return;
    };
    let scale = window.map_or(1.0, Window::scale_factor);
    let inside = scheme.controller() || node.contains_point(*place, ended.at * scale);
    tap.0 = inside && !asleep && !ended.dragged && ended.asked(&scheme).is_none();
}

/// The pointer is a hand over whatever can be pressed.
fn hand(
    mut commands: Commands,
    windows: Query<(Entity, Option<&CursorIcon>), With<PrimaryWindow>>,
    buttons: Query<&Interaction, (With<Tap>, Without<Asleep>)>,
) {
    let Ok((window, icon)) = windows.single() else {
        return;
    };
    let over = buttons.iter().any(|over| *over != Interaction::None);
    let wanted = CursorIcon::System(if over {
        SystemCursorIcon::Pointer
    } else {
        SystemCursorIcon::Default
    });
    if icon != Some(&wanted) {
        commands.entity(window).insert(wanted);
    }
}

fn wear(
    mut buttons: Query<
        (
            &Press,
            &Interaction,
            Has<Asleep>,
            Has<ControllerFocused>,
            Has<Lit>,
            Option<&Children>,
            Option<&mut Frame>,
        ),
        Without<Rim>,
    >,
    mut rims: Query<(&Rim, &mut Frame)>,
) {
    for (press, interaction, asleep, focused, lit, children, frame) in &mut buttons {
        let over = focused || lit || *interaction == Interaction::Hovered;
        let down = *interaction == Interaction::Pressed;
        let look = press.frame(over, down, asleep);
        if let Some(mut frame) = frame {
            frame.set_if_neq(look);
            continue;
        }
        for child in children.into_iter().flatten() {
            if let Ok((rim, mut frame)) = rims.get_mut(*child) {
                frame.set_if_neq(press.frame(over || rim.ready, down, asleep && !rim.ready));
            }
        }
    }
}

/// A button gives way under the finger.
fn give(
    time: Res<Time<Real>>,
    mut buttons: Query<
        (&Interaction, Has<Asleep>, &mut UiTransform),
        (With<Press>, Without<Arrive>),
    >,
) {
    let part = 1.0 - (-28.0 * time.delta_secs()).exp();
    for (interaction, asleep, mut transform) in &mut buttons {
        let to = match interaction {
            Interaction::Pressed if !asleep => 0.955,
            Interaction::Hovered if !asleep => 1.015,
            _ => 1.0,
        };
        let now = transform.scale.x;
        if now != to {
            let next = now.lerp(to, part);
            transform.scale = Vec2::splat(if (next - to).abs() < 0.001 { to } else { next });
        }
    }
}

#[expect(clippy::type_complexity, reason = "a query is its type")]
fn raise(
    time: Res<Time<Real>>,
    scheme: Res<ControlScheme>,
    mut cards: Query<
        (
            &Raise,
            &Interaction,
            Has<ControllerFocused>,
            Has<Asleep>,
            &mut UiTransform,
            &mut ImageNode,
        ),
        Without<Arrive>,
    >,
) {
    let up = |card: &Raise, interaction: &Interaction, focused: bool, asleep: bool| {
        !asleep && (card.up || focused || (!scheme.touch() && *interaction != Interaction::None))
    };
    let any = cards
        .iter()
        .any(|(card, interaction, focused, asleep, ..)| up(card, interaction, focused, asleep));
    let part = 1.0 - (-14.0 * time.delta_secs()).exp();
    for (card, interaction, focused, asleep, mut transform, mut image) in &mut cards {
        let (height, bright) = match (up(card, interaction, focused, asleep), any) {
            _ if asleep => (0.0, 0.45),
            (true, _) => (-10.0, 1.0),
            (false, true) => (0.0, 0.7),
            (false, false) => (0.0, 0.92),
        };
        let now = match transform.translation.y {
            Val::Px(y) => y,
            _ => 0.0,
        };
        let next = now.lerp(height, part);
        if (next - now).abs() > 0.01 {
            transform.translation = Val2::px(0.0, next);
        }
        let shade = image.color.to_linear().red;
        let next = shade.lerp(Color::srgb(bright, bright, bright).to_linear().red, part);
        if (next - shade).abs() > 0.001 {
            image.color = LinearRgba::rgb(next, next, next).into();
        }
    }
}

fn tint(
    worth: Query<(&Worth, &Children), Added<Worth>>,
    mut rims: Query<&mut ImageNode, With<Rim>>,
) {
    for (worth, children) in &worth {
        for child in children {
            if let Ok(mut rim) = rims.get_mut(*child) {
                rim.color = match worth.0 {
                    Rarity::R => Color::srgb(0.72, 0.86, 1.0),
                    Rarity::Sr => Color::srgb(0.86, 0.72, 1.0),
                    Rarity::Ssr => Color::srgb(1.0, 0.93, 0.7),
                    Rarity::Ur => Color::srgb(1.0, 0.66, 0.7),
                };
            }
        }
    }
}

fn stand(
    lit: Query<&Children, (Added<Lit>, Without<Press>)>,
    shaded: Query<&Children, Added<Shaded>>,
    mut rims: Query<&mut Frame, With<Rim>>,
    mut waits: Query<&mut Wait>,
) {
    for child in lit.iter().flatten() {
        if let Ok(mut frame) = rims.get_mut(*child) {
            *frame = match *frame {
                Frame::Round => Frame::RoundReady,
                _ => Frame::SlotReady,
            };
        }
    }
    for child in shaded.iter().flatten() {
        if let Ok(mut wait) = waits.get_mut(*child) {
            wait.0 = 1.0;
        }
    }
}

fn scroll(
    time: Res<Time<Real>>,
    size: Res<UiScale>,
    windows: Query<&Window, With<PrimaryWindow>>,
    touches: Option<Res<Touches>>,
    mut wheel: MessageReader<MouseWheel>,
    mut pages: Query<(
        &mut Scroll,
        &mut ScrollPosition,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
) {
    /// logical pixels of one notch of the wheel
    const NOTCH: f32 = 56.0;
    let dt = time.delta_secs().max(0.0001);
    let turned: f32 = wheel
        .read()
        .map(|wheel| match wheel.unit {
            MouseScrollUnit::Line => -wheel.y * NOTCH,
            MouseScrollUnit::Pixel => -wheel.y,
        })
        .sum();
    let window = windows.single().ok();
    let scale = window.map_or(1.0, Window::scale_factor);
    let finger = touches.as_ref().and_then(|touches| touches.iter().next());
    let point = finger
        .map(|finger| finger.position())
        .or_else(|| window.and_then(Window::cursor_position));
    for (mut scroll, mut position, node, transform, seen) in &mut pages {
        if !seen.get() {
            continue;
        }
        let over = point.is_some_and(|point| node.contains_point(*transform, point * scale));
        let most = ((node.content_size.y - node.size.y) * node.inverse_scale_factor).max(0.0);
        let by = match finger {
            Some(finger) if over => {
                let by = -finger.delta().y / size.0;
                scroll.speed = scroll.speed.lerp(by / dt, 0.4);
                by
            }
            _ => {
                let glide = scroll.speed * dt;
                scroll.speed *= (-5.0 * dt).exp();
                glide + if over { turned } else { 0.0 }
            }
        };
        let to = (position.y + by).clamp(0.0, most);
        if to != position.y {
            position.y = to;
        } else if by.abs() > 0.5 {
            // at the end
            scroll.speed = 0.0;
        }
    }
}

/// A page that goes on beyond its edge fades out there.
fn edges(
    mut commands: Commands,
    new: Query<Entity, Added<Scroll>>,
    pages: Query<(&ComputedNode, &ScrollPosition)>,
    mut edges: Query<(&Beyond, &ChildOf, &mut Visibility)>,
) {
    /// of the plates such pages lie on
    const GROUND: Color = Color::srgb(0.095, 0.112, 0.15);
    let clear = GROUND.with_alpha(0.0);
    for page in &new {
        commands.entity(page).with_children(|page| {
            for (edge, top, bottom, shades) in [
                (Beyond::Above, px(0), auto(), [GROUND, clear]),
                (Beyond::Below, auto(), px(0), [clear, GROUND]),
            ] {
                page.spawn((
                    edge,
                    Node {
                        height: px(34),
                        ..at(px(0), px(0), top, bottom)
                    },
                    BackgroundGradient::from(LinearGradient::to_bottom(
                        shades.map(ColorStop::auto).to_vec(),
                    )),
                    IgnoreScroll(BVec2::TRUE),
                    ZIndex(1),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ));
            }
        });
    }
    for (edge, page, mut visibility) in &mut edges {
        let Ok((node, position)) = pages.get(page.parent()) else {
            continue;
        };
        let most = (node.content_size.y - node.size.y) * node.inverse_scale_factor;
        let more = match edge {
            Beyond::Above => position.y,
            Beyond::Below => most - position.y,
        };
        visibility.set_if_neq(if more > 2.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

fn dress(sheets: Res<Sheets>, mut frames: Query<(&Frame, &mut ImageNode), Changed<Frame>>) {
    for (frame, mut image) in &mut frames {
        let piece = frame.piece();
        image.image = sheets.frames.clone();
        image.rect = Some(piece.rect);
        image.visual_box = VisualBox::BorderBox;
        image.image_mode = if piece.border == 0.0 {
            NodeImageMode::Stretch
        } else {
            // the engine measures borders in the pixels of the layout, whatever the screen has
            NodeImageMode::Sliced(TextureSlicer {
                border: BorderRect::all(piece.border),
                max_corner_scale: SHEET,
                ..default()
            })
        };
    }
}

fn cover(
    time: Res<Time<Real>>,
    images: Res<Assets<Image>>,
    mut covers: Query<(&Cover, &ComputedNode, &mut ImageNode)>,
) {
    let turn = time.elapsed_secs() * TAU;
    let sway = Vec2::new((turn / 47.0).sin(), (turn / 61.0).cos());
    for (cover, node, mut image) in &mut covers {
        let Some(whole) = images.get(&image.image).map(Image::size_f32) else {
            continue;
        };
        if node.size.min_element() < 1.0 {
            continue;
        }
        let part = node.size * (whole / node.size).min_element() * (1.0 - cover.drift);
        let from = cover.focus * whole - part * 0.5 + sway * whole * cover.drift * 0.5;
        let from = from.clamp(Vec2::ZERO, whole - part);
        let rect = Some(Rect::from_corners(from, from + part));
        if image.rect != rect {
            image.rect = rect;
            image.image_mode = NodeImageMode::Stretch;
        }
    }
}

#[cfg(test)]
pub fn painted(name: &str) -> bool {
    places().contains_key(name)
}

fn hang(sheets: Res<Sheets>, mut icons: Query<(&Icon, &mut ImageNode), Changed<Icon>>) {
    for (icon, mut image) in &mut icons {
        let place = sheets.places.get(icon.0.as_ref());
        debug_assert!(place.is_some(), "no picture is called {}", icon.0);
        image.image = sheets.tiles.clone();
        image.rect = Some(place.copied().unwrap_or(sheets.places["empty"]));
        image.image_mode = NodeImageMode::Stretch;
    }
}

fn fill(
    time: Res<Time<Real>>,
    mut gauges: Query<(&mut Gauge, &Children)>,
    mut fills: Query<(&Fill, &mut Node, &mut ImageNode)>,
) {
    for (mut gauge, children) in &mut gauges {
        let value = gauge.value.clamp(0.0, 1.0);
        let pale = if gauge.pale > value {
            (gauge.pale - time.delta_secs() * 0.45).max(value)
        } else {
            value
        };
        if gauge.pale != pale {
            gauge.pale = pale;
        }
        for child in children {
            if let Ok((fill, mut node, mut image)) = fills.get_mut(*child) {
                let width = percent(if *fill == Fill::Pale { pale } else { value } * 100.0);
                if node.width != width {
                    node.width = width;
                }
                if *fill == Fill::Full && image.color != gauge.colour {
                    image.color = gauge.colour;
                }
            }
        }
    }
}

fn turn(
    mut waits: Query<(&Wait, &mut BackgroundGradient), Changed<Wait>>,
    mut commands: Commands,
    fresh: Query<Entity, (With<Wait>, Without<BackgroundGradient>)>,
) {
    for entity in &fresh {
        commands
            .entity(entity)
            .insert(BackgroundGradient::default());
    }
    for (wait, mut gradient) in &mut waits {
        let left = wait.0.clamp(0.0, 1.0);
        if left <= 0.0 {
            if !gradient.0.is_empty() {
                gradient.0.clear();
            }
            continue;
        }
        let edge = TAU * (1.0 - left);
        let stop = |colour: Color, angle: f32| AngularColorStop::new(colour, angle);
        gradient.0 = vec![
            ConicGradient::new(
                UiPosition::CENTER,
                vec![
                    stop(Color::NONE, 0.0),
                    stop(Color::NONE, edge),
                    stop(NIGHT, edge),
                    stop(NIGHT, TAU),
                ],
            )
            .into(),
        ];
    }
}

fn beat(time: Res<Time<Real>>, mut numbers: Query<(&mut Beat, Ref<Text>, &mut UiTransform)>) {
    const LASTS: f32 = 0.24;
    for (mut beat, text, mut transform) in &mut numbers {
        if text.is_changed() && !text.is_added() && beat.0 < LASTS * 0.4 {
            beat.0 = LASTS;
        } else if beat.0 > 0.0 {
            beat.0 = (beat.0 - time.delta_secs()).max(0.0);
        } else {
            continue;
        }
        transform.scale = Vec2::splat(1.0 + 0.22 * (beat.0 / LASTS).powi(2));
    }
}

fn arrive(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut nodes: Query<(Entity, &mut Arrive, &mut UiTransform, &mut Visibility)>,
) {
    const LASTS: f32 = 0.22;
    for (entity, mut arrive, mut transform, mut visibility) in &mut nodes {
        arrive.age += time.delta_secs().min(0.05);
        let part = ((arrive.age - arrive.wait) / LASTS).clamp(0.0, 1.0);
        visibility.set_if_neq(if part > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let rest = (1.0 - part).powi(3);
        transform.translation = Val2::px(0.0, 26.0 * rest);
        transform.scale = Vec2::splat(1.0 - 0.05 * rest);
        if part >= 1.0 {
            commands.entity(entity).remove::<Arrive>();
        }
    }
}

/// The card of words: what it lies beside, what it says, and for how many frames it has been laid out.
#[derive(Component, Default)]
struct Card {
    on: Option<Entity>,
    of: Option<Hint>,
    frames: u32,
    /// what it was laid beside and how large it was then
    laid: Option<(Rect, Vec2)>,
}

/// What else can be chosen or read on a page. A card is a choice even if its button is the only thing
/// on it to press.
#[derive(SystemParam)]
struct Others<'w, 's> {
    nodes: Query<
        'w,
        's,
        (
            Entity,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static InheritedVisibility,
            Option<&'static CalculatedClip>,
            Option<&'static Frame>,
            Has<Tap>,
            Has<Hint>,
        ),
        Or<(With<Tap>, With<Hint>, With<Frame>)>,
    >,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Others<'_, '_> {
    /// Where everything else on the page of `on` is, and whether it can be chosen.
    fn around(&self, on: Entity) -> Vec<(Rect, bool)> {
        let page = self.parents.root_ancestor(on);
        let holds = |outer, inner| self.parents.iter_ancestors(inner).any(|it| it == outer);
        self.nodes
            .iter()
            .filter(|(other, _, _, seen, ..)| {
                seen.get()
                    && *other != on
                    && self.parents.root_ancestor(*other) == page
                    && !holds(*other, on)
                    && !holds(on, *other)
            })
            .filter_map(|(_, node, place, _, clip, frame, tap, hint)| {
                let choice = tap || frame.is_some_and(|frame| frame.is_card());
                let rect = Rect::from_center_size(place.translation, node.size);
                let rect = clip.map_or(rect, |clip| rect.intersect(clip.clip));
                ((choice || hint) && !rect.is_empty())
                    .then(|| (scaled(rect, node.inverse_scale_factor), choice))
            })
            .collect()
    }
}

fn scaled(rect: Rect, by: f32) -> Rect {
    Rect::from_corners(rect.min * by, rect.max * by)
}

#[expect(clippy::type_complexity, reason = "a query is its type")]
fn explain(
    mut commands: Commands,
    scheme: Res<ControlScheme>,
    press: Res<Pressing>,
    hints: Query<(
        Entity,
        &Hint,
        &Interaction,
        Has<ControllerFocused>,
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
    )>,
    mut cards: Query<
        (
            Entity,
            &mut Card,
            &mut UiTransform,
            &mut Visibility,
            &ComputedNode,
        ),
        Without<Hint>,
    >,
    others: Others,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let (Ok((card_entity, mut card, mut transform, mut visibility, size)), Ok(window)) =
        (cards.single_mut(), windows.single())
    else {
        return;
    };
    let over =
        hints
            .iter()
            .filter(|hint| hint.6.get())
            .find(|(entity, _, interaction, focused, ..)| {
                *focused
                    || if scheme.touch() {
                        press.asked(&scheme) == Some(*entity)
                    } else {
                        **interaction == Interaction::Hovered
                    }
            });
    let Some((on, hint, .., target, place, _)) = over else {
        *card = Card::default();
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    if card.of.as_ref() != Some(hint) {
        card.of = Some(hint.clone());
        // words that change under the pointer do not flicker
        if card.on.replace(on) != Some(on) {
            card.frames = 0;
        }
        commands
            .entity(card_entity)
            .despawn_children()
            .with_children(|card| {
                if !hint.title.is_empty() {
                    card.spawn(title(hint.title.clone(), 18.0, GOLD));
                }
                if !hint.text.is_empty() {
                    prose(card, &hint.text, 15.0, PAPER);
                }
            });
    }
    card.frames += 1;
    visibility.set_if_neq(if card.frames > 2 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    let to_logical = target.inverse_scale_factor;
    let own = size.size() * to_logical;
    let target = Rect::from_center_size(place.translation, target.size());
    let target = scaled(target, to_logical);
    if card.laid.replace((target, own)) == Some((target, own)) {
        return;
    }
    let window = window.size() * window.scale_factor() * to_logical;
    let at = beside(target, own, window, &others.around(on));
    transform.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
}

/// Where a card of `own` size lies next to something, inside the window. As long as there is another
/// place it covers none of the `others` that can be chosen, and those that can be read only where the
/// way around them is long.
fn beside(target: Rect, own: Vec2, window: Vec2, others: &[(Rect, bool)]) -> Vec2 {
    const GAP: f32 = 8.0;
    let most = (window - own - GAP).max(Vec2::splat(GAP));
    // in the middle of it, or just before or behind something
    let steps = |axis: usize| -> Vec<f32> {
        others
            .iter()
            .map(|(rect, _)| rect)
            .chain([&target])
            .flat_map(|rect| [rect.min[axis] - GAP - own[axis], rect.max[axis] + GAP])
            .chain([target.center()[axis] - own[axis] * 0.5])
            .map(|at| at.clamp(GAP, most[axis]))
            .collect()
    };
    let cost = |at: Vec2| {
        let card = Rect::from_corners(at, at + own);
        let covered = |rect: Rect| rect.intersect(card).size().element_product();
        let others: f32 = others
            .iter()
            .map(|(rect, choice)| covered(*rect) * if *choice { 1.0 } else { 0.01 })
            .sum();
        let way = card.center() - target.center();
        let between = way.abs() - (own + target.size()) * 0.5;
        // the pointer hides what is below it
        let below = if way.y > 0.0 { 12.0 } else { 0.0 };
        covered(target) + others + between.max(Vec2::ZERO).length() + way.length() * 0.25 + below
    };
    let (across, down) = (steps(0), steps(1));
    across
        .iter()
        .flat_map(|x| down.iter().map(|y| Vec2::new(*x, *y)))
        .min_by(|a, b| cost(*a).total_cmp(&cost(*b)))
        .unwrap_or_default()
}

#[cfg(test)]
pub mod bench;

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES: [Frame; 26] = [
        Frame::Panel,
        Frame::Plain,
        Frame::Tooltip,
        Frame::Button,
        Frame::ButtonOver,
        Frame::ButtonDown,
        Frame::ButtonOff,
        Frame::Gold,
        Frame::GoldOver,
        Frame::GoldDown,
        Frame::Slot,
        Frame::SlotReady,
        Frame::Round,
        Frame::RoundReady,
        Frame::SlotBack,
        Frame::RoundBack,
        Frame::Stick,
        Frame::Knob,
        Frame::Bar,
        Frame::BarFill,
        Frame::Ribbon,
        Frame::Divider,
        Frame::CardR,
        Frame::CardSr,
        Frame::CardSsr,
        Frame::CardUr,
    ];

    #[test]
    fn every_frame_lies_on_the_sheet() {
        for frame in FRAMES {
            assert!(PIECES.contains_key(frame.name()), "{frame:?} is not drawn");
        }
    }

    /// The table says how thick a painted edge is; the picture must agree.
    #[test]
    fn an_edge_ends_where_the_table_says() {
        let sheet = Image::from_buffer(
            include_bytes!("../../assets/ui/kit.webp"),
            bevy::image::ImageType::Extension("webp"),
            bevy::image::CompressedImageFormats::NONE,
            true,
            bevy::image::ImageSampler::Default,
            bevy::asset::RenderAssetUsages::MAIN_WORLD,
        )
        .unwrap();
        for frame in FRAMES {
            let piece = frame.piece();
            // the edge of a slot lies on its picture and holds no words
            let slot = matches!(
                frame,
                Frame::Slot | Frame::SlotReady | Frame::Round | Frame::RoundReady
            );
            if slot || piece.edge == 0.0 {
                continue;
            }
            let middle = piece.rect.center().y as u32;
            // how bright each pixel is on the way from the left side to the middle
            let light: Vec<f32> = (0..piece.rect.half_size().x as u32)
                .map(|x| {
                    let colour = sheet.get_color_at(piece.rect.min.x as u32 + x, middle);
                    let colour = colour.unwrap().to_srgba();
                    (colour.red + colour.green + colour.blue) * colour.alpha
                })
                .collect();
            let last = light
                .windows(2)
                .rposition(|two| (two[0] - two[1]).abs() > 0.055)
                .unwrap() as f32
                + 1.0;
            assert!(
                (last - piece.edge).abs() <= 2.0,
                "{frame:?} is painted {last} deep, the table says {}",
                piece.edge
            );
        }
    }

    #[test]
    fn everything_that_is_shown_has_a_picture() {
        use crate::game::{
            BondCardId, BondId,
            content::{HEROES, SKILLS},
            crafting::RecipeId,
            encounters::EncounterId,
        };
        let heroes = HEROES.iter().flat_map(|hero| {
            ["hero", "passive", "ultimate"].map(|what| format!("{what}_{}", hero.id))
        });
        let others = (SKILLS.iter().map(|skill| skill.id))
            .chain(BondCardId::ALL.iter().map(|card| card.definition().id))
            .chain(BondId::ALL.iter().map(|family| family.definition().id))
            .chain(EncounterId::ALL.iter().map(|encounter| encounter.picture()))
            .chain(RecipeId::ALL.iter().map(|recipe| recipe.id()))
            .map(str::to_owned);
        for name in heroes.chain(others) {
            assert!(painted(&name), "{name} is not painted");
        }
    }

    #[test]
    fn numbers_stand_out_with_their_signs_and_units() {
        let parts = |text| {
            numbers_apart(text)
                .into_iter()
                .filter(|(_, number)| *number)
                .map(|(part, _)| part)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            parts("Deals 1,250 damage, +15% speed for 1.5 s."),
            ["1,250", "+15%", "1.5"]
        );
        assert_eq!(parts("对 3 个敌人造成 128% 伤害。"), ["3", "128%"]);
        let whole: String = numbers_apart("a 1.5-2 b")
            .into_iter()
            .map(|p| p.0)
            .collect();
        assert_eq!(whole, "a 1.5-2 b");
    }

    #[test]
    fn a_large_number_is_written_in_groups() {
        let written = [0.0, 4540.4, 63_000.0, 1_234_567.0].map(whole);
        assert_eq!(written, ["0", "4540", "63,000", "1,234,567"]);
    }

    #[test]
    fn a_sentence_is_held_together_where_a_line_would_end_badly() {
        for (text, wanted) in [
            (
                "It leaves after 90 s. Get behind it.",
                "It leaves after 90~s. Get behind~it.",
            ),
            (
                "Mends the gate.\nHolds 5 m for 10 s.",
                "Mends the~gate.\nHolds 5~m for 10~s.",
            ),
            ("+10% resistance pierced.", "+10% resistance pierced."),
            ("用于城门的永久强化。", "用于城门的永|久|强|化|。"),
            ("移动速度 +0.5 米/秒。", "移动速度 +0.5~米|/|秒|。"),
            (
                "移动速度 +15%，闪避冷却 −15%。",
                "移|动|速|度~+15%|，闪|避|冷|却~−15%|。",
            ),
            (
                "获得 1 枚黄金果实，开启羁绊「力量之道」「智力之道」。",
                "获得 1~枚黄金果实，开启羁绊「|力|量|之|道|」「|智|力|之|道|」|。",
            ),
        ] {
            let held = held(text).replace(TIE, "~").replace('\u{2060}', "|");
            assert_eq!(held, wanted);
        }
    }

    #[test]
    fn the_card_of_words_never_leaves_the_window_nor_covers_what_it_speaks_of() {
        let window = Vec2::new(390.0, 844.0);
        let own = Vec2::new(300.0, 120.0);
        for middle in [
            Vec2::new(20.0, 20.0),
            Vec2::new(380.0, 830.0),
            Vec2::new(200.0, 400.0),
        ] {
            let target = Rect::from_center_size(middle, Vec2::splat(48.0));
            let at = beside(target, own, window, &[]);
            assert!(at.cmpge(Vec2::ZERO).all() && (at + own).cmple(window).all());
            let card = Rect::from_corners(at, at + own);
            assert!(card.intersect(target).is_empty(), "{card:?} on {target:?}");
        }
    }

    #[test]
    fn the_card_of_words_covers_no_other_choice() {
        let window = Vec2::new(1280.0, 720.0);
        let hand = [364.0, 640.0, 916.0]
            .map(|x| Rect::from_center_size(Vec2::new(x, 350.0), Vec2::new(252.0, 396.0)));
        let own = Vec2::new(320.0, 130.0);
        for (i, card) in hand.iter().enumerate() {
            let others: Vec<_> = (0..3)
                .filter(|j| *j != i)
                .map(|j| (hand[j], true))
                .collect();
            let at = beside(*card, own, window, &others);
            let words = Rect::from_corners(at, at + own);
            for card in hand {
                assert!(words.intersect(card).is_empty(), "{words:?} on {card:?}");
            }
        }
    }

    #[test]
    fn windows_have_three_shapes() {
        assert_eq!(Shape::of(Vec2::new(1280.0, 720.0)), Shape::Wide);
        assert_eq!(Shape::of(Vec2::new(844.0, 390.0)), Shape::Low);
        assert_eq!(Shape::of(Vec2::new(390.0, 844.0)), Shape::Tall);
        assert_eq!(Shape::of(Vec2::new(1024.0, 768.0)), Shape::Wide);
    }

    /// A button under a pointer that can be moved and pressed.
    fn pad() -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<ControlScheme>()
            .init_resource::<Time<Real>>()
            .init_resource::<Fingers>()
            .init_resource::<Pressing>()
            .add_systems(Update, taps);
        app.world_mut().insert_resource(ControlScheme::Keyboard);
        let mut window = Window {
            resolution: (400, 400).into(),
            ..default()
        };
        window.set_cursor_position(Some(Vec2::splat(100.0)));
        app.world_mut().spawn((window, PrimaryWindow));
        let button = app
            .world_mut()
            .spawn((
                Press::Plain,
                ComputedNode {
                    size: Vec2::splat(60.0),
                    ..default()
                },
                UiGlobalTransform::from_translation(Vec2::splat(100.0)),
            ))
            .id();
        (app, button)
    }

    fn set(app: &mut App, button: Entity, interaction: Interaction) -> bool {
        *app.world_mut().get_mut::<Interaction>(button).unwrap() = interaction;
        app.update();
        app.world().get::<Tap>(button).unwrap().0
    }

    #[test]
    fn a_press_counts_once_and_when_it_ends() {
        let (mut app, button) = pad();
        assert!(!set(&mut app, button, Interaction::Pressed));
        assert!(!set(&mut app, button, Interaction::Pressed));
        assert!(set(&mut app, button, Interaction::Hovered));
        assert!(!set(&mut app, button, Interaction::Hovered));
    }

    #[test]
    fn a_drag_is_not_a_press() {
        let (mut app, button) = pad();
        set(&mut app, button, Interaction::Pressed);
        app.world_mut()
            .query::<&mut Window>()
            .single_mut(app.world_mut())
            .unwrap()
            .set_cursor_position(Some(Vec2::new(100.0, 122.0)));
        set(&mut app, button, Interaction::Pressed);
        assert!(!set(&mut app, button, Interaction::Hovered));
    }

    #[test]
    fn a_sleeping_button_does_nothing() {
        let (mut app, button) = pad();
        app.world_mut().entity_mut(button).insert(Asleep);
        set(&mut app, button, Interaction::Pressed);
        assert!(!set(&mut app, button, Interaction::Hovered));
    }

    /// A phone with a button and something to read on it, and two fingers.
    fn glass() -> (App, Entity, Entity) {
        use bevy::input::touch::{TouchInput, touch_screen_input_system};
        let mut app = bench::app(Vec2::new(844.0, 390.0), super::super::GameLanguage::English);
        app.add_message::<TouchInput>()
            .add_systems(First, touch_screen_input_system);
        let mut place = |left: f32| {
            app.world_mut()
                .spawn((
                    Hint::new("What", "it is"),
                    Node {
                        width: px(60),
                        height: px(60),
                        ..at(px(left), auto(), px(200), auto())
                    },
                ))
                .id()
        };
        let (button, picture) = (place(700.0), place(500.0));
        app.world_mut().entity_mut(button).insert(Press::Plain);
        app.world_mut()
            .entity_mut(picture)
            .insert(Interaction::default());
        app.update();
        (app, button, picture)
    }

    fn touch(app: &mut App, id: u64, phase: bevy::input::touch::TouchPhase, x: f32) {
        app.world_mut()
            .write_message(bevy::input::touch::TouchInput {
                phase,
                position: Vec2::new(x, 230.0),
                window: Entity::PLACEHOLDER,
                force: None,
                id,
            });
        app.update();
    }

    #[test]
    fn a_second_finger_presses_while_a_thumb_steers() {
        use bevy::input::touch::TouchPhase::{Canceled, Ended, Moved, Started};
        let (mut app, button, _) = glass();
        let tapped = |app: &App| app.world().get::<Tap>(button).unwrap().0;
        // whichever of the two the engine takes for the first one
        for (thumb, finger) in [(1, 2), (9, 4)] {
            touch(&mut app, thumb, Started, 100.0);
            touch(&mut app, thumb, Moved, 150.0);
            touch(&mut app, finger, Started, 730.0);
            assert_eq!(
                app.world().get::<Interaction>(button),
                Some(&Interaction::Pressed)
            );
            touch(&mut app, thumb, Moved, 90.0);
            assert!(!tapped(&app));
            touch(&mut app, finger, Ended, 732.0);
            assert!(tapped(&app));
            touch(&mut app, thumb, Moved, 95.0);
            assert!(!tapped(&app), "once");
            touch(&mut app, finger + 10, Started, 730.0);
            touch(&mut app, finger + 10, Canceled, 730.0);
            assert!(!tapped(&app), "the hand has taken it back");
            touch(&mut app, thumb, Ended, 95.0);
        }
    }

    #[test]
    fn a_finger_that_stays_reads_and_does_not_press() {
        use bevy::input::touch::TouchPhase::{Ended, Started};
        let (mut app, button, picture) = glass();
        for (on, x) in [(button, 730.0), (picture, 530.0)] {
            touch(&mut app, 1, Started, x);
            for _ in 0..12 {
                app.update();
            }
            let world = app.world_mut();
            let (card, seen) = world.query::<(&Card, &Visibility)>().single(world).unwrap();
            assert!(card.of.is_some() && *seen == Visibility::Visible, "{on}");
            touch(&mut app, 1, Ended, x);
            assert!(!app.world().get::<Tap>(button).unwrap().0);
            app.update();
        }
    }
}
