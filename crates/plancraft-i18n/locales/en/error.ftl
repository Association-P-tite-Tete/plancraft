# English catalogue, domain "error". Fluent format: key = text, variables { $name }.

# Command registry messages (English). Missing keys fall back to French.
error-command-not-found = Command “{ $name }” does not exist.
error-command-duplicate = A command named “{ $name }” is already registered.
error-invalid-command-name = Invalid command name “{ $name }”: expected domain.verb in lowercase.
error-wall-not-found = Wall "{ $wall_id }" does not exist.
error-invalid-section-line = The section line needs at least two distinct points (more than { $min_distance } mm apart).
error-wall-too-short = Wall too short ({ $length } mm): two points must be at least 1 mm apart.
error-walltype-not-found = Wall type "{ $walltype_id }" does not exist.
error-walltype-in-use = Type "{ $name }" is used by { $walls } wall(s).
error-material-not-found = Material "{ $material_id }" does not exist.
error-wall-face-not-found = No wall face matches: wall "{ $wall_id }" does not exist.
error-lining-not-found = Lining "{ $lining_id }" does not exist.
error-opening-not-found = Opening "{ $opening_id }" does not exist.
error-window-not-found = Roof window "{ $window_id }" does not exist.
error-opening-out-of-wall = The opening extends past the wall ({ $length } mm long).
error-opening-overlap = The opening overlaps opening "{ $opening_id }" of the same wall.
error-wall-too-thin = Wall too thin ({ $thickness } mm): a pocket door needs at least { $minimum } mm.
error-niche-too-deep = Niche too deep ({ $depth } mm): the wall is only { $thickness } mm thick.
error-niche-not-found = Niche "{ $niche_id }" not found.
error-opening-too-high = Head at { $head_height } mm: higher than the wall ({ $wall_height } mm).
error-room-not-found = Room "{ $room_id }" does not exist.
error-slab-not-found = Floor "{ $slab_id }" does not exist.
error-floortype-not-found = Floor type "{ $floortype_id }" does not exist.
error-floortype-in-use = Floor type "{ $name }" is used by { $slabs } floor(s).
error-invalid-polygon = Invalid outline: it needs at least three points and must not cross itself.
error-invalid-pack = Rule pack rejected: { $file } ({ $pointer }): { $detail }.
error-pack-conflict = A rule pack for { $jurisdiction } is already loaded.
error-rule-not-found = Rule "{ $id }" does not exist.
error-rule-missing-for-country = No rule "{ $id }" for country { $country } on { $date }.
error-unsupported-schema = Unsupported schema: only IFC4 is written.
error-lot-not-found = Lot "{ $lot_id }" does not exist.
error-empty-lot = Lot "{ $number }" has no closed room: shares cannot be computed.
error-no-weighted-area = Every weighted area is zero: there are no shares to split. Enter a coefficient above 0.
error-invalid-coefficient = The coefficient must be a number between 0 and 100.
error-diagnostic-not-found = Diagnostic "{ $diagnostic_id }" does not exist.
error-unknown-diagnostic-type = Diagnostic type "{ $type }" does not exist (asbestos, lead, termites, electrical, gas, dpe, risks, sanitation, measurement).
error-shape-not-found = Takeoff shape "{ $shape_id }" does not exist.
error-lot-number-taken = Lot number "{ $number }" is already taken.
error-point-outside-room = The point is outside room "{ $room_id }".
error-opening-outside-slab = The floor opening goes beyond the floor ({ $area_mm2 } mm² outside).
error-stair-not-found = Staircase "{ $stair_id }" does not exist.
error-image-too-large = Image too large: at most { $max } pixels per side.
error-render-unavailable = No renderer is available on this machine.
error-view-name-taken = A view named "{ $name }" already exists.
error-roof-view-not-saved = The roof plan cannot be saved as a view: show the level to keep first.
error-layer-name-taken = A layer named "{ $name }" already exists.
error-layer-not-found = Layer "{ $layer_id }" does not exist.
error-layer-protected = Layer "{ $layer }" is the default layer of a category: it cannot be deleted.
error-layer-locked = Layer "{ $layer }" is locked: its objects cannot be modified.
error-unknown-jurisdiction = No rule pack is loaded for jurisdiction "{ $jurisdiction }" (loaded packs: { $loaded }).
error-unknown-language = Language "{ $language }" is not available (languages: { $allowed }).
error-invalid-profile = Unknown regulatory profile: "{ $profile }". Allowed profiles: { $allowed }.
error-invalid-date = Invalid date: "{ $date }". Expected format: YYYY-MM-DD.
error-template-name-taken = A template named "{ $name }" already exists.
error-template-not-found = Template "{ $template_id }" does not exist.
error-sample-unavailable = The sample project is not available ({ $detail }).
error-cancelled = The command was stopped on request.
error-input-required = The user must confirm before the command is applied.
error-confirmation-declined = The proposal was declined: the project is unchanged.
error-invalid-continuation = The confirmation continuation is invalid or was altered.
error-project-changed = The project changed since the confirmation request: a new request is issued.
error-test-failure = Simulated failure at step { $step }.
error-parcel-not-closed = The outline entered as lengths does not close: gap of { $gap_mm } mm (tolerance { $tolerance_mm } mm).
error-parcel-not-found = { $source ->
    [cadastre] No cadastral parcel matches “{ $query }”.
   *[other] The project has no parcel.
}
error-parcel-missing = The project has no parcel: draw it or import it from the cadastre before the site plan.
error-invalid-location = Invalid location ({ $field }): latitude from -90 to 90°, longitude from -180 to 180°, known IANA time zone (for example Europe/Paris).
error-location-missing = The project is not placed on the map: give its latitude and longitude before setting the sun.
error-feature-not-found = Site element “{ $feature_id }” does not exist.
error-cadastre-unreachable = The cadastre service ({ $service }) is not responding: check the Internet connection, then try again.
error-invalid-length = Cannot read “{ $text }”: type a positive length or a simple calculation, such as 350-7 or 120/2.
error-phase-not-applicable = Object "{ $object_id }" has no phase here: a room follows its walls, and a floor tied to a level or a room cannot be deleted.
error-device-not-found = Electrical device "{ $device_id }" does not exist.
error-elec-link-incompatible = A "{ $control }" cannot drive a "{ $target }".
error-link-not-found = Control link "{ $link_id }" does not exist.
error-sheet-not-found = Sheet "{ $sheet_id }" does not exist.
error-viewport-not-found = Viewport "{ $viewport_id }" does not exist.
error-view-in-use = View "{ $view_id }" is placed on a sheet: remove its viewport first.
error-proposal-not-found = Proposal "{ $proposal_id }" not found.
error-proposal-conflict = The proposal no longer applies to the changed project: step { $step } ({ $command }) fails ({ $cause }). Nothing was changed.
error-variant-not-found = Variant "{ $variant_id }" not found.
error-too-many-variants = The project already has { $max } variants, main included.
error-variant-name-taken = A variant is already named "{ $name }".
error-cannot-delete-main = The main variant cannot be deleted.
error-step-failed = Step { $step } ({ $command }) of the proposal fails ({ $cause }).
error-outside-project = This step would act outside the project (personal price list, other project, file on this computer, conversion): do it yourself.
error-step-not-allowed = "{ $command }" is not allowed here: a proposal, a sequence or a history only runs commands that modify the project.
error-underlay-not-found = Underlay “{ $underlay_id }” does not exist.
error-underlay-locked = Underlay “{ $underlay_id }” is locked: unlock it to calibrate or move it.
error-calibration-points-identical = The two calibration points are the same: pick two distinct image points.
error-no-underlay-here = There is no underlay at this point: click the image or PDF to scale.
error-facade-target = Point to the façade with a wall or a direction, one of the two only, without a room or a place along the wall.
error-page-not-found = Page { $page } does not exist (the document has { $pages }).
error-invalid-underlay-file = The underlay file cannot be read: { $detail }.
error-titleblock-not-found = Title block template "{ $titleblock_id }" does not exist.
error-unknown-field = Field "{ $field }" is not a free field of the sheet's title block.
error-annotation-not-found = Annotation “{ $annotation_id }” does not exist.
error-target-not-found = Target “{ $target }” does not exist.
error-license-required = A declared free licence is required: SPDX identifier (CC0 or CC-BY) and author.
error-unknown-category = Category "{ $category }" does not exist: rooms, doors, windows, electrical, plumbing, furniture, appliances or hvac (heating and ventilation).
error-unknown-column = Column "{ $column }" does not exist for category "{ $category }".
error-schedule-not-found = Schedule "{ $schedule_id }" does not exist.
error-schedule-not-numbered = Schedule "{ $schedule_id }" has no numbering.
error-table-not-found = Table "{ $table_id }" is not placed on any sheet.
error-unit-mismatch = The price unit ({ $price_unit }) differs from the takeoff unit of category "{ $category }" ({ $takeoff_unit }).
error-invalid-csv = Unreadable CSV file: { $detail }.
error-write-failed = The file "{ $path }" could not be written.
# DXF and DWG (S12.4)
error-invalid-dxf = The file is not a readable DXF ({ $reason }).
error-dwg-converter-missing = No DWG converter is configured: set its path in the preferences, or in the { $variable } variable. It is called as: { $call }.
error-dwg-conversion-failed = The DWG conversion failed ({ $reason }: { $detail }).
error-underlay-layer-not-found = Layer “{ $layer }” does not exist in underlay “{ $underlay_id }”.
error-underlay-not-calibrated = Underlay “{ $underlay_id }” is not calibrated: calibrate it (two points and their real distance) before tracing it.
error-underlay-not-vector = Underlay “{ $underlay_id }” is not a PDF page: its dimensions cannot be read as text.
error-unsupported-version = Version { $version } is not supported; version written: { $supported }.
error-desktop-not-running = No PlanCraft application is open: start the desktop application, then run “plancraft-cli mcp --connect” again.
error-object-not-found = Object "{ $object_id }" does not exist.
error-item-not-found = Object "{ $item_id }" is not in the library.
error-fixture-not-found = Plumbing fixture "{ $fixture_id }" does not exist.
error-pipe-not-found = Network run "{ $pipe_id }" does not exist.
error-object-not-resizable = Object "{ $item_id }" has a fixed size.
error-panel-not-found = Electrical panel "{ $panel_id }" does not exist.
error-circuit-not-found = Circuit "{ $circuit_id }" does not exist.
error-equipment-not-found = Equipment "{ $equipment_id }" (panel, heating or ventilation) does not exist.
error-invalid-host = This item cannot be placed there: { $type ->
    [radiator] { hvac-type-radiator }
    [underfloor_heating] { hvac-type-underfloor-heating }
    [heat_pump_indoor] { hvac-type-heat-pump-indoor }
    [heat_pump_outdoor] { hvac-type-heat-pump-outdoor }
    [boiler] { hvac-type-boiler }
    [water_tank] { hvac-type-water-tank }
    [ventilation_unit] { hvac-type-ventilation-unit }
    [extract_vent] { hvac-type-extract-vent }
    [air_inlet] { hvac-type-air-inlet }
   *[other] { $type }
} ({ $host ->
    [wall] on a wall
    [floor] on the floor
    [ceiling] on the ceiling
   *[other] { $host }
}).
error-cabinet-not-found = Kitchen cabinet "{ $cabinet_id }" does not exist.
error-run-too-short = The { $length } mm run is too short: no module (the narrowest is { $min } mm) or filler fits.
error-model-too-complex = The model has { $triangles } triangles, more than the configured maximum ({ $max }).
error-invalid-model = The 3D model cannot be read: { $detail }.
error-item-in-use = Object "{ $item_id }" is placed { $count } times in the project.
error-block-name-taken = A block named "{ $name }" already exists in the library.
error-block-not-found = Block not found: { $block_id }.
error-blocks-overlap = Some blocks overlap: { $block_ids }.
error-invalid-block = Invalid block file ({ $detail }).
error-roof-not-found = { $roof_id ->
    [none] This project has no roof.
   *[other] Roof "{ $roof_id }" does not exist.
}
error-no-exterior-walls = Level "{ $level_id }" has no exterior wall to carry a roof.
error-invalid-slope = A roof plane slope must be above 0° and at most 75°.
error-edge-not-found = The roof has no side number { $edge_index }.
error-dormer-not-found = Dormer "{ $dormer_id }" does not exist.
error-dormer-out-of-plane = This dormer goes beyond its roof plane or spans a notch in it: change its size or its slope, or place it elsewhere. A recessed terrace must stay inside the outer walls that rise above its floor.
error-dormer-panels-too-thick = With these thicknesses there is no room left for the dormer window: reduce them, or enlarge the dormer.
error-facade-wall-not-found = No outside wall runs along the eave under the dormer: place it above an outside wall.
error-bay-out-of-dormer = The bay is wider or taller than the free space in this dormer, between its walls and roof.
error-opening-out-of-plane = This roof window goes beyond its roof plane or spans a notch in it: change its size or place it elsewhere.
error-roof-opening-overlap = A dormer or a roof window already takes up this place.
error-framing-not-found = Framing "{ $framing_id }" does not exist.
error-worktop-not-found = Worktop "{ $worktop_id }" does not exist.
error-cutout-not-found = Cutout "{ $cutout_id }" does not exist.
error-cutout-outside-worktop = The cutout extends beyond the worktop.
error-cutout-overlap = There is no room: another worktop cutout is at the same place.
error-worktop-required = Click a worktop: the hob and the sink sit on it.
error-archive-not-found = Archive "{ $archive_id }" does not exist.
error-asset-in-use = Asset "{ $asset_id }" is still in use.
error-asset-not-found = Asset "{ $asset_id }" does not exist in this project.
error-asset-too-large = The asset is too large ({ $size } bytes, maximum { $max }).
error-doc-not-found = Document "{ $doc }" is not open.
error-file-corrupted = File "{ $path }" is damaged: it cannot be opened.
error-file-not-found = File "{ $path }" cannot be found.
error-invalid-input = Invalid input for command "{ $command }" (field "{ $field }").
error-invalid-json = Invalid JSON: { $detail }
error-invalid-output = Command "{ $command }" produced an invalid output.
error-invalid-project = The project file is invalid (field "{ $field }").
error-invalid-reference = Unknown reference: { $reference }
error-invalid-scale = Invalid scale "{ $scale }": write 1:50 (from 1:1 to 1:100000).
error-invalid-script = Invalid script: { $detail }
error-io-error = File access error on "{ $path }".
error-level-name-taken = A level is already named "{ $name }".
error-level-not-empty = Level "{ $name }" contains { $objects } object(s): confirm the deletion.
error-level-not-found = Level "{ $level_id }" does not exist.
error-level-overlap = Level "{ $name }" would overlap level "{ $other }".
error-no-open-group = No operation group is open.
error-nothing-to-redo = There is nothing to redo.
error-nothing-to-undo = There is nothing to undo.
error-path-reserved = This folder holds PlanCraft automatic backups, whose files it deletes: save the project elsewhere.
error-path-required = Give the file to save the project to.
error-replay-failed = Replay failed at operation "{ $op_id }" ({ $cause }).
error-schema-too-new = This project was saved by a newer version of PlanCraft (format { $found }, supported version: { $supported }).
error-style-not-found = Style "{ $style_id }" does not exist.
error-unsupported-media-type = Unsupported file type: { $media_type }.
error-view-not-found = View "{ $view_id }" does not exist.
error-unknown-locale = Locale "{ $locale }" is not available (languages: { $allowed }).
error-invalid-value = Value "{ $value }" cannot be read: expected a number, an ISO 8601 date (YYYY-MM-DD) or an ISO 4217 currency code.
error-op-not-found = Operation "{ $op_id }" is not in the history: nothing was undone.
error-host-too-small = The { $width } mm appliance does not fit in a { $host_width } mm cabinet.
error-host-unsuitable = This appliance does not go in this cabinet: an oven goes in a base or tall cabinet, a dishwasher in a base cabinet, a fridge in a tall cabinet or against a wall.
error-host-occupied = This cabinet already holds an appliance.
error-appliance-not-found = Appliance "{ $appliance_id }" does not exist.
error-conflicting-infill = The infill cannot set both a spacing and a number of elements.
error-railing-not-found = Guardrail “{ $railing_id }” does not exist.
error-invalid-thickness = Impossible wall thickness ({ $thickness } mm): each end must keep a positive thickness, at the foot and at the top once the batters are taken off.
error-invalid-format = Invalid layout format: the piece dimensions must be positive ({ $w } × { $h } mm) and the joint zero or more ({ $joint } mm).
error-layout-not-found = Room "{ $room_id }" has no floor layout.
error-defect-not-found = Defect "{ $defect_id }" does not exist.
error-unsupported-image = { $named ->
    [false] This file is not a recognised image (PNG, JPEG, WebP, TIFF), or it is damaged.
   *[other] The file "{ $path }" is not a recognised image (PNG, JPEG, WebP, TIFF), or it is damaged.
}
error-image-too-many-pixels = { $named ->
    [false] This image is too large
   *[other] The image "{ $path }" is too large
}: { $width } × { $height } pixels. For this kind of image, PlanCraft accepts { $max_megapixels } million pixels. { $grey ->
    [true] Reduce its dimensions, then try again.
   *[other] Reduce its dimensions or convert it to greyscale, then try again.
}
error-paragraph-not-found = Paragraph "{ $paragraph_id }" does not exist in the description.
error-revision-description-required = The revision description is empty: describe the change.
error-revision-scheme-locked = Sheet "{ $sheet_id }" already has revisions in another scheme.
error-zone-out-of-wall = The zone goes beyond the face of wall "{ $wall_id }" (length { $length } mm, height { $height } mm).
error-walls-not-contiguous = Wall "{ $wall_id }" does not touch the previous one: a zone only continues across adjoining walls.
error-zone-not-found = Wall covering zone "{ $zone_id }" does not exist.
error-above-structural-ceiling = The suspended ceiling ({ $height } mm, { $thickness } mm thick, insulation included) is above the structural ceiling ({ $structural } mm).
error-ceiling-not-found = Suspended ceiling "{ $ceiling_id }" not found.
error-boxing-not-found = Boxing "{ $boxing_id }" not found.
error-invalid-path = Invalid path: at least two points, no zero-length segment.
error-render-too-large = Render too large: { $width } × { $height } pixels requested, at most { $max_width } × { $max_height }.
error-unknown-trade = Tool “{ $tool }” of command “{ $command }” declares an unknown trade: “{ $trade }”.
error-unknown-icon = Tool “{ $tool }” of command “{ $command }” declares an icon missing from the manifest: “{ $icon }”.
error-tool-duplicate = Tool “{ $id }” is declared twice (command “{ $command }”).
error-tool-not-found = No tool “{ $tool }” in the registry.
error-tool-gesture-invalid = The “{ $gesture }” gesture of tool “{ $tool }” does not find its fields in command “{ $command }”.
error-category-mismatch = Different categories: “{ $source }” cannot be replaced by “{ $target }”.
error-no-roof-above = No roof plane covers wall “{ $wall_id }”.
error-split-out-of-range = The cut point must lie inside the wall ({ $length } mm long), at least 1 mm from its ends.
error-split-through-opening = The cut point goes through opening or niche "{ $opening_id }".
error-walls-not-aligned = The two walls are not aligned (0.5° and 1 mm tolerance).
error-walls-differ = The two walls do not share type, thickness, height and category, or do not touch the same thing on the other side.
error-walls-not-touching = The two walls do not meet end to end.
error-no-intersection = The wall's extension does not meet the target wall's line.
error-walls-not-chained = The walls do not form a single chain connected end to end.
error-element-not-found = Element "{ $id }" does not exist in this document.
error-clipboard-empty = The clipboard is empty: copy some elements first.
error-array-too-large = Array of { $count } copies refused: { $max } at most.
error-degenerate-axis = The mirror axis must go through two distinct points.
error-last-level = Level "{ $name }" is the only one in the project: it cannot be deleted.
error-help-not-found = No help page for “{ $id }”.

error-export-too-large = The file would exceed { $max_bytes } bytes ({ $bytes } bytes), even with textures reduced to the smallest size.
error-issue-not-found = Issue “{ $issue_id }” does not exist.
error-viewpoint-not-found = Viewpoint “{ $viewpoint_id }” does not exist in this issue.
error-invalid-bcf = Unreadable BCF file: { $detail }
error-bcf-too-large = This BCF file is too large or too complex to open. Ask for a file with fewer remarks, snapshots or linked objects.
error-tab-not-found = The tab "{ $tab_id }" is not open.
error-tab-not-closable = The plan tab cannot be closed.
error-invalid-sh3d = Unreadable .sh3d file: { $detail }
error-unknown-method = Method "{ $method }" does not exist in the project's pack (methods: { $allowed }).

error-anchor-not-found = Dimension anchor “{ $field }” points to no object of the view.
error-dimension-not-found = Dimension “{ $dimension_id }” does not exist.
error-dimension-empty = Nothing to measure in this direction: the dimension would be zero.
error-unsupported-view = View “{ $view }” cannot be exported as { $format }.

# S25.10
error-recovery-in-use = Project "{ $project_id }" is open in another program, which is using this recovery. Close it there, then try again.
error-recovery-not-found = No recovery for project "{ $project_id }".
error-recovery-unreadable = The project recovery cannot be read; it is kept in the folder "{ $folder }".

# S25.9
error-format-unknown = Unrecognized format for "{ $name }": this file can be neither opened nor imported.
error-format-not-supported = "{ $name }" is in the { $format_id } format, which PlanCraft cannot read yet.

# S25.2
error-storage-failed = The preferences cannot be saved to "{ $path }".
error-nothing-to-freeze = Nothing to freeze: no code in use has a price in your library.

# Built-in assistant (S14.13)
error-assistant-not-configured = No AI is connected: choose one in the Assistant panel, or connect an external agent over MCP.
error-assistant-address-refused = Address refused: it must start with https://. http:// is accepted only for a service open on this computer (localhost).
error-assistant-failed = { $reason ->
    [auth] The assistant's provider rejects the key: check it in the Assistant panel. { $detail }
    [network] The assistant's provider does not answer: check the Internet connection, or open the software if it is on this computer. { $detail }
    [rate_limited] The assistant's provider is overloaded or your quota is used up: try again later. { $detail }
    [billing] The account with the assistant's provider has no credit left: add a payment method there. { $detail }
    [model] The chosen model cannot be found or cannot use PlanCraft's tools: choose another one in the Assistant panel. { $detail }
    [context] The model's working memory is too small to read a project: raise it (64,000 recommended) in the software's settings. { $detail }
    [refused] The assistant refused this request.
    [too_long] The assistant did not finish: ask for a simpler change.
   *[provider] The assistant returned no usable answer. { $detail }
}
error-keychain-unavailable = The system keychain is unavailable, the key is not saved: { $detail }

# S12.12
error-invalid-ids = The IDS file does not conform to the IDS 1.0 schema ({ $detail }).
error-invalid-ifc = The IFC file cannot be read at line { $line } ({ $detail }).
error-structure-no-room = No closed room contains this point.
error-rule-unverified = Rule "{ $rule_id }" is not verified against the official text: the certificate cannot be issued.
error-lot-not-concerned = Unit "{ $lot_id }" is neither a dwelling nor professional premises: no private floor area.
error-texture-too-large = Image too large for a texture: { $width } × { $height } px, { $size } bytes (at most 4096 px per side and 16 MiB).
error-invalid-face = Face “{ $face }” does not exist on this object.

# Thermal check (S19.4)
error-climate-zone-unknown = Unknown climate zone: enter a site postal code in metropolitan France.
error-climate-zone-unknown-department = Unknown climate zone: the rule does not cover department { $department }, only metropolitan France.
error-climate-zone-unknown-country = Unknown climate zone: the site is in country { $country }, the rule only covers metropolitan France.

# Keyboard shortcuts (S25.3)
error-action-not-found = The action "{ $action }" does not exist.
error-shortcut-conflict = The shortcut { $shortcut } is already used by "{ $name }".
error-shortcut-reserved = The shortcut { $shortcut } is reserved by the system or by PlanCraft.
error-shortcut-invalid = "{ $shortcut }" cannot be a shortcut here. A tool takes a single letter, Ctrl (Cmd on Mac) with a letter, or a function key. A menu takes Ctrl or Cmd with a letter, a digit or a sign, or a function key.
error-not-recognized = Stroke not recognised: draw a longer, straighter stroke.
error-survey-not-found = This survey is no longer in progress.
error-survey-not-closed = The room does not close: { $gap_mm } mm remain. Retake the last measurement or check the angles.
error-survey-crosses = The measured walls do not form a room: check the angles and which way you went around.
error-survey-closed = The room is already closed: finish the survey, or retake the last measurement.
error-survey-empty = The survey has no measurement yet.
