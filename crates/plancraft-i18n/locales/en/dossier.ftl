# English catalogue, domain "dossier". Fluent format: key = text, variables { $name }.

# Buyer's pack (S11.4)
dossier-generate-summary = Assembles the buyer's pack into one PDF: cover, contents, existing and proposed plans, areas per unit, works description, visuals and diagnostics.
dossier-pdf-title = Buyer's pack - { $project }
dossier-title = Buyer's pack
dossier-date = Pack issued on { $date }
dossier-toc = Contents
dossier-page = Page { $page } / { $total }
dossier-section-cover = Cover
dossier-section-plans = Plans
dossier-section-surfaces = Areas per unit
dossier-section-description = Works description
dossier-section-renders = Visuals
dossier-section-diagnostics = Diagnostics
dossier-plan = Plan - { $level }
dossier-plan-existing = Existing plan - { $level }
dossier-plan-projected = Proposed plan - { $level }
dossier-surfaces-lot-head = Unit
dossier-surfaces-habitable = Habitable
dossier-surfaces-carrez = Carrez
dossier-surfaces-floor = Floor
dossier-surfaces-whole = Whole property
dossier-surfaces-lot = Unit { $number }
dossier-surfaces-lot-named = Unit { $number } - { $name }
dossier-surfaces-unit = Areas in m², proposed state, closed rooms.
dossier-surfaces-rule-habitable = Habitable area: { $reference } (rule { $rule }).
dossier-surfaces-rule-carrez = Carrez area: { $reference } (rule { $rule }).
dossier-surfaces-unverified = Warning: rule { $rule } has not been verified yet; the area that depends on it is indicative.
dossier-render-ai = Image generated or edited by artificial intelligence
dossier-render-not-contractual = Non-contractual image
dossier-diagnostics-on = Validity assessed on { $date }.
dossier-diagnostics-type = Diagnostic
dossier-diagnostics-date = Performed on
dossier-diagnostics-until = Valid until
dossier-diagnostics-status = Status
dossier-diagnostics-no-term = no limit
dossier-diagnostics-note = End date excluded. An expired diagnostic must be redone before signing.

dossier-section-welcome = Welcome
dossier-section-outside = Garden side
dossier-section-rooms = Main rooms
dossier-section-open-house = Open house
dossier-section-site = Land and annexes
dossier-section-notice = Specification
dossier-section-energy = Energy
dossier-section-contact = Notes and contact

# Visit brochure (S11.10)
dossier-preview-summary = Shows one page of the visit brochure as an image, with the images and texts that can be replaced, without writing a file.
dossier-visit-and = and
dossier-visit-articles = the *
dossier-visit-quoted = “{ $name }”
dossier-visit-months = January, February, March, April, May, June, July, August, September, October, November, December
dossier-visit-date = { $day } { $month } { $year }
dossier-visit-north = N
dossier-visit-yes = Yes
dossier-visit-no = No
dossier-visit-facing-n = north
dossier-visit-facing-ne = north-east
dossier-visit-facing-e = east
dossier-visit-facing-se = south-east
dossier-visit-facing-s = south
dossier-visit-facing-sw = south-west
dossier-visit-facing-w = west
dossier-visit-facing-nw = north-west
dossier-visit-level-cellar = Cellar
dossier-visit-level-basement = Basement
dossier-visit-level-ground = Ground floor
dossier-visit-level-storey = First floor
dossier-visit-level-storey-n = Floor { $n }
dossier-visit-level-attic = Attic

# Page titles
dossier-visit-page-cover = Cover
dossier-visit-page-welcome = Welcome
dossier-visit-page-outside = Facing { $facing }
dossier-visit-page-bedrooms = The bedrooms
dossier-visit-page-open = The open house
dossier-visit-page-site = The land
dossier-visit-page-annexes = The annexes
dossier-visit-page-site-annexes = The land and annexes
dossier-visit-page-notice = What it is made of
dossier-visit-page-energy = Energy
dossier-visit-page-notes = Your impressions
dossier-visit-page-short = The house in brief
dossier-visit-page-plans = The plans

# Cover
dossier-visit-kind-house = House
dossier-visit-kind-building = Building
dossier-visit-title-with = { $what } with { $features }
dossier-visit-feature-garden = garden
dossier-visit-feature-garage = garage
dossier-visit-feature-cellar = cellar
dossier-visit-figure-habitable = living area
dossier-visit-figure-bedrooms = { $count ->
    [one] bedroom
   *[other] bedrooms
}
dossier-visit-figure-garage = garage
dossier-visit-figure-cellar = cellar
dossier-visit-figure-land = of land

# Notices
dossier-visit-note-cover = Artist's impression, not contractual.
dossier-visit-note-default = Presentation document, not contractual.
dossier-visit-note-surfaces = Areas computed from the project, to be confirmed by a survey. Not contractual.
dossier-visit-note-images = Artist's impression: furniture, materials, gutters and garden are suggestions. Not contractual.
dossier-visit-note-furniture = Furniture and materials shown as examples. Not contractual.
dossier-visit-note-plan = Furnished plan shown as an example. Stair footprints are not counted in living areas. Not contractual.
dossier-visit-note-notice = Specification drawn up from the project, not contractual.
dossier-visit-note-ai = Image generated or edited by artificial intelligence.
dossier-visit-legal-surface = Living area as defined by { $reference }, computed from the project and to be confirmed by a survey.
dossier-visit-legal-date = Document issued on { $date }.

# Presentation
dossier-visit-welcome-lead = This booklet helps you picture the house: room by room, with its plans, its areas and what it is made of.
dossier-visit-levels = { $count ->
    [one] The house is on a single level.
   *[other] The house has { $count } living levels.
}
dossier-visit-levels-cellar = { $count ->
    [one] The house has one living level above a basement.
   *[other] The house has { $count } living levels above a basement.
}
dossier-visit-entrance = The entrance faces { $facing } and opens onto { $room }.
dossier-visit-level-rooms = { $level }: { $rooms }.
dossier-visit-works-kept = Already in place: { $items }.
dossier-visit-works-new = Planned in the project: { $items }.
dossier-visit-outside-lead = The side facing { $facing }.
dossier-visit-outside-depth = On this side, the land extends { $depth } in front of the house.
dossier-visit-outside-land = The plot measures { $area } in all.
dossier-visit-bay-open = A { $size } glazed opening leads outside.
dossier-visit-open-lead = Without roof or ceiling, to see at a glance how the rooms connect.

# Rooms
dossier-visit-lead-living-entrance = You step straight into the living room.
dossier-visit-lead-living = The living space of the house.
dossier-visit-lead-bedrooms-same = { $count } bedrooms of the same size, { $area } each.
dossier-visit-lead-bedrooms = { $count } bedrooms, from { $min } to { $max }.
dossier-visit-lead-new-room = A room created entirely by the project.
dossier-visit-lead-worktop = { $length } of worktop.
dossier-visit-lead-area = A room of { $area }.
dossier-visit-light = { $count ->
    [one] Daylight comes from the { $facings }.
   *[other] Daylight comes through { $count } openings: { $facings }.
}
dossier-visit-room-light = { $room } gets daylight from the { $facings }.
dossier-visit-rooms-light = All get daylight from the { $facings }.
dossier-visit-through = The room runs through the house from one side to the other.
dossier-visit-neighbours = A door leads directly to: { $rooms }.
dossier-visit-stair-here = The stairs start in this room.
dossier-visit-equipment = Fittings: { $items }.
dossier-visit-fact-area = Area
dossier-visit-fact-dimensions = Dimensions
dossier-visit-fact-height = Ceiling height
dossier-visit-fact-worktop = Worktop
dossier-visit-fact-habitable = Living area
dossier-visit-fact-level-habitable = Total living area
dossier-visit-fact-rooms = Rooms
dossier-visit-fact-land = Land
dossier-visit-fact-floor = Floor area
dossier-visit-fact-counted = Counted in living area
dossier-visit-height-range = { $min } to { $max }

# Plans, land
dossier-visit-plan-of = Plan: { $level }
dossier-visit-plan-legend = { $number }. { $room }, { $area }
dossier-visit-plan-text = { $count ->
    [one] A single room: { $rooms }.
   *[other] { $count } rooms on this level: { $rooms }.
}
dossier-visit-site-lead = { $area } of land.
dossier-visit-site-house = The house covers { $size } on the ground, walls included.
dossier-visit-site-networks = Connections located on the plot: { $networks }.
dossier-visit-network-water = water
dossier-visit-network-electricity = electricity
dossier-visit-network-gas = gas
dossier-visit-network-sewer = sewer
dossier-visit-network-telecom = telecoms
dossier-visit-the-house = The house
dossier-visit-access = Access

# Short version
dossier-visit-short-annex = { $room }: { $area } of floor.
dossier-visit-short-level = { $level }, { $area } of living area
dossier-visit-short-works = The project
dossier-visit-short-build = The building
dossier-visit-label-text = { $label }: { $text }

# Energy
dossier-visit-energy-official = The energy certificate rates the house { $class }.
dossier-visit-energy-official-text = Energy certificate result: { $result }.
dossier-visit-energy-official-plain = An energy certificate is attached to the project.
dossier-visit-energy-official-title = Official energy performance certificate
dossier-visit-energy-dates = Issued on { $date }. Valid until: { $until }. The full document comes with the sale file.
dossier-visit-energy-no-term = not specified
dossier-visit-energy-target = The target after works is class { $class }.
dossier-visit-energy-not-diagnosis = This is not a certificate
dossier-visit-energy-target-note = This letter is a target given by the seller. Only a certified assessor can issue the energy certificate, which comes with the sale file.
dossier-visit-energy-none = No energy certificate is attached to this document.
dossier-visit-energy-none-title = Ask for the certificate
dossier-visit-energy-none-note = The energy certificate is issued by a certified assessor and comes with the sale file.
dossier-visit-ask-title = Questions to ask during the visit
dossier-visit-ask-energy = Energy
dossier-visit-ask-energy-text = The heating system and last year's bills. Insulation of the attic, walls and floor.
dossier-visit-ask-works = Works
dossier-visit-ask-works-text = What is already done, what the price includes and the completion date.
dossier-visit-ask-land = Land
dossier-visit-ask-land-text = Boundaries, easements and what may be built.
dossier-visit-ask-budget = Budget
dossier-visit-ask-budget-text = Property tax, purchase costs and mandatory surveys.
dossier-visit-contact-title = To come back or ask a question
dossier-visit-contact-name = Your contact
dossier-visit-contact-phone = Telephone
dossier-visit-contact-email = Email

# Specification
dossier-visit-notice-legend = Each item shows its status. Kept: already in place. New: planned in the project. To be specified: ask the seller.
dossier-visit-state-kept = Kept
dossier-visit-state-new = New
dossier-visit-state-both = Kept and new
dossier-visit-state-unknown = To be specified
dossier-visit-lot-structure = Structure and envelope
dossier-visit-lot-openings = Doors and windows
dossier-visit-lot-interior = Interior
dossier-visit-lot-kitchen = Kitchen
dossier-visit-lot-bathroom = Bathrooms
dossier-visit-lot-services = Water and electricity
dossier-visit-lot-heating = Heating
dossier-visit-item-walls = Outer walls
dossier-visit-item-cellar-walls = Basement walls
dossier-visit-item-floors = Floors
dossier-visit-item-roof = Roof
dossier-visit-item-covering = Roof covering
dossier-visit-item-insulation = Insulation
dossier-visit-item-outer-doors = Outer doors
dossier-visit-item-bays = Glazed doors
dossier-visit-item-windows = Windows
dossier-visit-item-inner-doors = Inner doors
dossier-visit-item-shutters = Shutters
dossier-visit-item-glazing = Glazing
dossier-visit-item-partitions = Inner walls and partitions
dossier-visit-item-stairs = Stairs
dossier-visit-item-finishes = Floor finishes
dossier-visit-item-cabinets = Kitchen units
dossier-visit-item-worktop = Worktop
dossier-visit-item-appliances = Appliances
dossier-visit-item-hot-water = Hot water
dossier-visit-item-plumbing = Plumbing
dossier-visit-item-board = Electrical board
dossier-visit-item-sockets = Sockets
dossier-visit-item-safety = Safety
dossier-visit-item-ventilation = Ventilation
dossier-visit-item-ev = Electric vehicle
dossier-visit-item-heating = Heating system
dossier-visit-missing-covering = Material and year of installation to be given.
dossier-visit-missing-insulation = Walls, attic and lower floor: type and thickness to be given.
dossier-visit-missing-glazing = Single or double, year of installation to be given.
dossier-visit-missing-finishes = Finishes to be given.
dossier-visit-missing-heating = Energy, appliances and year of installation to be given.
dossier-visit-wall-plain = { $material }, { $thickness }.
dossier-visit-wall-layers = { $material }, { $thickness }, with { $others }. Total thickness: { $total }.
dossier-visit-wall-thickness = Thickness: { $total }.
dossier-visit-floors = { $count ->
    [one] One level. Floor thickness: { $thickness }.
   *[other] { $count } levels. Floor thickness: { $thickness }.
}
dossier-visit-roof-gable = Two slopes at { $pitch }°, { $overhang } eaves overhang.
dossier-visit-roof-hip = Four slopes at { $pitch }°, { $overhang } eaves overhang.
dossier-visit-roof-windows = { $count ->
    [one] One roof window.
   *[other] { $count } roof windows.
}
dossier-visit-roof-dormers = { $count ->
    [one] One dormer.
   *[other] { $count } dormers.
}
dossier-visit-layer = { $material }, { $thickness }
dossier-visit-insulation-walls = Outer walls: { $layers }. Attic and lower floor to be given.
dossier-visit-insulation-part = Some of the outer walls: { $layers }. The rest is to be given.
dossier-visit-size-count = { $count } of { $size }
dossier-visit-bay = { $size } opening, facing { $facing }.
dossier-visit-outer-door = { $size } door, facing { $facing } ({ $level }).
dossier-visit-windows = { $count ->
    [one] One window: { $sizes }.
   *[other] { $count } windows: { $sizes }.
}
dossier-visit-inner-doors = { $count ->
    [one] One door: { $sizes }.
   *[other] { $count } doors: { $sizes }.
}
dossier-visit-shutters = { $count ->
    [one] One shutter.
   *[other] { $count } shutters.
}
dossier-visit-stair-straight = Straight stairs, { $width } wide, { $risers } risers ({ $from } to { $to }).
dossier-visit-stair-turning = Turning stairs, { $width } wide, { $risers } risers ({ $from } to { $to }).
dossier-visit-floor-finish = { $material }: { $rooms }.
dossier-visit-cabinets-low = { $length } of base and tall units.
dossier-visit-cabinets-high = { $length } of wall units.
dossier-visit-worktop = { $length } long, { $thickness } thick.
dossier-visit-worktop-material = { $material }, { $length } long, { $thickness } thick.
dossier-visit-thing-width = { $thing }, { $width }
dossier-visit-thing-count = { $count } { $thing }
dossier-visit-room-count = { $room }: { $count }
dossier-visit-water-heater = Electric water heater ({ $room }).
dossier-visit-plumbing = Networks drawn: { $networks }.
dossier-visit-pipe-cold = cold water
dossier-visit-pipe-hot = hot water
dossier-visit-pipe-waste = waste
dossier-visit-board = { $count ->
    [one] One protected circuit.
   *[other] { $count } separately protected circuits.
}
dossier-visit-board-room = { $count ->
    [one] One protected circuit ({ $room }).
   *[other] { $count } separately protected circuits ({ $room }).
}
dossier-visit-data-sockets = { $count ->
    [one] One television or network socket.
   *[other] { $count } television or network sockets.
}
dossier-visit-smoke = { $count ->
    [one] One smoke detector: { $rooms }.
   *[other] { $count } smoke detectors: { $rooms }.
}
dossier-visit-ventilation = Mechanical extraction: { $rooms }.
dossier-visit-ev-charger = Charging point.
dossier-visit-heating-outlet = electric outlet for a heater
