# English catalogue, domain "panel". Fluent format: key = text, variables { $name }.

panel-lots-title = Lots
panel-lots-add = Add a lot
panel-lots-number = Number
panel-lots-name = Name
panel-lots-kind = Kind
panel-lots-rooms = Rooms
panel-lots-unassigned = Rooms without a lot
panel-lots-drop-hint = Drag rooms here to assign them to the lot.
panel-estimate-title = Estimate
panel-estimate-margin = Margin
panel-estimate-total-ht = Net total
panel-estimate-vat = VAT
panel-estimate-total-ttc = Gross total

# Desktop app Library panel (S14.4)
panel-library-title = Library
panel-library-search = Search for an object
panel-library-category = Category
panel-library-empty = No object found.
panel-library-catalog = Catalogue
panel-library-blocks-title = My blocks
panel-library-blocks-name = Block name
panel-library-blocks-save = Save selection
panel-library-blocks-empty = No saved block.

# Declared panels (S24.2)
panel-inspector-name = Properties
panel-library-name = Library
panel-journal-name = Journal
panel-phases-name = Phases
panel-defects-name = Defects
panel-issues-name = Remarks
panel-levels-name = Levels and layers
panel-help-name = Help
panel-outline-name = Objects
panel-materials-name = Materials
panel-empty = No project open
panel-close = Close panel

# Sheets panel (S24.11)
panel-sheets-name = Sheets
panel-sheets-new = New sheet
panel-sheets-new-name = Sheet
panel-sheets-up = Move sheet up
panel-sheets-down = Move sheet down
panel-sheets-viewports = { $count } view(s)
panel-sheets-place = Place on the sheet

# Diagnostics panel (S21.1)
panel-diagnostics-name = Diagnostics
panel-diagnostics-empty = No diagnostic attached to the project.
panel-diagnostics-until = valid until { $date } (excluded)
panel-diagnostics-unlimited = no time limit
panel-diagnostics-file = report attached
panel-diagnostics-delete = Remove the diagnostic
panel-diagnostics-add = Add a diagnostic
panel-diagnostics-type = Diagnostic type
panel-diagnostics-date = Date performed
panel-diagnostics-usage = Use
panel-diagnostics-path = Report path (PDF), optional
panel-diagnostics-alerts = { $count } diagnostic(s) expired or expiring soon.

# Buyer's pack panel (S11.4)
panel-dossier-name = Buyer's pack
panel-dossier-hint = One PDF: cover, contents, plans, areas per unit, works description, visuals and diagnostics.
panel-dossier-lots = Units
panel-dossier-no-lots = No unit: areas cover the whole property.
panel-dossier-renders = Visuals
panel-dossier-renders-hint = One image path (PNG, JPEG) per line; the first one illustrates the cover.
panel-dossier-path = PDF file
panel-dossier-path-hint = /path/buyers-pack.pdf
panel-dossier-generate = Generate the pack
panel-dossier-busy = Generating…
panel-dossier-done = { $pages } pages written to { $path }.
panel-dossier-missing = Sections left out for lack of data:
panel-dossier-warning-rule-unverified = Area computed with an unverified rule
panel-dossier-warning-ai-render = AI-generated visual, notice added
panel-dossier-warning-diagnostic-expired = Expired diagnostic, to redo before signing

# Distribution board panel (S24.8)
panel-elec-name = Board
panel-elec-empty = No distribution board in the project.
panel-elec-place-panel = Place a board
panel-elec-diagram = Diagram
panel-elec-no-rcd = Without RCD
panel-elec-devices = { $count } device(s)
panel-elec-autoplace = Complete the electrics
panel-elec-autoplace-hint = Proposes the sockets, lighting points and controls missing in the rooms of the displayed level
panel-elec-autoplace-proposed = Proposed devices, dashed on the plan: { $count }. Accept or reject the proposal above the command bar.
panel-elec-autoplace-none = Nothing to propose: the rooms on this level already have the number of devices PlanCraft checks.
panel-elec-autoplace-no-room = No room on this level: close the walls to create a room.
panel-elec-assign = Assign selection
panel-elec-unassign = Remove from circuit
panel-elec-new-circuit = New circuit
panel-elec-no-selection = First select electrical devices in the view.
panel-elec-moved = { $count } device(s) moved from their previous circuit.

# Rooms, areas and lots panel (S24.7)
panel-rooms-name = Rooms
panel-rooms-tab-rooms = Rooms
panel-rooms-name-col = Name
panel-rooms-usage = Use
panel-rooms-floor = Floor
panel-rooms-habitable = Habitable
panel-rooms-total = Level total
panel-rooms-all-levels = All levels
panel-rooms-phase = Phase
panel-rooms-phase-existing = Existing
panel-rooms-phase-projected = Proposed
panel-rooms-empty = No closed room on this level: close the walls for a room to appear.
panel-rooms-select-hint = Click: select and frame; double click: rename
panel-lots-create = Create the lot ({ $count } room(s))
panel-rooms-unverified-badge = unverified
panel-rooms-unverified-badge-hint = Value computed with a rule not yet checked against the official text.
panel-shares-title = Shares
panel-shares-base = Base
panel-shares-total = Total
panel-shares-situation = Situation
panel-shares-situation-of = Situation coefficient of lot { $lot }
panel-shares-weighted = Weighted
panel-shares-shares = Shares
panel-shares-coefficient = Coefficient
panel-shares-coefficient-of = Coefficient for use { $usage }
panel-shares-empty = No private lot: create the lots in the Lots tab.
panel-shares-not-closed = Lot { $number }, { $name }: room not closed, left out of the shares.
panel-shares-no-weight = Every weighted area is zero: no shares were split. Enter a coefficient above 0.
panel-shares-hint = Indicative coefficients with no regulatory value: to be confirmed by the surveyor. Cleared field: supplied value.

# Takeoff and estimate panel (S24.12)
panel-takeoff-name = Takeoff
panel-takeoff-tab = Takeoff
panel-takeoff-group-by = Group by
panel-takeoff-by-lot = Lot
panel-takeoff-by-room = Room
panel-takeoff-by-phase = Phase
panel-takeoff-ungrouped = No group
panel-takeoff-empty = Nothing to measure yet.
panel-takeoff-pick-hint = Select and frame the objects of this line
panel-takeoff-format = Format
panel-takeoff-path = File
panel-takeoff-export = Export
panel-takeoff-exported = Table written: { $path }
panel-estimate-designation = Description
panel-estimate-quantity = Quantity
panel-estimate-unit-price = Net unit price
panel-estimate-total = Net total
panel-estimate-vat-rate = VAT %
panel-estimate-price-missing = no price
panel-estimate-price-save = Save price
panel-estimate-frozen-on = frozen on { $date }
panel-estimate-frozen-delta = (library: { $delta } difference)
panel-estimate-freeze = Freeze prices
panel-estimate-freeze-confirm = Copy { $count } library prices into the project?
panel-estimate-cancel = Cancel
panel-estimate-frozen-done = { $count } prices frozen in the project.

# Compliance panel (S24.13)
panel-checks-name = Compliance
panel-checks-empty = Nothing to fix.
panel-checks-severity-error = Errors
panel-checks-severity-warning = Warnings
panel-checks-severity-advice = Advice
panel-checks-pick-hint = Select the object and frame it
panel-checks-source = Source
panel-checks-lining-refit = Set back against walls
panel-checks-all = All checks
panel-checks-version = version { $version }
panel-checks-verified-on = verified on { $date }
panel-checks-failed = Check { $source } could not run ({ $code }).
panel-checks-rules-evaluated = Country rules compared with the plan: { $count }.
panel-checks-rules-not-evaluated = Rules not evaluated here: { $count }
panel-checks-rules-hint = An empty result says nothing about them: check them yourself, or with the check shown.
panel-checks-rules-by = check: { $source }
panel-checks-advice-evaluated = Advice without regulatory value compared with the plan: { $count }.
panel-checks-rules-no-object = Rules with nothing to compare in the plan: { $count }
panel-checks-rules-out-of-profile = Rules outside the chosen profile: { $count }
panel-checks-rules-profiles = profile: { $profiles }
panel-checks-profile = Profile
panel-checks-tab = Checks
panel-decency-title = Decent housing
panel-decency-criterion-area = Habitable area
panel-decency-criterion-ceiling-height = Ceiling height
panel-decency-criterion-volume = Habitable volume
panel-decency-lot = Lot { $number }
panel-decency-whole = Whole dwelling
panel-decency-met = criteria met
panel-decency-not-met = criteria not met
panel-decency-min = min. { $value }
panel-decency-no-room = No closed main room (living room, dining room, bedroom, office).
panel-decency-empty = No lot of the dwelling type.
panel-decency-no-rule = No decent housing rule for the project's country.
panel-decency-hint = One main room must reach the area and the height, or the volume. Equipment and energy performance are not checked.

# Site panel (S24.15)
panel-site-name = Site

# Energy panel (S24.20)
panel-energy-name = Energy

# Assistant panel (S14.25)
panel-assistant-name = Assistant
