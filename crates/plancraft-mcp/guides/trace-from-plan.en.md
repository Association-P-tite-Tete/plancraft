# Tracing an existing plan (PDF, scan, photo)

Recommended procedure to recreate the walls and openings of an existing plan in PlanCraft.
PlanCraft measures; you, the agent, decide what to draw. Dimensions written on the plan always
take precedence over what the image lets you measure.

## 1. Place the underlay

1. Open or create the project (`project.open`, `project.new`) and pick the level (`level.list`).
2. Import the plan: `underlay.import` with `path` (PDF, PNG, JPEG, TIFF, WebP) and `page` for a
   multi-page PDF. For a vector PDF (exported from drawing software), add `"lines": true`: its
   strokes become exact and snappable. A DXF is imported with `import.dxf`: it is already to scale.
3. Look at the plan: `view.render` shows the level with its underlay; find the scale bar, the
   dimensions and north.

## 2. Read the dimensions

- Vector PDF: `underlay.read_dimensions` returns each dimension text, its value in mm
  ("4,25" = 4250) and its position, in image pixels (`position_px`) and in the project. A whole
  number without a unit ("425") has no value: depending on the plan it is centimetres or
  millimetres; decide with the scale.
- Scan or photo: read the dimensions on the image yourself. Note each value and the two
  extension lines it measures.

## 3. Calibrate the underlay

`underlay.calibrate`: two image points (`p1_px`, `p2_px`, in pixels) and their real distance
(`distance_mm`), ideally the longest dimension of the plan. Give `angle_deg` (often 0 or 90) to
straighten a skewed scan, and `anchor` to put a building corner at the origin
(`{"px": [u, v], "at": [0, 0]}`). Until the underlay is calibrated, detection refuses
(`underlay_not_calibrated`).

Check the calibration against a second dimension: if it is off by more than 1 %, calibrate again.

## 4. Detect the strokes

`underlay.detect_lines` with `angle_snap_deg: 90` (or 45 for a plan with cut corners) returns:

- `segments`: straight strokes in project mm (`stroke` = axis of a drawn line, `edge` = boundary
  of a filled area), with a confidence;
- `wall_candidates`: likely walls (two close parallel strokes), with their axis, thickness and a
  confidence. Neighbouring axes are already joined at corners.

On a scan or a photo, detection is a noisy aid: drop uncertain candidates, dimensions and
furniture, and add what is missing by hand.

## 5. Draw

1. Walls: `wall.create` with the axis points (`points`) and the thickness (`thickness`); draw the
   perimeter as one polyline (`closed: true`), then the inner walls. Round thicknesses to usual
   values (200, 100, 70 mm…) and adjust lengths to match the dimensions, not the image.
2. Openings: a break in the faces of a wall is an opening. `door.place` or `window.place` with
   `offset` (distance from the wall start to the reveal) and `width` read from the dimensions.
   Heights: those of the plan if written, otherwise usual values (door 2150, window 1250), telling
   the user so.
3. For a large tracing, prepare the command sequence with `proposal.create`, show it
   (`proposal.preview`) and apply it once the user agrees.

## 6. Check

- Compare each dimension of the plan with the model (`wall.list`, `dimension.temporary`): the
  deviation must stay under 2 cm.
- If a reference survey exists, `model.compare` with its path (`reference_path`) returns the
  deviation of each matched wall and opening and the elements without a match.
- Fade or hide the underlay (`underlay.update`: `opacity`, `visible`), then save (`project.save`).

Tell the user what remains uncertain (unreadable dimension, assumed wall, default height) rather
than making it up.
