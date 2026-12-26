# English catalogue, domain "room". Fluent format: key = text, variables { $name }.

room-detect-summary = Recomputes the rooms of a level from walls, partitions and linings, keeping their ids.
room-update-summary = Changes the name, use or colour of a room.
room-restore-summary = Puts the rooms of a level back as they were (undo).
room-list-summary = Lists rooms with their name, use, outline and state.
room-label-style-summary = Sets the room labels of a view: fields shown, font, size in paper mm and frame.
room-label-move-summary = Places a room label at a point inside the room, or puts it back in automatic position.
room-label-restore-summary = Puts room label styles back as they were (undo).
room-label-list-summary = Lists room labels with their position and text lines.
room-default-name = Room { $n }
room-usage-living = Living room
room-usage-dining = Dining room
room-usage-kitchen = Kitchen
room-usage-bedroom = Bedroom
room-usage-office = Office
room-usage-bathroom = Bathroom
room-usage-shower-room = Shower room
room-usage-wc = Toilet
room-usage-hallway = Hallway
room-usage-entrance = Entrance
room-usage-laundry = Laundry
room-usage-storage = Storage
room-usage-dressing = Walk-in closet
room-usage-garage = Garage
room-usage-cellar = Cellar
room-usage-attic = Attic
room-usage-technical-room = Technical room
room-usage-veranda = Conservatory
room-usage-other = Other
# Number of rooms (S22.1/REQ-03): CLDR plural, 0 is plural in English.
room-count =
    { $count ->
        [one] { $count } room
       *[other] { $count } rooms
    }

# Thermal properties (S19.3)
room-set-heated-summary = Sets whether rooms are heated.
