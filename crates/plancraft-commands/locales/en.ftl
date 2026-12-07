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
