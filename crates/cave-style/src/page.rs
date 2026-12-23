//! How a sheet's furniture looks (spec 2026-12-23-sheet-layout-design, L2 to L5): the title block, north arrow and
//! scale bar styles. Presets carry a look; a cave's own settings are laid over it.

use serde::Serialize;

/// How the title block is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TitleStyle {
    /// A ruled box with the name and the title lines stacked (as sheets always looked).
    #[default]
    Boxed,
    /// A full-width dark strip along the bottom, the name and the title lines on one row in paper colour.
    Banner,
    /// Words only: a serif name and the lines under it, no box.
    Minimal,
}

/// How the north arrow is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NorthStyle {
    /// An arrow with its head, and the magnetic arm when the declination is known (as sheets always looked).
    #[default]
    Arrow,
    /// An eight-point compass rose with N.
    Rose,
    /// One line and N.
    Minimal,
}

/// How the scale bar is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BarStyle {
    /// Blocks alternately filled and open (as sheets always looked).
    #[default]
    Blocks,
    /// A line with ticks and numbers.
    Line,
    /// A metric bar over an imperial one.
    Dual,
}

macro_rules! named {
    ($t:ident, $( $v:ident => $n:literal ),+ $(,)?) => {
        impl $t {
            /// Every style, in the order a list shows them.
            pub const ALL: &'static [$t] = &[$($t::$v),+];

            /// The style's name as stored and sent.
            pub fn name(self) -> &'static str {
                match self {
                    $($t::$v => $n),+
                }
            }

            /// The style a stored name stands for (exact lowercase, spaces round it allowed); `None` for anything else.
            pub fn from_name(text: &str) -> Option<$t> {
                let t = text.trim();
                $t::ALL.iter().copied().find(|s| s.name() == t)
            }
        }
    };
}

named!(TitleStyle, Boxed => "boxed", Banner => "banner", Minimal => "minimal");
named!(NorthStyle, Arrow => "arrow", Rose => "rose", Minimal => "minimal");
named!(BarStyle, Blocks => "blocks", Line => "line", Dual => "dual");

/// How a sheet's furniture looks: one style each for the title block, north arrow and scale bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PageLook {
    /// The title block's style.
    pub title: TitleStyle,
    /// The north arrow's style.
    pub north: NorthStyle,
    /// The scale bar's style.
    pub bar: BarStyle,
}

/// The look of a cave with no style (and of Classic ink and Print B&W): boxed, arrow, blocks, as sheets looked before.
pub const DEFAULT_PAGE_LOOK: PageLook = PageLook {
    title: TitleStyle::Boxed,
    north: NorthStyle::Arrow,
    bar: BarStyle::Blocks,
};

/// The parts of the page look a cave has changed; `None` keeps the preset's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageParts {
    /// Title block style.
    pub title: Option<TitleStyle>,
    /// North arrow style.
    pub north: Option<NorthStyle>,
    /// Scale bar style.
    pub bar: Option<BarStyle>,
}

impl PageParts {
    /// True when nothing is changed.
    pub fn is_empty(&self) -> bool {
        *self == PageParts::default()
    }

    /// `base` with these changes laid over it.
    pub fn apply(&self, base: PageLook) -> PageLook {
        PageLook {
            title: self.title.unwrap_or(base.title),
            north: self.north.unwrap_or(base.north),
            bar: self.bar.unwrap_or(base.bar),
        }
    }
}
