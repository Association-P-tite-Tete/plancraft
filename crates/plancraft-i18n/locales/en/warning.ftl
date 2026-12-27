# English catalogue, domain "warning". Fluent format: key = text, variables { $name }.

warning-room-not-closed = Room not closed: its boundaries no longer enclose the space.
warning-floor-step = { $height } mm step between two neighbouring rooms.
warning-rule-unverified = Rule "{ $rule_id }" has not yet been checked against the official text.
warning-translation-missing = The summary of rule "{ $rule_id }" is not translated: it is shown in the country's language.
warning-existing-building-only = Rule "{ $rule_id }" covers works on an existing building; the project is declared as new.
warning-thermal-existing-insulation = Existing insulated walls or floors, below the minimum or of unknown resistance, not checked: { $count }. If their insulation is part of the works, draw it as a new lining or mark the element as new.
warning-thermal-altitude-unknown = Site altitude unknown: checked against the requirements below { $altitude } m, which are lower. Enter the ground altitude.
warning-profile-missing = The project has no regulatory profile: all rules were applied.
warning-elec-outside-room = Electrical device { $device_id } is not inside any room.
warning-elec-light-without-control = Light point { $device_id } has no control.
warning-viewport-clipped = The view overflows the frame of viewport "{ $viewport_id }" at this scale: it is clipped to the frame.
warning-marker-name-hidden = The name of marker "{ $name }" is too large for viewport "{ $viewport_id }": it is not drawn. Enlarge the viewport or shorten the name.
warning-price-missing = Line without a price: counted as zero.
warning-price-not-found = Requested price not found in the price book.
warning-unit-mismatch = The price unit differs from the line unit: line counted as zero.
warning-price-from-library = Price taken from the library, not yet copied into the project.
warning-fixture-overlaps-wall = Plumbing fixture { $fixture_id } overlaps wall { $wall_id }.
warning-block-no-host = Wall-mounted element { $object_id } of the block has no wall nearby: it is placed unattached.
warning-roof-simplified = The wall outline is not a rectangle: the roof covers its bounding rectangle.
warning-dormer-out-of-plane = A dormer goes beyond its plane since the last change: it is not drawn.
warning-dormer-wall-missing = A wall dormer has had no front wall under it since the last change.
warning-opening-out-of-plane = A roof window goes beyond its plane since the last change: it is not drawn.
warning-framing-not-sized = Framing sections are not sized: they must be checked by a professional.
warning-framing-partial = Some bays received no truss (return wing or gable): partial framing.
warning-cutout-too-close-to-edge = Cutout { $distance } mm from the worktop edge, below the { $min } mm minimum.
warning-cutout-outside-worktop = A cutout extends beyond the worktop: its cabinets have changed.
warning-cutout-reduced = Cutout reduced for lack of room: { $width } × { $depth } mm instead of { $usual_width } × { $usual_depth } mm.
warning-worktop-too-long = Worktop piece of { $length } mm, longer than the material's { $max_length } mm: joint proposed.
warning-profile-not-rental = The project's regulatory profile is not "rental": the decency check is given for information only.
warning-local-rules-to-check = National criterion only: local health regulations may be stricter and must be checked.
warning-individual-leases-not-covered = A house share with individual leases has its own criteria, which this check does not cover.
warning-symbol-fallback = Symbol "{ $kind }" is missing from set { $set }: French symbol used.
warning-nothing-evaluated = No rule could be compared with the project: no finding does not mean it is compliant.
warning-no-regulatory-check = Project without a country: no regulatory rule was checked, only ergonomic advice.
warning-archive-failed = The previous version could not be archived: { $detail }.
warning-asset-missing = A project asset is missing from the file: { $asset_id }.
warning-poses-off-face = Elements to set back against their wall: { $count }. See the Compliance panel, or run lining.refit.
warning-autosave-failed = The recovery save could not be written: { $detail }.
warning-recovery-available = A recovery save newer than the file exists ({ $at }).
warning-height-assumed = Room without a defined ceiling: level height assumed.
warning-rule-missing-for-country = No habitable area rule for this country: floor areas only.
warning-roof-sides-ignored = The roof cannot follow the wall outline: its settings by side do not apply.
warning-room-usage-undefined = Use not set: { $rooms }. Only the minimum shared by all rooms is proposed there. Choose their use, then try again.
warning-bathroom-zones-unchecked = { $rooms }: distances around the shower and the bath are not checked. Verify where the proposed devices are.
warning-insufficient-wall-space = Not enough free wall in "{ $room }": only the devices that fit were placed.
warning-elec-rule-missing = No rule “{ $rule_id }” for the project country.
warning-thermal-data-missing = Missing thermal data: a layer without λ or R, a roof without layers, or a window without Uw.
warning-thermal-indicative = Indicative report: thermal bridges are not counted. It does not replace a thermal study or an energy performance certificate.
warning-thermal-surface-unverified = The surface resistances included in R and U have not yet been checked against the official text.
warning-thermal-room-open = Room “{ $name }” has lost walls, demolished or deleted: it is counted as outdoors. If it is kept, draw the walls that close it.
warning-thermal-room-unclosed = Room “{ $name }” is not closed by walls: it is counted with its last outline. Close its walls for a correct report; if it no longer exists, delete it: this outline distorts the report.
warning-thermal-resistance-thickness = The resistance of “{ $material_id }” is given without a thickness and is used for layers of different thicknesses: give the thickness, or give λ.
warning-ventilation-usage-undefined = { $lot ->
        [none] Rooms
       *[other] Unit { $lot }, rooms
    } without a usage, not checked: { $rooms }. Choose their usage: the number of main rooms sets the required airflows.
warning-ventilation-no-main-room = { $lot ->
        [none] No main room
       *[other] Unit { $lot }: no main room
    } (living room, bedroom, office): the required airflows are those of a one-room dwelling. Check the usage of the rooms.
warning-ventilation-no-kitchen = { $lot ->
        [none] No kitchen
       *[other] Unit { $lot }: no kitchen
    }: its extraction is not checked. A kitchen open onto the living room also needs an air outlet.
warning-ventilation-open-bedroom = { $lot ->
        [none] No bedroom
       *[other] Unit { $lot }: no bedroom
    }: { $rooms } counts as one main room. A living room open onto a bedroom counts as two, with higher airflows.
warning-ventilation-rooms-without-lot = Rooms outside any unit, not checked: { $rooms }. Assign them to their dwelling.
warning-ventilation-no-dwelling = No dwelling to check: every room belongs to a unit of another type.
warning-ventilation-room-open = Room “{ $name }” no longer has all its walls: its ventilation is not checked. If it is kept, draw the walls that close it.
