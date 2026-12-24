//! Why a layer edit was refused.

use cave_id::Id;
use std::fmt;

/// Why a layer edit was refused. The words in [`fmt::Display`] are what a person reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayerError {
    /// The layer is neither a default layer this cave can have nor a live layer of your own.
    NoSuchLayer,
    /// A default layer cannot be deleted (only a layer of your own can).
    NotOwn,
    /// The layer is a media layer, which has no look.
    NoLook,
    /// Not a look part, or not a value that part may take.
    BadLook,
    /// A name was empty.
    EmptyName,
    /// Another group or state already has that name.
    NameInUse,
    /// Nothing was picked.
    NothingPicked,
    /// This thing stays on its fixed layer (survey and media things, and anything that is on no layer).
    NotMovable(Id),
    /// A thing can go back to its own kind's default layer or to a layer of your own, not to another kind's default.
    NotItsKind(Id),
    /// The new id is already used by something in the cave.
    IdTaken,
    /// There is no such group.
    NoSuchGroup,
    /// Groups nest one level deep: the parent must be a top-level group.
    TooDeep,
    /// There is no such saved state.
    NoSuchState,
    /// There is no such trip.
    NoSuchTrip,
    /// A layer state file that cannot be read.
    BadStateFile,
    /// A layer state file with a layer whose settings cannot be read.
    BadStateRecord,
    /// The thing is on no layer.
    NoLayer,
    /// Use for layer on a thing with no look of its own.
    FollowsLayer,
    /// New layer from picked with things drawn in more than one view (plan, profile, section): a layer belongs to one.
    MixedPlanes,
    /// The layer belongs to another view than the thing was drawn in (a profile line onto a plan layer).
    OtherPlane(Id),
    /// The cave refused the change (the reason, for a log; people read a plain sentence).
    Refused(String),
}

impl fmt::Display for LayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            LayerError::NoSuchLayer => "That layer is not in this cave.",
            LayerError::NotOwn => "A default layer cannot be deleted.",
            LayerError::NoLook => "Scans and media have no look to change.",
            LayerError::BadLook => "That is not a look this layer can take.",
            LayerError::EmptyName => "Give it a name.",
            LayerError::NameInUse => "That name is already used.",
            LayerError::NothingPicked => "Pick something first.",
            LayerError::NotMovable(_) => "Survey and media things stay on their own layers.",
            LayerError::NotItsKind(_) => {
                "A thing can go back to its own kind's layer or to a layer of your own."
            }
            LayerError::IdTaken => "That id is already used.",
            LayerError::NoSuchGroup => "That group is not in this cave.",
            LayerError::TooDeep => "Groups go only one level deep.",
            LayerError::NoSuchState => "That saved state is not in this cave.",
            LayerError::NoSuchTrip => "That trip is not in this cave.",
            LayerError::BadStateFile => "That is not a layer state file.",
            LayerError::BadStateRecord => {
                "A layer in that state file has settings that cannot be read."
            }
            LayerError::NoLayer => "This is on no layer.",
            LayerError::FollowsLayer => "This one already follows its layer.",
            LayerError::MixedPlanes => {
                "Those were drawn in different views (plan, profile, section): a layer holds one view's drawings."
            }
            LayerError::OtherPlane(_) => "That layer holds another view's drawings.",
            LayerError::Refused(_) => "That change could not be made.",
        };
        f.write_str(s)
    }
}

impl std::error::Error for LayerError {}
