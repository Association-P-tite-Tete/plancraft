# Remarques et échanges BCF (S12.11)
issue-create-summary = Crée une remarque liée à des objets, avec la caméra de la vue 3D, un commentaire et une capture.
issue-list-summary = Liste les remarques avec leurs objets liés et les GlobalId IFC sans objet dans le projet.
issue-open-summary = Ouvre une remarque : la vue 3D reprend la caméra du point de vue et les objets liés sont sélectionnés.
issue-restore-summary = Remet les remarques du projet (annulation des commandes de remarques).
issue-bcf-export-summary = Exporte les remarques en BCF 3.0 (sujets, commentaires, points de vue, captures).
issue-bcf-import-summary = Importe un fichier BCF 3.0 : crée les remarques et les relie aux objets de même GlobalId IFC.

# Panneau Remarques
issue-panel-import = Ouvrir des remarques reçues
issue-panel-empty = Aucune remarque. Partagez le plan, puis ouvrez ici le fichier que l'on vous renvoie.
issue-panel-see = Voir la remarque : { $title }
issue-panel-missing = L'objet visé n'est plus dans le projet.
issue-panel-skipped-snapshots = { $count ->
    [one] Une capture n'a pas pu être reprise (illisible ou trop grande). La remarque est gardée.
   *[other] { $count } captures n'ont pas pu être reprises (illisibles ou trop grandes). Les remarques sont gardées.
}
issue-panel-missing-objects = { $count ->
    [one] Un objet visé par une remarque n'est pas dans ce projet. La remarque est gardée.
   *[other] { $count } objets visés par les remarques ne sont pas dans ce projet. Les remarques sont gardées.
}
