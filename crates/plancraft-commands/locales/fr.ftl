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
