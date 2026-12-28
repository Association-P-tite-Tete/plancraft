# Issues and BCF exchange (S12.11)
issue-create-summary = Creates an issue linked to objects, with the 3D view camera, a comment and a snapshot.
issue-list-summary = Lists issues with their linked objects and the IFC GlobalIds that match no object in the project.
issue-open-summary = Opens an issue: the 3D view takes the viewpoint camera and the linked objects are selected.
issue-restore-summary = Restores the project issues (undo of issue commands).
issue-bcf-export-summary = Exports issues to BCF 3.0 (topics, comments, viewpoints, snapshots).
issue-bcf-import-summary = Imports a BCF 3.0 file: creates the issues and links them to objects with the same IFC GlobalId.

# Remarks panel
issue-panel-import = Open remarks you received
issue-panel-empty = No remarks. Share the plan, then open the file you get back here.
issue-panel-see = Show the remark: { $title }
issue-panel-missing = The object it points to is no longer in the project.
issue-panel-skipped-snapshots = { $count ->
    [one] One snapshot could not be read or is too large. Its remark is kept.
   *[other] { $count } snapshots could not be read or are too large. Their remarks are kept.
}
issue-panel-missing-objects = { $count ->
    [one] One object targeted by a remark is not in this project. The remark is kept.
   *[other] { $count } objects targeted by the remarks are not in this project. The remarks are kept.
}
