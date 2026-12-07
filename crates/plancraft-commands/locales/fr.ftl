# Messages du registre de commandes (français, langue de référence).
# Format Fluent : clé = texte, variables { $nom }.

error-command-not-found = La commande « { $name } » n'existe pas.
error-command-duplicate = Une commande nommée « { $name } » est déjà enregistrée.
error-invalid-command-name = Le nom de commande « { $name } » est invalide : il doit être de la forme domaine.verbe, en minuscules.
error-invalid-input = Entrée invalide pour la commande « { $command } » (champ « { $field } »).
error-invalid-output = La commande « { $command } » a produit une sortie invalide.

command-list-summary = Liste toutes les commandes du registre, triées par nom.
command-describe-summary = Décrit une commande : schémas d'entrée et de sortie, codes d'erreur.

project-new-summary = Crée un projet d'un niveau « RDC » et l'ouvre dans l'espace de travail.
project-describe-schema-summary = Renvoie le schéma de project.json et sa version.
error-template-not-found = Le gabarit « { $template_id } » n'existe pas.
error-invalid-project = Le fichier de projet est invalide (champ « { $field } »).
error-schema-too-new = Ce projet a été enregistré par une version plus récente de PlanCraft (format { $found }, version prise en charge : { $supported }).
project-open-summary = Ouvre un fichier .plancraft et renvoie l'identifiant du document.
project-save-summary = Enregistre le document dans un fichier .plancraft (écriture sûre).
project-close-summary = Ferme le document et libère son identifiant.
asset-add-summary = Ajoute une ressource (image, PDF, modèle) au projet, stockée une seule fois.
asset-remove-summary = Retire une ressource du projet.
error-doc-not-found = Le document « { $doc } » n'est pas ouvert.
error-file-not-found = Le fichier « { $path } » est introuvable.
error-file-corrupted = Le fichier « { $path } » est endommagé : il ne peut pas être ouvert.
error-io-error = Erreur d'accès au fichier « { $path } ».
error-path-required = Indiquez le fichier où enregistrer le projet.
error-asset-too-large = La ressource est trop grosse ({ $size } octets, maximum { $max }).
error-unsupported-media-type = Type de fichier non pris en charge : { $media_type }.
error-asset-not-found = La ressource « { $asset_id } » n'existe pas dans ce projet.
error-asset-in-use = La ressource « { $asset_id } » est encore utilisée.
warning-asset-missing = Une ressource du projet est absente du fichier : { $asset_id }.

history-undo-summary = Annule la dernière opération du document (ou tout son groupe).
history-redo-summary = Rétablit la dernière opération annulée (ou tout son groupe).
history-list-summary = Liste les opérations de l'historique : date, commande, origine, état.
history-replay-summary = Rejoue l'historique depuis le projet de départ dans un nouveau document.
history-begin-group-summary = Ouvre un groupe : ses opérations s'annuleront en une seule fois.
history-end-group-summary = Ferme le groupe d'opérations ouvert.
error-nothing-to-undo = Il n'y a rien à annuler.
error-nothing-to-redo = Il n'y a rien à rétablir.
error-replay-failed = Le rejeu a échoué à l'opération « { $op_id } » ({ $cause }).
error-no-open-group = Aucun groupe d'opérations n'est ouvert.

autosave-configure-summary = Règle la sauvegarde automatique : activation, intervalle, nombre d'archives gardées.
autosave-tick-summary = Écrit la sauvegarde de récupération des projets modifiés dont l'intervalle est écoulé.
archive-list-summary = Liste les versions précédentes du projet (archives datées) avec date et taille.
archive-restore-summary = Ouvre une archive datée ou la sauvegarde de récupération comme nouveau document.
error-archive-not-found = L'archive « { $archive_id } » n'existe pas.
warning-recovery-available = Une sauvegarde de récupération plus récente que le fichier existe ({ $at }).
warning-autosave-failed = La sauvegarde de récupération n'a pas pu être écrite : { $detail }.
warning-archive-failed = La version précédente n'a pas pu être archivée : { $detail }.

level-create-summary = Ajoute un niveau (cave, sous-sol, rez-de-chaussée, étage, combles) avec ses hauteurs.
level-update-summary = Modifie un niveau ; les niveaux posés dessus suivent sa nouvelle hauteur.
level-delete-summary = Supprime un niveau et, avec force, les objets qu'il contient.
level-list-summary = Liste les niveaux par altitude, avec hauteur sous plafond et état enterré.
error-level-not-found = Le niveau « { $level_id } » n'existe pas.
error-level-overlap = Le niveau « { $name } » chevaucherait le niveau « { $other } ».
error-level-name-taken = Un niveau s'appelle déjà « { $name } ».
error-level-not-empty = Le niveau « { $name } » contient { $objects } objet(s) : confirmez la suppression.

view-plan-set-summary = Règle la vue plan : niveau affiché, hauteur de coupe, style, échelle, grille.
view-get-summary = Décrit la vue plan : niveau, style, échelle, centre, zoom, partie visible, pas de grille.
view-zoom-summary = Zoome la vue plan autour d'un point qui reste fixe à l'écran.
view-pan-summary = Déplace la vue plan.
view-fit-summary = Cadre dans la vue tous les objets du niveau affiché.
error-view-not-found = La vue « { $view_id } » n'existe pas.
error-style-not-found = Le style « { $style_id } » n'existe pas.
error-invalid-scale = Échelle « { $scale } » invalide : écrire 1:50 (de 1:1 à 1:100000).
error-object-not-found = L'objet « { $object_id } » n'existe pas.

cli-ok = OK
cli-error = Erreur : { $message } ({ $code })
error-invalid-json = JSON invalide : { $detail }
error-invalid-script = Script invalide : { $detail }
error-invalid-reference = Référence inconnue : { $reference }
wall-create-summary = Trace des murs droits suivant une ligne de points, raccordés en L, T et X.
wall-update-summary = Modifie un mur (extrémités, épaisseur, hauteur, alignement) ; les raccords suivent.
wall-delete-summary = Supprime un ou plusieurs murs ; les raccords des murs voisins sont recalculés.
wall-restore-summary = Remet des murs supprimés avec leurs identifiants et leur rang (annulation).
wall-list-summary = Liste les murs avec leurs paramètres et leur contour calculé, raccords compris.
error-wall-not-found = Le mur « { $wall_id } » n'existe pas.
error-wall-too-short = Mur trop court ({ $length } mm) : deux points doivent être à au moins 1 mm.
