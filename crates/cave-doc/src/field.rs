//! What can be stored on a trip, station or shot, and the value types each field holds.

use crate::anchored::AnchoredPath;
use cave_geom::{Path, Point};
use cave_id::Id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The kinds of stored entity.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Kind {
    /// A survey trip: one visit with its own date, team and declination.
    Trip,
    /// A named survey point.
    Station,
    /// A measurement between two stations (or a splay).
    Shot,
    /// A traced line (wall, ledge, pit edge, ...).
    Feature,
    /// A placed symbol (stalactite, breakdown, ...).
    Symbol,
    /// A piece of text on the map.
    Text,
    /// A scanned page the team keeps track of (which pages have been dealt with). Its id comes from
    /// its path, so two people marking the same page write to the same entity and agree.
    Scan,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// One LiDAR shot from CaveCAD Capture (a `.cvcap` file in the package's `lidar/` folder), attached to a station. Like a scan
    /// page it is an entry that references a file: nothing of the shot's data is in the cave file. Its id comes from the shot's
    /// own id, so every device that attaches the same shot writes to the same object.
    LidarShot,
    /// The outline a scan is trimmed to on a trip in a view. An object of its own with a stable id, so it can be selected,
    /// annotated and moved on its own. Its id comes from trip, view and path, so two people trimming the same page agree.
    ScanTrim,
    /// A pattern the caver authored: a motif, a linetype or a fill. Its id comes from its kind and name, so two people saving the same
    /// pattern write to the same entity and agree.
    Pattern,
    /// A drawing-wide setting (the drawing's scale, ...), one entity per named setting. Its id comes from its name, so two
    /// people changing the same setting write to the same entity and agree.
    Setting,
    /// A station photo: a picture in the package's `images/` folder, tied to a station (by id, or by a typed label while
    /// the station does not exist yet). Like a scan page it is an entry that references a file: the picture is never in
    /// the cave file.
    Photo,
    /// A measurement saved on a clip with depth: where in the clip it was taken and the one or two points picked. The
    /// distance itself is never stored: it is worked out from the clip's depth file each time (source vs derived).
    ClipMeasure,
    /// A voice note: a recording in the package's `audio/` folder, tied to a station (by id, or by a typed label while
    /// the station does not exist yet). Like a photo it is an entry that references a file: the sound is never in the
    /// cave file.
    VoiceNote,
    /// A person who worked on the cave. Its id comes from the name with case and spaces ignored (`cave_team::caver_id`),
    /// so two devices that type the same name offline make one caver; a rename keeps the id.
    Caver,
    /// One person on one trip. Its id comes from the trip and the caver (`cave_team::member_id`), so two devices adding
    /// the same person to the same trip agree, and people added on different devices are all kept.
    TripMember,
    /// One station of a cave brought into this one is the same place as a station of this one (an equate, like
    /// Survex's `*equate`). Both stations stay; the survey joins them with a rigid zero-length leg.
    StationTie,
    /// The record that another cave (another cave id) was brought into this one: which cave, from which device, and
    /// the prefix its clashing station names were given. Its id comes from that cave's id, so the record is one object
    /// wherever the bring-in is repeated.
    CaveFold,
    /// A layer: a name, whether it shows, is locked or prints, and a look. A kind's default layer has an id made from
    /// its palette key; a layer a person made has a random id.
    Layer,
    /// A named group of layers in the layer manager (one level of nesting: `GroupParent`).
    LayerGroup,
    /// One layer filed in one group; its id comes from the pair, so filing it twice on two devices is one entry.
    LayerGroupMember,
    /// A saved layer state: what each layer's switches and look were, restored on request.
    LayerState,
    /// One trip's things on one layer: Show, Lock and Plot for just those. Its id comes from the pair.
    TripLayer,
    /// A profile: the stations an extended elevation goes through. A survey's own profile has an id made from the
    /// survey's key and is only ever set; a profile a person made has a random id and a name.
    Profile,
}

/// The type of value a field holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ValueType {
    /// Free text.
    Text,
    /// A measurement; `None` means not measured.
    Number,
    /// Yes or no.
    Flag,
    /// A reference to another entity; `None` means no reference.
    Ref,
    /// A position; `None` means not placed.
    Point,
    /// A traced line; `None` means not drawn.
    Path,
    /// Free-form text tags, name to value.
    Map,
    /// A stroke anchored to stations; `None` means not drawn.
    Anchored,
}

/// A stored value.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Value {
    /// Free text.
    Text(String),
    /// A measurement, or `None` for not measured (distinct from `Some(0.0)`).
    Number(Option<f64>),
    /// Yes or no.
    Flag(bool),
    /// A reference to another entity by id.
    Ref(Option<Id>),
    /// A position, or `None` for not placed.
    Point(Option<Point>),
    /// A traced line, or `None` for not drawn. Stored whole; edits replace it.
    Path(Option<Path>),
    /// Free-form tags. Stored whole; edits replace it.
    Map(BTreeMap<String, String>),
    /// A stroke anchored to stations, or `None` for not drawn. Stored whole.
    Anchored(Option<AnchoredPath>),
}

impl Value {
    /// Which [`ValueType`] this value is.
    pub fn value_type(&self) -> ValueType {
        match self {
            Value::Text(_) => ValueType::Text,
            Value::Number(_) => ValueType::Number,
            Value::Flag(_) => ValueType::Flag,
            Value::Ref(_) => ValueType::Ref,
            Value::Point(_) => ValueType::Point,
            Value::Path(_) => ValueType::Path,
            Value::Map(_) => ValueType::Map,
            Value::Anchored(_) => ValueType::Anchored,
        }
    }

    /// False for values that must never be stored: non-finite numbers or points, and paths
    /// that fail [`Path::validate`].
    pub fn is_valid(&self) -> bool {
        match self {
            Value::Number(Some(n)) => n.is_finite(),
            Value::Point(Some(p)) => p.is_finite(),
            Value::Path(Some(p)) => p.validate().is_ok(),
            Value::Anchored(Some(a)) => a.is_valid(),
            _ => true,
        }
    }
}

/// Every field of every kind. A field belongs to exactly one [`Kind`] and holds one value type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Field {
    /// Trip name.
    TripName,
    /// Trip date as `YYYY-MM-DD`, or empty.
    TripDate,
    /// Trip team, free text.
    TripTeam,
    /// Magnetic declination in degrees, positive east, already applied to azimuths.
    TripDeclination,
    /// Where the declination came from: `file`, `user`, `igrf`, or empty.
    TripDeclinationSource,
    /// Unit of every distance and LRUD in the trip: `ft` or `m` (empty means metres).
    TripDistanceUnit,
    /// The cave's name (the file's first line), kept on the first trip.
    TripCaveName,
    /// Instruments used on the trip, free text.
    TripInstruments,
    /// A note about the trip's first station.
    TripStartNote,
    /// Position of the trip among trips (smaller is earlier; ties break by id).
    TripOrder,
    /// The scanned field-book pages that go with the trip: relative paths in the person's scans
    /// folder, one per line. Only the names are kept; the pictures stay on the person's machine.
    TripScans,
    /// How each linked scan is placed under the map: scan path to `mode;px,py,station;...` (see
    /// `cave-scans`). The anchors are kept, never the resulting transform, so a scan follows the survey.
    TripScanAlign,
    /// Walls at the trip's first station (nothing arrives there, so no shot carries them).
    TripStartLeft,
    /// See `TripStartLeft`.
    TripStartRight,
    /// See `TripStartLeft`.
    TripStartUp,
    /// See `TripStartLeft`.
    TripStartDown,
    /// The start station's left side was written "P" (open passage).
    TripStartLeftOpen,
    /// See `TripStartLeftOpen`.
    TripStartRightOpen,
    /// See `TripStartLeftOpen`.
    TripStartUpOpen,
    /// See `TripStartLeftOpen`.
    TripStartDownOpen,
    /// How the tape was held: `slope` (default, empty means slope) or `horizontal`.
    TripTapeMode,
    /// Station label shown to people (not its identity).
    StationLabel,
    /// The team's mark on a station: `open`, `assigned`, `pushed`, `closed`, ... (empty: none).
    StationStatus,
    /// The team's own note on a station (separate from the note written in the survey).
    StationTeamNote,
    /// Who has the lead.
    StationAssigned,
    /// The station is an agreed benchmark (drawn as a fixed survey point), not just a survey point.
    StationBenchmark,
    /// Fixed easting/x in metres, when this station is a fixed point.
    StationFixedX,
    /// Fixed northing/y.
    StationFixedY,
    /// Fixed elevation/z.
    StationFixedZ,
    /// The trip a shot belongs to.
    ShotTrip,
    /// Station the shot starts at.
    ShotFrom,
    /// Station the shot ends at; none for a splay's missing end.
    ShotTo,
    /// Tape distance.
    ShotDistance,
    /// True bearing in degrees clockwise from north.
    ShotAzimuth,
    /// Inclination in degrees, positive up.
    ShotInclination,
    /// Backsight bearing, if one was read.
    ShotBackAzimuth,
    /// Backsight inclination, if one was read (reads sign-flipped).
    ShotBackInclination,
    /// The notes record no bearing for this shot (a plumbed pitch).
    ShotAzimuthOmitted,
    /// Hold this leg rigid when adjusting loops.
    ShotNoAdjust,
    /// Leave this shot out of everything (a void shot, a station never found again).
    ShotExcludeFromAll,
    /// The shot's note.
    ShotNote,
    /// The declination this shot's azimuth was computed with (degrees); absent means "its trip's".
    ShotDeclination,
    /// Leave this shot out of length totals.
    ShotExcludeFromLength,
    /// Position of the shot in survey order (smaller is earlier; ties break by id).
    ShotOrder,
    /// Distance to the left wall at the TO station.
    ShotLeft,
    /// Distance to the right wall.
    ShotRight,
    /// Distance to the ceiling.
    ShotUp,
    /// Distance to the floor.
    ShotDown,
    /// Passage is open on the left (no wall), not merely unmeasured.
    ShotLeftOpen,
    /// Passage is open on the right.
    ShotRightOpen,
    /// Passage is open above.
    ShotUpOpen,
    /// Passage is open below.
    ShotDownOpen,
    /// A splay: geometry only, no named TO station.
    ShotSplay,
    /// Position the stations but draw nothing.
    ShotExcludeFromPlot,
    /// The sweep a splay belongs to (an instrument's scan mode: many splays taken in one go at a station): the id of
    /// the sweep's first shot. Empty for an ordinary splay.
    ShotSweep,
    /// The class the surveyor gave the shot on the instrument (the X1's mark): `feature`, `ridge`, `generic` or
    /// `backsight`. Empty for none.
    ShotClass,
    /// The traced line itself.
    FeaturePath,
    /// What the feature is (`wall`, `ledge`, `pit`, ...).
    FeatureType,
    /// How it is drawn (`plain` or a shaped-line style).
    FeatureShape,
    /// The trip whose ground the feature sits on.
    FeatureTrip,
    /// For section traces, the station the section is cut at.
    FeatureStation,
    /// For profile linework, the run (key) whose band the stroke was drawn on.
    FeatureRun,
    /// Which view the stroke was drawn in, and so what its points mean: `profile` (anchored to
    /// the band of its run), `section` (in the plane across the passage at its station), or `map`
    /// (in plan, anchored to the survey). `FeatureType` says what it IS (wall, ledge, pit, ...).
    FeatureView,
    /// Shaped lines: true puts the ornament on the left of the direction of travel instead of the right.
    FeatureFlip,
    /// Words that go with the stroke: a label next to a symbol, or the text of a text stroke.
    FeatureText,
    /// A stroke anchored to stations (follows the survey when it changes).
    FeatureAnchored,
    /// The caver's note on a drawn line or area (a wall, a ledge, a fill ...). Separate from `FeatureText`, which is drawn
    /// on the map as the words of a label, text or callout.
    FeatureNote,
    /// How this one line is drawn, when it differs from its type's own look: `linetype;scale;density` (see `cave-draw`).
    /// Empty means the type's look.
    FeatureStyle,
    /// Which stretches of the stroke are straight instead of curved: one character per fit point, `1` when the stretch
    /// that leaves that point (to the next, or from the last back to the first on a loop) is straight, `0` when it is
    /// part of the smooth curve. Empty, or of another length than the points, means every stretch is curved.
    FeatureStraight,
    /// This one drawn thing's own ink colour, `#rrggbb`, when it differs from its kind's (Map Style). Empty: By Kind.
    FeatureColor,
    /// This one drawn thing's own line weight, paper millimetres (Map Style). Empty: By Kind.
    FeatureWeight,
    /// This one drawn thing's own opacity, 0 to 1 (Map Style). Empty: By Kind.
    FeatureOpacity,
    /// A paper-coloured mask behind this symbol or text: `1` on, `0` off, empty By Kind (Map Style).
    FeatureMask,
    /// How big this symbol's or text's mask is against its own extent (1.0 its border, 1.1 ten percent larger). Empty: By Kind.
    FeatureMaskScale,
    /// This one word's own type family on sheets (`sans`, `serif`, `mono`, `cond`), when it differs from its kind's
    /// (Map Style). Empty: By Kind.
    FeatureFont,
    /// This one word's own italic on sheets: `1` italic, `0` upright, empty By Kind (Map Style).
    FeatureItalic,
    /// Free-form tags.
    FeatureTags,
    /// Which symbol from the palette.
    SymbolName,
    /// Where it is placed.
    SymbolAt,
    /// Rotation in degrees counter-clockwise.
    SymbolRotation,
    /// Scale factor (1 is natural size).
    SymbolScale,
    /// The trip whose ground the symbol sits on.
    SymbolTrip,
    /// Free-form tags (attribute values).
    SymbolTags,
    /// The trip whose ground the text sits on.
    TextTrip,
    /// The scan's path relative to the scans folder.
    ScanPath,
    /// The team's note on a scanned page.
    ScanNote,
    /// The page has been dealt with (typed up, traced). Unmarked means it still needs attention.
    ScanComplete,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// The shot's own id, from the Capture file's header (what makes the same shot the same object everywhere).
    LidarShotId,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// Where the file is in the package, relative to it: `lidar/<shot id>.cvcap`.
    LidarPath,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// SHA-256 (lowercase hex) of the file: its content identity; a new file for the same shot (it was placed on a station in Capture) is a new value.
    LidarSha,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// The file's size in bytes when it was attached.
    LidarSize,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// The station the shot is attached to; empty while it waits for one. Stations are named by id, so renaming a station keeps
    /// its shots.
    LidarStation,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// The station id the Capture file's header named (kept as written, to tell a newly placed shot from one a person moved).
    LidarHeaderStation,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// The station label the Capture file's header wrote (display, and the fallback for matching).
    LidarStationLabel,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// When the shot was taken, milliseconds since 1970 (display only).
    LidarCapturedAt,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// The device that took it (display only).
    LidarDevice,
    /// Retired (CaveCAD Capture removed 2026-12-12): kept so older caves read and carry it.
    /// How the shot sits at its station: `x`, `y`, `z` (metres), `rotation` (degrees), `scale`, as text numbers; whatever else
    /// the shot needs to be placed. Empty means as Capture placed it.
    LidarPose,
    /// The trip the trim belongs to.
    ScanTrimTrip,
    /// The view the trim applies in (`map`, `profile:<run>`, `section:<station>`).
    ScanTrimView,
    /// The scan (or sketch piece) the trim is of, as a path relative to the scans folder.
    ScanTrimPath,
    /// The outline: `px,py;px,py;...` in pixels from the scan's top left, three or more points. Everything outside it is
    /// left out of the views. The scan itself is never changed.
    ScanTrimOutline,
    /// What the pattern is: `motif`, `line` or `fill`.
    PatternKind,
    /// The pattern's name, as people see it.
    PatternName,
    /// The pattern's definition, as JSON text (see `cave-pattern`).
    PatternDef,
    /// Which setting this is (`drawing-scale`, ...).
    SettingKey,
    /// The setting's value, as text.
    SettingValue,
    /// The words.
    TextBody,
    /// Where the text starts.
    TextAt,
    /// Text height in drawing units.
    TextHeight,
    /// Rotation in degrees counter-clockwise.
    TextRotation,
    /// Where the photo's picture is in the package, relative to it: `images/<photo id>.<ext>` (the extension of the file
    /// taken).
    PhotoPath,
    /// The station the photo is tied to, by id. Empty while it waits for a station that does not exist yet.
    PhotoStation,
    /// The station label typed when the photo was taken before its station existed: the photo is matched by this label
    /// (case and spaces ignored, first in survey order) until it is moved, which clears it.
    PhotoStationLabel,
    /// The caption (optional).
    PhotoCaption,
    /// Where the camera pointed, degrees magnetic, as the phone measured it; `None` when not measured. Shown with the
    /// trip's declination added.
    PhotoHeading,
    /// Degrees above (+) or below (-) level the camera pointed; `None` when not measured.
    PhotoTilt,
    /// When it was taken (ISO 8601, from the phone or the file). Display only: never orders anything.
    PhotoTakenAt,
    /// SHA-256 (lowercase hex) of the picture when it was added: what tells the right file from a changed one.
    PhotoSha,
    /// The picture's size in bytes when it was added.
    PhotoSize,
    /// The trip the photo was taken on (the survey session's trip on the phone; on the desktop the trip that reached its
    /// station). What the trip's team says about the photo (who took it) hangs on this.
    PhotoTrip,
    /// A clip's length in seconds: set, the photo is a video clip (its picture is `.mp4` or `.mov`); `None` for a still.
    PhotoSeconds,
    /// The clip (a `Photo` with depth) the measurement is on.
    MeasurePhoto,
    /// Seconds into the clip where it was measured.
    MeasureAt,
    /// The first point picked, in clip pixels from the top left (x right, y down).
    MeasureA,
    /// The second point picked, in clip pixels; `None` for a distance from the camera.
    MeasureB,
    /// The person's words for it ("chamber"), shown before the value.
    MeasureLabel,
    /// A person chose the photo's station (moved it): card placement keeps it, as a LiDAR shot keeps `LidarStation`.
    PhotoStationChosen,
    /// Where the voice note's recording is in the package: `audio/<note id>.<ext>` (the recording's own type: `m4a` on
    /// an iPhone, `webm` on Android, the file's type when added on the desktop).
    NotePath,
    /// The station the voice note is tied to, by id. Empty while it waits for a station that does not exist yet.
    NoteStation,
    /// The station label typed when the note was recorded before its station existed: matched by this label (case and
    /// spaces ignored, first in survey order) until the note is moved, which clears it.
    NoteStationLabel,
    /// The trip the note was recorded on (the survey session's trip on the phone; on the desktop the trip that reached
    /// its station). Who recorded it hangs on this.
    NoteTrip,
    /// The note's title (optional).
    NoteTitle,
    /// What was said, as text: the transcript the phone made on the device itself, where it can; editable. Empty when none.
    NoteText,
    /// How long the recording is, in seconds; `None` when not known.
    NoteSeconds,
    /// When it was recorded (ISO 8601). Display only: never orders anything.
    NoteRecordedAt,
    /// SHA-256 (lowercase hex) of the recording when it was added: what tells the right file from a changed one.
    NoteSha,
    /// The recording's size in bytes when it was added.
    NoteSize,
    /// The caver's name as typed. Display only: the id came from the name when the caver was first made, and a rename
    /// keeps it.
    CaverName,
    /// A note about the caver (optional).
    CaverNote,
    /// The caver this one was merged into (Merge in the Cavers view). A merged caver is not removed: it stays as this
    /// record, so a trip place another device gave it before the sync is shown under the caver it was merged into
    /// (`cave_team::resolve`). None for a caver that was never merged.
    CaverMergedInto,
    /// The trip the member was on.
    MemberTrip,
    /// The caver the member is.
    MemberCaver,
    /// What they did on the trip (`instruments`, `book`, `sketch`, `point`, `photographer`, or free text); empty when
    /// not said.
    MemberRole,
    /// The trip's station prefix: the next-station suggestion counts `<prefix>1`, `<prefix>2`, ... so teams surveying
    /// offline from one tie-in station never hand out the same names. Empty for none.
    TripPrefix,
    /// The station the trip starts from (its tie-in), by id; none when not set. An empty page starts there.
    TripStartStation,
    /// Who took the photo: the caver, set at capture from the photo's trip (its member tagged `photographer`,
    /// `cave_team::capture_photographer`), on the after-shot sheet, or in the property registry. None when not known.
    PhotoBy,
    /// Who recorded the voice note: the caver using the phone when it was recorded (changeable). None when not known.
    NoteBy,
    /// The brought-in cave's station this tie joins.
    TieStation,
    /// This cave's station it is the same place as.
    TieTo,
    /// The bring-in this tie was made by.
    TieFold,
    /// The id of the cave that was brought in (as its file records it).
    FoldCaveId,
    /// Its name when it was brought in.
    FoldCaveName,
    /// The device its sync file came from ("Ana's iPhone").
    FoldFromDevice,
    /// The prefix its clashing station names were given; empty when both names were kept.
    FoldPrefix,
    /// Where a clip starts playing, seconds into its file (a person's trim: the file is never cut). `None`: its start.
    PhotoTrimIn,
    /// Where a clip stops playing, seconds into its file. `None`: its end. Depth points and saved measurements outside
    /// the span stay in the cave, unseen, and come back when the span is widened.
    PhotoTrimOut,
    /// The clip's poster frame, seconds into its file. `None`: the middle of the trim span.
    PhotoPoster,
    /// The clip plays without sound. Playback only: the file, exports and sync copies keep their sound.
    PhotoMute,
    /// A person's correction of the measured heading, degrees (within ±180). `PhotoHeading` keeps the reading; a clip's
    /// whole direction track turns by this.
    PhotoHeadingTurn,
    /// A person's correction of the measured tilt, degrees.
    PhotoTiltTurn,
    /// A heading a person typed for a photo with no reading, degrees magnetic. Never a turn of a reading that does not
    /// exist; ignored while `PhotoHeading` holds a reading.
    PhotoHeadingGiven,
    /// A tilt a person typed for a photo with no reading, degrees. Ignored while `PhotoTilt` holds a reading.
    PhotoTiltGiven,
    /// The language the voice note's transcript is made in (BCP-47, `en-US`); empty: the device's own language.
    NoteLanguage,
    /// The layer's name.
    LayerName,
    /// True when the layer is switched off (hidden).
    LayerHidden,
    /// True when the layer is locked: its things show but cannot be changed.
    LayerLocked,
    /// True when the layer is left off sheets (does not plot).
    LayerNoPlot,
    /// A note a person left on the layer.
    LayerNote,
    /// The layer's colour, as text; empty to keep each thing's own.
    LayerColor,
    /// The layer's line weight in paper mm; not set to keep each thing's own.
    LayerWeight,
    /// The layer's line type, by name; empty to keep each thing's own.
    LayerLinetype,
    /// The layer's opacity from 0 to 1; not set to keep each thing's own.
    LayerOpacity,
    /// Unused (superseded by one field per part, `LayerMask` ... `LayerTaper`, 2026-12-23); carried for files that hold
    /// it. Was the layer's word, mask and taper look parts: part name to value text.
    LayerLook,
    /// True for a layer a person made (false for a kind's default layer).
    LayerOwn,
    /// The group's name.
    GroupName,
    /// The group this group sits in (one level of nesting); none for a top-level group.
    GroupParent,
    /// The group the member is filed in.
    MemberGroup,
    /// The layer filed in the group.
    MemberLayer,
    /// The saved layer state's name.
    StateName,
    /// What each layer's switches and look were: layer id to a record of them.
    StateRecords,
    /// True when everything of the trip is switched off.
    TripHidden,
    /// True when everything of the trip is locked.
    TripLocked,
    /// True when everything of the trip is left off sheets.
    TripNoPlot,
    /// The trip of the pair.
    TripLayerTrip,
    /// The layer of the pair.
    TripLayerLayer,
    /// True when the trip's things on this layer are switched off.
    TripLayerHidden,
    /// True when the trip's things on this layer are locked.
    TripLayerLocked,
    /// True when the trip's things on this layer are left off sheets.
    TripLayerNoPlot,
    /// The layer a drawn line or area is on; none for its kind's default layer.
    FeatureLayer,
    /// The layer a symbol is on; none for its kind's default layer.
    SymbolLayer,
    /// The layer a word is on; none for its kind's default layer.
    TextLayer,
    /// A layer of your own's mask behind its symbols and words: `1` on, `0` off, empty to keep the default.
    LayerMask,
    /// A layer of your own's mask size, 1 to 3 times; not set to keep the default.
    LayerMaskScale,
    /// A layer of your own's font (`sans`, `serif`, `mono`, `cond`); empty to keep the default.
    LayerFont,
    /// A layer of your own's italic: `1` on, `0` off, empty to keep the default.
    LayerItalic,
    /// A layer of your own's letter case, by name; empty to keep the default.
    LayerCase,
    /// A layer of your own's letter spacing in em; not set to keep the default.
    LayerSpacing,
    /// A layer of your own's word size in pt; not set to keep the default.
    LayerSize,
    /// A layer of your own's line taper in paper mm; not set to keep the default.
    LayerTaper,
    /// True when a default group (one from the catalogue, at an id made from its path) was deleted.
    GroupGone,
    /// True when the layer is taken out of the group (a default layer out of the group the catalogue files it in).
    MemberOut,
    /// The view a layer of your own belongs to: `plan` (or empty), `profile` or `section`. Only things drawn in that
    /// view may be moved onto it (Nathan, 2026-12-23: Plan, Profile and Section drawings are on separate layers).
    LayerPlane,
    /// The views the member draws on the trip's phones, in cave mode: `plan`, `profile` and `section`, comma-separated
    /// in that order; empty for none (that phone adds photos, clips and notes only).
    MemberDraws,
    /// A cross-section sketch drawn ahead of the survey (phone cave mode): the name of the station it is drawn at, kept
    /// until a station of that name exists; the sketch then shows at that station (matched by name, ignoring case).
    /// Empty on a sketch that names its station by `FeatureStation`.
    FeatureStationLabel,
    /// The near reading on the left when the notes give two (`2.5/10`: the near rock, then the full extent past a
    /// ledge). `ShotLeft` keeps the far one, which is the wall. In the trip's distance unit; unset for a single reading.
    ShotLeftNear,
    /// See `ShotLeftNear`.
    ShotRightNear,
    /// See `ShotLeftNear`.
    ShotUpNear,
    /// See `ShotLeftNear`.
    ShotDownNear,
    /// The near reading on the left at the trip's first station (see `ShotLeftNear`).
    TripStartLeftNear,
    /// See `TripStartLeftNear`.
    TripStartRightNear,
    /// See `TripStartLeftNear`.
    TripStartUpNear,
    /// See `TripStartLeftNear`.
    TripStartDownNear,
    /// The name of a profile a person made (a survey's own profile goes by the survey's key and has none).
    ProfileName,
    /// The stations a profile goes through, in order: station ids separated by spaces, the first and last station and
    /// any in between that say which way it goes. Empty on a survey's own profile: its ends are found automatically.
    ProfileStations,
}

impl Field {
    /// The kind of entity this field belongs to.
    pub fn kind(self) -> Kind {
        self.meta().0
    }

    /// The type of value this field holds.
    pub fn value_type(self) -> ValueType {
        self.meta().1
    }

    /// The one place that says which kind and value type each field has.
    fn meta(self) -> (Kind, ValueType) {
        use Field::*;
        use Kind as K;
        use ValueType as V;
        match self {
            TripName => (K::Trip, V::Text),
            TripDate => (K::Trip, V::Text),
            TripTeam => (K::Trip, V::Text),
            TripDeclination => (K::Trip, V::Number),
            TripDeclinationSource => (K::Trip, V::Text),
            TripDistanceUnit => (K::Trip, V::Text),
            TripTapeMode => (K::Trip, V::Text),
            TripOrder => (K::Trip, V::Number),
            TripCaveName | TripInstruments | TripStartNote | TripScans => (K::Trip, V::Text),
            TripScanAlign => (K::Trip, V::Map),
            TripStartLeft | TripStartRight | TripStartUp | TripStartDown => (K::Trip, V::Number),
            TripStartLeftOpen | TripStartRightOpen | TripStartUpOpen | TripStartDownOpen => {
                (K::Trip, V::Flag)
            }
            StationLabel => (K::Station, V::Text),
            StationStatus | StationTeamNote | StationAssigned => (K::Station, V::Text),
            StationBenchmark => (K::Station, V::Flag),
            StationFixedX => (K::Station, V::Number),
            StationFixedY => (K::Station, V::Number),
            StationFixedZ => (K::Station, V::Number),
            ShotTrip => (K::Shot, V::Ref),
            ShotFrom => (K::Shot, V::Ref),
            ShotTo => (K::Shot, V::Ref),
            ShotDistance => (K::Shot, V::Number),
            ShotAzimuth => (K::Shot, V::Number),
            ShotInclination => (K::Shot, V::Number),
            ShotBackAzimuth => (K::Shot, V::Number),
            ShotBackInclination => (K::Shot, V::Number),
            ShotAzimuthOmitted => (K::Shot, V::Flag),
            ShotNoAdjust => (K::Shot, V::Flag),
            ShotOrder => (K::Shot, V::Number),
            ShotNote => (K::Shot, V::Text),
            ShotDeclination => (K::Shot, V::Number),
            ShotExcludeFromLength => (K::Shot, V::Flag),
            ShotExcludeFromAll => (K::Shot, V::Flag),
            ShotLeft => (K::Shot, V::Number),
            ShotRight => (K::Shot, V::Number),
            ShotUp => (K::Shot, V::Number),
            ShotDown => (K::Shot, V::Number),
            ShotLeftOpen => (K::Shot, V::Flag),
            ShotRightOpen => (K::Shot, V::Flag),
            ShotUpOpen => (K::Shot, V::Flag),
            ShotDownOpen => (K::Shot, V::Flag),
            ShotSplay => (K::Shot, V::Flag),
            ShotExcludeFromPlot => (K::Shot, V::Flag),
            ShotSweep => (K::Shot, V::Text),
            ShotClass => (K::Shot, V::Text),
            FeaturePath => (K::Feature, V::Path),
            FeatureType => (K::Feature, V::Text),
            FeatureShape => (K::Feature, V::Text),
            FeatureTrip => (K::Feature, V::Ref),
            FeatureStation => (K::Feature, V::Ref),
            FeatureRun => (K::Feature, V::Text),
            FeatureView => (K::Feature, V::Text),
            FeatureFlip => (K::Feature, V::Flag),
            FeatureText | FeatureNote => (K::Feature, V::Text),
            FeatureAnchored => (K::Feature, V::Anchored),
            FeatureStyle | FeatureStraight | FeatureColor | FeatureMask | FeatureFont
            | FeatureItalic => (K::Feature, V::Text),
            FeatureWeight | FeatureOpacity | FeatureMaskScale => (K::Feature, V::Number),
            FeatureTags => (K::Feature, V::Map),
            SymbolName => (K::Symbol, V::Text),
            SymbolAt => (K::Symbol, V::Point),
            SymbolRotation => (K::Symbol, V::Number),
            SymbolScale => (K::Symbol, V::Number),
            SymbolTrip => (K::Symbol, V::Ref),
            SymbolTags => (K::Symbol, V::Map),
            ScanPath | ScanNote => (K::Scan, V::Text),
            ScanComplete => (K::Scan, V::Flag),
            LidarShotId | LidarPath | LidarSha | LidarHeaderStation | LidarStationLabel
            | LidarDevice => (K::LidarShot, V::Text),
            LidarSize | LidarCapturedAt => (K::LidarShot, V::Number),
            LidarStation => (K::LidarShot, V::Ref),
            LidarPose => (K::LidarShot, V::Map),
            ScanTrimTrip => (K::ScanTrim, V::Ref),
            ScanTrimView | ScanTrimPath | ScanTrimOutline => (K::ScanTrim, V::Text),
            SettingKey | SettingValue => (K::Setting, V::Text),
            PatternKind | PatternName | PatternDef => (K::Pattern, V::Text),
            TextTrip => (K::Text, V::Ref),
            TextBody => (K::Text, V::Text),
            TextAt => (K::Text, V::Point),
            TextHeight => (K::Text, V::Number),
            TextRotation => (K::Text, V::Number),
            PhotoPath | PhotoStationLabel | PhotoCaption | PhotoTakenAt | PhotoSha => {
                (K::Photo, V::Text)
            }
            PhotoStation | PhotoTrip => (K::Photo, V::Ref),
            PhotoHeading | PhotoTilt | PhotoSize | PhotoSeconds => (K::Photo, V::Number),
            MeasurePhoto => (K::ClipMeasure, V::Ref),
            MeasureAt => (K::ClipMeasure, V::Number),
            MeasureA | MeasureB => (K::ClipMeasure, V::Point),
            MeasureLabel => (K::ClipMeasure, V::Text),
            PhotoStationChosen => (K::Photo, V::Flag),
            NotePath | NoteStationLabel | NoteTitle | NoteText | NoteRecordedAt | NoteSha => {
                (K::VoiceNote, V::Text)
            }
            NoteStation | NoteTrip => (K::VoiceNote, V::Ref),
            NoteSeconds | NoteSize => (K::VoiceNote, V::Number),
            CaverName | CaverNote => (K::Caver, V::Text),
            CaverMergedInto => (K::Caver, V::Ref),
            MemberTrip | MemberCaver => (K::TripMember, V::Ref),
            MemberRole => (K::TripMember, V::Text),
            TripPrefix => (K::Trip, V::Text),
            TripStartStation => (K::Trip, V::Ref),
            PhotoBy => (K::Photo, V::Ref),
            NoteBy => (K::VoiceNote, V::Ref),
            TieStation | TieTo | TieFold => (K::StationTie, V::Ref),
            FoldCaveId | FoldCaveName | FoldFromDevice | FoldPrefix => (K::CaveFold, V::Text),
            PhotoTrimIn | PhotoTrimOut | PhotoPoster => (K::Photo, V::Number),
            PhotoMute => (K::Photo, V::Flag),
            PhotoHeadingTurn | PhotoTiltTurn | PhotoHeadingGiven | PhotoTiltGiven => {
                (K::Photo, V::Number)
            }
            NoteLanguage => (K::VoiceNote, V::Text),
            LayerName => (K::Layer, V::Text),
            LayerHidden => (K::Layer, V::Flag),
            LayerLocked => (K::Layer, V::Flag),
            LayerNoPlot => (K::Layer, V::Flag),
            LayerNote => (K::Layer, V::Text),
            LayerColor => (K::Layer, V::Text),
            LayerWeight => (K::Layer, V::Number),
            LayerLinetype => (K::Layer, V::Text),
            LayerOpacity => (K::Layer, V::Number),
            LayerLook => (K::Layer, V::Map),
            LayerOwn => (K::Layer, V::Flag),
            GroupName => (K::LayerGroup, V::Text),
            GroupParent => (K::LayerGroup, V::Ref),
            MemberGroup => (K::LayerGroupMember, V::Ref),
            MemberLayer => (K::LayerGroupMember, V::Ref),
            StateName => (K::LayerState, V::Text),
            StateRecords => (K::LayerState, V::Map),
            TripHidden => (K::Trip, V::Flag),
            TripLocked => (K::Trip, V::Flag),
            TripNoPlot => (K::Trip, V::Flag),
            TripLayerTrip => (K::TripLayer, V::Ref),
            TripLayerLayer => (K::TripLayer, V::Ref),
            TripLayerHidden => (K::TripLayer, V::Flag),
            TripLayerLocked => (K::TripLayer, V::Flag),
            TripLayerNoPlot => (K::TripLayer, V::Flag),
            FeatureLayer => (K::Feature, V::Ref),
            SymbolLayer => (K::Symbol, V::Ref),
            TextLayer => (K::Text, V::Ref),
            LayerMask | LayerFont | LayerItalic | LayerCase => (K::Layer, V::Text),
            LayerMaskScale | LayerSpacing | LayerSize | LayerTaper => (K::Layer, V::Number),
            GroupGone => (K::LayerGroup, V::Flag),
            MemberOut => (K::LayerGroupMember, V::Flag),
            LayerPlane => (K::Layer, V::Text),
            MemberDraws => (K::TripMember, V::Text),
            FeatureStationLabel => (K::Feature, V::Text),
            ShotLeftNear | ShotRightNear | ShotUpNear | ShotDownNear => (K::Shot, V::Number),
            TripStartLeftNear | TripStartRightNear | TripStartUpNear | TripStartDownNear => {
                (K::Trip, V::Number)
            }
            ProfileName | ProfileStations => (K::Profile, V::Text),
        }
    }

    /// What an unset field reads as: empty text, not measured, false, no reference.
    pub fn default_value(self) -> Value {
        match self.value_type() {
            ValueType::Text => Value::Text(String::new()),
            ValueType::Number => Value::Number(None),
            ValueType::Flag => Value::Flag(false),
            ValueType::Ref => Value::Ref(None),
            ValueType::Point => Value::Point(None),
            ValueType::Path => Value::Path(None),
            ValueType::Map => Value::Map(BTreeMap::new()),
            ValueType::Anchored => Value::Anchored(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_declared_types() {
        use Field::*;
        for f in [
            TripName,
            TripDeclination,
            StationFixedZ,
            ShotFrom,
            ShotSplay,
            ShotLeft,
            ShotLeftOpen,
        ] {
            assert_eq!(f.default_value().value_type(), f.value_type());
        }
    }

    #[test]
    fn kinds_split_as_expected() {
        assert_eq!(Field::TripDate.kind(), Kind::Trip);
        assert_eq!(Field::StationLabel.kind(), Kind::Station);
        assert_eq!(Field::ShotDownOpen.kind(), Kind::Shot);
    }

    #[test]
    fn unmeasured_is_not_zero() {
        assert_ne!(Value::Number(None), Value::Number(Some(0.0)));
        assert!(!Value::Number(Some(f64::NAN)).is_valid());
    }
}
