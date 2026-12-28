# Catalogue français (langue source), domaine « panel ». Format Fluent : clé = texte, variables { $nom }.

panel-lots-title = Lots
panel-lots-add = Ajouter un lot
panel-lots-number = Numéro
panel-lots-name = Nom
panel-lots-kind = Nature
panel-lots-rooms = Pièces
panel-lots-unassigned = Pièces sans lot
panel-lots-drop-hint = Glissez des pièces ici pour les rattacher au lot.
panel-estimate-title = Estimation
panel-estimate-margin = Marge
panel-estimate-total-ht = Total HT
panel-estimate-vat = TVA
panel-estimate-total-ttc = Total TTC

# Panneau Bibliothèque de l'application de bureau (S14.4)
panel-library-title = Bibliothèque
panel-library-search = Rechercher un objet
panel-library-category = Catégorie
panel-library-empty = Aucun objet trouvé.
panel-library-catalog = Catalogue
panel-library-blocks-title = Mes blocs
panel-library-blocks-name = Nom du bloc
panel-library-blocks-save = Enregistrer la sélection
panel-library-blocks-empty = Aucun bloc enregistré.

# Panneaux déclarés (S24.2)
panel-inspector-name = Propriétés
panel-library-name = Bibliothèque
panel-journal-name = Journal
panel-phases-name = Phases
panel-defects-name = Désordres
panel-issues-name = Remarques
panel-levels-name = Niveaux et calques
panel-help-name = Aide
panel-outline-name = Objets
panel-materials-name = Matériaux
panel-empty = Aucun projet ouvert
panel-close = Fermer le panneau

# Panneau Feuilles (S24.11)
panel-sheets-name = Feuilles
panel-sheets-new = Nouvelle feuille
panel-sheets-new-name = Feuille
panel-sheets-up = Monter la feuille
panel-sheets-down = Descendre la feuille
panel-sheets-viewports = { $count } vue(s)
panel-sheets-place = Poser sur la feuille

# Panneau Diagnostics (S21.1)
panel-diagnostics-name = Diagnostics
panel-diagnostics-empty = Aucun diagnostic rattaché au projet.
panel-diagnostics-until = valable jusqu'au { $date } (exclu)
panel-diagnostics-unlimited = sans limite de durée
panel-diagnostics-file = rapport joint
panel-diagnostics-delete = Retirer le diagnostic
panel-diagnostics-add = Ajouter un diagnostic
panel-diagnostics-type = Type de diagnostic
panel-diagnostics-date = Date de réalisation
panel-diagnostics-usage = Usage
panel-diagnostics-path = Chemin du rapport (PDF), facultatif
panel-diagnostics-alerts = { $count } diagnostic(s) expiré(s) ou bientôt expiré(s).

# Panneau Dossier acquéreur (S11.4)
panel-dossier-name = Dossier acquéreur
panel-dossier-hint = Un PDF : page de garde, sommaire, plans, surfaces par lot, descriptif, visuels et diagnostics.
panel-dossier-lots = Lots
panel-dossier-no-lots = Aucun lot : les surfaces portent sur l'ensemble du bien.
panel-dossier-renders = Visuels
panel-dossier-renders-hint = Un chemin d'image (PNG, JPEG) par ligne ; le premier illustre la page de garde.
panel-dossier-path = Fichier PDF
panel-dossier-path-hint = /chemin/dossier-acquereur.pdf
panel-dossier-generate = Générer le dossier
panel-dossier-busy = Génération en cours…
panel-dossier-done = { $pages } pages écrites dans { $path }.
panel-dossier-missing = Sections omises faute de données :
panel-dossier-warning-rule-unverified = Surface calculée avec une règle non vérifiée
panel-dossier-warning-ai-render = Visuel généré par IA, mention ajoutée
panel-dossier-warning-diagnostic-expired = Diagnostic expiré, à refaire avant la signature

# Panneau Tableau (S24.8)
panel-elec-name = Tableau
panel-elec-empty = Aucun tableau électrique dans le projet.
panel-elec-place-panel = Poser un tableau
panel-elec-diagram = Schéma
panel-elec-no-rcd = Sans différentiel
panel-elec-devices = { $count } appareil(s)
panel-elec-autoplace = Compléter l'électricité
panel-elec-autoplace-hint = Propose les prises, points lumineux et commandes qui manquent dans les pièces du niveau affiché
panel-elec-autoplace-proposed = Appareils proposés, en tireté sur le plan : { $count }. Validez ou rejetez la proposition au-dessus de la barre de commande.
panel-elec-autoplace-none = Rien à proposer : les pièces de ce niveau ont déjà le nombre d'appareils que PlanCraft contrôle.
panel-elec-autoplace-no-room = Aucune pièce sur ce niveau : fermez les murs pour créer une pièce.
panel-elec-assign = Affecter la sélection
panel-elec-unassign = Retirer du circuit
panel-elec-new-circuit = Nouveau circuit
panel-elec-no-selection = Sélectionne d'abord des appareils électriques dans la vue.
panel-elec-moved = { $count } appareil(s) retiré(s) de leur ancien circuit.

# Panneau Pièces, surfaces et lots (S24.7)
panel-rooms-name = Pièces
panel-rooms-tab-rooms = Pièces
panel-rooms-name-col = Nom
panel-rooms-usage = Usage
panel-rooms-floor = Au sol
panel-rooms-habitable = Habitable
panel-rooms-total = Total du niveau
panel-rooms-all-levels = Tous les niveaux
panel-rooms-phase = Phase
panel-rooms-phase-existing = Existant
panel-rooms-phase-projected = Projeté
panel-rooms-empty = Aucune pièce fermée sur ce niveau : fermez les murs pour qu'une pièce apparaisse.
panel-rooms-select-hint = Clic : sélectionner et cadrer ; double clic : renommer
panel-lots-create = Créer le lot ({ $count } pièce(s))
panel-rooms-unverified-badge = non vérifiée
panel-rooms-unverified-badge-hint = Valeur calculée avec une règle pas encore vérifiée sur le texte officiel.
panel-shares-title = Tantièmes
panel-shares-base = Base
panel-shares-total = Total
panel-shares-situation = Situation
panel-shares-situation-of = Coefficient de situation du lot { $lot }
panel-shares-weighted = Pondérée
panel-shares-shares = Tantièmes
panel-shares-coefficient = Coefficient
panel-shares-coefficient-of = Coefficient de l'usage { $usage }
panel-shares-empty = Aucun lot privatif : créez les lots dans l'onglet Lots.
panel-shares-not-closed = Lot { $number }, { $name } : pièce non fermée, non comptée dans les tantièmes.
panel-shares-no-weight = Toutes les surfaces pondérées sont nulles : aucun tantième réparti. Donnez un coefficient supérieur à 0.
panel-shares-hint = Coefficients indicatifs, sans valeur réglementaire : à valider par le géomètre. Champ vidé : valeur fournie.

# Panneau Métrés et estimation (S24.12)
panel-takeoff-name = Métrés
panel-takeoff-tab = Métrés
panel-takeoff-group-by = Regrouper par
panel-takeoff-by-lot = Lot
panel-takeoff-by-room = Pièce
panel-takeoff-by-phase = Phase
panel-takeoff-ungrouped = Sans groupe
panel-takeoff-empty = Aucun ouvrage à métrer pour l'instant.
panel-takeoff-pick-hint = Sélectionner et cadrer les objets de cette ligne
panel-takeoff-format = Format
panel-takeoff-path = Fichier
panel-takeoff-export = Exporter
panel-takeoff-exported = Tableau écrit : { $path }
panel-estimate-designation = Désignation
panel-estimate-quantity = Quantité
panel-estimate-unit-price = Prix unitaire HT
panel-estimate-total = Total HT
panel-estimate-vat-rate = TVA %
panel-estimate-price-missing = sans prix
panel-estimate-price-save = Enregistrer le prix
panel-estimate-frozen-on = figé le { $date }
panel-estimate-frozen-delta = (bibliothèque : { $delta } d'écart)
panel-estimate-freeze = Figer les prix
panel-estimate-freeze-confirm = Copier { $count } prix de la bibliothèque dans le projet ?
panel-estimate-cancel = Annuler
panel-estimate-frozen-done = { $count } prix figés dans le projet.

# Panneau Conformité (S24.13)
panel-checks-name = Conformité
panel-checks-empty = Aucun point à corriger.
panel-checks-severity-error = Erreurs
panel-checks-severity-warning = Avertissements
panel-checks-severity-advice = Conseils
panel-checks-pick-hint = Sélectionner l'objet et le cadrer
panel-checks-source = Source
panel-checks-lining-refit = Reposer contre les murs
panel-checks-all = Tous les contrôles
panel-checks-version = version { $version }
panel-checks-verified-on = vérifiée le { $date }
panel-checks-failed = Le contrôle { $source } n'a pas pu être fait ({ $code }).
panel-checks-rules-evaluated = Règles du pays comparées au plan : { $count }.
panel-checks-rules-not-evaluated = Règles non évaluées ici : { $count }
panel-checks-rules-hint = Un résultat vide ne vaut pas pour elles : à vérifier vous-même, ou par le contrôle indiqué.
panel-checks-rules-by = contrôle : { $source }
panel-checks-advice-evaluated = Conseils sans valeur réglementaire comparés au plan : { $count }.
panel-checks-rules-no-object = Règles sans objet à comparer dans le plan : { $count }
panel-checks-rules-out-of-profile = Règles hors du profil choisi : { $count }
panel-checks-rules-profiles = profil : { $profiles }
panel-checks-profile = Profil
panel-checks-tab = Contrôles
panel-decency-title = Décence
panel-decency-criterion-area = Surface habitable
panel-decency-criterion-ceiling-height = Hauteur sous plafond
panel-decency-criterion-volume = Volume habitable
panel-decency-lot = Lot { $number }
panel-decency-whole = Logement entier
panel-decency-met = critères atteints
panel-decency-not-met = critères non atteints
panel-decency-min = min. { $value }
panel-decency-no-room = Aucune pièce principale fermée (séjour, salle à manger, chambre, bureau).
panel-decency-empty = Aucun lot de type logement.
panel-decency-no-rule = Aucune règle de décence pour le pays du projet.
panel-decency-hint = Une pièce principale doit atteindre la surface et la hauteur, ou le volume. Équipements et performance énergétique ne sont pas contrôlés.

# Panneau Terrain (S24.15)
panel-site-name = Terrain

# Panneau Énergie (S24.20)
panel-energy-name = Énergie

# Panneau Assistant (S14.25)
panel-assistant-name = Assistant
