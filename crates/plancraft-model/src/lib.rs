//! Modèle de bâtiment de PlanCraft et format `project.json` (S01.1).
//!
//! Toutes les longueurs sont en millimètres (INV-8) ; les unités d'affichage sont une préférence
//! du projet. Le format est décrit par un schéma JSON publié (`docs/format/project.schema.json`)
//! et versionné par `schema_version`, avec une migration par passage de version (INV-9).

mod archive;
pub mod cache;
pub mod defect;
pub mod description;
pub mod diagnostic;
mod format;
mod locale;
mod price;
mod project;
mod room_label;
mod schedule;
mod sheet;
pub mod snap;
pub mod survey;
mod time;
pub mod variant;

pub use archive::{
    asset_extension, read_archive, read_zip_entry, sha256_hex, write_archive, ArchiveError,
    Manifest, ManifestFile, OpenedArchive, FORMAT_VERSION, MAX_DECOMPRESSED,
};
pub use defect::{Defect, DefectKind};
pub use description::{Description, DescriptionParagraph, DescriptionPhase, DescriptionRubric};
pub use diagnostic::{Diagnostic, DiagnosticKind, DiagnosticUsage};
pub use format::{
    migrate, project_schema, read_project, write_project, FormatError, Migration, MIGRATIONS,
    SCHEMA_VERSION,
};
pub use format::{
    v10_to_v11, v11_to_v12, v12_to_v13, v13_to_v14, v14_to_v15, v15_to_v16, v16_to_v17, v17_to_v18,
    v18_to_v19, v19_to_v20, v1_to_v2, v20_to_v21, v21_to_v22, v22_to_v23, v23_to_v24, v24_to_v25,
    v25_to_v26, v26_to_v27, v27_to_v28, v28_to_v29, v29_to_v30, v2_to_v3, v30_to_v31, v31_to_v32,
    v32_to_v33, v33_to_v34, v34_to_v35, v35_to_v36, v36_to_v37, v37_to_v38, v38_to_v39, v39_to_v40,
    v3_to_v4, v40_to_v41, v41_to_v42, v42_to_v43, v43_to_v44, v44_to_v45, v45_to_v46, v46_to_v47,
    v47_to_v48, v48_to_v49, v49_to_v50, v4_to_v5, v50_to_v51, v51_to_v52, v52_to_v53, v53_to_v54,
    v54_to_v55, v55_to_v56, v56_to_v57, v57_to_v58, v58_to_v59, v59_to_v60, v5_to_v6, v60_to_v61,
    v61_to_v62, v62_to_v63, v63_to_v64, v64_to_v65, v65_to_v66, v66_to_v67, v67_to_v68, v68_to_v69,
    v69_to_v70, v6_to_v7, v70_to_v71, v71_to_v72, v72_to_v73, v73_to_v74, v74_to_v75, v75_to_v76,
    v76_to_v77, v77_to_v78, v78_to_v79, v79_to_v80, v7_to_v8, v80_to_v81, v81_to_v82, v82_to_v83,
    v83_to_v84, v84_to_v85, v85_to_v86, v86_to_v87, v8_to_v9, v9_to_v10,
};
pub use locale::{
    jurisdiction_country, primary_language, LocaleDefaults, LocaleField, LocaleProfile, PaperSize,
    UnitSystem,
};
pub use price::{Price, PriceUnit};
pub use project::{
    builtin_views, clear_height, country_defaults, default_layers, derived_id, Address,
    AirTransfer, Anchor, AnchorRef, Appliance, ApplianceKind, Arch, AreaUnit, Asset,
    AutoDimensions, Backsplash, Band, Boxing, BoxingAgainst, BuiltinView, Cabinet, CabinetFront,
    CabinetKind, Ceiling, CeilingPlane, CircuitUsage, Client, CoreReference, CreatedPhase, Cutout,
    CutoutKind, Designer, DimensionArrow, DimensionOrientation, DimensionStyle, DimensionUnit,
    DisplayUnits, Dormer, DormerKind, DormerPlacement, DrawingLayer, DropCeiling, ElecAnchor,
    ElecCircuit, ElecDevice, ElecKind, ElecLink, ElecPanel, Elevation, ElevationKind, Extensions,
    Finishes, FloorLayout, FloorType, Framing, FramingSections, FramingSystem, FrontKind,
    FrontOpening, GeoReference, Guard, HingeSide, HvacEquipment, HvacKind, HvacMount, ImportedItem,
    InfillKind, Issue, IssueCamera, IssueComment, IssueViewpoint, Layer, LayerCategory,
    LayerFunction, LayoutPattern, LeaderAnnotation, LeaderTarget, Legend, LengthUnit, Level,
    LevelKind, LevelMark, Lining, LiningMode, Lintel, Location, Lot, LotKind, ManualDimension,
    ManualDimensionKind, MaterialLicense, MaterialThermal, Niche, ObjectPhase, Opening,
    OpeningKind, OpeningThermal, PanelEquipment, PanelEquipmentKind, Parcel, ParcelSource,
    PedimentShape, PhaseHatch, PhaseLine, PhaseState, PhaseStyle, Pipe, PipeNetwork, PlacedObject,
    Preferences, Project, ProjectId, ProjectInfo, ProjectMaterial, Railing, RailingInfill,
    RailingKind, RcdType, Recess, RecessBay, ReferenceBuilding, Regulatory, RegulatoryProfile,
    Roof, RoofAttachment, RoofEdge, RoofEdgeKind, RoofFall, RoofShape, RoofWindow, RoofWindowGrid,
    RoofWindowOperation, Room, RoomState, RoomUsage, SavedView, Section, Shutter, ShutterBox,
    ShutterKind, Site, SiteFeature, SiteFeatureKind, SitePlan, SketchBlock, Slab, SlabBasis,
    SlabOpening, SlabOpeningUsage, Stair, StairShape, SunSetting, TakeoffShape, TextAlign,
    TextAnnotation, TextureTransform, Thermal, TimberSection, Timestamp, Underlay, VectorLayer,
    VectorPath, VectorUnderlay, Ventilation, ViewAnnotations, ViewDimensions, ViewPhase, Wall,
    WallAlignment, WallCategory, WallContact, WallFinishZone, WallLayer, WallShape, WallSide,
    WallType, Weighting, WindowSetting, Worktop, ZoneSegment, DEFAULT_DROP_CEILING_THICKNESS,
    DEFAULT_FLOOR_THICKNESS, DEFAULT_MIN_CUT, DEFAULT_VIEW_SCALE, DEFAULT_WALL_THICKNESS,
    MIN_POCKET_WALL, PERSONAL_FIELDS,
};
pub use room_label::{RoomLabelField, RoomLabelFont, RoomLabelStyle, DEFAULT_ROOM_LABEL_MM};
pub use schedule::{
    Schedule, ScheduleCategory, ScheduleColumn, ScheduleNumbering, ScheduleSort, SheetTable,
};
pub use sheet::{
    Orientation, PaperFormat, Revision, RevisionScheme, RevisionTable, Sheet, SheetTitleblock,
    ViewNetwork, Viewport, DEFAULT_SHEET_MARGIN,
};
pub use survey::{Survey, SurveyDirection, SurveyOpening, SurveyOpeningKind, SurveyWall};
pub use time::format_utc_millis;
