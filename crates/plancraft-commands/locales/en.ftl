# Command registry messages (English). Missing keys fall back to French.

error-command-not-found = Command “{ $name }” does not exist.
error-command-duplicate = A command named “{ $name }” is already registered.
error-invalid-command-name = Invalid command name “{ $name }”: expected domain.verb in lowercase.

command-list-summary = Lists every command in the registry, sorted by name.
command-describe-summary = Describes a command: input and output schemas, error codes.

cli-ok = OK
cli-error = Error: { $message } ({ $code })
wall-create-summary = Draws straight walls along a line of points, joined as L, T and X.
wall-update-summary = Changes a wall (ends, thickness, height, alignment); joins follow.
wall-delete-summary = Deletes one or more walls; neighbouring joins are recomputed.
wall-restore-summary = Puts deleted walls back with their ids and order (undo).
wall-list-summary = Lists walls with their parameters and computed outline, joins included.
error-wall-not-found = Wall "{ $wall_id }" does not exist.
error-wall-too-short = Wall too short ({ $length } mm): two points must be at least 1 mm apart.
walltype-list-summary = Lists the project's wall types with their layers and thickness.
walltype-create-summary = Creates a layered wall type (layers from outside to inside).
walltype-update-summary = Changes a wall type; walls of that type follow its new thickness.
walltype-restore-summary = Puts a wall type back as it was (undo).
walltype-delete-summary = Deletes a wall type that no wall uses.
wall-set-type-summary = Applies a wall type (or none) to walls, with a reference line.
error-walltype-not-found = Wall type "{ $walltype_id }" does not exist.
error-walltype-in-use = Type "{ $name }" is used by { $walls } wall(s).
error-material-not-found = Material "{ $material_id }" does not exist.
walltype-builtin-parpaing-20 = Concrete block 20
walltype-builtin-parpaing-20-doublage = Concrete block 20 + lining 13+100
walltype-builtin-brique-20 = Brick 20
walltype-builtin-brique-20-doublage = Brick 20 + lining 13+100
walltype-builtin-pierre-50 = Stone 50
walltype-builtin-pierre-50-doublage = Stone 50 + lining 13+100
walltype-builtin-beton-20 = Concrete 20
walltype-builtin-beton-20-doublage = Concrete 20 + lining 13+100
walltype-builtin-ossature-bois = Timber frame 145
walltype-builtin-ossature-bois-doublage = Timber frame 145 + lining 13+45
partition-create-summary = Draws partitions (72/48 type by default) whose ends snap to wall faces.
lining-create-summary = Adds a lining (glued or on a frame) against a wall face, along all or part of its length.
lining-delete-summary = Deletes a lining.
lining-list-summary = Lists linings with their host wall, thickness and computed outline.
error-wall-face-not-found = No wall face matches: wall "{ $wall_id }" does not exist.
error-lining-not-found = Lining "{ $lining_id }" does not exist.
walltype-builtin-cloison-72-48 = Partition 72/48
walltype-builtin-cloison-98-48 = Partition 98/48
