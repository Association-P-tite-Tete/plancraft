<!-- Textes tenus à la main du catalogue des commandes (S02.5). `plancraft-cli docs commands`
     les assemble avec le registre pour écrire docs/commands.md. Format : « # En-tête » (début du
     catalogue), « # Domaine <préfixe> : <titre> » (introduction d'un domaine), « ## <commande> »
     (remarques sur une commande). -->

# En-tête

Toutes les fonctions de PlanCraft sont des commandes du registre (`crates/plancraft-commands`),
appelées de la même façon par l'interface, la CLI et le serveur MCP (INV-1, INV-2).
En ligne de commande : [`docs/guides/cli.md`](guides/cli.md). Par un assistant IA (MCP) : [`docs/guides/mcp.md`](guides/mcp.md).

Ce fichier est **généré** depuis le registre par `plancraft-cli docs commands` (S02.5) et vérifié
en CI : ne pas le modifier à la main. Les textes d'introduction et les remarques viennent de
[`docs/commands-notes.md`](commands-notes.md) ; résumés, champs, sorties, erreurs et exemples
viennent du registre. Schéma JSON de chaque commande : [`docs/commands/`](commands/).

## Conventions

- Nom : `domaine.verbe` en minuscules ASCII (`wall.create`, `room.label.update`) ; les segments après le domaine peuvent commencer par un chiffre (`view.3d.set_camera`).
- Nature : `read` (lecture seule), `write` (modifie un projet, rend son inverse pour l'annulation)
  ou `session` (agit sur l'espace de travail : créer, ouvrir, fermer, enregistrer ; hors historique).
  Une commande `write` ou `session` qui échoue laisse tout dans l'état d'avant l'appel.
- Entrée et sortie : objets JSON décrits par JSON Schema 2020-12 ; l'entrée est validée avant
  l'appel.
- Erreur : `{code, message_key, params, path}` ; `path` est un pointeur JSON (RFC 6901) vers le
  champ fautif, vide sinon ; `message_key` se traduit (français par défaut).
- Erreurs possibles pour toute commande : `command_not_found`, `invalid_input`.
- Validation par l'utilisateur (S02.7) : une commande peut déclarer des points de validation
  (`confirms` dans `command.describe`). Sans réponse, elle s'arrête sur l'erreur `input_required`
  (question, choix, choix par défaut, aperçu) sans rien modifier, puis elle est relancée depuis
  le début avec la réponse ; un refus rend `confirmation_declined`. En MCP, la demande devient un
  résultat `input_required` (élicitation et `requestState` signé) et l'argument `confirm: "auto"`
  applique le choix par défaut ; en CLI, `run` pose la question sur le terminal (`--confirm auto`
  pour les scripts). Annuler, rétablir et rejouer ne redemandent jamais.
- Historique : chaque commande `write` réussie est enregistrée dans l'historique du document
  visé par son champ `doc`, avec son origine (`ui`, `cli`, `mcp`). Une commande qui génère des
  identifiants les ajoute à l'entrée enregistrée pour que le rejeu les réutilise. Annuler, rétablir,
  rejouer et `command.sequence` ne lancent que des commandes `write` (`step_not_allowed`) et ne
  touchent qu'au projet (`outside_project`). L'essai d'une proposition peut lire un fichier de
  l'hôte et la bibliothèque de l'utilisateur, sans rien y écrire.
- Exemples : exécutés en CI sur un espace de travail neuf, avec une horloge et un aléa fixes ;
  une entrée qui vise `doc-1` trouve ouvert un projet neuf « Maison » (`maison.plancraft` dans
  l'appel CLI), avec l'image, le mur, l'équipement, la toiture ou la fenêtre de toit que
  l'exemple vise. Les identifiants affichés sont donc fixes, ceux d'un vrai appel diffèrent.

# Domaine command : Registre

## command.list

- En bref : entrée `{trade?, tools?}` ; sortie `{commands: [{name, kind, summary_key, tools?}], tools?}` triées par nom ; `tools` : outils de l'interface qui exécutent la commande `{id, trade, icon, rank, level, shortcut?, defaults?, gesture, host?, fills}` (S14.9, S24.1) ; `gesture` : `point`, `host`, `segment`, `polyline`, `polygon`, `rectangle` ou `apply` ; `fills` : champs du schéma d'entrée remplis par le geste ; avec `tools: true`, la sortie ajoute la liste plate des outils `{command, id, …}` triée par métier puis rang, absent si aucun ; `trade` ne garde que les commandes ayant un outil de ce métier (`structure`, `openings`, `rooms`, `electricity`, `water`, `kitchen_bath`, `dimensions`, `layout`)
- Story : S02.1, S14.9, S24.1

## command.audit

- En bref : entrée `{names?, checks?}` ; sortie `{commands: [{name, missing: [{check, detail, excepted}]}], total, failing}` ; contrôles `example`, `example_run` (sortie validée contre le schéma), `error_key` et `summary` (fr, en), `mode` (`data/modes/marks.json`), `inverse` (exemple puis inverse : projet identique) ; manques admis listés dans `data/registry/audit_exceptions.json` (raison et story de suivi obligatoires) ; `plancraft docs audit --check` échoue en CI sur tout manque hors exceptions
- Story : S26.5

## command.describe

- En bref : entrée `{name}` ; sortie `{name, kind, summary_key, input_schema, output_schema, errors, long_running, examples, confirms}` ; `confirms` : points de validation `{id, question_key, choices: [{id, label_key}], default, preview}` (S02.7)
- Story : S02.1

## command.sequence

- En bref : entrée `{doc, steps: [{command, input}]}` ; exécute les étapes dans l'ordre sur le document `doc` (qui remplace celui de chaque étape), hors historique ; sert d'annulation à une commande modifiante suivie de la détection des pièces (inverse de la commande, puis `room.restore`) ; sortie `{steps}`
- Story : S05.1


# Domaine checks : Contrôles réunis

Tous les contrôles du projet dans une seule liste (S24.13) : chaque commande de contrôle se
déclare par la marque `x-plancraft-check` de son schéma d'entrée (`output` : forme de sa sortie,
`findings`, `issues` ou `checks` ; `each` : champ d'identifiant itéré sur une catégorie d'objets ;
`severity` : gravité d'un contrôle en échec). Aujourd'hui : `rules.check`, `stair.check` (pour
chaque escalier), `plumb.check`, `kitchen.check` (conseils). Un contrôle ajouté plus tard n'a
qu'à poser la marque.

## checks.run

- En bref : entrée `{doc, sources?: [commande], severity_min?: "advice"|"warning"|"error", level_id?}` ; sortie `{findings: [{source, severity, message_key, params, object_ids, level_id?, rule_id?, rule_status?, value?, limit?, unit?}], failed_checks: [{source, code}], ran: [commande], warnings: [{code, jurisdiction?, source?, rule_ids?, edition?}], rules?: {evaluated, not_evaluated, out_of_profile}}` ; requête
- Gravités : `error`, `warning`, sinon conseil (`info` des règles, `recommendation` de la cuisine) ; résultats triés des erreurs aux conseils
- Messages : clé du contrôle (`finding-below-min`…) ou `checks-<domaine>-<code>` (`checks-stair-riser-too-high`, `checks-plumb-counter-slope`…) ; valeurs et limites relayées, aucun seuil dans la commande
- `rule_status` : statut de la règle citée au référentiel (`verified`, `unverified`)
- Un contrôle en erreur va dans `failed_checks` ; les autres résultats restent
- `level_id` : passé aux contrôles qui le prennent, escaliers de ce niveau seulement, résultats d'autres niveaux écartés
- `warnings` : `no_regulatory_check` quand le projet est sans pays (ses conseils ne sont pas un contrôle réglementaire) ou que le référentiel n'a aucune règle pour sa juridiction ; `nothing_evaluated` quand aucun objet n'a été comparé à une règle, sinon `profile_missing` quand toutes les règles ont servi faute de profil réglementaire ; avec `source`, avertissements repris d'un contrôle qui a quelque chose à contrôler (`elec.check` : `rule_unverified`, `edition_to_determine`, `rule_missing_for_country`), un par code
- `rules` : règles évaluées, non évaluées et hors profil de `rules.check`, quand il a été exécuté
- Erreurs : `doc_not_found`, `invalid_input`
- Story : S24.13
# Domaine project : Projet

Les commandes sur un projet ouvert reçoivent son identifiant de document `doc`, renvoyé par
`project.new` (et `project.open`, S01.2).

## project.new

- En bref : entrée `{name, country?, language?, template_id?, levels?, units?}` (pays ISO 3166-1, défaut `FR` ; langue BCP 47, défaut celle du pays) ; sortie `{doc, project_id}` ; projet d'un niveau `RDC` aux unités par défaut du pays ; avec `template_id` (S01.6), niveaux, calques, préférences, bibliothèques et fiche concepteur viennent du gabarit (`maison-individuelle` : RDC et R+1), pays et langue aussi sauf s'ils sont donnés
- `levels: {count, basement}` (S25.1) : `count` niveaux hors sol, rez-de-chaussée compris (1 à 5), étages ajoutés au-dessus (`R+1`, `R+2`… en français, `Floor 1`… en anglais) ; `basement: true` ajoute une `Cave` sous le rez-de-chaussée ; hauteurs reprises du rez-de-chaussée. `{count: 2, basement: true}` donne Cave, RDC, R+1.
- `units: {length?, area?}` (S25.1) : unités d'affichage (`millimeter`, `centimeter`, `meter`, `foot_inch` ; `square_meter`, `square_foot`) ; le fichier garde des millimètres (INV-8).
- Erreurs : `template_not_found`, `invalid_input` (niveaux hors de 1 à 5)
- Story : S01.1, S01.6, S25.1

## project.set_info

- En bref : fiche du projet ; entrée `{doc, client?, designer?, site_address?, active_phase?}`, chaque partie remplacée en entier, `null` l'efface, absente reste inchangée ; client `{name?, address?, phone?, email?}`, concepteur `{company_name?, address?, company_id?, phone?, email?, logo_asset_id?}`, adresse `{lines?, postal_code?, city?, country?}` ; logo = ressource ajoutée par `asset.add` ; en France, `company_id` est un SIRET (14 chiffres, clé de Luhn) ; sortie `{}` ; annulation : fiche précédente
- `active_phase` (S16.2) : phase de création donnée aux objets créés ensuite, `existing` ou `new` (`null` : neuf).
- `cadastral_refs` (S11.9) : références cadastrales du bien (« AB 123 »…), liste entière remplacée, vide = effacées ; données personnelles, retirées des gabarits et des exports anonymisés.
- Erreurs : `doc_not_found`, `invalid_input` (courriel, SIRET), `asset_not_found`
- Story : S01.6

## project.regulatory.set

- En bref : profil réglementaire et date de référence du projet ; entrée `{doc, profile?, reference_date?: "AAAA-MM-JJ"}`, `profile` parmi `new_sale` (neuf vendu), `new_own` (neuf pour soi), `renovation`, `rental` (location) ; `null` retire le profil ou ramène la date au jour de création du projet ; absent : inchangé ; sortie `{profile?, reference_date}` ; annulation : valeurs précédentes
- La date de référence (date de dépôt du dossier) remplace la date du jour pour toute règle lue pour le projet : `rules.check`, seuil de hauteur des surfaces (`ceiling.*`, `surface.*`, `planning_area.*`), garde-corps des trémies, escaliers. Le profil limite `rules.check` aux règles dont le champ `profiles` le contient (règle sans `profiles` : tous les profils).
- Erreurs : `doc_not_found`, `invalid_profile` (hors de la liste), `invalid_date` (pas une date `AAAA-MM-JJ` du calendrier)
- Story : S18.9

## project.regulatory.get

- En bref : entrée `{doc}` ; sortie `{profile?, reference_date}` ; sans date fixée, `reference_date` est le jour de création du projet
- Story : S18.9

## project.set_locale

- En bref : profil pays du projet ; entrée `{doc, jurisdiction?, doc_language?, locale?, units?, paper?, currency?, vat_profile?, graphic_conventions?}` ; sortie `{locale: {jurisdiction, doc_language, locale, units, paper, currency, vat_profile, graphic_conventions, overridden?, regulatory?}}`
- La juridiction (`FR`, `CA-QC`) applique les valeurs `defaults` des manifestes de ses packs, du pays à la région, sur la table intégrée du pays ; une région sans pack prend celui de son pays. Un champ donné est « fixé » (`overridden`) et gardé quand la juridiction change ; `null` le rend au pack. `units` : `metric`, `imperial` ; `paper` : `a4`, `a3`, `letter`, `legal`, `tabloid` ; `currency` : ISO 4217
- Le pays (`country`) et la langue des documents (`language`) du projet suivent le profil ; les règles du projet (surfaces, garde-corps, escaliers) sont lues pour la juridiction. Aucune longueur n'est convertie (INV-8) : l'affichage, le papier et les documents relèvent de S22.4, S22.5 et S22.6
- Pour une juridiction française, `regulatory` reprend `project.regulatory.get` (S18.9), dont les commandes ne changent pas
- Sans pays (S23.3) : `jurisdiction: "none"` choisit le pack sans pays, juridiction `ZZ` (région inconnue de CLDR) : conseils d'ergonomie seulement, `rules.check` porte l'avertissement `no_regulatory_check` et le cartouche des feuilles la mention traduite « Aucune conformité réglementaire vérifiée »
- Erreurs : `doc_not_found`, `unknown_jurisdiction` (aucun pack chargé, profil inchangé), `unknown_language` (langue sans catalogue), `invalid_input` (code mal formé)
- Annulation : `project.restore_locale` remet le profil, le pays et la langue précédents
- Story : S23.2

## project.get_locale

- En bref : entrée `{doc}` ; sortie `{locale}` comme `project.set_locale`
- Story : S23.2

## project.restore_locale

- En bref : annulation de `project.set_locale` ; entrée `{doc, locale, country, language}` ; remet ces valeurs telles quelles
- Story : S23.2

## project.describe_schema

- En bref : entrée `{}` ; sortie `{schema_version, schema}` (schéma de `project.json`, voir `docs/format/`)
- Story : S01.1

## project.open

- En bref : entrée `{path}` (fichier `.plancraft`) ; sortie `{doc, warnings: [{code, message_key, params}]}` ; un avertissement `asset_missing` par ressource absente ; `recovery_available` (`archive_id` à donner à `archive.restore`, `at`) si une sauvegarde de récupération est plus récente que le fichier ou contient des opérations qu'il n'a pas, sauf celle d'un projet ouvert dans un autre programme
- Story : S01.2

## project.save

- En bref : entrée `{doc, path?}` (défaut : fichier du document) ; sortie `{path, bytes, warnings}` ; écriture dans un fichier temporaire puis renommage ; la version précédente du fichier devient une archive datée (`archive_failed` en avertissement si impossible) ; la récupération du projet est retirée, après passage en archive si elle vient d'une session précédente non reprise
- S25.1 : l'archive reçoit `thumbnail.png`, vignette du plan (rez-de-chaussée) de 256 × 192 pixels, et le projet passe en tête des projets récents (`recent.list`) ; `project.open` fait de même avec la vignette de l'archive
- Story : S01.2, S25.1

## project.close

- En bref : entrée `{doc}` ; sortie `{}` ; l'identifiant est ensuite refusé ; la récupération écrite par ce document est retirée, pas celle d'une session précédente ni d'un autre document ; reprise par ce document et jamais enregistrée depuis, elle est mise de côté (`archive.kept`)
- Story : S01.2

## project.describe

- En bref : lecture pour une IA ; entrée `{doc, detail?: "summary"|"full", level_ids?, categories?, bbox?, limit?, cursor?}` ; sortie `{units: "mm", project, levels: [{id, name, kind, elevation, storey_height, floor_thickness, counts, room_area_mm2}], totals: {objects, room_area_mm2}, objects?: [{id, short_id, category, layer_category, layer_id, level_id, bbox, props}], next_cursor?}` ; catégories `wall`, `partition`, `lining`, `door`, `window`, `opening` (ouvertures libres, S03.6), `niche`, `room`, `slab`, `slab_opening`, `stair`, `electrical` (appareils électriques, S08.1), ou catégories de calque (`opening` retient portes et fenêtres, S01.5) ; `bbox` retient les objets dont l'emprise touche la zone ; `summary` ne donne que les comptes et surfaces ; 500 objets par page par défaut, `next_cursor` à repasser dans `cursor` ; `short_id` = 6 derniers chiffres hexadécimaux de l'identifiant (repères de `view.render`) ; les contours détaillés sont dans `object.get`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input` (catégorie inconnue, curseur invalide)
- Story : S02.4

## project.tree

- En bref : lecture ; entrée `{doc, group_by: "category"|"room", level_ids?, query?, view_id?, lang?}` ; sortie `{nodes: [{id, label, trade?, count, object_id?, detail?, visible?, children?}]}` ; les objets sont ceux de `project.describe`, plus les lucarnes et fenêtres de toit sous leur toit (`object_id` est alors le toit)
- `category` : métier puis sorte ; `room` : branche Toiture, puis niveaux, pièces et objets, le reste sous « Hors pièce » ; une porte ou une fenêtre va dans la pièce où elle s'ouvre, un appareil accroché dans la pièce de sa face
- `label` : nom traduit (`lang`, sinon la langue du projet) suivi de la pièce ; `detail` : circuit (`C8`), taille ; `count` : objets sous la ligne ; `trade` absent d'une branche qui mêle des métiers
- `query` : chaque mot doit se trouver dans le nom ou la pièce, sans tenir compte des accents ; `view_id` ajoute `visible`, d'après `view.visibility.get`
- Erreurs : `doc_not_found`, `level_not_found`, `view_not_found`
- Story : S24.22

# Domaine history : Historique

Les opérations d'un groupe (`history.begin_group` … `history.end_group`) s'annulent et se
rétablissent en une fois ; un groupe ouvert dans un groupe ouvert n'en fait qu'un. Au-delà de
1 000 opérations par document (`Workspace::history_limit`), les plus anciennes sont gardées sur
disque par l'hôte et relues à l'annulation. L'historique est écrit dans l'archive
(`history.jsonl`, voir `docs/format/`).

## history.undo

- En bref : entrée `{doc, to?}` ; sortie `{undone: [op_id]}` (de la plus récente à la plus ancienne) ; sans `to`, annule la dernière opération appliquée, ou tout son groupe
- Retour ciblé (`to`) : annule toutes les opérations plus récentes que `to`, qui reste appliquée, une à une (un groupe peut être coupé) ; « Revenir ici » du panneau Journal de l'application
- Erreurs : `nothing_to_undo` (rien d'appliqué après `to`), `op_not_found` (`to` absent de l'historique : rien n'est annulé), `outside_project` et `step_not_allowed` (étape hors du projet)
- Stories : S01.3, S14.11

## history.redo

- En bref : entrée `{doc}` ; sortie `{redone: op_id}` ; rétablit la dernière opération annulée, ou tout son groupe ; une nouvelle commande `write` après une annulation efface ce qui restait à rétablir
- Erreurs : `nothing_to_redo`, `outside_project`, `step_not_allowed`
- Story : S01.3

## history.list

- En bref : entrée `{doc, limit?, offset?}` ; sortie `{ops: [{op_id, at, command, origin, undone, group?}], total}` de la plus ancienne à la plus récente
- Story : S01.3

## history.replay

- En bref : entrée `{doc, until?: op_id}` ; sortie `{doc}` : nouveau document, rejoué depuis le projet de départ de l'historique jusqu'à `until` inclus (par défaut toutes les opérations appliquées)
- Erreurs : `doc_not_found`, `replay_failed` (`op_id`, `command`, `cause`), `io_error`
- Story : S01.3

## history.begin_group

- En bref : entrée `{doc, label}` ; sortie `{}`
- Story : S01.3

## history.end_group

- En bref : entrée `{doc}` ; sortie `{}`
- Story : S01.3

# Domaine proposal : Propositions

Boucle de dialogue avec l'assistant (S13.2) : il prépare une modification sous forme de
proposition, la montre en image, et ne l'applique qu'après l'accord de l'utilisateur. Une
proposition est un état de session du document : elle n'est jamais enregistrée dans le fichier
et disparaît à sa fermeture. Ses étapes sont gardées telles que l'historique les enregistre
(identifiants générés compris) : l'application recrée les mêmes objets, avec les mêmes
identifiants que dans l'aperçu.

## proposal.create

- En bref : entrée `{doc, title, steps: [{command, input}]}` ; sortie `{proposal_id, results}` (sortie de chaque étape) ; exécute les étapes sur une copie du projet, l'original et son historique ne changent pas ; hors historique
- Étapes : commandes de nature `write` seulement ; leur champ `doc` est remplacé par la copie (il peut être omis) ; les validations des étapes prennent leur choix par défaut (l'accord porte sur la proposition entière)
- Origine : une proposition créée par un agent connecté en MCP ou par l'assistant intégré le garde en mémoire ; l'application la montre dans le bandeau de proposition (S14.13)
- Erreurs : `doc_not_found`, `step_failed` (`step`, `command`, `cause`, `cause_params` ; `cause` vaut `step_not_allowed` pour une commande qui n'est pas `write` ou réservée à l'interface, `outside_project` pour une étape qui agit hors du projet) ; rien n'est créé
- Story : S13.2

## proposal.preview

- En bref : entrée `{doc, proposal_id, view?, level_id?, compare?: bool, width?, height?}` ; sortie `{png_base64, width, height, compare, diff: {added, removed, modified}}` ; lecture seule ; en MCP l'image est aussi rendue en contenu image
- Différences : objets (`{id, category, level_id}`) ajoutés, supprimés ou modifiés par rapport au projet courant
- `compare: true` : état actuel à gauche, état proposé à droite, au même niveau et au même cadrage (emprise commune), séparés par un trait ; `width` est la largeur de chaque moitié (image de `2 × width + 4` pixels, 4096 au plus)
- Erreurs : `doc_not_found`, `proposal_not_found`, `view_not_found`, `level_not_found`, `image_too_large`, `render_unavailable`
- Story : S13.2

## proposal.apply

- En bref : entrée `{doc, proposal_id}` (et `confirm?: "ask"|"auto"` en MCP) ; sortie `{applied, conflicts: [{id, category, level_id}]}` ; `applied` : nombre d'opérations d'historique, toutes dans un seul groupe au titre de la proposition (un seul Annuler la retire) ; la proposition appliquée est supprimée
- Validation : point `apply` (choix `apply` par défaut, ou `decline`) avec l'aperçu de la vue plan du projet proposé ; en MCP, résultat `input_required` (MRTR) ; un refus rend `confirmation_declined` et laisse le projet et la proposition tels quels
- Projet modifié depuis la création : les étapes sont rejouées sur l'état courant ; `conflicts` liste les objets modifiés à la fois par l'utilisateur et par la proposition ; une étape qui ne passe plus rend `proposal_conflict` (`step`, `command`, `cause`) sans rien modifier
- Historique : l'origine des opérations est celle de la proposition (`mcp` pour un agent ou l'assistant intégré, S14.13), même quand l'utilisateur valide d'un clic
- Erreurs : `doc_not_found`, `proposal_not_found`, `proposal_conflict`, `input_required`, `confirmation_declined`
- Story : S13.2

## proposal.discard

- En bref : entrée `{doc, proposal_id}` ; sortie `{}` ; supprime la proposition sans l'appliquer ; hors historique
- Erreurs : `doc_not_found`, `proposal_not_found`
- Story : S13.2

# Domaine assistant : Assistant intégré

Assistant intégré à l'application (S14.13) : l'utilisateur écrit une demande, un modèle de langage lit le projet et prépare une proposition (`proposal.create`). Il n'a que les commandes de lecture et `proposal.create` : rien ne change sans `proposal.apply`. Un agent externe n'en a pas besoin, il appelle `proposal.create` lui-même par le serveur MCP.

## assistant.ask

- En bref : entrée `{doc, text, language?}` ; sortie `{proposal_id?}` ou `{question?}` (question de précision), et `usage?` (jetons lus et écrits annoncés par le fournisseur, coût estimé en centièmes de dollar américain si le prix du modèle est connu) ; ne modifie ni le projet ni l'historique ; commande longue (progression et annulation)
- Ce que le modèle peut faire : décrire les commandes, exécuter les commandes de lecture qui prennent un document (et les catalogues livrés), créer une proposition. Refusés : écrire directement, lire ou écrire un fichier, le réseau, les commandes longues, `command.sequence`
- Données envoyées au fournisseur : le texte, la langue, le niveau actif et les réponses des commandes de lecture que le modèle demande
- L'échange tourne sur une copie de l'espace de travail : l'application et les agents continuent de servir ; 24 allers-retours au plus
- Erreurs : `doc_not_found`, `assistant_not_configured`, `assistant_failed` (`reason` : `auth`, `network`, `rate_limited`, `refused`, `too_long`, `billing`, `model`, `context`, `provider`), `cancelled`
- Story : S14.13, S14.25

## assistant.configure

- En bref : entrée `{provider, base_url?, api_key?, model?}` ; sortie `{provider, base_url?, model, configured}` ; hors historique, réglage de l'utilisateur
- Fournisseurs : `mistral`, `google`, `openai`, `anthropic` en ligne ; `ollama`, `lmstudio` ouverts sur l'ordinateur, sans clé ; `custom`, service compatible (`/chat/completions`) à l'adresse `base_url`
- Clé : rangée dans le trousseau du système (Windows, macOS, Secret Service sous Linux), jamais dans le projet, les préférences ni un journal ; une par fournisseur, et par hôte et port pour `custom` ; absente, la clé rangée est gardée ; vide, elle est retirée. Une adresse qui change d'hôte ou de port demande une nouvelle clé
- Adresse : `https`, ou `http` pour `localhost`, `127.0.0.1` et `[::1]` ; aucune redirection n'est suivie
- Modèle : `auto` (défaut) prend celui que PlanCraft conseille parmi ceux que le service annonce
- Exposition : interface et CLI seulement ; absente du serveur MCP, une clé ne passe pas par un agent
- Erreurs : `invalid_input`, `assistant_address_refused`, `keychain_unavailable`, `storage_failed`
- Story : S14.13, S14.25

## assistant.providers

- En bref : entrée `{}` ; sortie `{providers: [{id, name, kind, key_url?, pricing_url?, billing_url?, download_url?, cost_estimate?, estimated_on?, base_url?, available, configured, models?}]}` ; lecture seule
- Logiciels de l'ordinateur : interrogés sur la boucle locale seulement ; `available: false` s'ils ne répondent pas ; `models` donne les modèles installés, sans ceux qu'Ollama exécuterait sur un serveur distant
- `cost_estimate` : centièmes de dollar américain par demande, calculés et non mesurés, à la date `estimated_on` (`data/assistant/providers.json`)
- Exposition : interface et CLI seulement
- Story : S14.25

## assistant.test

- En bref : entrée `{provider, base_url?, api_key?, model?}` ; sortie `{ok, model, tools}` ; n'enregistre rien ; commande longue, un modèle local peut mettre des minutes à se charger
- Un seul échange, avec les consignes et les outils d'une vraie demande et un texte fixe : aucune donnée du projet n'est envoyée ; l'usage est facturé par le fournisseur
- Erreurs : `invalid_input`, `assistant_address_refused`, `assistant_not_configured`, `keychain_unavailable`, `assistant_failed` (`reason` : `auth`, `billing`, `network`, `rate_limited`, `model`, `context` si la mémoire de travail annoncée est sous 16 000 jetons), `cancelled`
- Exposition : interface et CLI seulement
- Story : S14.25

# Domaine autosave : Sauvegarde automatique

Rangées dans le stockage de l'application fourni par l'hôte (`Env::data_*` ; dossier de données
de l'application sur le bureau, `PLANCRAFT_DATA_DIR` pour le changer), par projet :
`projects/<project_id>/recovery.plancraft` et `projects/<project_id>/archives/<ms>.plancraft`.
Un projet ouvert plusieurs fois, dans un programme ou dans plusieurs (application et serveur MCP), a
une récupération par document : `recovery-2.plancraft`, `recovery-3.plancraft`… Chacune est réservée
par un verrou du système, `locks/<project_id>.<n>.lock`, tant que son document est ouvert : personne
d'autre n'y écrit, ne la retire ni ne la propose. Le verrou tombe avec le programme, même tué net ; le
fichier, vide, reste.
Une récupération mise de côté sans être reprise devient `archives/<ms>-kept.plancraft` : elle ne
compte pas dans la limite et reste jusqu'à ce que l'utilisateur la supprime (`archive.delete`). PlanCraft efface ou remplace ces fichiers lui-même :
ouvert à la main, un tel fichier donne un projet sans chemin (`save_path_unknown`), et `project.save`
refuse d'y écrire (`path_reserved`).
Le fichier du projet n'est jamais écrit par la sauvegarde automatique.

## autosave.configure

- En bref : entrée `{enabled?, interval_s?, keep_archives?}` (1 à 86 400 s ; 0 à 1 000 archives, sans compter les récupérations mises de côté) ; sortie `{enabled, interval_s, keep_archives}` (défaut : activée, 120 s, 10)
- Story : S01.7

## autosave.tick

- En bref : entrée `{}` ; appelée par la minuterie du serveur MCP ; l'application de bureau a la sienne, qui fait le même travail sans arrêter le dessin ; un groupe d'opérations ouvert est attendu, un intervalle de plus au maximum ; sortie `{written: [doc], warnings}` : récupération écrite pour chaque document modifié depuis au moins l'intervalle ; `autosave_failed` en avertissement, le travail continue
- Story : S01.7

# Domaine recovery : Reprise après plantage

Récupérations écrites par la sauvegarde automatique, proposées au démarrage après un arrêt non propre (marque `session.lock` du stockage de l'application). Seule `recovery.list` est un outil MCP.

## recovery.list

- En bref : entrée `{}` ; sortie `{items: [{project_id, slot, name, path?, saved_at?, newer_than_file, missing_from_file?, in_use?, unreadable?}], unclean_exit}` ; `slot` : numéro de la récupération, un projet ouvert plusieurs fois en a plusieurs ; `missing_from_file` : pas plus récente que le fichier, mais avec des opérations qu'il n'a pas ; `in_use` : tenue par un autre programme, ni à reprendre ni à abandonner ; une fiche `recoveries/<project_id>.json` (`<project_id>.<n>.json` pour les suivantes ; chemin d'origine) accompagne chaque récupération, écrite avant elle ; sans récupération, elle est ignorée ; une récupération sans fiche est listée, sans `path` ; une récupération que le stockage refuse de lire est rendue `unreadable`, `io_error` si le dossier des fiches est refusé ; stockage sans réservation (certains disques réseau) : les récupérations des sessions passées ne sont jamais retirées toutes seules, elles s'accumulent et sont reproposées à chaque démarrage jusqu'à être reprises ou abandonnées, même celles d'un programme encore ouvert ; `unclean_exit` : marque de session trouvée au démarrage ; lecture seule
- Story : S25.10

## recovery.open

- En bref : entrée `{project_id, slot?, preview?}` (1 par défaut) ; sortie `{doc, warnings}` ; `preview` : lire seulement, pour comparer, la récupération reste à reprendre ; ouvre la récupération comme projet modifié, lié à son fichier d'origine, sans écrire ce fichier ; fiche absente ou refusée par le stockage : ouvert sans fichier, avertissement `save_path_unknown` ; `recovery_unreadable` (`folder` : dossier du stockage qui la contient, gardée) ; `recovery_not_found` ; `recovery_in_use` si un autre programme la tient ; annulation : `project.close`
- Story : S25.10

## recovery.discard

- En bref : entrée `{project_id, slot?}` (1 par défaut) ; sortie `{archived_as}` ; la récupération devient une archive datée du projet, hors de la limite du nombre d'archives, jamais effacée ; `archive.restore` la rouvre ; `recovery_not_found` ; `recovery_in_use` si un autre programme la tient ; une récupération que le stockage refuse de lire y est déplacée telle quelle ; `io_error` si le déplacement échoue aussi, elle reste en place
- Story : S25.10

# Domaine crash : Rapports d'incident

## crash.report

- En bref : entrée `{}` ; sortie `{reports: [{path, created_at, version}], issue_url}` ; rapports `crash/<ms>.txt` écrits par le crochet de panique de l'application et de la CLI (version, système, message nettoyé, pile d'appel sans chemins, 50 dernières commandes sans arguments), du plus récent au plus ancien ; `issue_url` : formulaire de ticket prérempli (version, système), le rapport est joint à la main ; rien n'est envoyé ; lecture seule
- Story : S25.10

# Domaine archive : Archives

Voir aussi le domaine `autosave` : même stockage.

## archive.list

- En bref : entrée `{doc}` ; sortie `{archives: [{archive_id, at, bytes}]}` de la plus récente à la plus ancienne
- Story : S01.7

## archive.kept

- En bref : entrée `{}` ; sortie `{items: [{project_id, archive_id, name, at, bytes, unreadable?}]}`, du plus récent au plus ancien : récupérations abandonnées ou jamais reprises de tous les projets, sans ouvrir de projet ; `archive.restore` les rouvre ; vide dans le navigateur, qui garde ses copies autrement ; lecture seule
- Story : S25.10

## archive.delete

- En bref : entrée `{project_id, archive_id}` ; sortie `{}` ; supprime le fichier, sans annulation ; une archive déjà supprimée n'est pas une erreur ; `archive_not_found` si l'identifiant n'en est pas un ; interface et CLI seulement, l'écran demande une confirmation
- Story : S25.10

## archive.restore

- En bref : entrée `{doc, archive_id}`, ou `{project_id, archive_id}` pour un projet qui n'est pas ouvert ; `recovery`, `recovery-2`… pour une récupération, avec `doc` seulement (`invalid_input` sinon) ; sortie `{doc, warnings}` : nouveau document ; une archive datée s'ouvre sans fichier, la récupération reprend le fichier du projet ; `recovery_in_use` si un autre programme la tient ; `io_error` si le stockage refuse la lecture
- Story : S01.7

# Domaine layer : Calques

Chaque objet a une catégorie fixe, dérivée de son type (`wall` : murs, cloisons, doublages ;
`opening` : portes, fenêtres ; `room` ; `slab` : planchers, trémies ; `stair` ; `electrical` :
appareils électriques (S08.1) ; puis `plumbing`, `furniture`, `dimension`, `text` pour les objets à venir) et exactement un calque :
celui où il a été rangé, sinon le calque par défaut de sa catégorie, créé avec le projet et
protégé. La visibilité d'un calque se règle par vue ; le verrou vaut pour tout le projet : toute
commande qui modifierait, supprimerait ou créerait un objet d'un calque verrouillé est refusée
avec `layer_locked` (contrôle commun du registre, après la commande et avant le recalcul des
pièces). Quand un mur est déplacé, coupé, raccordé, prolongé ou retourné, ce qui y est accroché le
suit même sous un calque verrouillé ; choisi seul, il reste protégé, et raccourcir le mur au-delà de
lui est refusé, car il glisserait avec le bout du mur. Une commande acceptée s'annule
toujours. Toutes les commandes de calques s'annulent par `layer.restore`.

## layer.create

- En bref : entrée `{doc, name, color?: "#rrggbb", layer_id?}` ; calque visible et déverrouillé ; nom unique sans tenir compte de la casse ; sortie `{layer_id}`
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Erreurs : `doc_not_found`, `layer_name_taken`
- Story : S01.5

## layer.update

- En bref : entrée `{doc, layer_id, name?, color?, locked?, visibility?: {view_id: bool}}` ; `visibility` masque (`false`) ou affiche (`true`) le calque dans les vues nommées ; sortie `{layer_id}`
- Erreurs : `doc_not_found`, `layer_not_found`, `layer_name_taken`, `view_not_found`
- Story : S01.5

## layer.delete

- En bref : entrée `{doc, layer_id}` ; les objets du calque reviennent dans le calque par défaut de leur catégorie ; sortie `{moved}`
- Erreurs : `doc_not_found`, `layer_not_found`, `layer_protected` (calque par défaut)
- Story : S01.5

## layer.list

- En bref : entrée `{doc}` ; sortie `{layers: [{layer_id, name, color?, locked, default_for?, object_count, hidden_in}]}` ; `default_for` : catégorie dont c'est le calque par défaut ; `hidden_in` : vues où le calque est masqué
- Story : S01.5

## layer.restore

- En bref : remet tout l'état des calques d'un document (calques, rangement des objets, calques masqués par vue) ; inverse de toutes les commandes de calques
- Story : S01.5

# Domaine level : Niveaux

Longueurs en millimètres. Un niveau occupe la tranche `[elevation, elevation + storey_height)` ;
deux niveaux jointifs sont acceptés, deux niveaux qui se chevauchent non. Types : `cellar`,
`basement`, `ground_floor`, `storey`, `attic`. Les noms sont uniques sans tenir compte de la casse.

## level.create

- En bref : entrée `{doc, name, kind, elevation?, storey_height, floor_thickness, level_id?}` ; sans `elevation`, au-dessus du plus haut niveau ; sortie `{level_id, elevation}` ; le niveau reçoit son plancher de niveau (S04.1) ; inverse : `level.delete`
- Story : S01.4

## level.update

- En bref : entrée `{doc, level_id, name?, kind?, elevation?, storey_height?, floor_thickness?, propagate?}` ; avec `propagate` (défaut `true`), les niveaux posés sur celui-ci suivent son haut ; sortie `{level_id, moved: [level_id]}` ; inverse : `level.update` aux valeurs précédentes
- Story : S01.4

## level.delete

- En bref : entrée `{doc, level_id, force?}` ; sortie `{}` ; inverse : `level.create` avec le même identifiant
- Erreurs : `doc_not_found`, `level_not_found`, `level_not_empty` (murs, planchers, trémies, escaliers ou appareils électriques posés sur le niveau, sauf `force`), `last_level` (seul niveau du projet, S24.6)
- Story : S01.4

## level.list

- En bref : entrée `{doc}` ; sortie `{levels: [{level_id, name, kind, elevation, storey_height, floor_thickness, clear_height, underground}]}` par altitude croissante ; `clear_height` = hauteur d'étage moins le plancher du niveau au-dessus
- Story : S01.4

# Domaine wall : Murs

Longueurs en millimètres, coordonnées dans le repère du niveau (x vers la droite, y vers le
haut). Un mur n'enregistre que ses paramètres ; contours et raccords sont calculés : extrémités
confondues à 1 mm près (L, ou étoile à partir de trois murs), extrémité posée dans le corps d'un
autre mur (T : elle s'arrête sur sa face, le mur touché reste entier), axes qui se croisent (X :
le mur le plus récent perd la partie commune). Deux murs à moins de 5° ne se prolongent pas : ils
sont coupés d'équerre. `alignment` : `center` (défaut), la ligne est l'axe ; `left`, la ligne est
la face gauche (corps à droite dans le sens du tracé) ; `right`, l'inverse.

## wall.create

- En bref : entrée `{doc, level_id, points: [[x, y], …] (≥ 2), closed?, thickness?, height?, alignment?, wall_ids?}` ; N points donnent N−1 murs, `closed` ajoute le mur du dernier point au premier ; épaisseur par défaut : `preferences.wall_thickness` du projet ; hauteur par défaut : hauteur d'étage du niveau ; sortie `{wall_ids}` ; inverse : `wall.delete` des murs créés
- Erreurs : `doc_not_found`, `level_not_found`, `wall_too_short` (deux points à moins de 1 mm, `path` = le second point), `invalid_input` (épaisseur ou hauteur ≤ 0, chaîne fermée de moins de 3 points)
- Story : S03.1

## wall.update

- En bref : entrée `{doc, wall_id, start?, end?, thickness?, height?, alignment?, thickness_end?, batter?: {left?, right?}, shape?, contact?}` ; seules les propriétés fournies changent, les raccords suivent ; `thickness` refusée (`invalid_input`) sur un mur typé ; ouvertures et doublages gardent leur distance au départ du mur : `opening_out_of_wall` si le mur raccourci coupe une ouverture, `opening_too_high` si le mur abaissé passe sous un linteau de fenêtre, `wall_too_thin` si un galandage ne tient plus, `niche_too_deep` si une niche traverserait le mur aminci ; sortie `{wall_id}` ; inverse : `wall.update` aux valeurs précédentes
- Mur ancien (S03.7) : `thickness` est l'épaisseur au départ, `thickness_end` celle de la fin (interpolée entre les deux, mur simple seulement) ; `batter` = fruit de chaque face, retrait horizontal en tête en mm (positif vers l'intérieur du mur), montré en coupe et en 3D, surfaces de face réelles dans les métrés ; `shape` remplace toute la forme (`{}` : mur droit d'épaisseur constante) ; épaisseur nulle ou négative à une extrémité, en pied ou en tête : `invalid_thickness`. `wall.list` donne `thickness_end` et `batter` `[gauche, droite]`
- Contact (#696) : `contact` dit ce que touche le mur là où aucune pièce n'est dessinée derrière lui, jamais déduit : `open_air` (défaut), `heated_building` (mitoyen : ni perte ni exigence), `unheated_building` (contrôlé comme sur un local non chauffé) ou `ground` (enterré : R sans U, isolation neuve à l'examen). Pour une partie d'un mur, `wall.split` d'abord ; les deux moitiés gardent le contact du mur coupé
- Story : S03.1, S03.7

## wall.delete

- En bref : entrée `{doc, wall_id}` ou `{doc, wall_ids: [...]}` ; sortie `{}` ; inverse : `wall.restore`
- Validation : un mur porteur (type à couche porteuse) demande `delete_load_bearing` (`delete` par défaut, ou `keep`) avec l'aperçu du niveau sans le mur ; `keep` rend `confirmation_declined` (S02.7)
- Story : S03.1

## wall.restore

- En bref : entrée `{doc, walls: [{level_id, index, wall}]}` ; remet des murs supprimés avec leur identifiant et leur rang ; sert surtout d'annulation à `wall.delete` ; sortie `{}` ; inverse : `wall.delete`
- Story : S03.1

## wall.set_type

- En bref : entrée `{doc, wall_ids, walltype_id | null, reference?: "core_exterior" | "core_interior" | "center"}` ; le mur prend l'épaisseur du type ; `reference` place la ligne tracée sur la face extérieure, la face intérieure ou le milieu de la partie porteuse (de la première à la dernière couche porteuse), sinon l'alignement du mur s'applique à l'épaisseur totale ; `null` rend les murs simples ; sortie `{count}` ; inverse : `wall.set_type` avec `restore` (états précédents)
- Story : S03.2

## wall.list

- En bref : entrée `{doc, level_id?}` ; sortie `{walls: [{wall_id, level_id, start, end, thickness, height, alignment, length, walltype_id?, category?, contact?, outline, layers}]}` ; `contact` absent pour un mur sur l'air extérieur ; `category` = `partition` pour une cloison (absent pour un mur) ; `outline` = contour calculé, raccords compris (plusieurs polygones si un mur plus ancien le croise) ; `layers` = couches raccordées `{material_id?, load_bearing, outline}`, une seule pour un mur simple
- Story : S03.1

## wall.attach_to_roof

- En bref : entrée `{doc, wall_ids, roof_id?}` ; sans `roof_id`, chaque mur suit la toiture qui couvre son tracé (son niveau d'abord, puis les autres) ; sortie `{attached: [{wall_id, roof_id, outline, area_mm2, top_mm}]}`, `outline` en `[t, z]` (t le long du tracé, z altitude absolue) ; inverse : `wall.roof_links.restore`
- Le mur garde sa hauteur propre dans le modèle ; son haut suit la sous-face des pans le long de son tracé (découpé là où elle est plus basse, élevé là où elle est plus haute), recalculé à chaque lecture (changement de pente ou de hauteur). Hors des pans, le mur garde sa hauteur. Métrés et 3D utilisent ce contour ; les murs sur un pignon sont déjà prolongés par la toiture.
- Erreurs : `doc_not_found`, `wall_not_found`, `roof_not_found`, `no_roof_above`, `invalid_input`
- Story : S03.10

## wall.detach_from_roof

- En bref : entrée `{doc, wall_ids}` ; sortie `{detached}` (murs qui suivaient une toiture) ; inverse : `wall.roof_links.restore`
- Story : S03.10

## wall.split

- En bref : entrée `{doc, wall_id, at}` ; coupe à `at` mm du départ ; le premier morceau garde l'identifiant, le second en reçoit un neuf ; baies, niches, accroches au-delà de la coupe passent au second morceau (distance diminuée de `at`) ; un doublage ou une zone de revêtement à cheval est coupé en deux ; l'épaisseur variable (S03.7) est partagée au point de coupe ; sortie `{wall_ids: [id, id]}` ; inverse : `wall.edit_restore`
- Erreurs : `split_out_of_range` (à moins de 1 mm d'une extrémité), `split_through_opening` (coupe dans une baie, un logement de galandage ou une niche)
- Story : S03.11

## wall.join

- En bref : entrée `{doc, wall_ids: [a, b]}` ; réunit deux murs alignés (0,5° et 1 mm) qui se touchent bout à bout, de mêmes type, épaisseur (ou même pente, S03.7), hauteur, catégorie, alignement et contact (#696) ; deux murs typés doivent être tracés dans le même sens ; le premier est gardé, dans son sens ; les éléments du second suivent (côtés et charnières échangés s'il était tracé à l'envers) ; doublages identiques contigus fusionnés ; sortie `{wall_id}`
- Erreurs : `walls_not_aligned`, `walls_differ`, `walls_not_touching`
- Story : S03.11

## wall.extend

- En bref : entrée `{doc, wall_id, to_wall_id, end?: "start"|"end"}` ; déplace l'extrémité (par défaut la plus proche) jusqu'au tracé du mur cible : prolonge ou raccourcit ; quand le départ bouge, baies et accroches gardent leur place dans le plan ; sortie `{start, end}`
- Erreurs : `no_intersection` (parallèle, ou rencontre hors du tracé de la cible), `opening_out_of_wall` (une baie sortirait du mur)
- Story : S03.11

## wall.offset

- En bref : entrée `{doc, wall_ids, distance}` ; les murs doivent former une seule chaîne raccordée bout à bout (ouverte ou fermée), dont le sens est celui du premier mur ; `distance` positive vers sa droite (son extérieur) ; les sommets intérieurs sont recalculés ; un mur voisin dont une extrémité est sur un sommet suit ce sommet, un mur raccordé en T est prolongé ou raccourci jusqu'au tracé décalé ; sortie `{changed}`
- Erreurs : `walls_not_chained`, `opening_out_of_wall`
- Story : S03.11

## wall.edit_restore

- En bref : remet les murs d'un niveau, ses objets, appareils et meubles, les élévations, calques, phases et finitions ; inverse des quatre commandes d'édition des murs (les pièces et planchers sont remis par la suite commune)
- Story : S03.11

## wall.finish_zone.create

- En bref : entrée `{doc, segments: [{wall_id, side, start, end}], bottom, top, material_id, zone_id?}` ; pose un matériau par-dessus la finition de la face, de `bottom` à `top` (mm depuis le plancher fini) et de `start` à `end` le long de la ligne tracée ; les morceaux suivants doivent être sur des murs qui touchent le précédent par une extrémité (`walls_not_contiguous`) ; limites hors de la face : `zone_out_of_wall` ; sortie `{zone_id, area_mm2}`, surface nette (ouvertures plus grandes que le seuil de la règle de métré `finish_zone` déduites) ; inverse : `wall.finish_zone.delete`
- Story : S03.9

## wall.finish_zone.update

- En bref : entrée `{doc, zone_id, segments?, bottom?, top?, material_id?}` ; mêmes contrôles que la création ; sortie `{zone_id, area_mm2}` ; inverse : `wall.finish_zone.restore` (zone précédente)
- Story : S03.9

## wall.finish_zone.delete

- En bref : entrée `{doc, zone_id}` ; sortie `{}` ; inverse : `wall.finish_zone.restore`
- Story : S03.9

## wall.finish_zone.restore

- En bref : entrée `{doc, level_id, index?, zone, textures?}` ; remplace la zone de même identifiant ou la remet au rang donné, avec le placement de son motif s'il est fourni ; sert d'annulation ; sortie `{}`
- Story : S03.9

## wall.finish_zone.list

- En bref : entrée `{doc, level_id?}` ; sortie `{zones: [{zone_id, level_id, segments, bottom, top, material_id, gross_area_mm2, area_mm2}]}` ; les morceaux d'un mur supprimé ne comptent plus
- Story : S03.9

# Domaine walltype : Types de murs

Un type de mur est une liste de couches de l'extérieur vers l'intérieur : `{material_id, thickness,
function, load_bearing}`, avec `function` parmi `structure`, `insulation`, `finish`, `air`.
L'extérieur est à droite du sens du tracé : un contour tracé dans le sens trigonométrique a son
extérieur dehors. Épaisseur du type = somme des couches ; les murs du type la suivent. Un projet
neuf reçoit la bibliothèque de son pays (`data/walltypes/fr.json` : parpaing 20, brique 20, pierre
50, béton 20, ossature bois, chacun avec et sans doublage ; cloisons 72/48 et 98/48), aux identifiants fixes d'un projet à
l'autre. Matériaux : `data/materials.json`. Aux raccords, chaque limite de couche rejoint celle à la
même distance de la face en regard : à composition égale, couche porteuse contre couche porteuse.

## walltype.list

- En bref : entrée `{doc}` ; sortie `{types: [{walltype_id, name, name_key?, thickness, layers, walls}]}` ; `walls` = nombre de murs du type
- Story : S03.2

## walltype.create

- En bref : entrée `{doc, name, layers, name_key?, walltype_id?, index?}` ; sortie `{walltype_id, thickness}` ; inverse : `walltype.delete`
- Erreurs : `doc_not_found`, `invalid_input` (couche d'épaisseur ≤ 0, aucune couche), `material_not_found`
- Story : S03.2

## walltype.update

- En bref : entrée `{doc, walltype_id, name?, layers?}` ; sortie `{walltype_id, thickness, walls_updated}` ; les murs du type prennent la nouvelle épaisseur ; inverse : `walltype.restore`
- Story : S03.2

## walltype.restore

- En bref : entrée `{doc, walltype}` (type complet) ; remet un type tel qu'il était, clé de traduction comprise ; sert d'annulation à `walltype.update` ; inverse : `walltype.restore`
- Story : S03.2

## walltype.delete

- En bref : entrée `{doc, walltype_id}` ; sortie `{}` ; inverse : `walltype.create` au même rang
- Erreurs : `doc_not_found`, `walltype_not_found`, `walltype_in_use` (au moins un mur du type)
- Story : S03.2

# Domaine door : Portes

Une porte est une ouverture rangée dans son mur hôte (voir `opening.*` pour la modifier, la
retirer ou la lister). `offset` = distance entre le départ de la ligne tracée du mur et le bord du
tableau ; la porte suit le mur quand il est modifié. Le mur est percé sur toute son épaisseur,
toutes couches, entre `offset` et `offset + width` ; un doublage s'y interrompt. Types : `swing`
(battante), `double_swing` (deux vantaux égaux), `sliding_surface` (coulissante en applique, le
long de la face `opens_to`), `pocket` (galandage : logement dans le mur, long d'un vantail, du côté
`hinge_side`, mur d'au moins 100 mm). `hinge_side` : `start` ou `end`, le bord du tableau côté
paumelles ; `opens_to` : `left` ou `right`, la face vers laquelle la porte s'ouvre. Passage libre =
largeur de tableau − 2 × huisserie (`frame`).

## door.place

- En bref : entrée `{doc, wall_id, offset, width, height, kind, hinge_side?, opens_to?, frame?, opening_id?, index?}` (défauts : `start`, `left`, huisserie 0) ; sortie `{opening_id, clear_width}` ; inverse : `opening.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `bay_out_of_dormer` (cachée par une joue épaisse de lucarne pendante), `opening_out_of_wall` (tableau ou logement hors du mur), `opening_overlap` (tableau ou logement sur une autre ouverture du mur ; bord à bord accepté), `wall_too_thin` (galandage dans un mur de moins de 100 mm), `invalid_input` (cotes ≤ 0, huisserie plus large que la moitié du tableau, type inconnu)
- Story : S03.4

# Domaine opening : Ouvertures

Ouvertures percées dans les murs : portes (`door.place`, S03.4), fenêtres (`window.place`,
S03.5) et ouvertures libres (`opening.free.place`, S03.6), qui partagent le même objet. Un type
reste dans sa famille : une porte ne devient pas une fenêtre, ni une ouverture libre une porte
(`invalid_input` sur `/kind`).

## opening.free.place

- En bref : ouverture sans menuiserie (passage, baie de mur porteur, trémie murale), percée sur toute l'épaisseur ; entrée `{doc, wall_id, offset, width, height, sill?, shape?: "rect" | "arch", arch_rise?, lintel?: {height, bearing}, opening_id?}` (défauts : allège 0, rectangulaire ; `arch` sans `arch_rise` = plein cintre, flèche = demi-largeur) ; `height` va jusqu'au sommet (clé de l'arc) ; le linteau, de largeur `width + 2 × bearing`, est dessiné en coupe (partie coupée en béton) et en élévation (traits cachés) ; sortie `{opening_id, area_m2}` (surface de baie, segment d'arc compris, déduite des métrés de mur selon la règle) ; inverse : `opening.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `bay_out_of_dormer` (cachée par une joue épaisse de lucarne pendante), `opening_out_of_wall` (hors des extrémités du mur, ou sommet plus linteau au-dessus du mur), `opening_overlap` (sur une autre ouverture ou une niche du mur), `invalid_input` (cotes ≤ 0, flèche nulle ou plus grande que la demi-largeur ou la hauteur, `arch_rise` sans `shape: "arch"`)
- Story : S03.6

## opening.update

- En bref : entrée `{doc, opening_id, offset?, width?, height?, kind?, flip?: "hinge" | "side", hinge_side?, opens_to?, frame?, sill?, shutter?, remove_shutter?, setting?, shape?, arch_rise?, lintel?, remove_lintel?}` ; `flip` inverse les paumelles (`hinge`) ou le côté d'ouverture (`side`) après les autres changements ; `shutter`, `remove_shutter` et `setting` pour les fenêtres seulement ; `sill` pour les fenêtres et les ouvertures libres ; `shape`, `arch_rise`, `lintel` et `remove_lintel` pour les ouvertures libres seulement ; mêmes contrôles que `door.place` et `window.place` ; sortie `{opening_id}` ; inverse : `opening.restore` (ouverture précédente)
- Story : S03.4

## opening.delete

- En bref : entrée `{doc, opening_id}` ; le mur se referme ; sortie `{}` ; inverse : `opening.restore` au même rang
- Story : S03.4

## opening.list

- En bref : entrée `{doc, level_id?, wall_id?}` ; sortie `{openings: [{opening_id, host_wall_id, level_id, kind, offset, width, height, hinge_side, opens_to, frame, clear_width, leaf_width, pocket?, sill, head_height, visible_height, shutter?, setting?, window_outline?, arch?, lintel?, lintel_length?, area_m2}]}` ; `lintel_length` = largeur de baie plus les deux appuis, `area_m2` = surface de baie ; `width` et `height` = cotes de tableau, `clear_width` = passage libre, `leaf_width` = largeur d'un vantail (rayon du débattement), `pocket` = contour du logement d'un galandage, `head_height` = allège + hauteur (linteau), `visible_height` = hauteur moins un coffre intérieur, `window_outline` = menuiserie en plan à sa position dans le mur
- Story : S03.4

## opening.handles

- En bref : entrée `{doc, opening_id}` ; sortie `{handles: [{kind: "slide" | "toggle", role: "slide" | "width_start" | "width_end" | "swing" | "hinge", point, axis?, command: "opening.update", field, base?, value?, also?, step?, input}]}` ; contrat du moteur de poignées de S24.1 : un glissement envoie `base` + déplacement le long de `axis` dans `field` (et `also.base + also.factor × déplacement` dans `also.field`, pour la largeur côté départ dont le bord opposé ne bouge pas), une bascule envoie `value` ; sens (`swing`) pour toute menuiserie sauf châssis fixe, main (`hinge`) pour une menuiserie à un vantail ; lecture seule
- Erreurs : `doc_not_found`, `opening_not_found`
- Story : S24.4

## opening.restore

- En bref : entrée `{doc, wall_id, index?, opening}` (ouverture complète) ; remplace l'ouverture de même identifiant, ou la remet au rang `index` ; sert d'annulation à `opening.update` et `opening.delete` ; sortie `{}` ; inverse : `opening.restore` ou `opening.delete`
- Story : S03.5

# Domaine window : Fenêtres

Une fenêtre est une ouverture (voir `opening.*`) : même repérage que les portes (`offset`, tableau),
plus l'allège `sill` en mm depuis le plancher fini du niveau. Types : `single` (un vantail),
`double` (deux vantaux), `tilt_turn` (oscillo-battante), `sliding` (coulissante), `fixed` (fixe),
`french_door` (porte-fenêtre, allège forcée à 0). Linteau = allège + hauteur ; il ne doit pas
dépasser la hauteur du mur, coffre de volet extérieur compris. Volet roulant `shutter` : `{kind:
"roller", box: "inside" | "outside", box_height}` ; un coffre intérieur est pris dans la hauteur de
la baie, un coffre extérieur se pose au-dessus du linteau. `setting` place la menuiserie au nu
intérieur (`inner`, face gauche du tracé), extérieur (`outer`, face droite) ou en tableau
(`middle`, défaut). En plan : menuiserie, vantaux ouvrants vers `opens_to`, lignes d'allège, coffre
en tirets.

## window.place

- En bref : entrée `{doc, wall_id, offset, width, height, sill?, kind, shutter?, setting?, hinge_side?, opens_to?, frame?, opening_id?}` (allège par défaut 950) ; sortie `{opening_id, head_height}` ; inverse : `opening.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `bay_out_of_dormer` (cachée par une joue épaisse de lucarne pendante), `opening_out_of_wall`, `opening_overlap`, `opening_too_high` (linteau, ou coffre extérieur, au-dessus du mur), `invalid_input` (type de porte, coffre intérieur plus haut que la baie, cotes ≤ 0)
- Story : S03.5

# Domaine niche : Niches

Une niche (S03.6) est creusée dans une face de mur (`side` : `left` ou `right` dans le sens du
tracé) sur une profondeur `depth` inférieure à l'épaisseur du mur (toutes couches). Elle est
rangée dans le mur et repérée comme une ouverture (`offset` depuis le départ du tracé), de
`sill` à `sill + height` au-dessus du plancher fini ; elle suit le mur et disparaît avec lui. Le
plan, la 3D, les élévations (vue de sa face) et les coupes montrent le creux ; les métrés la
comptent à l'unité (catégorie `niche`) ; l'export IFC l'écrit en vide `RECESS`. Une niche ne
recoupe ni une ouverture du mur, ni une autre niche de la même face (`opening_overlap`). Elle se
modifie par `niche.update` (et non `opening.update` : ce n'est pas une ouverture traversante).

## niche.place

- En bref : entrée `{doc, wall_id, side, offset, width, height, sill, depth, niche_id?}` ; sortie `{niche_id}` ; inverse : `niche.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `opening_out_of_wall` (hors des extrémités ou au-dessus du mur), `opening_overlap`, `niche_too_deep` (profondeur ≥ épaisseur du mur), `invalid_input` (cotes ≤ 0)
- Story : S03.6

## niche.update

- En bref : entrée `{doc, niche_id, side?, offset?, width?, height?, sill?, depth?}` ; mêmes contrôles que `niche.place` ; sortie `{niche_id}` ; inverse : `niche.restore` (niche précédente)
- Story : S03.6

## niche.delete

- En bref : entrée `{doc, niche_id}` ; le mur est rebouché ; sortie `{}` ; inverse : `niche.restore` au même rang
- Story : S03.6

## niche.restore

- En bref : entrée `{doc, wall_id, index?, niche}` (niche complète) ; remplace la niche de même identifiant, ou la remet au rang `index` ; sert d'annulation ; sortie `{}`
- Story : S03.6

## niche.list

- En bref : entrée `{doc, level_id?, wall_id?}` ; sortie `{niches: [{niche_id, host_wall_id, level_id, side, offset, width, height, sill, depth, remaining, outline}]}` ; `remaining` = épaisseur de mur restant au fond, `outline` = contour en plan du creux
- Story : S03.6

# Domaine partition : Cloisons

Une cloison est un mur de catégorie `partition` portant un type de cloison (plaques de plâtre sur
ossature métallique) : `wall.update`, `wall.delete`, `wall.set_type` et `wall.list` s'appliquent
aux cloisons. Elle s'arrête sur la face d'un mur qu'elle touche sans le couper (raccord en T).

## partition.create

- En bref : entrée de `wall.create` sans `thickness`, plus `partitiontype_id?` (défaut : « Cloison 72/48 », `0193d2a0-0000-7000-8000-000000000011`, 73 mm) et `snap?` (mm, défaut 50 ; 0 : pas d'accrochage) ; la première et la dernière extrémité d'une ligne ouverte se posent sur la face de mur la plus proche à moins de `snap`, en glissant le long de la cloison : l'accrochage ne change jamais sa direction ; dans l'alignement d'un mur, elle rejoint son extrémité, sur l'axe ; un mur parallèle n'accroche pas ; sortie `{wall_ids}` ; inverse : `wall.delete` des cloisons créées
- Erreurs : celles de `wall.create`, plus `walltype_not_found` (type absent du projet)
- Story : S03.3

# Domaine lining : Doublages

Un doublage est plaqué contre une face de mur : `side` `left` ou `right` dans le sens du tracé (un
mur typé a son extérieur à droite), portion `from`..`to` en mm le long de la ligne tracée. Il est
rangé dans son mur hôte : il le suit quand le mur bouge et disparaît avec lui. Couches depuis la
face du mur : lame d'air (`framed` seulement), isolant (`mineral_wool`), plaque (`plasterboard`).
Son contour s'arrête sur les murs voisins et les doublages plus anciens (angle intérieur raccordé).

## lining.check

- En bref : entrée `{doc, level_id?}` ; appareils électriques, objets, équipements de chauffage et meubles de cuisine accrochés à un mur mais à plus de 1 mm de sa face finie, doublage compris ; sortie `{issues: [{kind: "off_face", value, object_ids, level_id}]}`, un résultat par niveau ; repris par `checks.run`
- Deux causes : un projet enregistré quand la pose ignorait les doublages (`project.open` rend alors `poses_off_face`), ou un élément propre à une variante alors que le doublage a changé dans une autre. Seule la variante courante est lue
- Erreurs : `doc_not_found`, `level_not_found`

## lining.create

- En bref : entrée `{doc, wall_id, side: "left" | "right", from?, to?, mode: "glued" | "framed", insulation, air_gap?, board, lining_id?, index?}` ; sortie `{lining_id, thickness}` (somme lame d'air + isolant + plaque) ; ce qui est adossé au mur se pose devant la plaque, même s'il ne couvre qu'une partie du doublage ; inverse : `lining.delete`
- Erreurs : `doc_not_found`, `wall_face_not_found` (aucun mur `wall_id`, par exemple supprimé), `invalid_input` (`air_gap` en mode collé, portion hors du mur ou vide, épaisseurs négatives)
- Story : S03.3

## lining.delete

- En bref : entrée `{doc, lining_id}` ; sortie `{}` ; inverse : `lining.create` au même rang, même identifiant
- Erreurs : `doc_not_found`, `lining_not_found`
- Story : S03.3

## lining.list

- En bref : entrée `{doc, level_id?, wall_id?}` ; sortie `{linings: [{lining_id, host_wall_id, level_id, side, from, to, mode, insulation, air_gap?, board, thickness, outline, layers}]}` ; `outline` = morceaux calculés
- Story : S03.3

## lining.refit

- En bref : entrée `{doc, level_id?}` ; repose sur la face finie les éléments que `lining.check` signale, le long du mur au même endroit ; les découpes de plan de travail et les appareils portés par un meuble le suivent ; sortie `{moved}` ; une seule annulation remet tout
- Seule la variante courante change
- Erreurs : `doc_not_found`, `level_not_found`, `layer_locked` si un des éléments est sur un calque verrouillé

# Domaine room : Pièces

Une pièce est un espace d'un niveau fermé par des murs, cloisons ou doublages ; son contour suit
leurs faces intérieures (anneau extérieur puis trous : un poteau ou un mur isolé dans la pièce en
est un trou). Une porte ou une fenêtre ne relie pas deux pièces. Les pièces sont recalculées
automatiquement après toute commande qui change les limites d'un niveau, dans la même opération
d'historique : annuler remet les pièces d'avant, noms compris. Une pièce garde son identifiant
tant qu'elle recouvre le plus sa version précédente : coupée en deux, la plus grande partie le
garde ; deux pièces fusionnées, la plus grande le garde. Une pièce dont l'espace n'est plus fermé
reste, état `not_closed`, avec son dernier contour. Nom par défaut « Pièce N » dans la langue du
projet. Usages : `living`, `dining`, `kitchen`, `bedroom`, `office`, `bathroom`, `shower_room`,
`wc`, `hallway`, `entrance`, `laundry`, `storage`, `dressing`, `garage`, `cellar`, `attic`,
`technical_room`, `veranda`, `other` (libellés `room-usage-*`).

## room.detect

- En bref : entrée `{doc, level_id}` ; recalcule les pièces du niveau en gardant identifiants, noms et usages ; un petit local fermé dessiné dans une pièce ouverte est une nouvelle pièce, retirée du contour de la grande ; sortie `{created, updated, unclosed}` ; inverse : `room.restore`
- Story : S05.1

## room.update

- En bref : entrée `{doc, room_id, name?, usage?, color?: "#rrggbb"}` ; sortie `{room_id}` ; inverse : `room.restore`
- Erreurs : `doc_not_found`, `room_not_found`, `invalid_input` (nom vide, usage inconnu, couleur mal formée)
- Story : S05.1

## room.restore

- En bref : entrée `{doc, level_id, rooms, room_counter}` ; remet les pièces d'un niveau telles quelles ; sert d'annulation ; sortie `{}` ; inverse : `room.restore`
- Story : S05.1

## room.list

- En bref : entrée `{doc, level_id?, phase?}` ; sortie `{rooms: [{room_id, level_id, name, usage?, color?, polygon, state}]}` ; `polygon` = anneau extérieur puis trous, `state` = `closed` ou `not_closed`
- `phase` (S16.1) : pièces selon l'état de cette phase, recalculées avec les seuls murs qu'elle montre ; le modèle n'est pas changé.
- Story : S05.1, S16.1

# Domaine room_label : Étiquettes de pièces

Chaque pièce porte en plan une étiquette dont le texte est recalculé à chaque lecture : il suit
toujours le nom, le contour et le plafond de la pièce. Champs possibles, une ligne chacun dans
l'ordre du style : `name`, `floor_area` (surface au sol), `habitable_area` (surface habitable selon
la règle du pays, ligne omise sans règle), `height` (hauteur sous plafond ; minimale et maximale
sous un plafond rampant, `h 1,00–2,60 m`). Surfaces en m² à deux décimales, séparateur décimal de
la langue du projet (`20,00 m²` en français, `20.00 m²` en anglais). L'étiquette se place au point
intérieur le plus éloigné des bords de la pièce, sauf si elle a été déplacée ; une étiquette
déplacée qui se retrouve hors de sa pièce après un changement des murs redevient automatique, dans
la même opération d'historique. Le style est rangé par niveau (vue plan) ; par défaut : nom et
surface au sol, police normale, 2,5 mm, sans cadre. La taille est en mm papier : le texte imprimé
garde la même hauteur à toutes les échelles. Libellés : clés `label-room-*`.

## room_label.style

- En bref : entrée `{doc, view_id?, fields: ["name"|"floor_area"|"habitable_area"|"height"], font?: "regular"|"bold", size_mm?, frame?: bool}` ; `view_id` : vue plan (`plan` par défaut) ou vue enregistrée, le style vaut pour son niveau ; `font`, `size_mm`, `frame` absents : inchangés ; sortie `{count}` (étiquettes du niveau) ; inverse : `room_label.restore`
- Erreurs : `doc_not_found`, `view_not_found`, `invalid_input` (aucun champ, champ en double, taille nulle ou négative)
- Story : S05.3

## room_label.move

- En bref : entrée `{doc, room_id, point: [x, y] | null}` ; `null` remet la position automatique ; sortie `{room_id}` ; inverse : `room_label.move` avec la position précédente (`null` = automatique)
- Position automatique : au milieu de la pièce ; au rendu, l'étiquette s'écarte au plus près là où elle ne croise ni cote, ni repère, ni symbole, à défaut là où elle en croise le moins
- Erreurs : `doc_not_found`, `room_not_found`, `point_outside_room`
- Story : S05.3

## room_label.list

- En bref : lecture ; entrée `{doc, level_id?}` ; sortie `{levels: [{level_id, style, labels: [{room_id, level_id, point, moved, lines}]}]}` ; `lines` : textes affichés, dans l'ordre des champs du style
- Story : S05.3

## room_label.restore

- En bref : entrée `{doc, room_labels}` ; remet les styles d'étiquettes par niveau ; sert d'annulation ; sortie `{}` ; inverse : `room_label.restore`
- Story : S05.3

# Domaine slab : Planchers

Chaque niveau a un plancher **de niveau** (`basis: {kind: "level"}`), créé avec lui, qui couvre
l'emprise extérieure de ses murs : murs, doublages et espaces qu'ils ferment, réunis. Un plancher
peut aussi suivre une pièce (`{kind: "room", room_id}`) ou un contour saisi (`{kind: "free"}`).
Les contours liés sont recalculés avec les pièces, dans la même opération d'historique que la
commande qui a changé les murs ; un plancher dont la pièce disparaît (fusion) garde son dernier
contour et devient libre. Contour : anneaux remplis pair-impair, en mm. Sans type, un plancher a
l'épaisseur de plancher du niveau. Le dessus est à l'altitude du niveau plus le décalage
(`offset`, négatif pour un décaissé) : c'est le sol fini des pièces qu'il porte. Sol fini d'une
pièce : son plancher de pièce, sinon le plancher libre qui la couvre au moins à moitié, sinon le
plancher du niveau.

## slab.create

- En bref : entrée `{doc, level_id, room_id? | polygon?: [[x, y]…], floortype_id?, offset?}` (une pièce ou un contour, pas les deux) ; sortie `{slab_id, thickness}` ; inverse : `slab.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `room_not_found`, `floortype_not_found`, `invalid_polygon` (moins de trois points, aire nulle, côtés qui se coupent), `invalid_input`
- Story : S04.1

## slab.update

- En bref : entrée `{doc, slab_id, floortype_id?, offset?, polygon?}` ; un contour saisi rend le plancher libre ; sortie `{slab_id}` ; inverse : `slab.restore`
- Story : S04.1

## slab.delete

- En bref : entrée `{doc, slab_id}` ; sortie `{}` ; inverse : `slab.restore`
- Story : S04.1

## slab.restore

- En bref : entrée `{doc, level_id, slabs}` ; remet les planchers d'un niveau tels quels ; sert d'annulation ; sortie `{}` ; inverse : `slab.restore`
- Story : S04.1

## slab.list

- En bref : entrée `{doc, level_id?}` ; sortie `{slabs: [{slab_id, level_id, basis, floortype_id?, offset, thickness, top, bottom, polygon}], rooms: [{room_id, level_id, finished_floor}], steps: [{level_id, room_ids: [haute, basse], height}]}` ; `steps` = ressauts entre pièces voisines (de part et d'autre d'un même mur), avertissement `warning-floor-step`
- Story : S04.1

# Domaine floor : Calepinage des sols

## floor.layout.set

- En bref : entrée `{doc, room_id, material_id, tile: {w, h}, joint?, pattern?: "straight" | "offset" | "diagonal" | "herringbone", offset_ratio?, origin?, angle_deg?, reuse_offcuts?, min_cut?, layout_id?}` ; un calepinage par pièce, remplacé s'il existe ; `origin` = coin d'un élément (par défaut un élément centré sur la pièce) ; `diagonal` ajoute 45° à l'angle ; `herringbone` pose des lames `w × h` à angle droit ; `offset_ratio` décale les rangées (0,5 par défaut) ; seuls les paramètres sont enregistrés, les éléments sont recalculés depuis le contour de la pièce ; dimension nulle, joint négatif ou décalage hors de [0, 1[ : `invalid_format` ; sortie `{layout_id}` ; inverse : `floor.layout.restore` (calepinage précédent) ou `floor.layout.clear`
- Story : S04.5

## floor.layout.clear

- En bref : entrée `{doc, room_id}` ; sortie `{}` ; inverse : `floor.layout.restore`
- Story : S04.5

## floor.layout.restore

- En bref : entrée `{doc, level_id, layout}` ; remplace le calepinage de la pièce ou l'ajoute ; sert d'annulation ; sortie `{}`
- Story : S04.5

## floor.layout.report

- En bref : entrée `{doc, room_id?}` ; sortie `{rooms: [{room_id, layout_id, material_id, full, cut, reused, waste_mm2, order_count, order_mm2, laid_mm2, small_cuts: [{width, at}]}]}` ; `order_count` = entiers + coupes qui ne viennent pas d'une chute ; avec `reuse_offcuts`, chaque coupe est prise dans la plus petite chute où elle tient (même sens, coupe en guillotine) ; `waste_mm2` = commandé moins posé (joints non posés) ; `small_cuts` = coupes plus étroites que `min_cut` (50 mm par défaut) ; le métré verse `floor_layout` en m² et en éléments
- Story : S04.5

# Domaine floortype : Types de planchers

Un type de plancher est une liste de couches du **dessus vers le dessous** (revêtement, chape,
isolant, structure, plafond), avec le même modèle de couche que les types de murs. Son épaisseur
est la somme des couches. Un projet neuf reçoit la bibliothèque de son pays
(`data/floortypes/fr.json` : dalle béton, poutrelles et hourdis, solivage bois, chapes et
revêtements courants).

## floortype.list

- En bref : entrée `{doc}` ; sortie `{types: [{floortype_id, name, name_key?, thickness, layers, slabs}]}` ; `slabs` = nombre de planchers du type
- Story : S04.1

## floortype.create

- En bref : entrée `{doc, name, layers: [{material_id, thickness, function, load_bearing}…]}` ; sortie `{floortype_id, thickness}` ; inverse : `floortype.delete`
- Erreurs : `doc_not_found`, `invalid_input`, `material_not_found`
- Story : S04.1

## floortype.delete

- En bref : entrée `{doc, floortype_id}` ; sortie `{}` ; inverse : `floortype.create`
- Erreurs : `doc_not_found`, `floortype_not_found`, `floortype_in_use`
- Story : S04.1

# Domaine rules : Règles

Référentiel de règles sourcées : aucune valeur réglementaire n'est écrite dans le code (INV-7).
Une règle a un identifiant `pays.domaine.nom` (`fr.surface.habitable`), un résumé reformulé par
langue et des versions datées (`valid_from` inclus, `valid_until` exclu), chacune avec ses
paramètres, sa source (texte, article, version, lien) et son statut : `verified` (date et nom de la
personne qui l'a vérifiée sur le texte officiel) ou `unverified`. Tout résultat calculé avec une
règle non vérifiée porte l'avertissement `rule_unverified`. Une règle absente pour un pays ou une
date n'a jamais de valeur par défaut (`rule_missing_for_country`). Les règles sont rangées en packs
par juridiction (S23.1) : un dossier `data/rules/<juridiction>/` avec un manifeste `pack.json`
(validé par `data/rules/pack.schema.json` : juridiction ISO 3166-1 alpha-2 ou ISO 3166-2, parent
éventuel, version, date de publication, langues, domaines) et un fichier `<domaine>.json` par
domaine (validé par `data/rules/schema.json`, voir `data/rules/README.md`). Chaque règle porte au
moins un cas de test, exécuté à chaque chargement. Une région hérite des règles de son parent (par
défaut son pays) et les surcharge à identifiant égal ; la juridiction se résout d'abord, la date
ensuite. Les sorties portent `jurisdiction`, le pack qui a servi la règle. Une règle de l'art (usage de la profession, non obligatoire) porte
`nature: "practice"` ; par défaut `regulation`. Date de référence : le jour même.

## rules.list

- En bref : entrée `{country?, jurisdiction?, domain?, status?}` ; sortie `{rules: [{id, country, jurisdiction, domain, status, verified_on?}]}` ; statut de la version en vigueur aujourd'hui ; une règle surchargée par une région est listée une fois par pack
- Story : S18.1, S23.1

## rules.get

- En bref : entrée `{id, jurisdiction?, date?: "AAAA-MM-JJ"}` ; `jurisdiction` par défaut : le pays du préfixe de l'identifiant ; sortie `{rule: {id, country, jurisdiction, domain, valid_from, valid_until?, parameters, source, status, verified_on?, verified_by?}, warnings}`
- Erreurs : `rule_not_found`, `rule_missing_for_country` (aucune version à cette date), `invalid_input` (date ou juridiction mal formée)
- Story : S18.1, S23.1

## rules.check

- En bref : entrée `{doc, domains?}` ; évalue les contrôles des règles du pays du projet ; sortie `{findings: [{rule_id, jurisdiction, severity, message_key, object_ids, values: {property, value, limit, unit?}}], warnings, evaluated: [{rule_id, status, objects}], not_evaluated: [{rule_id, status, checked_by?}], out_of_profile: [{rule_id, status, profiles, note_key?}]}`
- Ce qui a été vérifié : `evaluated` liste les règles comparées au projet et le nombre d'objets comparés (`objects: 0` : rien à comparer) ; `not_evaluated` liste les règles en vigueur du profil qui n'ont pas de contrôle ici, avec la commande qui les contrôle à part s'il y en a une (`checked_by`). Avertissement `{code: "nothing_evaluated"}` quand aucun objet n'a été comparé à aucune règle : un `findings` vide ne veut alors rien dire
- Hors profil : `out_of_profile` liste les règles en vigueur que le profil du projet écarte, avec les profils qu'elles visent ; `note_key` nomme le texte qui dit ce que ce profil laisse sans contrôle (`rental` : l'escalier d'une maison neuve construite pour être louée)
- Règles françaises évaluées : `fr.stairs.new_dwelling` (largeur entre limons, hauteur de marche, giron ; profil `new_sale`, hors parties communes d'un projet divisé), `fr.safety.window_guard` (fenêtre d'étage à allège basse qui donne sur le vide sans protection), `fr.safety.guardrail_height` (garde-corps d'étage, rampes et clôtures exclues), `fr.decence.main_room` (profil `rental`, mesures de `decency.check`, un écart par logement). Un garde-corps trop bas est une erreur, comme dans `railing.check` ; une fenêtre basse donne un avertissement, car sa protection peut exister sans être dessinée
- Fenêtre protégée : sur toute sa largeur, un garde-corps d'au moins la hauteur de la règle, à la fenêtre même (200 mm au plus de la face du mur, tolérance de dessin) ou au bord d'un plancher continu devant elle (balcon, terrasse). Un garde-corps au-delà du vide, trop bas ou trop court ne compte pas
- État projeté : un objet démoli n'est pas contrôlé. Juridiction : celle du profil pays, région comprise
- Profil réglementaire (S18.9) : règles lues à la date de référence du projet (`project.regulatory.set`), seulement celles du profil du projet ; sans profil, toutes les règles et l'avertissement `{code: "profile_missing"}` (sans `rule_id`) en tête de `warnings`
- Sévérités : `error`, `warning`, `info`, `advice` (conseil sans valeur réglementaire, seule sévérité du pack sans pays). Projet sans pays (juridiction `ZZ`, `none`) : avertissement `{code: "no_regulatory_check"}` dans `warnings` (S23.3)
- Story : S18.1, S18.9, S23.1, S23.3

## rules.explain

- En bref : entrée `{id, jurisdiction?, language?}` ; sortie `{id, jurisdiction, summary, language, parameters, source: {text, article, version, url?}, verified_on?, status, warnings}` ; sans traduction, résumé dans la langue du pays et avertissement `translation_missing`
- Story : S18.1, S23.1

## rules.packs.list

- En bref : entrée `{}` ; sortie `{packs: [{jurisdiction, alias?, parent?, version, published_on, languages, domains, rules, verified}]}` ; packs embarqués et chargés à chaud, triés par juridiction ; `verified` : règles dont la version en vigueur aujourd'hui est vérifiée
- Pack sans pays (S23.3) : juridiction `ZZ`, `alias: "none"` ; `none` est accepté partout où une juridiction est demandée (`rules.list`, `rules.get`, `rules.explain`, `project.set_locale`)
- Story : S23.1, S23.3

## rules.packs.load

- En bref : entrée `{path}` (dossier du pack, nommé d'après sa juridiction en minuscules) ; lit `pack.json` puis un `<domaine>.json` par domaine déclaré, valide, exécute les cas de test et sert les règles sans redémarrer ; sortie `{jurisdiction, rules}`
- Erreurs : `invalid_pack` (paramètres `file`, `pointer` : chemin JSON de l'erreur dans ce fichier, `detail`), `pack_conflict` (juridiction déjà chargée, jamais de choix implicite), `file_not_found`, `io_error`
- Annulation : aucune ; le pack vit dans la session, hors historique du projet, et disparaît à sa fermeture
- Story : S23.1

# Domaine ceiling : Plafonds

Plafond d'une pièce : un ou plusieurs pans inclinés. Un pan part d'une ligne basse (deux points)
à une hauteur basse et monte du côté **gauche** de la ligne (du premier vers le second point),
avec une pente en degrés ou une hauteur haute atteinte à une distance donnée de la ligne basse.
En chaque point, la hauteur est celle du pan le plus bas, plafonnée par `max_height` (partie
plate). Sans plafond, la pièce a un plafond plat à la hauteur sous plafond du niveau. Le seuil des
surfaces (1,80 m en France) vient du référentiel : règle `<pays>.surface.habitable`, paramètre
`min_height`, à la date de dernière modification du projet ; la vue plan trace la ligne de ce
seuil (pointillés) dans les pièces à plafond incliné.

## ceiling.set

- En bref : entrée `{doc, room_id, planes: [{low_line: [[x, y], [x, y]], low_height, slope_deg? | high_height? + high_line_offset?}], max_height?}` ; `planes` vide : plafond plat ; sortie `{room_id, min_height, max_height}` ; inverse : `room.restore`
- Erreurs : `doc_not_found`, `room_not_found`, `invalid_input` (hauteur négative, pente hors de 0 à 89°, ligne basse de longueur nulle, ni pente ni hauteur haute)
- Story : S04.4

## ceiling.height_at

- En bref : entrée `{doc, room_id, point: [x, y]}` ; sortie `{height}` en mm
- Erreurs : `doc_not_found`, `room_not_found`, `point_outside_room`
- Story : S04.4

## ceiling.below

- En bref : entrée `{doc, room_id, threshold?}` ; partie de la pièce dont la hauteur est sous le seuil (par défaut celui du référentiel) ; sortie `{room_id, threshold, rule_id?, polygon, area, warnings}` ; `polygon` = anneaux remplis pair-impair, `area` en mm² ; sert aux surfaces habitable et Carrez (S05.2, S05.6)
- Erreurs : `doc_not_found`, `room_not_found`, `rule_missing_for_country`, `invalid_input`
- Story : S04.4

## ceiling.check

- En bref : entrée `{doc, level_id?}` ; sortie `{issues: [{kind, value, limit, object_ids, room_id, level_id}]}` ; `opening_cut` : le plafond de la pièce `room_id`, ou son faux plafond, passe à `limit` mm devant l'ouverture (`object_ids`), dont le haut est à `value` mm, la plus petite hauteur qui la dégage ; `above_roof` : le plafond de la pièce monte à `value` mm là où le dessous du toit (`object_ids`), rangé dans ce niveau ou un autre, n'est qu'à `limit` mm, lucarnes à part ; repris par `checks.run`
- Le plafond n'est jamais déplacé : c'est à l'utilisateur de le monter ou de baisser l'ouverture. En 3D, un plafond en pente s'arrête de lui-même au bord des lucarnes et des fenêtres de toit
- Une lucarne ou une fenêtre de toit compte même si son toit est rangé dans un autre niveau, sauf si les pièces d'un étage l'en séparent. Au-dessus de la partie plate, elle est signalée quand elle perce la partie en pente ; une fenêtre de toit aussi, dès que la pièce a une partie en pente et que la partie plate la cache, même en entier ; au-dessus d'un plafond tout plat, ni l'une ni l'autre ne l'est
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.4

# Domaine dropceiling : Faux plafonds

Un faux plafond (S04.6) couvre une pièce (`room_id` : son contour suit la pièce tant qu'elle
existe) ou un contour libre (`level_id` + `points`), à `height` mm au-dessus du plancher fini ;
cette hauteur devient la hauteur sous plafond de la zone couverte (`ceiling.height_at`,
`ceiling.below`, surfaces). Sous-face en `type_id` (matériau, défaut `plasterboard`), épaisseur
`thickness` (défaut 50 mm). Le faux plafond, épaisseur comprise, doit rester sous le plafond
porteur le plus bas au-dessus de son contour (plafond de la pièce, rampants compris, sinon
hauteur sous plafond du niveau) : sinon `above_structural_ceiling`. Plan : contour en trait
interrompu ; coupe et 3D : volume de son épaisseur ; métrés : catégorie `drop_ceiling` en m².

## dropceiling.create

- En bref : entrée `{doc, room_id?, level_id?, points?, height, thickness?, type_id?, insulation?, ceiling_id?}` (`room_id`, ou `level_id` et `points`) ; `insulation` : laine minérale posée dessus, 0 à 1000 mm (#696), qui doit tenir sous le plafond porteur ; sortie `{ceiling_id}` ; inverse : `dropceiling.delete`
- Erreurs : `doc_not_found`, `room_not_found`, `level_not_found`, `above_structural_ceiling`, `invalid_input` (cotes ≤ 0, contour de moins de 3 points ou d'aire nulle, matériau inconnu, `room_id` et `points` ensemble ou aucun)
- Story : S04.6

## dropceiling.update

- En bref : entrée `{doc, ceiling_id, height?, thickness?, type_id?, insulation?, points?}` ; `points` remplace le contour et détache le faux plafond de sa pièce ; mêmes contrôles ; sortie `{ceiling_id}` ; inverse : `dropceiling.restore`
- Story : S04.6

## dropceiling.delete

- En bref : entrée `{doc, ceiling_id}` ; sortie `{}` ; inverse : `dropceiling.restore` au même rang
- Story : S04.6

## dropceiling.restore

- En bref : entrée `{doc, level_id, index?, ceiling}` (faux plafond complet) ; sert d'annulation ; sortie `{}`
- Story : S04.6

## dropceiling.list

- En bref : entrée `{doc, level_id?}` ; sortie `{ceilings: [{ceiling_id, level_id, room_id?, polygon, height, thickness, type_id, insulation, area_m2, structural_height}]}` ; `structural_height` = plafond porteur le plus bas au-dessus du contour
- Story : S04.6

# Domaine boxing : Coffrages

Un coffrage (S04.6) file une section `{width, height}` le long d'un tracé (`points`, au moins deux
points, sinon `invalid_path`), sous le plafond porteur : `against: "wall"` le loge dans l'angle
du mur et du plafond, à gauche du tracé (tracé sur la face du mur ; deux faces vues : dessous et
côté) ; `against: "ceiling"` le centre sous le plafond (retombée ; trois faces vues). Son haut
est au plafond porteur le plus bas le long du tracé. Plan : emprise en trait interrompu ; coupe
et 3D : volume ; métrés : `boxing` en ml et `boxing_face` en m² (longueur × faces vues).

## boxing.create

- En bref : entrée `{doc, level_id, points, section: {width, height}, against: "wall" | "ceiling", boxing_id?}` ; sortie `{boxing_id}` ; inverse : `boxing.delete`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_path`, `invalid_input` (section ≤ 0)
- Story : S04.6

## boxing.update

- En bref : entrée `{doc, boxing_id, points?, section?, against?}` ; sortie `{boxing_id}` ; inverse : `boxing.restore`
- Story : S04.6

## boxing.delete

- En bref : entrée `{doc, boxing_id}` ; sortie `{}` ; inverse : `boxing.restore` au même rang
- Story : S04.6

## boxing.restore

- En bref : entrée `{doc, level_id, index?, boxing}` (coffrage complet) ; sert d'annulation ; sortie `{}`
- Story : S04.6

## boxing.list

- En bref : entrée `{doc, level_id?}` ; sortie `{boxings: [{boxing_id, level_id, points, width, height, against, length_m, face_area_m2, z, outline}]}` ; `z` = `[bas, haut]` au-dessus du plancher fini, `outline` = un rectangle par segment
- Story : S04.6

# Domaine surface : Surfaces

Surfaces au sol et habitable des pièces, calculées à la lecture (rien n'est rangé). La surface au
sol est l'aire du contour de la pièce, mesuré au nu intérieur des murs et cloisons. La surface
habitable suit la règle `<pays>.surface.habitable` du référentiel, à la date de dernière
modification du projet : usages et niveaux exclus en entier, puis ouvrages déduits, puis parties
de hauteur sous le seuil. Les surfaces sont en mm² ; l'arrondi au centième de m² se fait à
l'affichage, sur le total exact.

## surface.report

- En bref : entrée `{doc, level_id?, phase?: "existing"|"projected"}` (défaut `projected`) ; sortie `{rule?: {id, country, verified}, phase, levels: [{level_id, name, rooms: [{room_id, name, floor_mm2, habitable_mm2?, exclusions: [{reason_key, category?, area_mm2}], height_assumed?, not_closed?}], totals: {floor_mm2, habitable_mm2?}}], totals, warnings: [{code, rule_id?, room_id?}]}`
- Usages exclus (catégories de la règle) : `garage` (`garages`), `cellar` (`cellars`), `attic` (`unfinished_attics`, combles non aménagés), `veranda` (`verandas`) ; niveaux de type cave (`cellars`) et sous-sol (`basements`) : `reason.excluded_use`, `reason.excluded_level`.
- Ouvrages déduits si la règle les liste : trémies d'escalier et emprises des escaliers (`steps_and_stairwells`, `reason.stairs`), gaines et conduits (`ducts`, `reason.ducts`) ; une trémie de vide n'a pas de plancher et se déduit toujours (`reason.slab_opening`).
- Hauteur : sans plafond défini, hauteur sous plafond du niveau, avec `height_assumed` ; partie sous le seuil `min_height` : `reason.height_below_min`.
- `warnings` : `rule_unverified` (avec `rule_id`), `rule_missing_for_country` (surfaces au sol seules, sans `habitable_mm2`), `height_assumed` et `room_not_closed` (avec `room_id`) ; une pièce non fermée reste listée, hors des totaux.
- `phase` : pièces recalculées avec les murs de la phase (S16.1) ; un mur démoli disparaît en `projected`.
- `method` (S23.4) : méthode du pack de la juridiction du projet (`fr.habitable` par défaut en France, `fr.carrez`, `fr.plancher`) ; la sortie rappelle `method: {id, label_key, reference}` pour l'en-tête des tableaux ; `habitable_mm2` est alors la surface selon cette méthode. Chaque méthode est une règle du domaine `surface` décrite par ses paramètres (`min_height`, `deductions`, `excluded`), déclarée dans le manifeste du pack (`surface_methods`) : aucun code propre au pays. Un pack sans méthode : surface habitable, sans `method`.
- Erreurs : `doc_not_found`, `level_not_found`, `unknown_method` (méthode absente du pack)
- Story : S05.2, S23.4

## surface.methods.list

- En bref : entrée `{doc}` ; sortie `{methods: [{id, label_key, reference, default}]}` : méthodes du pack de la juridiction du projet (celles du parent pour une région qui n'en déclare pas) ; lecture seule
- Story : S23.4

# Domaine decency : Décence et habitabilité

Contrôle du logement décent, pièce principale par pièce principale, avec la règle de décence du
pays du projet (référentiel, INV-7) et, s'il y en a, la règle plus stricte d'un pack régional.

## decency.check

- En bref : entrée `{doc, lot_id?, phase?: "projected"|"existing"}` ; sortie `{rule_ids, sources: [{rule_id, jurisdiction, verified}], thresholds?: {min_area, min_ceiling_height, min_volume}, dwellings: [{lot_id?, number?, ok, main_room_id?, rooms: [{room_id, name, ok, criteria: [{key, unit, measured, threshold, ok}]}]}], warnings: [{code, rule_id?, room_id?, name?}]}`
- Logements : un par lot d'habitation (`dwelling`), ou le projet entier s'il n'est pas divisé ; avec `lot_id`, ce lot seul. Pièces principales possibles : séjour, salle à manger, chambre, bureau et pièces sans usage ; les pièces non fermées sont ignorées et signalées.
- Critères (`area` en m², `ceiling_height` en mm, `volume` en m³) mesurés sur la partie habitable de la pièce : surface habitable de `surface.report` ; plus basse hauteur sous plafond de la partie à au moins la hauteur minimale de la surface habitable ; volume intégré sous le plafond (rampants compris, pas surface × hauteur maximale). Pièce conforme : surface et hauteur atteintes, ou volume atteint. Seuils compris (marge de 0,001 m² ou m³ et 0,01 mm pour l'arrondi des contours de pièces), les trois critères sur une même pièce. Logement conforme : une pièce principale conforme au moins (`main_room_id`, la plus grande).
- Règle locale (REQ-03) : pour chaque seuil, la valeur la plus stricte des packs de la juridiction du projet et de ses parents (`sources`).
- `warnings` : `rule_unverified` (décence ou surface habitable), `rule_missing_for_country` (sans règle : pas de logements), `profile_not_rental` (profil réglementaire autre que `rental`, ou absent ; résultats donnés quand même), `local_rules_to_check` (critère national seul, aucune règle locale dans les packs : règlement sanitaire départemental à vérifier), `individual_leases_not_covered` (colocation à baux individuels : critères propres, non contrôlés) ; par pièce principale possible : `height_assumed` (sans plafond défini, hauteur du niveau retenue : à mesurer sur place) et `room_not_closed` (pièce ignorée).
- Erreurs : `doc_not_found`, `lot_not_found`
- Story : S05.4

# Domaine lot : Lots

Un lot regroupe des pièces d'un ou de plusieurs niveaux (appartement en duplex, cave, parking,
parties communes) pour obtenir ses surfaces. Le rattachement est porté par la pièce (`lot_id`) :
une pièce n'est que dans un seul lot, et la rattacher à un autre lot la retire du premier. Quand
deux pièces fusionnent, la pièce disparue emporte son rattachement, la pièce conservée garde le
sien ; annuler la fusion rend à chacune son lot. Natures : `dwelling` (logement), `professional`
(local professionnel), `cellar` (cave), `garage`, `parking` (stationnement), `annex` (annexe),
`common_part` (partie commune), libellés `lot-kind-*`. Vue fournie « Lots » (style `lots`) : chaque
pièce teintée de la couleur de son lot, la sienne ou celle de la palette selon son rang ; les
pièces sans lot gardent le fond standard. Le numéro de lot est un vocabulaire de copropriété,
aucun calcul réglementaire ici (surface Carrez : S05.6).

## lot.create

- En bref : entrée `{doc, number, name?, kind, color?: "#rrggbb", lot_id?}` ; sortie `{lot_id}` ; inverse : `lot.restore`
- `number` est nettoyé des espaces et doit être unique dans le projet ; `lot_id` impose l'identifiant (rejeu).
- Erreurs : `doc_not_found`, `lot_number_taken`, `invalid_input` (numéro vide, nature inconnue, couleur mal formée)
- Story : S05.5

## lot.update

- En bref : entrée `{doc, lot_id, number?, name?, kind?, color?}` ; sortie `{lot_id}` ; inverse : `lot.restore`
- `name: ""` retire le nom.
- Erreurs : `doc_not_found`, `lot_not_found`, `lot_number_taken`, `invalid_input`
- Story : S05.5

## lot.delete

- En bref : entrée `{doc, lot_id}` ; ses pièces restent, sans lot ; sortie `{}` ; inverse : `lot.restore` (le lot et ses rattachements reviennent)
- Story : S05.5

## lot.assign_rooms

- En bref : entrée `{doc, lot_id, room_ids}` ; sortie `{assigned, moved_from}` : pièces rattachées et lots dont des pièces ont été retirées ; inverse : `lot.restore`
- Les pièces peuvent être de niveaux différents ; une pièce inconnue refuse tout l'appel (`room_not_found`, chemin `/room_ids/<i>`).
- Story : S05.5

## lot.restore

- En bref : entrée `{doc, lots, rooms: {room_id: lot_id|null}}` ; remet la liste des lots et le lot des pièces désignées ; sert d'annulation ; sortie `{}` ; inverse : `lot.restore`
- Story : S05.5

## lot.report

- En bref : entrée `{doc, lot_ids?}` ; sortie `{lots: [{lot_id, number, name?, kind, color, levels: [{level_id, level_name, rooms: [{room_id, name, floor_mm2, habitable_mm2?, not_closed?}], floor_mm2, habitable_mm2?}], floor_mm2, habitable_mm2?}], unassigned_rooms: [{room_id, level_id, name}]}`
- Surfaces de `surface.report` en état projeté, sans autre calcul : `habitable_mm2` absente sans règle de surface habitable pour le pays ; une pièce non fermée reste listée, hors des totaux.
- Erreurs : `doc_not_found`, `lot_not_found` (identifiant de `lot_ids` inconnu)
- Story : S05.5

# Domaine weighting : Pondération des surfaces

Coefficients de pondération d'une division en lots : un par usage de pièce, un de situation par
lot (étage, orientation, vue). Valeurs indicatives fournies (`data/lots/weighting.json`) sans
caractère normatif ; le géomètre valide la répartition.

## weighting.set

- En bref : entrée `{doc, room_types?: {usage: coef|null}, lots?: {lot_id: coef|null}}` ; sortie `{weighting: {room_types, lots}}` (coefficients en vigueur : chaque usage fourni ou saisi, chaque lot du projet)
- `null` remet la valeur fournie (usage) ou 1 (lot). Un usage sans valeur, ou une pièce sans usage, compte pour 1. Coefficient accepté : de 0 à 100.
- Erreurs : `doc_not_found`, `invalid_coefficient` (chemin `/room_types/<usage>` ou `/lots/<id>`), `lot_not_found`
- Annulation : `weighting.restore` avec la pondération précédente.
- Story : S05.8

## weighting.restore

- En bref : entrée `{doc, weighting}` ; remet la pondération du projet (annulation de `weighting.set`).
- Erreurs : `doc_not_found`, `invalid_coefficient` (mêmes bornes que `weighting.set`, chemin sous `/weighting`)
- Story : S05.8

# Domaine shares : Tantièmes

Répartition d'une base (1000, 10000…) entre les lots au prorata de leur surface pondérée, pour
préparer l'état descriptif de division.

## shares.compute

- En bref : entrée `{doc, base}` ; sortie `{lots: [{lot_id, number, name?, rooms: [{room_id, name, usage?, floor_mm2, coefficient, weighted_mm2}], floor_mm2, rooms_weighted_mm2, coefficient, weighted_mm2, shares}], base, total, warnings: [{code, lot_id?, number?, room_id?, name?}]}`
- Surface pondérée d'un lot : somme, sur ses pièces fermées, de la surface au sol (`surface.report`, état projeté) multipliée par le coefficient de l'usage, puis multipliée par le coefficient de situation du lot. Les parties communes ne reçoivent pas de tantièmes.
- Arrondi par la méthode des plus forts restes : la somme des tantièmes égale la base ; à reste égal, le plus petit identifiant de lot l'emporte.
- `total` : somme des tantièmes répartis. `warnings` : `room_not_closed` (pièce d'un lot non fermée, absente du calcul : les tantièmes sont faux tant qu'elle n'est pas refermée), `no_weighted_area` (surfaces pondérées toutes nulles : tantièmes à 0, `total` à 0).
- Erreurs : `doc_not_found`, `invalid_input` (base nulle), `empty_lot` (lot sans pièce fermée ; paramètres `lot_id`, `number`), `invalid_coefficient` (coefficient enregistré hors bornes)
- Story : S05.8

## shares.export

- En bref : entrée `{doc, path, format: "xlsx"|"ods"|"csv", base, locale?}` ; sortie `{path, rows, warnings}` (avertissements de `shares.compute`)
- Une feuille, une ligne par lot : numéro, nom, surface au sol, surface pondérée des pièces, coefficient de situation, surface pondérée (formule ARRONDI), tantièmes ; total des tantièmes en formule SOMME. CSV : mêmes colonnes, sans total. Sous le tableau, une note par pièce non fermée, donc non comptée.
- Erreurs : `doc_not_found`, `invalid_input`, `empty_lot`, `invalid_coefficient`, `no_weighted_area` (rien à répartir : aucun fichier écrit), `write_failed`
- Story : S05.8
# Domaine carrez : Surface privative (loi Carrez)

Surface privative des lots de copropriété, pièce par pièce, avec la règle `<pays>.surface.carrez`
du référentiel, et attestation PDF par lot.

## carrez.report

- En bref : entrée `{doc, lot_ids?, phase?: "projected"|"existing"}` ; sortie `{rule: {id, verified}, phase, lots: [{lot_id, number, name?, kind, concerned, reason_key?, measured_mm2, total_mm2, total_m2, rooms: [{room_id, name, level_id, level_name, floor_mm2, area_mm2, area_m2, included, reason_key?, deductions: [{reason_key, area_mm2}]}]}], warnings: [{code, rule_id?, room_id?}]}`
- Base : contour de la pièce au nu intérieur (S05.1) : murs, cloisons et embrasures de portes et fenêtres sont déjà hors du contour. Déductions de la règle : escaliers et trémies d'escalier (`reason.stairs`), gaines (`reason.ducts`), trémies de vide ; puis parties de hauteur sous `min_height` (`reason.height_below_min`).
- Exclusions : pièce d'usage exclu par la règle (cave, garage : `reason.carrez.excluded_use`), pièce non fermée (`reason.carrez.not_closed`), lot sous `min_lot_area` (`reason.carrez.small_lot`, total 0, `measured_mm2` garde la somme), lot ni logement ni local professionnel (`concerned: false`, `reason.carrez.not_concerned`).
- `total_m2` et `area_m2` : arrondis au centième de m².
- `warnings` : `rule_unverified`, `height_assumed` (pièce sans plafond : hauteur du niveau), `room_not_closed`.
- Erreurs : `doc_not_found`, `lot_not_found`, `rule_missing_for_country`
- Story : S05.6

## carrez.certificate

- En bref : entrée `{doc, lot_id, surveyor: {name, company?}, survey_date: "AAAA-MM-JJ", output_path, phase?}` ; sortie `{path, pages, bytes, total_m2}`
- PDF/A-2b A4 : projet, adresse du chantier, lot, règle et texte source, tableau des pièces (au sol, comptée, motif), total, date du mesurage et mesureur, mention de méthode (surfaces tirées du modèle, à confirmer par un mesurage sur place), ligne de signature. Texte en traits doublé du texte sélectionnable.
- Refusée tant que la règle de surface privative n'est pas vérifiée (`rule_unverified`, paramètre `rule_id`).
- Erreurs : `doc_not_found`, `lot_not_found`, `lot_not_concerned`, `rule_missing_for_country`, `rule_unverified`, `invalid_input` (date, mesureur vide), `io_error`
- Story : S05.6

# Domaine planning_area : Surfaces d'urbanisme

Surface de plancher et emprise au sol des formulaires de déclaration préalable et de permis,
calculées à la lecture. Existant = état des lieux (démolis compris, sans le neuf) ; total = état
projeté ; créé et supprimé = parties gagnées et perdues entre les deux, niveau par niveau.

## planning_area.report

- En bref : entrée `{doc}` ; sortie `{rule_ids, floor_area?: {existing, created, removed, total}, footprint?: {existing, created, removed, total}, deductions: [{reason_key, category?, area_mm2, level_id, state: "existing"|"projected"}], by_use?: [{usage?, floor_area_mm2}], warnings: [{code, rule_id?}]}` (mm²)
- Surface de plancher (règle `<pays>.surface.floor_area`) : au nu intérieur des façades, cloisons et murs intérieurs compris ; une façade est un mur qui touche le bord de l'emprise du niveau, baies bouchées. Déductions si la règle les liste : trémies d'escalier (`stair_and_lift_voids`, `reason.stair_voids`), hauteur sous le seuil, seuil compris selon `threshold_inclusive` (`low_height`, `reason.height_below_min`), garages (`parking`, `reason.parking`) ; une trémie de vide n'a pas de plancher (`reason.slab_opening`).
- Emprise au sol (règle `<pays>.surface.footprint`) : union, sur les niveaux, des murs et des pièces fermées (projection verticale) ; débords et saillies pas encore modélisés.
- `by_use` : surface de plancher après travaux par usage des pièces, quand au moins un usage est renseigné ; murs intérieurs et pièces sans usage : sans `usage`.
- `warnings` : `rule_unverified` et `rule_missing_for_country` (avec l'identifiant de la règle) ; sans règle, la surface correspondante est absente.
- Story : S05.7

# Domaine site : Terrain

Terrain du projet (S20.1) : une parcelle au plus, la direction du nord et les altitudes NGF du
terrain naturel et du niveau 0 de la maison. La parcelle est un contour fermé et simple dans le
repère du plan, dessiné (`points`) ou saisi par cotes (`legs`). Saisie par cotes : départ à
`origin` (`[0, 0]` par défaut), cap initial selon l'axe +X du plan ; chaque côté tourne d'abord à
gauche de `angle_deg` degrés (angle de déviation, négatif vers la droite), puis avance de
`length_mm` ; tous les côtés sont donnés et le dernier doit revenir au départ à 10 mm près
(sinon `parcel_not_closed`, avec l'écart `gap_mm`). Nord : degrés dans le sens horaire depuis le
haut de la feuille (axe +Y du plan), ramenés dans `[0, 360)`. Altitudes saisies en mètres NGF,
enregistrées en millimètres arrondis au millimètre. En plan, la parcelle est tracée au
rez-de-chaussée et, quand le nord est réglé, chaque niveau montre une flèche nord avec la lettre
N, à droite du dessin. Toutes les commandes `site.*` s'annulent par `site.restore`.

## site.parcel.set

- En bref : entrée `{doc, points?: [[x, y]…], legs?: [{length_mm, angle_deg}], origin?, parcel_id?}` ; sortie `{parcel_id, area_mm2, perimeter_mm}` ; inverse : `site.restore`
- Exactement un de `points` ou `legs` (`invalid_input` sinon) ; `origin` seulement avec `legs`. Le premier point n'est pas à répéter (répété, il est retiré). Une parcelle existante est remplacée, avec un nouvel identifiant. Contour de moins de trois sommets, d'aire nulle ou qui se recoupe : `invalid_polygon`.
- Story : S20.1

## site.parcel.update

- En bref : entrée `{doc, vertex_index, point: [x, y]}` ; sortie `{area_mm2}` ; inverse : `site.restore`
- Sommet posé sur un voisin ou contour qui se recoupe : `invalid_polygon` ; projet sans parcelle : `parcel_not_found`.
- Story : S20.1

## site.set_north

- En bref : entrée `{doc, angle_deg}` (-360 à 360) ; sortie `{angle_deg}` dans `[0, 360)` ; inverse : `site.restore`
- Story : S20.1

## site.set_location

- En bref : entrée `{doc, lat, lon, timezone?}` ; sortie `{lat, lon, timezone}` ; inverse : `site.restore`
- Position arrondie au millionième de degré. Fuseau IANA ; absent : déduit du lieu pour la France métropolitaine et l'outre-mer, sinon fuseau théorique de la longitude (`Etc/GMT±n`, sans heure d'été) : donner le fuseau réel hors de France. Latitude hors de -90 à 90, longitude hors de -180 à 180 ou fuseau inconnu : `invalid_location`. Le nord du projet ne change pas.
- Story : S06.8

## site.set_altitude

- En bref : entrée `{doc, ground_ngf_m?: m|null, level0_ngf_m?: m|null}` ; sortie `{ground_ngf_m, level0_ngf_m}` ; inverse : `site.restore`
- Valeur absente : inchangée ; `null` : effacée ; au moins une des deux ; de -500 à 9000 m.
- Story : S20.1

## site.restore

- En bref : inverse commun des commandes `site.*` : remet le terrain complet
- Story : S20.1

## site.get

- En bref : entrée `{doc}` ; sortie `{parcel: {id, polygon, area_mm2, perimeter_mm, area_m2, perimeter_m}|null, north_deg, ground_ngf_m, level0_ngf_m}` ; lecture seule
- `area_m2` et `perimeter_m` arrondis à 0,01 (affichage, REQ-04).
- `parcel.source` : provenance d'une parcelle importée du cadastre (référence, millésime, contenance), absente pour un contour saisi à la main (S24.15, panneau Terrain).
- `timezone_manual` : le fuseau diffère de celui déduit du lieu ; le panneau Terrain le redonne à `site.set_location` quand seule la position change.
- Story : S20.1

## site.parcel.import_cadastre

- En bref : entrée `{doc, parcel_id, buildings?: bool}` (identifiant cadastral à 14 caractères donné par `cadastre.search`) ; sortie `{parcel_id, area_mm2, source, geo, buildings, north_deg}` ; inverse : `site.restore`
- Remplace la parcelle par son contour officiel du plan cadastral (service WFS de la Géoplateforme de l'IGN, données PCI Express sous Licence Ouverte Etalab 2.0). Coordonnées projetées en Lambert-93 (EPSG:2154 ; outre-mer : UTM, EPSG:5490, 2972, 2975, 4471), puis ramenées au repère du plan en mm autour d'une origine arrondie au mètre, enregistrée dans `site.geo` (gardée si le plan est déjà placé dans la même projection).
- `area_mm2` : surface du contour ; `source.contenance_m2` : contenance cadastrale (surface fiscale), qui peut en différer. `source` donne aussi la référence, le millésime (`vintage`, édition des données publiée par le service, `null` si illisible), la date d'import et la licence.
- `buildings: true` : emprises des bâtiments existants qui recouvrent la parcelle d'au moins 1 m², enregistrées comme contours de référence (`site.reference_buildings`, nature `hard` ou `light`) et tracées avec la parcelle ; sans l'option, les contours de référence précédents sont retirés.
- Nord : posé d'après la convergence des méridiens au centre de la parcelle si le nord du projet n'est pas encore réglé (`north_deg` de la sortie), inchangé sinon (`north_deg: null`). De même, la position du soleil (`site.set_location`) prend le centre de la parcelle si elle n'est pas encore réglée (S24.15).
- Service injoignable, délai dépassé ou réponse illisible : `cadastre_unreachable` (`service`), projet inchangé ; parcelle inconnue : `parcel_not_found`. Commande longue (tâche MCP).
- L'historique enregistre le résultat lu : annuler puis rétablir, ou rejouer l'historique, ne refait aucune requête.
- Story : S20.2

## site.feature.place

- En bref : entrée `{doc, kind, position?: [x, y], points?: [[x, y]…], props?: {rotation_deg?, size_mm?, label?}}` ; sortie `{feature_id}` ; inverse : `site.restore`
- `kind` : `access` (flèche dont la pointe est à `position`, orientée par `rotation_deg`), `parking` (rectangle de 2,5 × 5 m centré sur `position`, ou contour `points` de 3 sommets ou plus), `fence` (ligne brisée `points`), `tree` (cercle de `size_mm`, 4 m par défaut), raccordements `water`, `electricity`, `sewer`, `telecom`, `gas` (point de branchement `position`, ou tracé `points` depuis le réseau : symbole au premier point, sigle du réseau). Exactement un de `position` ou `points` (`invalid_input` sinon).
- Story : S20.3

## site.feature.delete

- En bref : entrée `{doc, feature_id}` ; sortie `{}` ; inverse : `site.restore` ; élément inconnu : `feature_not_found`
- Story : S20.3

# Domaine siteplan : Plan de masse

Plan de masse (S20.3) : vue de la parcelle avec le bâti projeté (emprise au sol après travaux,
murs et pièces fermées de tous les niveaux, en aplat), le bâti existant (emprise avant travaux
si elle diffère, bâtiments importés du cadastre, en tirets), les éléments du terrain, l'altitude
du terrain naturel et celle du niveau 0 (mètres NGF), la flèche nord (nord en haut tant qu'il
n'est pas réglé). Symboles et textes ont une taille fixe sur le papier (textes de 2,5 mm). Son
identifiant sert de vue : `view.render`, fenêtre de feuille (`viewport.add`) à son échelle.
Rangé dans le terrain : toutes les commandes s'annulent par `site.restore`. Sans parcelle :
`parcel_missing`.

## siteplan.create

- En bref : entrée `{doc, scale?, name?}` (1/200 par défaut, 1/500 proposé, toute échelle de 1 à 100 000) ; sortie `{view_id, scale}` ; inverse : `site.restore`
- Nom par défaut « Plan de masse », numéroté s'il est pris.
- Story : S20.3

## siteplan.delete

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `site.restore`
- Story : S20.3

## siteplan.setback_dims

- En bref : entrée `{doc, view_id}` ; sortie `{dimensions: [{facade, boundary, facing, distance_mm, from, to}]}` ; inverse : `site.restore`
- Une cote par limite (côté `boundary` de la parcelle) : plus courte distance entre ce côté et une arête (`facade`) de l'emprise du bâti projeté, au millimètre, du point `from` de la façade au point `to` de la limite. `facing` : orientation de la limite vue de la parcelle (`N`, `NE`… d'après le nord du projet). Les cotes sont recalculées à chaque rendu ; sans bâti, aucune.
- Story : S20.3

# Domaine sun : Ensoleillement

Soleil du projet (S06.8) : position calculée par l'algorithme public de la NOAA (d'après
J. Meeus), à moins de 0,5° de l'algorithme SPA du NREL, réfraction comprise, pour la position
réglée par `site.set_location`. Azimut compté depuis le nord géographique dans le sens horaire ;
sur le plan, le nord du projet (`site.set_north`) s'y ajoute. Sans position : `location_missing`.
Hors périmètre : masques lointains (relief, immeubles voisins), apports solaires.

## sun.set

- En bref : entrée `{doc, datetime}` ; sortie `{datetime, azimuth_deg, elevation_deg, plan_bearing_deg, warnings}` ; inverse : `site.restore`
- `datetime` : heure locale du fuseau du projet `AAAA-MM-JJTHH:MM[:SS]`, ou avec décalage (`…Z`, `…+02:00`) convertie en heure locale ; une heure sautée au passage à l'heure d'été est prise une heure plus tard. La vue 3D prend alors la lumière et les ombres du soleil à cet instant ; ombres longues comprises quand il est bas.
- Soleil sous l'horizon : avertissement `sun_below_horizon` et éclairage de nuit (ambiant seul, sans ombre).
- Story : S06.8

## sun.study

- En bref : entrée `{doc, date, from, to, step_min, camera?, dir, width_px?, height_px?}` ; sortie `{images: [{time, path, azimuth_deg, elevation_deg}]}` ; lecture seule, tâche longue
- Une image PNG par pas de `from` à `to` compris (heures locales `HH:MM`), vue par la caméra de la vue 3D `camera` (`3d` par défaut), 1280 × 720 pixels par défaut ; 200 images au plus. Fichiers `sun-AAAA-MM-JJ-HHMM.png` dans le dossier `dir`, qui doit exister (sinon `write_failed`). Le réglage de `sun.set` n'est pas modifié. Les images sont écrites une fois toutes calculées : une étude annulée n'en laisse aucune (S24.15).
- Story : S06.8

# Domaine cadastre : Cadastre

Recherche dans le plan cadastral ouvert français (S20.2), par des services publics sans clé
d'API : géocodage de la Base Adresse Nationale et parcelles du PCI Express, servis par la
Géoplateforme de l'IGN (Licence Ouverte Etalab 2.0). Les requêtes passent par l'hôte ; sans
réseau, `cadastre_unreachable`.

## cadastre.search

- En bref : entrée `{query: "adresse" | "identifiant cadastral" | {insee, section, number}}` ; sortie `{parcels: [{id, address, city, section, number, area_m2, distance_m?}]}` ; lecture seule
- Adresse : géocodée, puis jusqu'à 5 parcelles les plus proches du point trouvé, de la plus proche à la plus lointaine (`distance_m`), avec l'adresse trouvée. Identifiant cadastral à 14 caractères (espaces et minuscules tolérés) ou référence décomposée : la parcelle elle-même ; section complétée à 2 caractères, numéro à 4 chiffres.
- `area_m2` : contenance cadastrale. Aucune parcelle : `parcel_not_found` ; service injoignable : `cadastre_unreachable`.
- Story : S20.2

# Domaine slab_opening : Trémies

Trémie : vide percé dans les planchers d'un niveau (escalier, gaine, conduit, vide sur séjour).
Elle appartient au niveau et retire **toutes les couches de tous les planchers** qu'elle recouvre
(plancher du niveau et plancher de pièce superposés, ou planchers voisins) : `slab.list` donne
pour chaque plancher son `net_polygon`, contour moins les trémies. Le contour doit rester dans les
planchers visés (à 1 mm² près). Un garde-corps simple peut border certains côtés (le côté `i` va
du sommet `i` au sommet `i + 1`) ; sa hauteur vient du référentiel : règle
`<pays>.safety.guardrail_height`, paramètre `min_height`, à la date de dernière modification du
projet. En vue plan : contour et croix de vide sur le niveau, garde-corps en trait épais, contour
en pointillé sur le niveau juste en dessous.

## slab_opening.create

- En bref : entrée `{doc, slab_id | level_id, polygon: [[x, y]…], usage: "stairs"|"shaft"|"flue"|"void", guard?: {sides: [index]}, opening_id?}` ; sortie `{opening_id, area_mm2, guard_height?, warnings}` ; `warnings` porte `rule_unverified` si la hauteur vient d'une règle non vérifiée ; inverse : `slab_opening.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `slab_not_found`, `opening_outside_slab` (surface hors plancher en `area_mm2`), `invalid_polygon` (contour qui se recoupe), `invalid_input` (côté inexistant, `slab_id` et `level_id` ensemble ou absents), `rule_missing_for_country`
- Story : S04.2

## slab_opening.update

- En bref : entrée `{doc, opening_id, polygon?, usage?, guard?}` ; `guard: {sides: []}` retire le garde-corps ; un contour modifié doit rester dans les planchers du niveau ; sortie `{opening_id, warnings}` ; inverse : `slab_opening.restore`
- Erreurs : `doc_not_found`, `opening_not_found`, `opening_outside_slab`, `invalid_polygon`, `invalid_input`, `rule_missing_for_country`
- Story : S04.2

## slab_opening.delete

- En bref : entrée `{doc, opening_id}` ; rebouche la trémie ; sortie `{}` ; inverse : `slab_opening.restore`
- Erreurs : `doc_not_found`, `opening_not_found`
- Story : S04.2

## slab_opening.restore

- En bref : entrée `{doc, level_id, openings}` ; remet les trémies d'un niveau telles quelles ; annulation commune des commandes de trémies
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.2

## slab_opening.list

- En bref : entrée `{doc, level_id?}` ; sortie `{openings: [{opening_id, level_id, polygon, usage, area_mm2, guard?, slab_ids}]}` ; `slab_ids` = planchers percés ; sert à la déduction des surfaces selon l'usage (S05.2)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.2

# Domaine railing : Garde-corps

Garde-corps (`guard`), rampe d'escalier (`handrail`) ou clôture (`fence`) le long d'un tracé
d'au moins deux points, enregistré sur son niveau. Seuls les paramètres sont gardés : poteaux
(aux sommets, et à entraxe égal quand `post_spacing_mm` est donné), barreaux et lisses sont
répartis à chaque lecture. Remplissage `balusters`, `rails` ou `panel` : un entraxe maximal
(`spacing`, nombre d'intervalles arrondi au-dessus, par travée entre poteaux) ou un nombre
imposé (`count`, à espacement égal sur tout le tracé), jamais les deux (`conflicting_infill`).
Le vide contrôlé est l'entraxe moins la section (`bar`, 20 mm par défaut). Attaché à un
escalier du même niveau (`host_id`), le pied suit la ligne de foulée de la volée et la main
courante reste parallèle à la pente. `railing.check` lit le référentiel : hauteur minimale
(`<pays>.safety.guardrail_height`, garde-corps seulement) et vides
(`<pays>.construction.guardrail_gaps` : petit gabarit pour les barreaux, écart de lisses en zone
basse quand l'édition en vigueur le prévoit) ; aucune valeur dans le code, et les clôtures ne
sont pas contrôlées. Métré : catégorie `railing` en ml, poteaux en unités.

## railing.create

- En bref : entrée `{doc, level_id, points, kind, height_mm, infill: {type, spacing?, count?, bar?}, post_spacing_mm?, host_id?, railing_id?}` ; sortie `{railing_id, layout}` (longueur, poteaux, remplissage, entraxe, vide, pied et main courante en 3D) ; inverse : `railing.delete`
- Erreurs : `doc_not_found`, `level_not_found`, `stair_not_found`, `invalid_path`, `conflicting_infill`, `invalid_input`
- Story : S03.8

## railing.check

- En bref : entrée `{doc, railing_id?}` ; sortie `{findings, warnings}` comme `rules.check` (`finding-below-min` pour la hauteur, `finding-above-max` pour un vide, avec l'id de la règle) ; `rule_unverified` pour chaque règle non vérifiée utilisée
- Story : S03.8

# Domaine stair : Escaliers

Escalier droit, quart tournant (gauche ou droite) ou demi-tour entre deux niveaux, enregistré sur
son niveau de départ. Seuls les paramètres sont gardés : hauteur à monter (différence des sols
finis sous le pied et sous l'arrivée), nombre de hauteurs, giron, tracé et contrôles sont
recalculés à chaque lecture et suivent les niveaux et les trémies. Sans nombre imposé, le nombre
de hauteurs est celui qui approche le plus la hauteur visée ; sans giron imposé, le giron est le
milieu de la plage de Blondel, réduit pour tenir dans `max_run` si besoin ; si aucune
combinaison ne tient (Blondel et hauteur maximale), l'escalier est créé au giron qui tient, avec
`stair_blondel_out_of_range`. Ligne de foulée à 50 cm du limon intérieur (au milieu pour un
escalier droit ou étroit) ; balancement : le giron est constant sur la ligne de foulée et
l'orientation des nez tourne progressivement autour du virage. Hauteur visée, plage de Blondel et
échappée viennent du référentiel (`<pays>.stairs.riser_height`, `.blondel`, `.headroom`), règles
de l'art (`nature: "practice"`), non réglementaires pour une maison individuelle.

## stair.create

- En bref : entrée `{doc, from_level_id, to_level_id, shape: "straight"|"quarter_left"|"quarter_right"|"half", origin: [x, y], direction_deg, width, risers?, going?, stringer?, max_run?, stair_id?}` ; `origin` = milieu de la première contremarche, `width` limons compris, `max_run` = reculement disponible ; sortie `{stair_id, rise, risers, riser_height, going, footprint, run, warnings}` ; inverse : `stair.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input` (niveau d'arrivée identique ou plus bas, dimensions nulles, virage qui ne tient pas dans les girons), `rule_missing_for_country`
- Story : S04.3

## stair.update

- En bref : entrée `{doc, stair_id, to_level_id?, shape?, origin?, direction_deg?, width?, risers?, going?, stringer?, max_run?, reset?: ["risers"|"going"|"max_run"]}` ; `reset` rend un paramètre automatique ; sortie comme `stair.create` ; inverse : `stair.restore`
- Erreurs : `doc_not_found`, `stair_not_found`, `level_not_found`, `invalid_input`, `rule_missing_for_country`
- Story : S04.3

## stair.delete

- En bref : entrée `{doc, stair_id}` ; sortie `{}` ; inverse : `stair.restore`
- Erreurs : `doc_not_found`, `stair_not_found`
- Story : S04.3

## stair.restore

- En bref : entrée `{doc, level_id, stairs}` ; remet les escaliers d'un niveau tels quels ; annulation commune des commandes d'escaliers
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.3

## stair.check

- En bref : entrée `{doc, stair_id}` ; sortie `{stair_id, checks: [{id, value?, min?, max?, rule_id?, status: "pass"|"fail"|"no_rule", code?}], opening_id?, warnings}` ; contrôles `riser_height`, `blondel` (2 h + g), `headroom` (échappée minimale le long de la ligne de foulée, verticalement depuis chaque nez de marche : sous une trémie du niveau d'arrivée jusqu'au plafond de ce niveau, ailleurs jusqu'à la sous-face de son plancher) et `opening` ; codes `stair_riser_too_high`, `stair_blondel_out_of_range`, `stair_headroom_too_low`, `stair_no_opening` ; `opening_id` = trémie traversée (lien escalier-trémie)
- Erreurs : `doc_not_found`, `stair_not_found`, `level_not_found`, `rule_missing_for_country`
- Story : S04.3

## stair.list

- En bref : entrée `{doc, level_id?}` ; sortie `{stairs: [{stair_id, from_level_id, stair, computed?, error?}]}` ; `computed` comme la sortie de `stair.create`, absent avec `error` si l'escalier ne se calcule plus (niveau d'arrivée supprimé)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.3

# Domaine structure : Outils du métier Structure

Aides des outils à la souris du métier Structure (S24.5) : reprise du contour d'une pièce fermée
(Maj+clic des outils Plancher, Trémie et Faux plafond). Le contrôle d'un escalier en aperçu passe par
`stair.create` et `stair.check` exécutés sur une copie du document, sans commande à part.

## structure.room_outline

- En bref : entrée `{doc, level_id, point: [x, y]}` ; sortie `{room_id, polygon: [[x, y]…]}`, anneau extérieur de la pièce fermée qui contient le point, tel que `room.list` le donne (face intérieure des murs et doublages), sans répéter le premier sommet ; lecture seule
- Erreurs : `doc_not_found`, `level_not_found`, `structure_no_room` (aucune pièce fermée ne contient le point)
- Story : S24.5

# Domaine elec : Électricité

Appareils électriques posés en plan (S08.1), un type par ligne de la légende française des
symboles (`kind`, dans l'ordre de la légende) : commandes `switch`, `double_switch`,
`two_way_switch`, `intermediate_switch` (permutateur), `pilot_light_switch` (à voyant),
`push_button`, `dimmer`, `shutter_control` (volet roulant) ; éclairage `ceiling_light`,
`wall_light`, `spotlight` (spot encastré / projecteur), `batten_light` (réglette),
`waterproof_light` ; prises et courant faible `socket` (bloc de prises multiples : `quantity`),
`switched_socket`, `waterproof_socket`, `rj45`, `tv_socket`, `usb_socket`, `cable_outlet` ;
circuits spécialisés `socket32a`, `hob`, `oven`, `washing_machine`, `dishwasher`, `dryer`,
`water_heater`, `heating_outlet` (chauffage), `ev_charger` ; distribution et sécurité
`distribution_board` (tableau), `communication_box`, `junction_box`, `ventilation` (VMC),
`smoke_detector`, `earth_electrode` (prise de terre) ; libellés `elec-kind-<type>`. Le catalogue
`data/elec/devices.json` donne la pose (murale ou au plafond) et la hauteur de pose par défaut,
valeur usuelle sans portée réglementaire (les contrôles de hauteur relèvent du référentiel de
règles, S08.4).

Accrochage d'un appareil mural (décision du 2026-12-12) : à moins de 200 mm d'une face de mur
(`SNAP_ATTACH_DISTANCE`), ou sur le mur imposé par `wall_id`, il se colle à la face au pied de la
perpendiculaire et regarde vers la pièce (`snap: "attached"`) ; de 200 à 500 mm
(`SNAP_SUGGEST_DISTANCE`), il reste libre à son point (prise de sol, îlot) et la sortie propose la
face la plus proche (`snap: "suggested"`, `suggested_wall_id`, `suggested_point` = pied de la ligne
d'attache) : `elec.update {wall_id: suggested_wall_id}` l'y accroche ; au-delà il reste libre
(`snap: "free"`), orienté par `rotation_deg`. Accroché, il suit son mur quand le mur bouge (même
distance depuis le départ du mur, même face) ; si le mur disparaît, il reste à sa dernière
position, libre.

Hauteur d'un appareil au plafond (décision du 2026-12-12) : celle du plafond de sa pièce à son
point (pente d'un plafond rampant de S04.4 comprise ; hors pièce ou plafond plat, la hauteur sous
plafond du niveau), moins sa `suspension` (luminaire suspendu, en mm). Elle se recalcule quand
l'appareil bouge et après toute commande qui change le plafond, la pièce ou le niveau (annulation
comprise) ; une `height` donnée pour un appareil au plafond est refusée.

Sa pièce se déduit de sa position à chaque lecture. Le plan le dessine avec le symbole de son type,
pris dans le jeu du pays du projet (`data/symbols/<jeu>/elec.json`, le jeu français `fr` à défaut),
dessiné par le projet ; un bloc de plusieurs postes (`quantity` > 1) est un seul symbole suivi de
« ×N ».

Liaisons de commande (S08.2) : une liaison relie une commande à un point qu'elle pilote. Les types
compatibles sont dans `data/elec/links.json` : commandes = interrupteur, double allumage, à voyant,
variateur, va-et-vient, permutateur, bouton-poussoir ; points commandés = points lumineux et prise
commandée ; une commande de volet ne pilote que la sortie de câble d'un volet, qui n'accepte
qu'elle. Le montage d'un point se déduit de ses commandes : boutons-poussoirs = télérupteur
(`impulse`, sans mélange avec d'autres commandes), deux va-et-vient ou plus (permutateurs compris) =
`two_way`, sinon `simple`. Les liaisons sont au niveau du projet (va-et-vient d'escalier entre deux
niveaux) ; le plan dessine un trait courbe de la commande vers chaque point quand les deux sont sur
le niveau affiché. Supprimer un appareil retire ses liaisons dans la même opération ; une liaison
dont un appareil n'existe plus (niveau supprimé) est ignorée.

Circuits et tableau (S08.3) : un tableau (`elec.panel.*`) est au niveau du projet, posé en un point
d'un niveau, avec son nombre de rangées et sa gaine technique (GTL). Il porte ses équipements
(différentiels, parafoudre, recharge de véhicule, contacteur, coffret de communication) et ses
circuits. Un circuit a un usage, une section, un calibre, un différentiel éventuel et les appareils
qu'il alimente ; ses numéros (`C1`, `C2`…) viennent d'un compteur du tableau et ne sont jamais
redonnés. Section, calibre et nombre de points maximal proposés viennent de la règle
`fr.electrical.circuits` du référentiel (édition 2002/A3 avant le 2025-09-01, série 2024 ensuite),
NON vérifiée (avertissement `rule_unverified`) ; sans valeur pour l'usage, il faut les donner. Seuls
les points d'utilisation comptent (points lumineux, prises, sorties spécialisées), selon leur
quantité ; une commande ne se rattache pas à un circuit pour être comptée. Exception, le circuit de
volets, qui compte un point par volet : la sortie de câble du volet, quel que soit le nombre de
commandes qui lui sont reliées ; une commande sans liaison compte pour une sortie non reliée du
circuit, ou à défaut pour un volet non dessiné. `points_uncertain` signale un compte qui repose sur
des volets non dessinés (sauf une commande seule) : relier chaque commande à la sortie de câble de
son volet le rend exact. Le schéma écrit « à confirmer » sous ce compte, et `overloaded` ne regarde
que les volets sûrs (sorties dessinées ou reliées). Le
schéma unifilaire se
calcule à la lecture ; l'identifiant du tableau sert de vue (`view.render`, planches). Le plan
écrit le numéro du circuit près de chaque appareil rattaché, précédé du rang du tableau quand le
projet en a plusieurs (`2.C3`).

## elec.place

- En bref : entrée `{doc, level_id, kind, point: [x, y], height?, suspension?, quantity?, wall_id?, rotation_deg?, device_id?}` ; `height` (appareil mural) en mm au-dessus du sol fini, par défaut celle du type ; `suspension` (appareil au plafond) en mm sous le plafond, 0 par défaut ; sortie `{device_id, room_id?, wall_id?, snap, suggested_wall_id?, suggested_point?, point, height, warnings}` ; `snap` = `attached` (collé, à moins de 200 mm ou mur imposé), `suggested` (libre, face proposée entre 200 et 500 mm) ou `free` ; `point` = point posé (sur la face du mur si accroché) ; `height` = hauteur posée (au plafond : plafond au point moins la suspension) ; `warnings` porte `elec_outside_room` si l'appareil n'est dans aucune pièce (il est posé quand même) ; inverse : `elec.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found` (mur imposé absent du niveau), `invalid_input` (type inconnu, hauteur négative, quantité nulle, `wall_id` ou `height` pour un appareil au plafond, `suspension` pour un appareil mural ou plus grande que la hauteur du plafond au point)
- Story : S08.1
- Interface (S24.8) : un outil `point` par type d'appareil de `data/elec/devices.json` (`outlet`, `switch`, `light`, puis `elec-<type>`) ; un clic à moins de 200 mm d'un mur passe ce `wall_id`, entre 200 et 500 mm l'aperçu montre l'accroche proposée en tireté ; une longueur tapée avant le clic donne `height` (mural) ou `suspension` (plafond)

## elec.update

- En bref : entrée `{doc, device_id, kind?, point?, height?, suspension?, quantity?, wall_id?, rotation_deg?}` ; un nouveau type sans `height` prend la hauteur par défaut de ce type ; un nouveau `point` ou `wall_id` (ou un changement de pose) réaccroche l'appareil, avec les mêmes zones que `elec.place` ; au plafond, la hauteur se recalcule au point avec la suspension donnée ou gardée ; sortie `{device_id, room_id?, wall_id?, snap, suggested_wall_id?, suggested_point?, point, height, warnings}` ; inverse : `elec.restore`
- Erreurs : `doc_not_found`, `device_not_found`, `wall_not_found`, `invalid_input`, `elec_link_incompatible` (nouveau type qui ne peut plus tenir une liaison de l'appareil : la retirer d'abord)
- Story : S08.1, S08.2

## elec.delete

- En bref : entrée `{doc, device_id}` ; sortie `{}` ; retire aussi les liaisons de commande de l'appareil (S08.2) ; inverse : `elec.restore`
- Erreurs : `doc_not_found`, `device_not_found`
- Story : S08.1, S08.2

## elec.restore

- En bref : entrée `{doc, level_id, devices, links?}` ; remet les appareils d'un niveau tels quels, et les liaisons de commande du projet si `links` est donné ; annulation commune des commandes électriques et du suivi des murs et des plafonds
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S08.1, S08.2

## elec.list

- En bref : entrée `{doc, level_id?, room_id?}` ; sortie `{symbol_set, devices: [{device_id, level_id, kind, room_id?, point, facing_deg, height, suspension?, quantity, wall_id?, circuit_id?}], links?: [{link_id, control_id, target_id, assembly}], warnings?}` ; appareils par niveau puis par pièce (ordre des pièces, hors pièce à la fin) ; `facing_deg` = direction du regard du symbole (0 = +x) ; `circuit_id` = circuit qui alimente l'appareil (S08.3) ; `symbol_set` = jeu de symboles de la convention graphique du projet (`locale.graphic_conventions`, déclarée par le pack ; jeu français à défaut, S23.5) ; `links` = liaisons de commande dont un appareil est listé, avec le montage du point (S08.2) ; `warnings` porte `elec_light_without_control` pour chaque point lumineux listé sans commande, et `symbol_fallback {set, kind}` pour chaque type listé dont le symbole manque au jeu actif (symbole français utilisé, S23.5) ; un filtre inconnu donne une liste vide
- Erreurs : `doc_not_found`
- Story : S08.1, S08.2, S08.3, S23.5

## hvac.place

- En bref : entrée `{doc, type, host: {wall_id?, level_id?, surface?: wall|floor|ceiling}, position?: [x, y], elevation?, rotation_deg?, size?: [l, p, h], zone?: [[x, y]…], props?: {power_w?, airflow_m3h?, volume_l?}, equipment_id?}` ; 9 types : `radiator`, `underfloor_heating` (zone au sol : `zone`, sans `position`), `heat_pump_indoor`, `heat_pump_outdoor`, `boiler`, `water_tank`, `ventilation_unit`, `extract_vent`, `air_inlet` ; avec `wall_id`, l'équipement s'accroche à la face du mur la plus proche de `position`, regarde vers la pièce et suit le mur quand il bouge ; avec `level_id`, il se pose au sol ou au plafond (premier support du type qui n'est pas un mur, ou `surface`), ou au mur le plus proche avec `surface: wall` ; `elevation` = dessous au-dessus du sol fini, par défaut celle du type au mur, 0 au sol, calculée sous le plafond ; taille par défaut celle du catalogue `data/hvac/types.json` ; un plancher chauffant refuse `position` et `size` ; sa zone ne se croise pas et son dernier point ne répète pas le premier ; taille limitée à 20 m, coordonnées données à 20 000 km ; sortie `{equipment_id, room_id?, level_id, mount, wall_id?, point, elevation}` ; inverse : `hvac.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found`, `invalid_host` (support que le type n'admet pas : entrée d'air au sol ou au plafond, plancher chauffant au mur ; ou aucun mur sur le niveau), `invalid_input` (type inconnu, hôte vide, `position` absente, zone de moins de 3 points ou d'aire nulle, taille nulle, `elevation` au plafond, caractéristique que le type n'admet pas)
- Story : S19.1

## hvac.update

- En bref : entrée `{doc, equipment_id, type?, host?, position?, elevation?, rotation_deg?, size?, zone?, props?}` ; repose l'équipement avec les mêmes règles que `hvac.place`, en gardant ce qui n'est pas donné (même mur ou même support, hauteur, taille si le type ne change pas) ; un nouveau type laisse tomber les caractéristiques qu'il n'admet pas ; `props` ne change que les caractéristiques données, `null` en efface une ; sans `host` ni `position`, un équipement mural garde sa place, et décroché de son mur il reste libre jusqu'à ce qu'un `host` soit donné ; un hôte sur un autre niveau y déplace l'équipement ; sortie comme `hvac.place` ; inverse : `hvac.restore`
- Erreurs : `doc_not_found`, `equipment_not_found`, `level_not_found`, `wall_not_found`, `invalid_host`, `invalid_input`
- Story : S19.1

## hvac.delete

- En bref : entrée `{doc, equipment_id}` ; sortie `{}` ; inverse : `hvac.restore`
- Erreurs : `doc_not_found`, `equipment_not_found`
- Story : S19.1

## hvac.restore

- En bref : entrée `{doc, levels: [{level_id, equipment}]}` ; remet les équipements de chauffage et de ventilation des niveaux tels quels ; annulation commune des commandes `hvac.*` et du suivi des murs
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S19.1

## hvac.list

- En bref : entrée `{doc, level_id?, room_id?, type?}` ; sortie `{equipment: [{equipment_id, level_id, type, mount, room_id?, wall_id?, point, rotation_deg, elevation, size, zone?, area_m2?, power_w?, airflow_m3h?, volume_l?}], types: [{type, mounts, size, wall_elevation, props, label}]}` ; équipements par niveau puis par pièce (ordre des pièces, hors pièce à la fin) ; `room_id` = pièce qui contient l'équipement (devant sa face au mur, centre de la zone d'un plancher chauffant) ; `types` = catalogue des types proposés, avec leurs supports admis (le premier sert par défaut) et leurs caractéristiques
- Erreurs : `doc_not_found`
- Story : S19.1

## thermal.report

- En bref : entrée `{doc, level_id?}` ; sortie `{walls: [{wall_id, level_id, side, room_id, other_room_id?, boundary, behind_wall_ids, from, to, area_mm2, layers: [{material_id?, thickness_mm, r_m2k_w?}], r_layers_m2k_w?, r_m2k_w?, u_w_m2k?, orientation_deg, thermal_data_missing}], windows: [{opening_id, wall_id?, roof_id?, kind?, level_id, room_id, area_mm2, boundary, orientation_deg, uw?, sw?, thermal_data_missing}], floors: [{kind, slab_id?, roof_id?, ceiling_id?, level_id, room_id, other_room_id?, boundary?, area_mm2, layers, r_layers_m2k_w?, r_m2k_w?, u_w_m2k?, thermal_data_missing}], rooms: [{room_id, level_id, heated}], warnings}` ; `floors` : planchers et toitures d'une pièce chauffée, `kind` parmi `low_floor` (sur local non chauffé ou sur vide), `ground_floor` (niveau le plus bas : sol ou vide sanitaire, sans U), `upper_floor` (sous combles ou local non chauffé), `flat_roof`, `roof` (toiture sans couches connues : donnée manquante) ; chaque mur est parcouru par pas de 100 mm : une portion est déperditive quand un côté est une pièce chauffée et l'autre l'extérieur (`exterior`) ou une pièce non chauffée (`unheated`) ; sans pièce en face, `contact` du mur (`wall.update`), ou du mur accolé le plus froid qui en a un, remplace l'extérieur : `heated_building` et `ground` (R des couches, sans `r_m2k_w` ni U), ou `unheated` sans `other_room_id` ; les menuiseries de ces murs restent `exterior` ; `side` = face côté chauffé ; couches de l'extérieur (face droite) vers l'intérieur, doublages compris ; R d'une couche = R fourni, sinon épaisseur / λ ; `r_m2k_w` = somme + résistances superficielles de `data/thermal/surface_resistances.json` (flux horizontal ; vers un local non chauffé, Rse = Rsi) ; `area_mm2` = longueur × hauteur du mur moins la part des baies dans la portion ; là où un autre mur touche celui-ci, la portion suit ce qui borde le mur juste à côté ; un mur accolé (parallèle à 30° près, à 300 mm au plus) est traversé : la paroi est découpée de face, chaque ligne garde les murs qui y sont pleins (`wall_id` le plus proche de la pièce, `behind_wall_ids` les autres), avec leurs couches et la lame d'air ; une menuiserie compte là où aucun mur plus froid ne la cache ; une fenêtre de toit au-dessus d'une pièce chauffée (au moins un tiers de sa surface) est listée avec `roof_id`, sans `wall_id` ni `kind`, et déduite de la toiture ; un plancher non saisi garde sa ligne, sans `slab_id` ni couches ; `orientation_deg` = azimut de la face froide depuis le nord (`site.north_deg`, nord en haut sinon), sens horaire ; `warnings` porte toujours `thermal_indicative` (ponts thermiques non comptés), `thermal_surface_unverified` tant que les résistances superficielles fournies ne sont pas vérifiées, `thermal_resistance_thickness` pour un matériau dont le R, donné sans épaisseur, sert à plusieurs épaisseurs, `thermal_room_open` pour une pièce que des démolitions ouvrent, ou déjà ouverte et dont les murs ne bordent plus 60 % du tour (extension effacée) : comptée comme l'extérieur, `thermal_room_unclosed` pour une autre pièce, chauffée ou non, déjà ouverte dans le dessin, ou d'un niveau importé sans murs (comptée avec son dernier contour), et `thermal_data_missing` pour une paroi dont une couche n'a ni λ ni R (mur sans type compris) et pour une menuiserie sans Uw. L'isolant d'un faux plafond (`dropceiling.create`, `insulation`) s'ajoute aux couches là où il est, sous le plancher haut d'une pièce chauffée ou, dans la pièce non chauffée du dessous, sous un plancher bas : cette part a sa ligne, avec `ceiling_id` ; sa plaque et l'air au-dessus ne sont pas comptés, et une toiture reste en donnée manquante ; deux faux plafonds isolés qui se recouvrent donnent `thermal_ceilings_overlap`, un seul isolant étant compté dans la partie commune.
- Erreurs : `doc_not_found`
- Story : S19.3

## thermal.check

- En bref : entrée `{doc, postal_code?}` ; sortie `{zone, column, department, zone_rule_id, rule_ids, findings: [{rule_id, object_id, key, found, required}], warnings, data_missing, not_checked: [{object_id, reason}], lines: [{object_id, room_id, state, rule_id?, gaps: [{key, found, required}], reasons}]}` ; `lines` donne un état par ligne de `thermal.report`, dans son ordre (murs, planchers, menuiseries) : `gap`, `missing` (donnée manquante), `review` (voir `reasons`), `ok` (comparée et suffisante), `existing` (existante, non comparée) ou `no_rule` ; département tiré du code postal donné, sinon de l'adresse du chantier (`info.site_address` ; 20000-20199 : 2A, 20200 et plus : 2B), zone par `fr.thermal.climate_zone`, colonne d'exigences `h1`, `h2` ou `h3` (H3 au-dessus de l'altitude de la règle, d'après `site.ground_ngf` : `h2`). Seuls les éléments neufs de la phase projetée sont contrôlés : mur ou plancher neuf qui a une couche isolante, mur existant qui reçoit un doublage isolant neuf ou un mur isolé neuf accolé, ouverture neuve. Un isolant ajouté en changeant le type d'une paroi existante ne se voit pas : le dessiner en doublage neuf ou marquer la paroi neuve (`phase.set`). R des couches (sans arrondi ni résistances superficielles ; `found` est arrondi vers le bas) sous le minimum de `fr.thermal.opaque_min_r` : `wall_r` (mur vers l'extérieur ou un local non chauffé), `low_floor_r` (plancher bas), `attic_floor_r` (combles), `flat_roof_r` (toiture-terrasse). Menuiseries (`fr.thermal.glazing`) : `window_uw` (fenêtre de plus de la petite surface, ou porte-fenêtre, au-dessus de `window_uw_max`), `door_ud` (entrée d'une maison individuelle au-dessus de `entrance_door_ud_max` : porte d'une pièce Entrée ; Ud donné comme `uw` par `opening.set_thermal`), `window_sw` (baie à volet dont Sw, protection déployée, dépasse `mobile_protection_sw_max`). `data_missing` : éléments travaillés sans λ, R ou Uw, et toitures (leurs couches ne sont pas dans le modèle). `not_checked` : éléments laissés à l'examen, `reason` parmi `small_window` (la règle vise Ug), `area_at_threshold`, `altitude_at_threshold`, `ground_floor` (terre-plein ou vide sanitaire), `buried_wall` (mur neuf ou isolé à neuf dit enterré), `insulated_ceiling` (faux plafond isolé sous un plancher existant, sous le minimum : un faux plafond n'a pas de phase), `upper_floor` (local non chauffé autre que des combles), `solar_protection` (volet sans Sw), `roof_window` (la règle fournie ne dit pas si elle vise les fenêtres de toit), `unheated_side` (menuiserie vers un local non chauffé), `door` (autre porte extérieure, ou porte d'un immeuble), `no_insulation` (mur ou plancher neuf sans couche isolante : la règle vise les travaux d'isolation), `professional_sw` (Sw d'une baie d'un lot professionnel). `warnings` porte `rule_unverified` par règle appliquée non vérifiée, `existing_building_only` pour un projet au profil neuf, `thermal_altitude_unknown` en H3 sans altitude (exigences de basse altitude appliquées), `thermal_existing_insulation` (parois existantes isolées, sous le minimum ou de résistance inconnue, non contrôlées, `count`), `rule_missing_for_country` quand le pays n'a pas la règle des parois ou des menuiseries, et reprend de `thermal.report` `thermal_room_open`, `thermal_room_unclosed`, `thermal_resistance_thickness` et `thermal_ceilings_overlap` : « aucun écart » ne vaut que sans eux. Lecture seule.
- Erreurs : `doc_not_found`, `climate_zone_unknown` (`postal_code` donné, sinon adresse du chantier : pas d'adresse de chantier, adresse d'un autre pays que le projet, ou code postal hors métropole), `rule_missing_for_country` (pays ou date sans table des zones)
- Story : S19.4

## thermal.restore

- En bref : entrée `{doc, thermal}` ; remet les données thermiques du projet telles quelles ; annulation commune de `material.set_thermal`, `opening.set_thermal` et `room.set_heated`
- Erreurs : `doc_not_found`
- Story : S19.3

## material.set_thermal

- En bref : entrée `{doc, material_id, lambda_w_mk?, r_m2k_w?, r_thickness_mm?}` ; enregistre la conductivité λ (W/(m·K)) ou la résistance fournie R (m²·K/W, qui prime) d'un matériau de la bibliothèque ou du projet, dans `thermal.materials` ; avec `r_thickness_mm`, R ne vaut que pour une couche de cette épaisseur, une autre prend λ ; une valeur absente reste, `null` l'efface ; sortie `{material_id}` ; inverse : `thermal.restore`
- Erreurs : `doc_not_found`, `invalid_input` (matériau inconnu, λ hors de 0,001 à 500 ou de plus de 1 pour un isolant, R hors de 0,001 à 100, épaisseur nulle ou négative)
- Story : S19.3

## opening.set_thermal

- En bref : entrée `{doc, opening_ids, uw?, sw?}` ; enregistre Uw (W/(m²·K)) et Sw (0 à 1) des ouvertures et fenêtres de toit données, dans `thermal.openings` ; une valeur absente reste, `null` l'efface ; Sw d'une fenêtre avec volet ou store : valeur protection déployée ; sortie `{}` ; inverse : `thermal.restore`
- Erreurs : `doc_not_found`, `opening_not_found`, `invalid_input` (liste vide, Uw hors de 0,05 à 20, Sw hors de 0..1)
- Story : S19.3

## room.set_heated

- En bref : entrée `{doc, room_ids, heated}` ; enregistre l'état chauffé des pièces dans `thermal.heated_rooms` ; une pièce sans état donné est chauffée, sauf usage garage, cave, combles ou véranda ou, sans usage, dans un niveau de cave, de sous-sol ou de combles ; une pièce coupée en deux garde son état (donné, ou par son usage) ; sortie `{}` ; inverse : `thermal.restore`
- Erreurs : `doc_not_found`, `room_not_found`, `invalid_input`
- Story : S19.3

## ventilation.check

- En bref : entrée `{doc, lot_id?}` ; sortie `{rule_ids, findings: [{rule_id, room_id, key, found, required, opening_id?}], warnings, dwellings: [{lot_id?, main_rooms}], rooms: [{room_id, required_m3h?, provided_m3h?, ok, rule_id}]}` ; logement = le lot donné, sinon chaque lot de type logement qui a des pièces, contrôlé à part, sinon les pièces hors lot ; pièces principales = séjour, salle à manger, chambre, bureau ; pièces humides = cuisine, salle de bains, salle d'eau, WC ; bouches d'extraction (`extract_vent`) et entrées d'air (`air_inlet`) rattachées à la pièce où elles sont posées (S19.1). Écarts (`key`) : `extract_missing` (pièce humide sans bouche ; dans un logement d'une pièce principale, une salle de bains contiguë à un WC dont la bouche extrait 15 m³/h passe) et `air_inlet_missing` (pièce principale sans entrée d'air), règle `fr.ventilation.principles` ; `extract_rate` (somme des débits des bouches sous le débit de `fr.ventilation.extract_rates` pour le nombre de pièces principales, 1 à 5 et plus ; `bathroom_*` pour chaque salle de bains ou de douche, `other_wet_room_*` pour une salle d'eau où un lavabo ou une vasque est posé, sans baignoire ni douche ; WC multiples à partir de `multiple_wc_from`, cuvette posée ou suspendue dans une autre pièce comprise) et `extract_rate_unknown` (bouche sans débit, `found` nul) ; `air_transfer_missing` (porte entre deux pièces du logement, dont une humide ou principale, sans détalonnage ni grille, `room_id` = pièce humide si elle en touche une ; une ouverture libre laisse passer l'air, une porte vers un garage, une cave, des combles ou une véranda reste étanche). État projeté : une porte démolie ou une pièce effacée ne compte pas. « Aucun écart » ne vaut que sans avertissement : `ventilation_usage_undefined` (pièces sans usage), `ventilation_no_main_room`, `ventilation_no_kitchen`, `ventilation_open_bedroom` (séjour sans chambre : ouvert sur une chambre, il compterait pour deux pièces), `ventilation_no_shower` (salle d'eau au débit plus bas, faute de douche posée), `ventilation_rooms_without_lot`, `ventilation_no_dwelling` (toutes les pièces sont dans des lots d'un autre type), `ventilation_room_open` (pièce ouverte, non contrôlée), `thermal_room_unclosed` (contrôlée avec son dernier contour), `rule_missing_for_country` (rien n'est contrôlé sans règle pour le pays), `rule_unverified` par règle appliquée non vérifiée. Lecture seule.
- Erreurs : `doc_not_found`, `lot_not_found`
- Story : S19.2

## opening.set_air_transfer

- En bref : entrée `{doc, opening_ids, undercut_mm?, grille?}` ; enregistre le passage de transit d'air de portes dans `ventilation.doors` : détalonnage en mm (200 au plus ; 0 ou `null` le retire) et grille de transfert ; une valeur absente reste ; sortie `{}` ; inverse : `ventilation.restore`
- Erreurs : `doc_not_found`, `opening_not_found`, `invalid_input` (liste vide, détalonnage négatif ou de plus de 200 mm, fenêtre ou ouverture libre)
- Story : S19.2

## ventilation.restore

- En bref : entrée `{doc, ventilation}` ; remet les données de ventilation du projet telles quelles ; annulation de `opening.set_air_transfer`
- Erreurs : `doc_not_found`
- Story : S19.2

## elec.link

- En bref : entrée `{doc, control_id, target_ids, link_ids?}` ; relie la commande à chaque point ; une paire déjà reliée reprend sa liaison ; sortie `{link_ids, assembly}` ; `assembly` = montage des points (`simple`, `two_way` ou `impulse`, le plus complet s'ils diffèrent) ; tout ou rien : une cible refusée n'en relie aucune ; inverse : `elec.link_restore`
- Erreurs : `doc_not_found`, `device_not_found`, `elec_link_incompatible` (l'appareil ne commande pas, la cible n'est pas commandable, bouton-poussoir mêlé à d'autres commandes sur un même point, ou commande de volet vers autre chose qu'une sortie de câble), `invalid_input`
- Story : S08.2
- Interface (S24.8) : outil Liaison `elec-link` (raccourci L) : la commande cliquée, puis ses points, Entrée appelle `elec.link` une fois ; refusée, la commande reste choisie ; les liaisons du niveau sont tracées en arcs tant que l'outil est actif

## elec.unlink

- En bref : entrée `{doc, link_id}` ; sortie `{}` ; inverse : `elec.link_restore`
- Erreurs : `doc_not_found`, `link_not_found`
- Story : S08.2

## elec.link_restore

- En bref : entrée `{doc, links}` ; remet les liaisons de commande du projet telles quelles ; annulation de `elec.link` et `elec.unlink`
- Erreurs : `doc_not_found`
- Story : S08.2

## elec.panel.create

- En bref : entrée `{doc, level_id, point: [x, y], name?, rows?, gtl?, panel_id?}` ; `rows` = rangées (1 par défaut, au moins 1) ; `gtl` = tableau en gaine technique ; nom par défaut « Tableau N » ; sortie `{panel_id, name}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S08.3

## elec.panel.update

- En bref : entrée `{doc, panel_id, name?, level_id?, point?, rows?, gtl?}` ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`, `level_not_found`, `invalid_input`
- Story : S08.3

## elec.panel.delete

- En bref : entrée `{doc, panel_id}` ; retire le tableau, ses équipements et ses circuits (les appareils restent, sans circuit) ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`
- Story : S08.3

## elec.panel.restore

- En bref : entrée `{doc, panels}` ; remet tous les tableaux du projet tels quels ; annulation commune de `elec.panel.*` et `elec.circuit.*` ; sortie `{}`
- Erreurs : `doc_not_found`
- Story : S08.3

## elec.panel.add_device

- En bref : entrée `{doc, panel_id, kind: "rcd"|"surge"|"ev"|"contactor"|"comm", rcd_type?: "AC"|"A"|"F", sensitivity_ma?, rating_a?, label?, equipment_id?}` ; un différentiel reçoit par défaut 30 mA, 40 A, type AC ; `rcd_type` et `sensitivity_ma` sont refusés pour un autre équipement ; sortie `{equipment_id}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`, `invalid_input`
- Story : S08.3

## elec.panel.remove_device

- En bref : entrée `{doc, equipment_id}` ; les circuits d'un différentiel retiré restent, sans différentiel ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `equipment_not_found`
- Story : S08.3

## elec.panel.list

- En bref : entrée `{doc}` ; sortie `{panels: [{id, name, level_id, point, rows, gtl, equipment, circuits}]}` ; tableaux tels qu'enregistrés
- Erreurs : `doc_not_found`
- Story : S08.3

## elec.panel.diagram

- En bref : entrée `{doc, panel_id, width_mm?}` ; sortie `{view_id, paper_mm: [largeur, hauteur], diagram: {lines: [{a, b, object_id?}], texts: [{at, text, height_mm}], bbox}}` ; schéma unifilaire en mm papier (y vers le haut) : arrivée, rail, un groupe par différentiel puis les circuits sans différentiel, puis les autres équipements ; `width_mm` = largeur du schéma (400 par défaut, le cadre d'une A3 ; une fenêtre de feuille impose la sienne si le schéma n'y tient pas) ; au-delà, la suite passe à la rangée suivante, reliée à gauche ; par circuit : disjoncteur, numéro, calibre, section, usage (ou libellé), points sur maximum ; `object_id` = équipement ou circuit dessiné ; `view_id` = identifiant du tableau, à passer à `view.render` ou à une planche
- Erreurs : `doc_not_found`, `panel_not_found`, `invalid_input` (largeur nulle ou négative)
- Story : S08.3

## elec.circuit.create

- En bref : entrée `{doc, panel_id, usage, section_mm2?, breaker_a?, rcd_id?, label?, circuit_id?}` ; `usage` parmi `lighting`, `sockets`, `worktop_sockets`, `cooking`, `oven`, `washing_machine`, `dishwasher`, `dryer`, `freezer`, `water_heater`, `heating`, `ev_charging`, `shutters`, `ventilation`, `other` ; section et calibre absents : valeurs du référentiel pour l'usage (prises en 1,5 mm² : 16 A) ; sortie `{circuit_id, number, section_mm2, breaker_a, max_points?, warnings}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`, `invalid_input` (`/section_mm2` ou `/breaker_a` sans valeur proposée pour l'usage, `/rcd_id` qui n'est pas un différentiel du tableau)
- Story : S08.3

## elec.circuit.update

- En bref : entrée `{doc, circuit_id, usage?, section_mm2?, breaker_a?, rcd_id?, no_rcd?, label?}` ; `no_rcd: true` détache le circuit de son différentiel ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `circuit_not_found`, `invalid_input`
- Story : S08.3

## elec.circuit.delete

- En bref : entrée `{doc, circuit_id}` ; ses appareils restent, sans circuit ; son numéro n'est pas redonné ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `circuit_not_found`
- Story : S08.3

## elec.circuit.assign

- En bref : entrée `{doc, circuit_id, device_ids}` ; rattache les appareils au circuit ; un appareil déjà sur un autre circuit le quitte ; sortie `{assigned, moved_from: [{device_id, circuit_id}]}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `circuit_not_found`, `device_not_found` (`/device_ids/i`)
- Story : S08.3

## elec.circuit.unassign

- En bref : entrée `{doc, device_ids}` ; détache les appareils de leur circuit ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`
- Story : S08.3

## elec.circuit.list

- En bref : entrée `{doc, panel_id?}` ; sortie `{circuits: [{circuit_id, panel_id, number, usage, section_mm2, breaker_a, rcd_id?, label?, devices, points, max_points?, overloaded, points_uncertain?}], unassigned, warnings}` ; `points` = points d'utilisation rattachés (quantité comprise) ; `overloaded` = plus de points que le maximum de la règle pour l'usage et la section ; `unassigned` = points d'utilisation sans circuit ; `warnings` porte `rule_unverified`, ou `rule_missing_for_country` sans règle pour le pays
- Erreurs : `doc_not_found`, `panel_not_found`
- Story : S08.3

## elec.route.list

- En bref : entrée `{doc, panel_id?, circuit_id?}` ; sortie `{indicative: true, routes: [{family, panel_id, circuit_id?, device_id?, points: [[x, y, z]…], length_mm}], total_mm}` ; `family` parmi `supply` (arrivée), `lighting`, `sockets`, `special`, `control` (commande vers son point lumineux), `network` (communication) ; `z` = altitude absolue en mm
- Tracé de principe calculé à la lecture : du raccordement électrique du terrain (`site.feature.place`) au tableau, puis du tableau au plafond du niveau de chaque appareil, le long des axes du mur du tableau, et à la verticale de l'appareil. Le parcours évite les trémies et le dehors quand un détour à angle droit le permet. Une commande liée (`elec.link`) rejoint son point lumineux ; une commande de volet déjà sur le circuit de son volet n'ajoute rien ; RJ45 et télévision partent du coffret de communication, à défaut du tableau. Sans raccordement, pas de tracé d'arrivée. Ni structure, ni regroupements : il ne remplace pas l'étude d'un électricien
- Erreurs : `doc_not_found`, `panel_not_found`, `circuit_not_found`
- Story : S08.7

## elec.bom

- En bref : entrée `{doc, group_by?: "room"|"circuit"|"project", cable_factor?}` (défaut `project`, 1,3) ; lecture seule ; sortie `{devices: [{type, range?, qty, group?: {room_id?, circuit_id?, circuit_number?}, device_ids}], protections: [{kind, rating_a?, rcd_type?, sensitivity_ma?, qty}], cables: [{section_mm2, length_mm}], circuit_cables: [{circuit_id, panel_id, number, section_mm2, length_mm}], cable_factor}` ; `qty` compte les postes (un bloc de N prises compte N) ; `protections` = disjoncteurs des circuits par calibre et équipements des tableaux (`rcd` par type, sensibilité et calibre) ; câble d'un circuit = chaînage tableau puis appareils dans l'ordre du circuit, distance de Manhattan en plan plus l'écart d'altitude des niveaux, majorée de `cable_factor`, arrondie au mm ; `range` (gamme) absente tant que le modèle n'en porte pas
- Erreurs : `doc_not_found`, `invalid_input` (`cable_factor` inférieur à 1)
- Story : S08.5

## elec.check

- En bref : entrée `{doc, level_id?}` ; lecture seule, projet dans son état projeté ; sortie `{checked, edition, date, rule_ids, findings: [{rule_id, key, severity, found, required, name, message_key, level_id?, room_id?, circuit_id?, device_id?, panel_id?, lot_id?, object_ids}], warnings}` ; règles `<pays>.electrical.rooms`, `.dedicated`, `.circuits`, `.installation` dans la version en vigueur à la date de référence du projet ; `checked` = un appareil ou un tableau est dessiné ; `edition` = version de la source des règles par pièce ; `name` = pièce, circuit, tableau ou logement visé
- Clés par pièce : `sockets`, `worktop_sockets` (prises de cuisine dont l'axe est entre 1 000 et 1 800 mm), `lights`, `controls` (une commande posée ailleurs compte si elle est liée à un point lumineux de la pièce) ; par appareil : `dedicated_circuit` (une prise 32 A dans une cuisine compte comme point de cuisson) ; par cuisine : `kitchen_circuit` (prises sur un circuit « Prises plan de travail » réservé à la cuisine, contrôlé dès qu'une prise est rattachée ; dans un séjour ouvert, prises au-dessus du plan de travail et prises au-delà du minimum du séjour, en `warning`) ; par circuit : `points_per_circuit`, `section`, `breaker`, `rcd_type` ; par différentiel de 30 mA au plus : `circuits_per_rcd` ; par logement qui a un tableau (lot d'habitation, ou projet entier sans lots) : `cooking_circuits`, `appliance_circuits`, `rcd_count`, `lighting_circuits`
- Séjour où des meubles de cuisine sont posés : surface diminuée de celle que la règle déduit, et prises de la cuisine ajoutées. Salle à manger comparée à la formule du séjour, en `warning`. Pièce d'un appareil mural cherchée devant le doublage de son mur. Blocs de prises comptés selon l'édition
- `severity` : `warning` quand la règle demande une vérification sur place ou de la clause, `error` sinon ; rien de dessiné (ni appareil ni tableau) : un seul `not_drawn`, `advice`
- Conseils (`advice`) sur ce qui échappe au contrôle : `usage_undefined` (pièce sans usage, seul le minimum commun est exigé), `panel_not_drawn` (logement équipé sans tableau), `unassigned_points` (points d'utilisation sur aucun circuit, `found` rattachés sur `required`), `shutter_points` (compte incertain d'un circuit de volets, `points_uncertain` de `elec.circuit.list`) ; si ce compte incertain dépasse le maximum, `shutter_points_max` en `warning`
- `warnings` : `rule_unverified` par règle non vérifiée, `rule_missing_for_country` par règle absente, `edition_to_determine` quand le projet n'a pas de date de référence (l'édition suit sa date de création)
- Limites : volumes de la salle d'eau, prise de la hotte et prises de communication non contrôlés ; ne remplace pas l'avis d'un électricien
- Reprise par `checks.run` et le panneau Conformité
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S08.4

## elec.autoplace

- En bref : entrée `{doc, room_ids?, kinds?: ["socket"|"light"|"switch"]}` (défaut : toutes les pièces, toutes les sortes) ; pose ce qui manque pour atteindre les minimums que contrôle `elec.check` ; sortie `{placed: [{device_id, room_id, type}], warnings}`
- Les appareils existants sont comptés, jamais déplacés ; le projet est lu dans son état projeté (rien sur un mur démoli)
- Prises : réparties le long des murs de la pièce, à 200 mm au moins d'un angle, hors baies, hors débattement des portes et hors des meubles, objets et appareils posés contre le mur à la hauteur de la prise, 500 mm entre appareils (200 mm si la place manque) ; en cuisine, celles du plan de travail d'abord, à 1 100 mm du sol, au-dessus des meubles bas (les autres aussi quand les meubles prennent le bas des murs) ; en salle d'eau, le plus loin possible des objets posés (les volumes ne sont pas contrôlés)
- Point lumineux : au plafond, au milieu de la pièce
- Commandes : à 150 mm de chaque porte, côté poignée ; dans une circulation, une commande sert les portes à moins de 2 m ; deux commandes : va-et-vient, au-delà : permutateurs. Elles ne sont pas reliées aux lampes : `elec.link`
- Avertissements : `insufficient_wall_space` (`room_id`, `room`), `room_usage_undefined` (`rooms`, pièces limitées au minimum commun), `bathroom_zones_unchecked` (`rooms`, salles d'eau qui reçoivent un appareil), `rule_unverified`, `rule_missing_for_country`
- `device_ids` : identifiants imposés à l'enregistrement, pour un rejeu exact ; refusés s'ils sont répétés ou déjà pris ; annulation en une étape
- Pour montrer la pose avant de la faire : `proposal.create` avec `elec.autoplace` pour étape ; c'est ce que fait le bouton « Compléter l'électricité »
- Erreurs : `doc_not_found`, `room_not_found` (`/room_ids/i`), `invalid_input` (`/device_ids/i`)
- Story : S08.6

# Domaine object : Objets

Accès à un objet quelconque du projet par son identifiant, quelle que soit sa catégorie ;
manipulation des objets de bibliothèque posés (S14.4).

## object.get

- En bref : entrée `{doc, object_id}` ; sortie `{units: "mm", object: {id, short_id, category, level_id, bbox, properties, computed}}` ; `properties` = toutes les propriétés enregistrées (une baie ou un doublage porte en plus `wall_id`) ; `computed` = valeurs calculées (longueur d'un mur, surface d'une pièce, marches d'un escalier…)
- Erreurs : `doc_not_found`, `object_not_found`
- Story : S02.4 ; `layer_category` et `layer_id` ajoutés par S01.5

## object.set_layer

- En bref : entrée `{doc, object_ids, layer_id}` ; range les objets dans le calque (le calque par défaut de leur catégorie les y remet) ; sortie `{count}` ; refusé si le calque de départ ou d'arrivée est verrouillé
- Erreurs : `doc_not_found`, `layer_not_found`, `object_not_found`, `layer_locked`
- Story : S01.5

## object.move

- En bref : entrée `{doc, object_ids, dx, dy, dz?}` ; déplace des objets de bibliothèque (S14.4) de `[dx, dy]` en plan et de `dz` en hauteur (mm) ; un objet mural se réaccroche à la face la plus proche de sa nouvelle position (règle de `library.place`) ; sortie `{count}` ; refusé si le calque d'un objet est verrouillé ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `layer_locked`
- Story : S14.4

## object.rotate

- En bref : entrée `{doc, object_ids, angle_deg, center?}` ; tourne des objets de bibliothèque de `angle_deg` (sens trigonométrique) autour de `center`, ou chacun autour de son centre ; un objet accroché à un mur s'en détache ; sortie `{count}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `layer_locked`
- Story : S14.4

## object.resize

- En bref : entrée `{doc, object_id, size_mm: [largeur, profondeur, hauteur]}` ; un objet accroché garde son dos contre le mur ; sortie `{object_id}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `object_not_resizable` (objet du catalogue à taille fixe : véhicules), `layer_locked`
- Story : S14.4

## object.update

- En bref : entrée `{doc, object_id, point?, rotation_deg?, elevation?, width?, depth?, height?}` ; commande de l'inspecteur pour les objets de bibliothèque ; sortie `{object_id}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `object_not_resizable`, `layer_locked`
- Story : S14.4

## object.delete

- En bref : entrée `{doc, object_ids}` ; supprime des objets de bibliothèque ; sortie `{count}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `layer_locked`
- Story : S14.4

## object.restore

- En bref : entrée `{doc, objects, remove}` ; retire les objets `remove` puis remet `objects` (niveau, rang, objet) tels quels ; annulation commune des commandes d'objets et du suivi des murs
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S14.4

## object.replace_all

- En bref : entrée `{doc, source_model_id, target_model_id, scope?}` ; modèle = id d'article de la bibliothèque ou `opening:<kind>:<largeur>x<hauteur>` pour une porte ou une fenêtre ; portée par niveau, pièce ou liste d'objets ; position, sens, hôte et niveau gardés ; une occurrence qui ne tient pas dans son mur est laissée et listée `does_not_fit` ; annulation en une étape
- Erreurs : `doc_not_found`, `category_mismatch`, `item_not_found`, `level_not_found`, `room_not_found`
- Story : S14.6

# Domaine library : Bibliothèque d'objets

Catalogue d'objets prêts à poser (S14.4) : mobilier, sanitaires, cuisine, extérieur, éclairage.
Chaque objet a une catégorie et une sous-catégorie, un calque (`furniture` : Mobilier, ou
`plumbing` : Plomberie), une pose (`floor` au sol, `wall` contre un mur, `ceiling` sous le
plafond), une taille par défaut (largeur × profondeur × hauteur en mm), une licence, un auteur et
une source. Le catalogue publié est dessiné par le projet (licence du projet, MIT OR Apache-2.0) :
volumes simples (pavés, cylindres, ellipsoïdes) et traits propres du symbole de plan, dans
`assets/library/`. Seules les licences CC0-1.0, CC-BY-4.0 et celle du projet sont admises ; un
objet sous CC-BY est cité dans la page d'attributions des exports PDF.

Repère d'un objet : origine au centre de son emprise, au sol ; +y local = devant, +x local = à
droite du devant. `rotation_deg` tourne le devant (0 = devant vers +y). Les modèles 3D sont lus à
la première demande (rendu), jamais pour lister, chercher ou poser.

Accrochage (décision du 2026-12-15) : un objet mural (`mounting: "wall"`) posé à moins de 200 mm
d'une face de mur (même distance que les appareils électriques), mesurée depuis son dos, ou sur le
mur imposé par `wall_id`, s'adosse à la face, devant vers la pièce, et suit le mur quand il bouge ;
plus loin, il reste libre. Un objet au plafond prend la hauteur du plafond moins sa hauteur. Les
objets au sol ne s'accrochent pas.

## library.list

- En bref : entrée `{category?, language?, doc?}` ; sortie `{categories: [{category, name, subcategories, count}], items: [{item_id, name_key, name, category, subcategory, layer, mounting, size, license, author, source, thumbnail}]}` ; `thumbnail` = vignette SVG (96 px) ; noms dans `language` (`fr` par défaut, région ignorée) ; sans `category`, tout le catalogue
- `doc` (S12.5) : les objets importés de ce document (`import.model`) sont ajoutés, sous-catégorie `imported`, nom saisi à l'import, vignette = contour vu de dessus
- Erreurs : `doc_not_found` (avec `doc`)
- Story : S14.4, S12.5

## library.search

- En bref : entrée `{query, lang?, category?}` ; objets dont le nom ou les mots-clés, dans **n'importe quelle langue livrée**, contiennent tous les mots de la recherche (sans accents ni majuscules) : « bathtub » trouve la baignoire en interface française ; `lang` = langue des noms rendus (celle de l'interface, français par défaut), elle ne restreint pas la recherche (`language`, ancien nom, reste accepté) ; sortie `{items}` comme `library.list`, chaque objet avec `matched_lang` (langue qui correspond, celle de l'interface d'abord)
- Chaque objet du catalogue a nom, mots-clés et description en français et en anglais (`library-item-<id>`, `-keywords`, `-description` dans `locales/<langue>/library.ftl`) ; un manque fait échouer la CI
- Erreurs : aucune propre
- Story : S14.4, S22.9

## library.thumbnail

- En bref : entrée `{item_id, size_px?}` (64, 128 par défaut, 256) ; sortie `{item_id, png_base64, source}` ; `source` : `drawn` (icône dessinée de `assets/icons/objets`, préférée), `model` (rendue depuis le modèle 3D, trois tons à la teinte du métier de la catégorie), `generic` (bloc de la catégorie à la taille de l'objet) ; lecture seule
- Rendu logiciel, même image sur toute machine ; vignette gardée en mémoire tant que sa source ne change pas
- Story : S14.21

## library.place

- En bref : entrée `{doc, item_id, level_id, point: [x, y], rotation_deg?, scale?, elevation?, wall_id?, object_id?}` ; `scale` = facteur uniforme ou `[sx, sy, sz]` ; `elevation` = hauteur du dessous au-dessus du sol fini (par défaut celle du catalogue ; au plafond : plafond moins hauteur) ; sortie `{object_id, point, rotation_deg, size, elevation, wall_id?}` ; l'objet va dans le calque de son type ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `item_not_found`, `wall_not_found`, `object_not_resizable` (`scale` sur un objet à taille fixe), `invalid_input` (`wall_id` pour un objet qui n'est pas mural), `layer_locked`
- Story : S14.4

# Domaine plumb : Plomberie

Appareils sanitaires et points d'eau (S09.1). Un appareil sanitaire est un objet de la
bibliothèque (S14.4) dont l'article appartient à un type du catalogue `data/plumbing/fixtures.json` :
`washbasin` (lavabo), `basin` (vasque à poser), `shower` (douche), `shower_tray` (receveur),
`bathtub` (baignoire), `wc` (WC posé), `wall_hung_wc` (WC suspendu), `bidet`, `sink` (évier),
`washing_machine` (lave-linge), `dishwasher` (lave-vaisselle), `water_heater` (ballon d'eau
chaude), `outdoor_tap` (robinet extérieur) ; libellés `plumb-fixture-kind-<type>`. Le type donne
l'article posé par défaut (ses dimensions sont les dimensions par défaut), d'autres articles du
même type (douche 80, 120…), l'adossement au mur et les points de raccordement. Un article d'un
type sanitaire posé par `library.place` est aussi un appareil : `plumb.fixture.list` le liste.
Les appareils se manipulent aussi avec les commandes `object.*`.

Adossement : comme un objet mural de la bibliothèque, un appareil posé à moins de 200 mm d'une
face de mur (mesurés depuis son dos), ou sur le mur imposé par `wall_id`, s'adosse à la face,
devant vers la pièce, et suit le mur quand il bouge.

Raccordements (`cold` eau froide, `hot` eau chaude, `waste` évacuation) : calculés à la lecture
d'après la position, l'orientation et la taille de l'appareil ; position en plan (mm du niveau)
et hauteur au-dessus du sol fini. Valeurs courantes de pose, sans portée réglementaire. Le plan
les marque d'un cercle (eau froide), d'un cercle barré (eau chaude) ou d'un carré (évacuation).

Pièce : celle qui contient le centre de l'appareil. Chevauchement : un appareil dont l'emprise
entre de plus de 1 mm dans un mur est posé quand même, avec l'avertissement
`fixture_overlaps_wall` (un par mur).

## plumb.fixture.place

- En bref : entrée `{doc, level_id, kind, point: [x, y], rotation_deg?, width?, depth?, height?, wall_id?, fixture_id?}` ; dimensions en mm, par défaut celles du type ; sortie `{fixture_id, item_id, point, rotation_deg, size, room_id?, wall_id?, connections: [{kind, point, height}], warnings}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found`, `invalid_input` (type inconnu, dimension nulle)
- Story : S09.1
- Interface (S24.9) : un outil `point` par type de `data/plumbing/fixtures.json` (`sink`, `wc`, `shower`, puis `plumb-<type>`) ; l'aperçu montre l'emprise de l'appareil, R la tourne de 90° (`rotation_deg`) ; un clic près d'un mur passe ce `wall_id`, dos au mur

## plumb.fixture.update

- En bref : entrée `{doc, fixture_id, kind?, point?, rotation_deg?, width?, depth?, height?, wall_id?}` ; un nouveau type prend l'article et les dimensions par défaut de ce type, sauf dimensions données ; un nouveau point ou mur réadosse l'appareil ; une rotation le détache du mur ; sortie `{fixture_id, connections, warnings}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `fixture_not_found` (objet absent ou qui n'est pas un appareil sanitaire), `wall_not_found`, `invalid_input`
- Story : S09.1

## plumb.fixture.delete

- En bref : entrée `{doc, fixture_id}` ; sortie `{}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `fixture_not_found`
- Story : S09.1

## plumb.fixture.list

- En bref : entrée `{doc, level_id?, room_id?}` ; sortie `{fixtures: [{fixture_id, level_id, kind, item_id, room_id?, point, rotation_deg, size, elevation, wall_id?, connections, warnings?}]}` ; par niveau, dans l'ordre de pose
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S09.1

Réseaux d'eau et d'évacuation (S09.2). Un tronçon est une polyligne en 3D d'un réseau (`cold`
eau froide, `hot` eau chaude, `waste` évacuation) posée sur un niveau : points `[x, y, z]` en mm,
`z` altitude de l'axe au-dessus du dessus du plancher du niveau (négative en dessous), diamètre
extérieur et matériau facultatifs. Format v39 (`Level.pipes`).

Raccordement : à la création ou à la mise à jour, une extrémité à moins de 50 mm (en plan) d'un
point de raccordement d'appareil du même réseau y est portée, son altitude gardée ; sinon, une
extrémité à moins de 50 mm (en 3D) d'un autre tronçon du même réseau est portée sur lui. Les
raccordements, le sens d'écoulement, les pentes et les traversées sont recalculés à la lecture : un
tronçon ne suit pas un appareil déplacé.

Sens d'écoulement d'une évacuation : déduit du graphe, jamais de l'ordre de saisie. Un tronçon
raccordé à un appareil s'en éloigne ; un tronçon qui part du bout aval d'un tronçon orienté le
prolonge ; un tronçon qui aboutit ailleurs sur un tronçon orienté s'y déverse. Sans appareil en
amont, l'eau va de l'extrémité la plus haute vers la plus basse. Pente d'un segment : dénivelé sur
longueur en plan, en %, positive quand il descend ; `null` pour une descente plus raide que 45°
(chute).

Référentiel (INV-7) : `<pays>.plumbing.waste_diameter` (diamètre extérieur minimal par type
d'appareil) et `<pays>.plumbing.waste_slope` (`min_slope`, `max_slope` en %). Pack FR : valeurs
usuelles publiques de la NF DTU 60.11, non vérifiées (avertissement `rule_unverified`).

Traversées (pour les métrés) : un mur est traversé quand un segment entre dans son emprise entre
le sol et le haut du mur ; un plancher quand un segment passe le milieu de son épaisseur (plancher
du niveau, ou du niveau au-dessus).

## plumb.pipe.create

- En bref : entrée `{doc, level_id, network, points: [[x, y, z]…], diameter_mm?, material?, pipe_id?}` ; au moins deux points distincts ; une évacuation sans diamètre reçoit le minimum du référentiel pour les appareils en amont ; sortie `{pipe_id, points, connected_to: [fixture_id], diameter_mm?, slope_pct?: [pente|null], crossings?: [{segment, kind: "wall"|"floor", element_id?, point}], warnings?}` ; inverse : `plumb.pipe.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S09.2
- Interface (S24.9) : outil Réseau `plumb-network` (raccourci E, polyligne) : réseau, diamètre (en mm), pente et hauteur de départ dans la barre ; la pente et la hauteur, réglages de l'outil seul, donnent le `z` de chaque point ; le curseur s'accroche aux raccords des sanitaires à moins de 100 mm et en prend la hauteur ; Entrée appelle la commande une fois ; les défauts de `plumb.check` sont tracés sur le plan

## plumb.pipe.update

- En bref : entrée `{doc, pipe_id, points?, diameter_mm?, material?}` ; un nouveau tracé est raccordé comme à la création ; sortie comme `plumb.pipe.create` ; inverse : `plumb.pipe.restore`
- Erreurs : `doc_not_found`, `pipe_not_found`, `invalid_input`
- Story : S09.2

## plumb.pipe.delete

- En bref : entrée `{doc, pipe_id}` ; sortie `{}` ; inverse : `plumb.pipe.restore`
- Erreurs : `doc_not_found`, `pipe_not_found`
- Story : S09.2

## plumb.pipe.restore

- En bref : entrée `{doc, level_id, pipes}` ; remplace les tronçons du niveau (annulation de `plumb.pipe.*`) ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S09.2

## plumb.pipe.list

- En bref : entrée `{doc, level_id?, network?}` ; sortie `{pipes: [{pipe_id, level_id, network, points, diameter_mm?, material?, length_mm, connected_to, upstream?, slope_pct?, crossings?}]}` ; `upstream` : appareils en amont d'une évacuation
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S09.2

## plumb.check

- En bref : entrée `{doc, level_id?}` ; sortie `{issues: [{pipe_id, level_id, segment?, kind: "slope_low"|"slope_high"|"counter_slope"|"diameter_small", severity: "warning"|"error", value, expected?, rule_id?}], warnings?}` ; contre-pente toujours en erreur ; une chute (plus raide que 45°) qui part du milieu d'un tronçon en reçoit l'eau ; si l'eau d'un appareil relié à son pied n'atteint aucune sortie sans remonter, et que son haut en a une, c'est une montée, donc une contre-pente ; tant qu'aucune sortie n'est dessinée, elle descend ; une sortie est un bout libre : une branche en pente vers le haut de la chute n'en est pas une, un tuyau bas à plat en est une, et la montée n'est alors plus signalée ; une montée suivie d'une sortie qui remonte en pente douce n'est pas signalée non plus, car rien ne la distingue d'une branche en attente (#516) ; diamètre comparé au minimum de l'appareil le plus exigeant en amont ; sans règle pour le pays, le contrôle correspondant est sauté (avertissement `rule_missing_for_country`) ; une règle de pente sans maximum ne produit pas de `slope_high` ; une règle de diamètre sans minimum par appareil (`sizing: to_verify`) ne produit pas de `diameter_small` et ajoute l'avertissement `diameter_to_verify` (aussi en sortie de `plumb.pipe.create` et `plumb.pipe.update`, qui ne proposent alors pas de diamètre)
- Story : S09.2, S18.6

## plumb.bom

- En bref : entrée `{doc, group_by?: "room"|"project", waste_pct?}` (défaut `project`, 10 %) ; lecture seule ; sortie `{pipes: [{network, material?, dn?, length_mm, group?}], fittings: [{network, kind: "elbow"|"tee"|"reducer", dn?, dn_small?, qty, group?}], fixtures: [{type, qty, group?, fixture_ids}], waste_pct}` ; longueurs développées en 3D majorées de `waste_pct`, arrondies au mm ; par pièce, chaque segment compte dans la pièce de son milieu ; coude = changement de direction de plus de 10° (sommet d'un tronçon ou deux tronçons bout à bout), té = bout sur le milieu d'un autre tronçon ou trois bouts au même point, réduction = deux tronçons bout à bout de diamètres différents ; le raccord à un appareil ne compte pas
- Erreurs : `doc_not_found`, `invalid_input` (`waste_pct` hors de 0 à 100)
- Story : S09.3

# Domaine kitchen : Cuisine

Meubles de cuisine modulaires (S10.1). Un meuble est un caisson paramétrique d'un niveau (format
v41, `levels[].cabinets`) : type (`base`, `wall`, `tall`, `corner`, `sink`, `drawers`,
`filler`), largeur, hauteur, profondeur, hauteur de pose, façades (porte à charnières `left` ou
`right`, porte relevable `up`, tiroir `pull`). Largeurs standard, fileurs et styles sont dans
`data/kitchen/styles.json` : largeurs 15, 20, 30, 40, 45, 50, 60, 80, 90 et 120 cm (toute autre
largeur est acceptée), fileur de 30 à 100 mm ; style `standard` : meubles bas 870 mm socle compris
et 600 mm de profondeur, meubles hauts de 720 mm posés à 1450 mm et 350 mm de profondeur,
colonnes de 2170 mm (haut des meubles hauts) ; style `haute` plus grand. Dimensions courantes en
France, décrites par le projet ; aucune règle réglementaire.

Un meuble posé près d'un mur s'y adosse (dos à moins de 200 mm de la face) et se colle au meuble
voisin de la même face et de la même rangée s'il en est à moins de 100 mm ; il suit son mur quand
le mur bouge. Un meuble qui chevauche une ouverture de son mur à la même hauteur, un autre meuble
ou un mur est posé quand même et signalé (`cabinet_conflict`). Plan : contour de l'emprise, en
tireté pour un meuble haut, diagonales pour une colonne ; 3D : socle en retrait, caisson et
façades générés.

## kitchen.cabinet.place

- En bref : entrée `{doc, level_id, kind, width_mm, wall_id?, side?, offset?, point?, rotation_deg?, fronts?, height?, depth?, elevation?, row?, style?, cabinet_id?}` ; `wall_id` + `side` + `offset` : posé sur cette face, bord à `offset` du départ du tracé ; `wall_id` + `point` : sur la face de ce mur la plus proche ; `point` seul : adossé à la face la plus proche s'il en est assez près, sinon libre ; dimensions par défaut de la rangée dans le style (`row` : rangée d'un fileur) ; façades par défaut : une porte jusqu'à 60 cm, deux au-delà, deux étages pour une colonne, trois tiroirs pour un meuble à tiroirs ; sortie `{cabinet_id, point, rotation_deg, wall_id?, warnings}` ; `warnings` = conflits `{code: "cabinet_conflict", cabinet_id, kind: "opening"|"cabinet"|"wall", object_id}` ; inverse : `kitchen.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found`, `invalid_input` (largeur ou dimension non positive, `offset` sans `side` ou hors du mur, ni `point` ni `wall_id`, porte `pull` ou tiroir qui n'est pas `pull`, façades d'un fileur, style inconnu)
- Story : S10.1

## kitchen.cabinet.update

- En bref : entrée `{doc, cabinet_id, kind?, width_mm?, height?, depth?, elevation?, fronts?, wall_id?, side?, offset?, point?, rotation_deg?}` ; un nouveau type sans `fronts` prend les façades du type ; une nouvelle position se pose comme avec `kitchen.cabinet.place` ; découpes et appareils suivent leur meuble ; sortie comme `kitchen.cabinet.place` ; inverse : `kitchen.restore`
- Erreurs : `doc_not_found`, `cabinet_not_found`, `wall_not_found`, `invalid_input`
- Story : S10.1

## kitchen.cabinet.delete

- En bref : entrée `{doc, cabinet_id}` ; sortie `{}` ; inverse : `kitchen.restore`
- Erreurs : `doc_not_found`, `cabinet_not_found`
- Story : S10.1

## kitchen.restore

- En bref : entrée `{doc, level_id, cabinets}` ; remet les meubles du niveau tels quels ; annulation commune des commandes `kitchen.*` et du suivi des murs ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.1

## kitchen.run.create

- En bref : entrée `{doc, wall_id, side, from, to, kind: "base"|"wall"|"tall", preferred_widths?, style?, run_id?, cabinet_ids?}` ; remplit la face entre `from` et `to` (mm le long du tracé) avec le moins de modules possible parmi `preferred_widths` (par défaut 30 à 90 cm), puis le plus petit reste ; un reste devient un fileur de 30 à 100 mm, en dernier ; si aucune combinaison ne tombe juste, le module voisin du fileur prend une largeur standard inférieure ; sortie `{run_id, cabinet_ids, widths, fillers: [{cabinet_id, width}], warnings}` ; inverse : `kitchen.restore` (retire tout le linéaire)
- Erreurs : `doc_not_found`, `wall_not_found`, `run_too_short` (aucun module ni fileur ne tombe juste), `invalid_input` (bornes hors du mur ou inversées, largeurs non positives)
- Story : S10.1

## kitchen.list

- En bref : entrée `{doc, level_id?}` ; sortie `{cabinets: [{cabinet_id, level_id, kind, name, width, height, depth, elevation, point, rotation_deg, wall_id?, side?, offset?, fronts, run_id?, conflicts?}], worktops: [{worktop_id, level_id, cabinet_ids, thickness, front_overhang, side_overhangs, material_id?, max_length, min_cutout_edge, top, polygons, joints, cutouts: [{cutout_id, kind, center, width, depth, rotation_deg, polygon}], backsplash?: {backsplash_id, height, height_set?, thickness, material_id?, segments}, warnings?}], worktop_materials: [{id, name, thickness, max_length}], appliances: [{appliance_id, level_id, kind, name, point, rotation_deg, width, depth, height, elevation, host_cabinet_id?, worktop_id?, cutout_id?, needs: {electrical?: {device, circuit, height}, water?: {fixture}}}], standard_widths, styles}` ; `name` = nom du type dans la langue du projet ; `offset` = bord du meuble le plus proche du départ de son mur ; contour, joints, découpes et crédence des plans de travail calculés à la lecture
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.1, S10.2, S10.3

Plans de travail (S10.2). Un plan de travail (format v43, `levels[].worktops`) garde ses réglages
et la liste des meubles bas qu'il couvre ; son contour se calcule à la lecture : union des emprises
des meubles couverts, prolongées du débord avant (20 mm par défaut) et, aux extrémités libres
(aucun autre meuble couvert contre le côté), des débords latéraux gauche et droite vus de face (0
par défaut), moins les murs. Il suit donc les meubles déplacés ; un meuble supprimé sort de la
liste, un meuble bas posé contre un meuble couvert à la même hauteur y entre. Les meubles de même
orientation forment une branche ; la plus longue passe d'un seul tenant, les autres viennent buter
contre elle (joint `corner`). Un morceau plus long que la longueur maximale reçoit des joints
proposés à intervalles égaux (joint `length`, avertissement `worktop_too_long`). Matériaux,
épaisseurs, longueurs maximales et valeurs par défaut dans `data/kitchen/worktops.json` (stratifié
38 mm et 4100 mm par défaut, distance minimale d'une découpe au bord 50 mm, crédence 600 mm et
10 mm d'épaisseur) : valeurs de fabrication courantes décrites par le projet, réglables ; aucune
règle réglementaire. Plan : contour et découpes (catégorie `worktop`, cuve d'évier, foyers de
plaque), joints en tireté (`worktop_joint`), crédence ; 3D : dalle percée posée sur les meubles,
crédence du dessus du plan à sa hauteur.

Avertissements des plans : `{code, worktop_id, cutout_id?, distance?, min?, length?, max_length?,
width?, depth?, usual_width?, usual_depth?}` avec `code` = `worktop_too_long`, `cutout_too_close_to_edge` (découpe plus près du bord que le
minimum), `cutout_outside_worktop` (découpe sortie du plan après un changement de meubles) ou, à la
pose seulement, `cutout_reduced` (découpe plus petite que sa taille courante, faute de place).

## kitchen.worktop.create

- En bref : entrée `{doc, cabinet_ids, thickness_mm?, front_overhang?, side_overhangs?: [gauche, droite], material_id?, max_length_mm?, min_cutout_edge_mm?, worktop_id?}` ; meubles bas posés au sol, d'un même niveau, sans autre plan ; épaisseur par défaut celle du matériau ; `material_id` du catalogue des plans (`laminate` par défaut) ou des matériaux du projet ; sortie `{worktop_id, polygon, polygons, joints: [{kind: "corner"|"length", from, to}], top, warnings}` ; `polygon` = plus grand anneau du contour, `top` = dessus du plan au-dessus du sol fini ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `cabinet_not_found`, `material_not_found`, `invalid_input` (liste vide ou en double, meuble haut ou colonne, meubles de niveaux différents, meuble déjà sous un plan, dimension négative)
- Bureau : outil « Plan de travail » de la palette Cuisine et bains, sur les meubles sélectionnés (bouton Appliquer de la barre de commande ou Entrée)
- Story : S10.2

## kitchen.worktop.update

- En bref : entrée `{doc, worktop_id, cabinet_ids?, thickness_mm?, front_overhang?, side_overhangs?, material_id?, max_length_mm?, min_cutout_edge_mm?}` ; un nouveau matériau du catalogue sans `thickness_mm` prend son épaisseur ; sortie comme `kitchen.worktop.create` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`, `cabinet_not_found`, `material_not_found`, `invalid_input`
- Story : S10.2

## kitchen.worktop.delete

- En bref : entrée `{doc, worktop_id}` ; retire le plan avec ses découpes et sa crédence ; sortie `{}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`
- Story : S10.2

## kitchen.worktop.restore

- En bref : entrée `{doc, level_id, worktops}` ; remet les plans de travail du niveau tels quels ; annulation commune des commandes de plans, découpes et crédences et du suivi des meubles ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.2

## kitchen.cutout.add

- En bref : entrée `{doc, worktop_id, kind: "sink"|"hob"|"other", center: [x, y], width?, depth?, rotation_deg?, cutout_id?}` ; `width` le long du plan, `depth` en travers ; une mesure absente prend la valeur du type (évier 780 × 480, plaque 560 × 490, autre 500 × 400), réduite de moitié au plus pour tenir dans le plan à la distance minimale du bord et à 20 mm des autres découpes ; orientation par défaut celle du meuble sous le centre ; sortie `{cutout_id, width, depth, polygon, warnings}` ; `warnings` = `cutout_too_close_to_edge` (`distance`, `min`), `cutout_reduced` (`width`, `depth`, `usual_width`, `usual_depth`) ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`, `cutout_outside_worktop`, `cutout_overlap` (une autre découpe est au même endroit), `invalid_input`
- Bureau : outil « Découpe », un clic sur le plan de travail pose la découpe, à la largeur disponible ou à la taille tapée dans la barre de commande
- Story : S10.2

## kitchen.cutout.delete

- En bref : entrée `{doc, cutout_id}` ; sortie `{}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `cutout_not_found`
- Story : S10.2

## kitchen.backsplash.create

- En bref : entrée `{doc, worktop_id, height_mm?, thickness_mm?, material_id?, backsplash_id?}` ; crédence le long des bords du plan contre les murs ; sans `height_mm`, du dessus du plan au dessous des meubles hauts qui le surplombent (600 mm s'il n'y en a pas) ; remplace la crédence existante ; sortie `{backsplash_id, height, segments}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`, `material_not_found`, `invalid_input`
- Bureau : outil « Crédence », sur le plan de travail sélectionné
- Story : S10.2

## kitchen.backsplash.delete

- En bref : entrée `{doc, worktop_id}` ; retire la crédence du plan ; sortie `{}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`
- Story : S10.2

Électroménager (S10.3). Un appareil (format v45, `levels[].appliances`) est une boîte
paramétrique : `hob` (plaque), `oven`, `microwave`, `hood` (hotte), `fridge`, `freezer`,
`dishwasher`, `sink` (évier). Il est encastré dans un meuble (il en suit la position ; posé au
nu des façades, sur le socle d'un meuble bas, à 900 mm dans une colonne pour un four ; un
lave-vaisselle est posé au sol), posé sur un plan de travail (plaque et évier y percent leur
découpe liée) ou posé librement. Dimensions, pose, découpe, porte (battante ou abattante, avec
son débattement) et besoins électriques (`device`, `circuit`, `height`) et en eau (`fixture`)
dans `data/kitchen/appliances.json` : valeurs courantes décrites par le projet. Plan : contour et
repère du type (hotte en tireté) ; 3D : pavé, façade seule pour un appareil encastré.

## kitchen.appliance.place

- En bref : entrée `{doc, kind, host_cabinet_id? | worktop_id? | level_id?, point?, attach?, rotation_deg?, width?, depth?, height?, elevation?, power_w?, appliance_id?, cutout_id?}` ; un seul hôte : meuble (encastrement), plan de travail (`point` = centre, sinon au-dessus du meuble sous évier ou du premier meuble où la découpe tient) ou niveau (pose libre, `point` obligatoire) ; `attach: true` avec `level_id` et `point` cherche l'hôte à cet endroit : plan de travail pour une plaque ou un évier (centré sur le meuble visé, réduit à la largeur du meuble et à la place libre), meuble qui convient et encore libre pour les autres (four : meuble bas ou colonne ; lave-vaisselle : meuble bas ; réfrigérateur : colonne ; micro-ondes : tout meuble), sinon mur proche ; sortie `{appliance_id, cutout_id?, point, rotation_deg, elevation, warnings}` ; `warnings` = avertissements de la découpe, dont `cutout_reduced` (une plaque de 600 au bout d'un plan peut passer à 536) ; inverse : `kitchen.appliance.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `cabinet_not_found`, `worktop_not_found`, `host_too_small` (meuble plus étroit que l'appareil, ou fileur), `worktop_required` (`attach` : pas de plan de travail sous le point), `host_unsuitable` (`attach` : le meuble visé ne reçoit pas cet appareil), `host_occupied` (`attach` : il en contient déjà un ; une colonne en empile de différents), `cutout_outside_worktop`, `cutout_overlap`, `invalid_input`
- Interface : outil « Électroménager », type choisi dans la barre de commande, un clic pose (`attach: true`)
- `power_w` : puissance électrique en W, reprise par la nomenclature `appliances` (S17.9) ; elle se change ensuite par `kitchen.appliance.update`
- Story : S10.3

## kitchen.appliance.update

- En bref : entrée `{doc, appliance_id, power_w?}` ; change la puissance électrique d'un appareil posé, en W, reprise par la nomenclature `appliances` ; `null` l'efface, absente elle reste ; sortie `{}` ; inverse : `kitchen.appliance.restore`
- Erreurs : `doc_not_found`, `appliance_not_found`, `invalid_input` (puissance négative)
- Interface : inspecteur d'un appareil sélectionné, champ « Puissance (W) »
- Story : S17.9

## kitchen.appliance.delete

- En bref : entrée `{doc, appliance_id}` ; retire l'appareil et sa découpe liée ; sortie `{}` ; inverse : `kitchen.appliance.restore`
- Erreurs : `doc_not_found`, `appliance_not_found`
- Story : S10.3

## kitchen.appliance.restore

- En bref : entrée `{doc, level_id, appliances, worktops?}` ; remet l'électroménager du niveau (et ses plans de travail si donnés) tel quel ; annulation commune ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.3

## kitchen.check

- En bref : entrée `{doc, level_id?, clearance_mm?, triangle_range_mm?: [min, max]}` ; recommandations d'ergonomie, pas des règles : passage devant chaque meuble posé au sol ou appareil debout jusqu'à l'obstacle le plus proche (meuble, appareil, mur) inférieur à `clearance_mm` (900 par défaut, mesuré entre façades) ; périmètre évier–plaque–réfrigérateur hors de `triangle_range_mm` (3600 à 6600 par défaut) ; débattements de portes de meubles ou d'appareils qui se recouvrent en plan et en hauteur (la porte d'un meuble qui encastre un appareil ne compte pas) ; sortie `{issues: [{kind: "clearance"|"triangle"|"door_clash", value, expected, objects, level_id, severity: "recommendation"}], category: "ergonomics"}`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S10.3

## kitchen.elevations

- En bref : entrée `{doc, level_id, ids?}` ; crée une élévation intérieure (S06.3) par mur et côté portant des meubles de cuisine accrochés, et par pièce si ce mur en borde plusieurs qui en ont (`room_id` de l'élévation), nommée « Élévation cuisine n », avec la cotation automatique (S07.1) ; une élévation qui montre déjà cette pièce sur ce mur est gardée, une élévation dont la pièce a disparu prend celle d'un mur resté sans élévation ; sortie `{view_ids, created}` ; annulation : élévations et cotations d'avant. Toute élévation intérieure dessine la cuisine posée contre le mur regardé (meubles, plans de travail, crédences, appareils) et y reporte les prises, sorties de câble et raccordements d'eau, par-dessus les meubles ; sa cotation ajoute les largeurs de modules (`module_widths`, sous le sol pour la rangée basse et les colonnes, au-dessus des meubles hauts), les hauteurs du plan de travail, de la crédence et des meubles hauts (`fitting_heights`) et la hauteur de chaque point de service depuis le sol (`service_height`). Calculés à la lecture : ils suivent chaque déplacement.
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S10.4

## kitchen.services.sync

- En bref : entrée `{doc, level_id, create?, worktop_outlets?, ids?}` ; compare les besoins des appareils (`needs` de `data/kitchen/appliances.json`) aux appareils électriques (S08.1) et sanitaires (S09.1) du niveau à moins de `services.match_distance` (1000 mm) de l'appareil ; un point couvre un besoin (un bloc de n prises en couvre n) ; une prise commandée couvre un besoin de prise, une prise 32 A un besoin de plaque. Avec `create: true`, crée les points manquants : point électrique au dos de l'appareil, accroché au mur proche, à la hauteur du besoin (`elec.place`) ; appareil sanitaire du type demandé à la place, à l'orientation et à la taille de l'appareil, accroché au mur de son dos (`plumb.fixture.place`) ; aucun mur pour un appareil en îlot ; et, avec `worktop_outlets: n`, des prises à `services.worktop_outlet_height` (1100 mm) réparties le long des bords des plans de travail contre les murs, jusqu'à n prises (les prises déjà au-dessus du plan comptent). Sortie `{missing: [{appliance_id, appliance_kind, need: {kind: "electrical", device, height}|{kind: "water", fixture}}], created, conflicts: [{kind: "behind_wall_cabinet"|"in_cutout", object_id, obstacle_id, cutout_id?}]}` : besoins restés sans point après la commande ; point derrière un meuble haut (dans son emprise et sa hauteur) ou dans une découpe (dans son rectangle, à `services.cutout_band` près de la hauteur du plan). Une seule entrée d'historique ; les appareils existants ne sont jamais modifiés. Le nombre réglementaire de prises est contrôlé par S08.4.
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input` (`worktop_outlets` sans `create`)
- Story : S10.4

# Domaine template : Gabarits

Un gabarit est un point de départ de projet. Gabarit fourni : `maison-individuelle` (RDC et R+1,
calques par défaut). Gabarits de l'utilisateur : archives `.plancraft` du stockage de
l'application (`templates/<id>.plancraft`), nommés par le nom de leur projet. Un gabarit ne garde
jamais la fiche client ni l'adresse du chantier.

## template.list

- En bref : entrée `{language?}` (langue des noms des gabarits fournis, défaut `fr`) ; sortie `{templates: [{template_id, name, source: "builtin"|"user"}]}`
- Story : S01.6

## template.save

- En bref : entrée `{doc, name, include_objects?}` ; enregistre le projet comme gabarit de l'utilisateur : niveaux, calques, préférences, bibliothèques et fiche concepteur (avec son logo) ; avec `include_objects: true`, les objets dessinés aussi ; nom unique sans tenir compte de la casse ; sortie `{template_id}` ; hors historique
- Erreurs : `doc_not_found`, `template_name_taken`, `io_error`
- Story : S01.6

# Domaine elevation : Élévations

Façades et élévations intérieures (S06.3). Le projet garde la définition de chaque élévation
(direction ou mur et côté, profondeur, échelle) ; le dessin est recalculé depuis le modèle à
chaque lecture et suit donc toute modification. Projection orthogonale, arêtes cachées retirées,
sortie vectorielle (`elevation.drawing`) ; l'identifiant d'une élévation sert aussi de vue pour
`view.render`. Repère du dessin : `u` en mm depuis le bord gauche, `z` altitude absolue. Un repère
(triangle et nom) est dessiné en plan pour chaque élévation.

## elevation.create

- En bref : entrée `{doc, kind: "facade"|"interior", direction?: "north"|"east"|"south"|"west"|degrés, all_facades?, wall_id?, side?: "left"|"right", room_id?, wall_offset?, depth?, name?, scale?}` ; sortie `{view_ids}` ; inverse : `elevation.restore`
- Direction en degrés : azimut depuis le nord (axe `+y`), sens horaire ; `wall_id` à la place de `direction` : la façade regardée de dehors, du côté du mur sans pièce, sinon de celui d'où l'on croise un nombre pair de murs, sinon de `side` ; `all_facades` crée les quatre façades selon les axes principaux des murs. Intérieure : le mur vu depuis son côté `side` (dans le sens du tracé), bornée par la pièce de ce côté : `room_id` si le mur en borde plusieurs, à défaut celle devant laquelle tombe `wall_offset` (mm depuis le départ du mur, point cliqué par l'outil Élévation), à défaut celle du milieu du mur. Si la pièce choisie n'est plus devant le mur, celle du milieu est montrée, et une note sous le dessin le dit si le mur en borde plusieurs.
- Façade : un mur et une direction ensemble, ou aucun des deux, ou `room_id` ou `wall_offset` : `invalid_input`.
- Story : S06.3

## elevation.update

- En bref : entrée `{doc, view_id, depth?: mm|null, name?, scale?, room_id?: pièce|null}` ; sortie `{view_id}` ; inverse : `elevation.restore`
- Story : S06.3

## elevation.delete

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `elevation.restore`
- Story : S06.3

## elevation.restore

- En bref : inverse commun des commandes `elevation.*` : remet la liste complète des élévations
- Story : S06.3

## elevation.list

- En bref : entrée `{doc}` ; sortie `{elevations: [{id, name, kind, azimuth?, wall_id?, side?, room_id?, depth?, scale}]}`
- Story : S06.3

## elevation.drawing

- En bref : entrée `{doc, view_id}` ; sortie `{view_id, name, scale, paper_mm: [largeur, hauteur], drawing: {lines: [{a, b, kind: "visible"|"cut"|"level", object_id?}], texts: [{at, text, height_mm}], bbox}}`
- Murs alignés : pas de trait vertical entre deux faces d'un même plan qui portent le même matériau de parement ; le trait reste au décroché de hauteur, au changement de plan ou de matériau
- Façade : altitude de chaque niveau, puis hauteurs d'égout et de faîtage de chaque toiture ; ce qui est sous le sol fini ne se dessine pas, sauf si une porte y est vue (tirets, sans couleur)
- Au rendu (image, feuille, PDF, DXF), chaque surface de façade prend la couleur de son matériau, à défaut une couleur par famille : mur, toiture, vitrage, porte
- Story : S06.3

# Domaine section : Coupes

Coupes verticales (S06.4). Le projet garde la définition de chaque coupe (niveau de tracé, ligne,
sens de vue, profondeur, échelle) ; le dessin est recalculé depuis le modèle à chaque lecture et
suit donc toute modification. La ligne est intersectée avec chaque couche des murs (raccords
compris, ouvertures percées à leur hauteur), des planchers (trémies retirées) et avec les marches
des escaliers : une partie coupée par couche, avec son matériau, contour en trait fort ; au rendu,
chaque partie reçoit la hachure de son matériau, et une couche plus mince que 0,5 mm sur le papier
est remplie sans hachure. Au-delà du plan, murs, planchers et marches sont dessinés en trait fin
jusqu'à la profondeur réglée, arêtes cachées retirées (méthode des élévations). Traits de niveau et
altitudes de part et d'autre. Ligne brisée : les segments parallèles au premier sont des plans de
coupe, les autres des décrochements qui ne coupent rien. Repère du dessin : `u` en mm depuis le
point de la ligne le plus à gauche de l'observateur, `z` altitude absolue. L'identifiant d'une
coupe sert de vue pour `view.render` ; en plan, chaque niveau montre la ligne de coupe en tirets,
ses extrémités en trait fort, une flèche dans le sens de vue et le nom à chaque bout.

## section.create

- En bref : entrée `{doc, level_id, line: [[x, y]…], look: "left"|"right", depth?, name?, scale?, view_id?}` ; sortie `{view_id}` ; inverse : `section.restore`
- `look` : côté regardé dans le sens du premier segment ; nom automatique `A`, `B`, `C`… (puis `A2`…) ; points confondus à moins de 1 mm fusionnés, `invalid_section_line` s'il reste moins de deux points ; profondeur absente : sans limite ; échelle par défaut 1:50.
- Story : S06.4

## section.update

- En bref : entrée `{doc, view_id, line?, look?, depth?: mm|null, name?, scale?}` ; sortie `{view_id}` ; inverse : `section.restore`
- Story : S06.4

## section.delete

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `section.restore`
- Story : S06.4

## section.restore

- En bref : inverse commun des commandes `section.*` : remet la liste complète des coupes
- Story : S06.4

## section.list

- En bref : entrée `{doc}` ; sortie `{sections: [{id, name, level_id, line, look, depth?, scale}]}`
- Story : S06.4

## section.drawing

- En bref : entrée `{doc, view_id}` ; sortie `{view_id, name, scale, paper_mm: [largeur, hauteur], drawing: {cuts: [{polygon, material_id?, object_id, thickness}], lines: [{a, b, kind: "visible"|"cut"|"level", object_id?}], texts: [{at, text, height_mm}], bbox}}`
- `thickness` : plus petite dimension de la partie coupée, en mm ; marches d'un escalier coupé : une seule partie au profil en marches.
- Story : S06.4

# Domaine sheet : Feuilles de mise en page

Feuilles de mise en page (S11.1) : formats ISO 216 A4 (210 × 297) à A0 (841 × 1189) ou format
personnalisé en mm (5000 mm de côté au plus), portrait (grand côté vertical) ou paysage, marges
réglables (10 mm par défaut) et cadre tracé à leur distance des bords. Repère d'une feuille : mm
papier, origine au coin bas gauche, `y` vers le haut. Le numéro d'une feuille est sa place dans le
projet, à partir de 1 : réordonner ou supprimer renumérote les autres. Le projet ne garde que les
réglages ; le dessin de la feuille est recalculé depuis le modèle à chaque lecture, par une scène
vectorielle unique (`plancraft_render::sheet::sheet_scene`) qui sert à l'écran (`view.render` de
la feuille) et servira à l'export PDF (S11.3). Formats ANSI et échelles impériales : S22.5 ;
cartouche : S11.2.

## sheet.create

- En bref : entrée `{doc, name, format: "A4"|"A3"|"A2"|"A1"|"A0"|"custom", width_mm?, height_mm?, orientation: "portrait"|"landscape", margins_mm?: mm|[haut, droite, bas, gauche], sheet_id?}` ; sortie `{sheet_id, number}` ; inverse : `sheet.restore`
- `width_mm` et `height_mm` seulement (et obligatoirement) pour `custom` ; ils sont rangés selon l'orientation. Marges qui ne laissent aucun cadre : `invalid_input`.
- Story : S11.1

## sheet.update

- En bref : entrée `{doc, sheet_id, name?, format?, width_mm?, height_mm?, orientation?, margins_mm?, order?}` ; sortie `{sheet_id}` ; inverse : `sheet.restore`
- `order` : nouveau numéro (de 1 au nombre de feuilles) ; les autres feuilles suivent.
- Story : S11.1

## sheet.delete

- En bref : entrée `{doc, sheet_id}` ; sortie `{}` ; inverse : `sheet.restore` ; supprime aussi les fenêtres de vue de la feuille
- Story : S11.1

## sheet.restore

- En bref : inverse commun des commandes `sheet.*` et `viewport.*` : remet la liste complète des feuilles, fenêtres comprises
- Story : S11.1

## sheet.list

- En bref : entrée `{doc}` ; sortie `{sheets: [{sheet_id, number, name, format, orientation, size_mm: [largeur, hauteur], margins_mm, frame_mm: [xmin, ymin, xmax, ymax], viewports: [{viewport_id, view_id, kind: "plan"|"elevation"|"section"|"missing", view_name?, rect_mm, scale?, scale_override?, center?, center_fixed, window?, clipped, hidden_names?}]}]}`
- `scale` : échelle effective ; `window` : partie du dessin visible dans le cadre ; `clipped` : le dessin déborde du cadre et y est rogné ; `hidden_names` : noms de repères de coupe ou d'élévation trop grands pour le cadre, non dessinés ; `missing` : l'élévation ou la coupe posée a été supprimée (cadre vide).
- Story : S11.1

## sheet.table.move

- En bref : entrée `{doc, table_id, position: [x, y]}` (coin haut gauche, mm papier, arrondi au 0,1 mm) ; sortie `{table_id, position}` ; annulation `sheet.restore`
- Erreurs : `table_not_found` (tableau posé nulle part, projet inchangé) ; `invalid_input` (`/position` hors de la feuille)
- L'éditeur de feuilles du bureau l'appelle une seule fois au relâchement d'un tableau glissé ; il pose les vues par `viewport.add` et les nomenclatures par `schedule.place` au point cliqué
- Story : S24.11

# Domaine viewport : Fenêtres de vue

Fenêtres de vue (S11.1) : une vue enregistrée (S06.6, dessinée en plan avec son niveau, ses
calques, sa phase et sa légende de phase), une élévation (S06.3) ou une coupe (S06.4) posée dans un
cadre `[x, y, largeur, hauteur]` de la feuille. Un point du dessin va au centre du cadre plus son
écart au centre de la vue divisé par l'échelle : une longueur L du modèle mesure L / échelle sur la
feuille. Échelles proposées 1:5, 1:10, 1:20, 1:50, 1:100, 1:200, 1:500, et toute échelle entière
libre ; sans échelle, celle de la vue. Sans centre réglé, la fenêtre centre l'emprise des objets du
niveau de la vue (limitée à son cadrage enregistré), ou le dessin entier d'une élévation ou d'une
coupe, recalculé quand le modèle change. Le dessin est rogné au cadre ; s'il déborde, l'avertissement
`viewport_clipped` le signale. Un nom de repère de coupe ou d'élévation trop grand pour la fenêtre
n'est pas dessiné : l'avertissement `marker_name_hidden` donne son nom. Le dessin d'une feuille utilise le style standard ; la vue 3D
arrivera avec S06.2.

## viewport.add

- En bref : entrée `{doc, sheet_id, view_id, rect_mm: [x, y, largeur, hauteur], scale?: "1:50"|50, center?: [x, y], networks?: ["electrical"|"plumbing"], viewport_id?}` ; sortie `{viewport_id, warnings}` ; inverse : `sheet.restore`
- Cadre vide ou hors de la feuille : `invalid_input`.
- `networks` (S08.7) : réseaux dessinés par-dessus la vue, le bâtiment en gris. Sur une coupe ou une élévation, `plumbing` ajoute les conduites et `electrical` le cheminement de principe (`elec.route.list`), à leur altitude ; sur un plan, `electrical` ajoute le cheminement du niveau. Une mention sous l'échelle nomme chaque réseau.
- La vue garde son style ; son nom et son échelle s'écrivent centrés en bas du cadre. Un plan de métier (`electricite`, `plomberie`, `toiture`) laisse de côté les repères de coupe et d'élévation. Le style `toiture` écrit la pente de chaque pan, en degrés et en pourcentage, à côté d'une flèche dans le sens de l'écoulement.
- Story : S11.1

## viewport.update

- En bref : entrée `{doc, viewport_id, rect_mm?, scale?: "1:50"|50|null, center?: [x, y]|null, networks?}` ; sortie `{viewport_id, warnings}` ; inverse : `sheet.restore`
- `null` rend l'échelle de la vue ou le centrage automatique ; `networks` vide : aucun réseau.
- Story : S11.1

## viewport.delete

- En bref : entrée `{doc, viewport_id}` ; sortie `{}` ; inverse : `sheet.restore`
- Story : S11.1

# Domaine dimension : Cotes

Cotation automatique (S07.1). Le projet garde, par niveau (vue plan) ou par élévation, les options
de la cotation automatique et le style des cotes (`dimensions` du projet) ; les cotes sont
recalculées depuis les murs et les ouvertures à chaque lecture : elles suivent toujours le modèle,
et relancer `dimension.auto` ne remplace que les cotes automatiques. `view_id` désigne une vue plan
de la session (son niveau actif) ou une élévation. En plan, quatre côtés selon les axes principaux
du bâtiment, trois chaînes par côté de l'intérieur vers l'extérieur (ouvertures, décrochements,
hors tout), une face de biais cotée parallèlement à elle-même ; en élévation, hauteurs des niveaux
et allège et hauteur de chaque baie vue. Les textes sont placés sans se recouvrir : glissés le long
de la cote, passés de l'autre côté de la ligne ou au-delà d'une extrémité, sinon éloignés avec une
ligne de rappel.

## dimension.auto

- En bref : entrée `{doc, view_id, exterior?, interior?, openings?, opening_heights?}` (options vraies par défaut) ; sortie `{created, removed}` (cotes et notes automatiques après et avant) ; inverse : `dimension.restore`
- `opening_heights` écrit près de chaque fenêtre « largeur × hauteur / all. allège » (`120 × 125 / all. 95`).
- Story : S07.1

## dimension.auto_style

- En bref : entrée `{doc, view_id, arrow?: "tick"|"arrow"|"dot", text_mm?, unit?: "cm"|"mm"|"m", precision?, offset_mm?}` ; sortie `{view_id, style}` ; inverse : `dimension.restore`
- Style par défaut : traits obliques, textes de 2,5 mm, chaînes tous les 8 mm (mm papier), unité d'affichage du projet (centimètres en France) au pas de 1. `precision` est le pas d'arrondi dans l'unité ; une demi-unité s'arrondit au-dessus (3425 mm au centimètre : `343`).
- Story : S07.1

## dimension.restore

- En bref : inverse commun des commandes `dimension.*` : remet la cotation de toutes les vues
- Story : S07.1

## dimension.list

- En bref : entrée `{doc, view_id}` ; sortie `{target_id, auto?, style, dimensions: {dimensions: [{kind, a, b, line, value, label: {text, at, angle, height, width, leader?, forced?}, objects, id?, arc?}], notes: [{object_id, label}]}, manual: {dimensions, marks: [{id, at, elevation, label}]}}`
- `kind` : `exterior_openings`, `exterior_steps`, `exterior_overall`, `interior`, `opening`, `level_heights`, `opening_heights` ; cotes manuelles (S07.2) : `linear`, `angular`, `radius`. Points en mm du niveau, ou `[u, z]` du dessin d'une élévation.
- Story : S07.1

## dimension.anchor_at

- En bref : entrée `{doc, view_id, point, tolerance_mm, screen_filters?}` ; sortie `{anchor?: {object_id, ref}, point}` : accroche d'objet la plus proche du point dans la tolérance (extrémités, coins et milieu des murs ; bords et milieu des ouvertures), au point exact de l'objet ; au-delà, pas d'`anchor` et le point donné revient tel quel (point libre). `screen_filters: true` ignore les objets masqués à l'écran (S24.21). Élévation : points libres seulement. L'interface convertit sa tolérance de 10 px écran en mm selon le zoom. Lecture seule
- Outils du métier Cotation (S24.10) : `dimension` (linéaire, Tab change l'orientation), `dimension-angular` (deux murs non parallèles), `dimension-radius` (trois points), `annotation-text` (champ de texte en place), `annotation-leader` (cible puis texte), `level-mark` ; geste `anchors`. Le décalage d'une cote posée à la souris est la distance du troisième clic, ramenée en mm papier à l'échelle de la vue
- Story : S24.10

## dimension.create

- En bref : entrée `{doc, view_id, kind: "linear"|"angular"|"radius", anchors: [{object_id, ref?} | {point}], orientation?: "aligned"|"horizontal"|"vertical", offset_mm?, override_text?}` ; sortie `{dimension_id, value}` (mm, ou degrés pour une cote angulaire) ; inverse : `dimension.restore`
- Cote manuelle (S07.2) : deux accroches (linéaire), deux murs (angulaire, `object_id` sans `ref`), trois points d'un arc (rayon). `ref` d'un mur : `start`, `end` (ligne tracée), `start_left`, `start_right`, `end_left`, `end_right` (coins des faces, raccords compris), `center` ; d'une ouverture : `start`, `end`, `center`. Un point libre ne suit pas les objets. Valeur et position recalculées à chaque lecture ; supprimer un objet accroché supprime la cote dans la même opération (une annulation remet les deux). Dans une élévation, accroches par points libres `[u, z]` seulement.
- `offset_mm` : décalage de la ligne de cote en mm papier (8 par défaut ; positif à gauche de la direction de cote), rayon de l'arc d'une cote angulaire. `override_text` s'affiche souligné à la place de la valeur.
- Story : S07.2

## dimension.update

- En bref : entrée `{doc, dimension_id, offset_mm?, override_text?: texte|null, orientation?}` ; sortie `{dimension_id}` ; inverse : `dimension.restore`
- Une orientation qui mesurerait zéro est refusée (`dimension_empty`) : la cote ne se verrait plus
- Calque des cotes verrouillé : poser, modifier, supprimer une cote ou un repère et régler la cotation automatique sont refusés (`layer_locked`) ; une cote part quand même avec le mur qu'elle mesure. De même, calque des textes verrouillé, pour les textes, repères fléchés et légendes
- Story : S07.2

## dimension.delete

- En bref : entrée `{doc, dimension_id}` (cote manuelle ou repère d'altitude) ; sortie `{}` ; inverse : `dimension.restore`
- Story : S07.2

## dimension.temporary

- En bref : entrée `{doc, object_id}` (mur ou ouverture) ; sortie `{level_id, dimensions: [{id, value, from, to, other_id?}]}` ; lecture seule, rien n'est enregistré
- `id` : mur `length` (ligne tracée), `neighbor_left`, `neighbor_right` (distance libre, face à face, au mur parallèle le plus proche de chaque côté du tracé, mesurée au milieu de la partie commune ; `other_id` : ce mur) ; ouverture `width`, `offset_start`, `offset_end` (du début du mur au tableau, du tableau à la fin du mur). Valeurs en mm, points en mm du niveau.
- Pour piloter une cote, l'interface appelle `wall.update` ou `opening.update` avec la valeur voulue (outil `TemporaryTool` de la vue plan) : longueur → fin du mur déplacée, début fixe ; distance à un voisin → mur sélectionné déplacé parallèlement ; largeur → bord de départ fixe ; distance à une extrémité → ouverture déplacée.
- Story : S07.4

# Domaine level_mark : Repères d'altitude

Repères d'altitude (S07.2), rangés avec la cotation de leur vue ; supprimés par `dimension.delete`.

## level_mark.create

- En bref : entrée `{doc, view_id, point?: [x, y], object_ref?: {object_id, ref?}}` ; sortie `{mark_id, elevation_mm}` ; inverse : `dimension.restore`
- Altitude par rapport au zéro du projet, recalculée à chaque lecture : en plan, un point vise le dessus du plancher du niveau de la vue ; un mur, son pied (`ref: "top"` : son haut) ; une ouverture, son allège (`ref: "head"` : son linteau) ; un plancher, son dessus. En élévation, `point: [u, z]` vise l'altitude `z`. Affichage signé en mètres à deux décimales (`+2,70`, `-2,40`).
- Story : S07.2

# Domaine view : Vue

État d'affichage d'un document : la vue plan `plan` et la vue 3D `3d` (S06.2), créées avec le projet. Longueurs
en millimètres, repère du projet (y vers le haut). Le zoom 1 montre le plan à sa taille papier
(échelle `1:50` par défaut, 96 pixels par pouce) ; les traits sont en millimètres papier. Seul
`view.plan.set` entre dans l'historique : zoomer, déplacer et cadrer ne s'annulent pas. Styles
fournis : `standard` (murs hachurés), `electricite` (murs en gris clair, symboles électriques en
noir) et `plomberie` (murs en gris clair, appareils sanitaires et réseaux en noir).

Vues enregistrées (S06.6) : réglages nommés rangés dans le projet (niveau, calques visibles, phase,
échelle, style, cadrage), sans copie du modèle. Un projet neuf en reçoit cinq : Plan général,
Électricité, Plomberie, Démolition (phase `demolition`) et Projet (phase `project`). Leur
identifiant sert aussi de vue à `view.render`. La phase est rangée dès maintenant ; les objets
seront filtrés et habillés selon elle avec les phases d'objets (E16).

## view.plan.set

- En bref : entrée `{doc, view_id, level_id?, cut_height?, style_id?, scale?: "1:50", grid?, viewport?: [largeur, hauteur], roof_plan?}` ; sortie `{view_id, roof_plan}` ; inverse : `view.plan.set` aux valeurs précédentes
- `roof_plan: true` (S24.23) remplace le niveau par le plan de toiture : tous les toits vus de dessus, du plus bas au plus haut, avec leurs pentes, sur les murs qu'ils couvrent en gris ; la vue se cadre sur les toits. Donner `level_id` ou `roof_plan: false` revient au niveau et à son cadrage. `level.list` ne change pas : la toiture n'est pas un niveau. `view.render` avec `level_id` ou `object_ids` rend le niveau, même dans ce plan
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `roof_not_found` (projet sans toiture), `style_not_found`, `invalid_scale`
- Story : S06.1, S24.23

## view.show_level

- En bref : entrée `{doc, view_id, level_id?}` ; montre le niveau `level_id`, ou le plan de toiture (S24.23) sans `level_id` ; sortie `{view_id, roof_plan}` ; sans annulation : ni le projet, ni son historique, ni les opérations à rétablir ne changent
- C'est la commande du choix de niveau de l'application ; `view.plan.set` règle le même niveau comme une opération annulable, avec le style, l'échelle et la hauteur de coupe
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `roof_not_found` (projet sans toiture)
- Story : S24.6, S24.23

## view.get

- En bref : entrée `{doc, view_id}` ; sortie `{view_id, level_id, cut_height, style_id, scale, grid, center, zoom, viewport, visible, grid_step, roof_plan}` ; dans le plan de toiture, `level_id` est le niveau que couvre le toit le plus haut ; sans niveau choisi, `level_id` est celui le plus proche de l'altitude 0 ; `visible` = emprise `[xmin, ymin, xmax, ymax]` à l'écran, `grid_step` = pas de grille en mm
- Story : S06.1

## view.zoom

- En bref : entrée `{doc, view_id, factor, center?: [x, y]}` ; le point `center` (centre de la fenêtre par défaut) reste fixe à l'écran ; zoom borné entre 0,01 et 1 000 ; sortie `{view_id, zoom}`
- Story : S06.1

## view.pan

- En bref : entrée `{doc, view_id, dx, dy}` en mm ; déplace le centre de la vue ; sortie `{view_id}`
- Story : S06.1

## view.fit

- En bref : entrée `{doc, view_id, object_ids?}` ; cadre les objets donnés (murs, pièces : S24.7 ; parcelle : S24.15 ; dalles et toitures : S24.20 ; faux plafonds : #696 ; repères de désordre : S24.19, ouvertures et fenêtres de toit : S24.20, avec 2 m autour) ou tout le niveau affiché, avec 5 % de marge ; niveau vide : la parcelle, sinon cadre de 10 × 10 m autour de l'origine ; sortie `{view_id, bbox}`
- Erreurs : `doc_not_found`, `view_not_found`, `object_not_found`
- Story : S06.1

## view.render

- En bref : image PNG d'une vue pour une IA ; entrée `{doc, view?: "plan"|view_id, level_id?, bbox?, object_ids?, width?, height?, labels?, screen_filters?}` ; sortie `{png_base64, width, height, scale, level_id, bbox}` ; taille par défaut 1024 × 768, 4096 pixels de côté au plus ; cadrage sur la zone, sur les objets (leur niveau par défaut) ou, sans l'un ni l'autre, sur tout le niveau ; `labels: true` superpose en bleu l'identifiant court de chaque objet visible ; par MCP, l'image est aussi rendue en contenu image du résultat ; `view` peut être l'identifiant d'une élévation (S06.3) ou d'une coupe (S06.4) : dessin cadré en entier, sans grille ; `screen_filters: true` ne dessine que les métiers montrés à l'écran (S24.21), tous sinon ; `view` peut aussi être l'identifiant d'une feuille (S11.1) : toute la feuille au 1:1 en mm papier (`scale` `1:1`, `bbox` `[0, 0, largeur, hauteur]`), image aux proportions du papier, grand côté de 2048 pixels par défaut ; `view: "3d"` rend la vue 3D (S06.2) en perspective avec ombres, `scale: "perspective"`, depuis la caméra de la vue ou, avec `object_ids` ou `bbox`, cadrée automatiquement dessus ; `level_id` n'y montre que ce niveau ; commande enregistrée avec le rendu (`plancraft_render::command::registry`), pas dans le registre sans GPU ; dans le navigateur, images 2D dessinées par le rendu logiciel du cœur (mêmes maillages, même échantillonnage), vue `3d` pas encore disponible (`render_unavailable`)
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `object_not_found`, `image_too_large`, `render_too_large` (navigateur, plus de 8192 pixels de côté), `render_unavailable` (aucun adaptateur graphique, même logiciel)
- Story : S02.4, S06.2 (vue `3d`), S14.22 (navigateur)

## view.app

- En bref : vue du projet dans le client IA (extension MCP Apps) ; entrée `{doc, mode?: "plan"|"3d", level_id?, image?: bool, width?, height?}` ; sortie `{resource_uri, doc, mode, level_id?, image_png?, summary}` ; `resource_uri` = `ui://plancraft/view`, ressource d'interface HTML autonome (type `text/html;profile=mcp-app`, sans réseau, CSP stricte) que l'outil MCP désigne dans `_meta.ui.resourceUri` ; `summary` résume le projet dans sa langue (niveaux, murs, ouvertures, pièces) ; `image: true` (par défaut) rend aussi l'image PNG de la vue (comme `view.render`) ; par MCP, un client qui déclare l'extension `io.modelcontextprotocol/ui` reçoit le résumé seul (la vue demande ses images par `view.render`), un autre client l'image et le résumé en contenu ; la vue ne passe que par des outils : `view.render`, `view.plan.pick`, `view.3d.pick`, `view.3d.orbit` (glisser en 3D) et `selection.set`, puis transmet l'objet cliqué à l'agent (`ui/update-model-context`) ; CLI : image PNG en base64 seulement ; lecture seule
- Erreurs : `doc_not_found`, `level_not_found`, `image_too_large`, `render_unavailable`
- Story : S02.8

## view.plan.pick

- En bref : entrée `{doc, view?: "plan"|view_id, level_id?, pixel: [x, y], viewport?: [largeur, hauteur], screen_filters?}` (1 024 × 768 par défaut, comme `view.render`) ; sortie `{object_id?, category?, point}` : l'objet sous le pixel d'une image de `view.render` rendue avec les mêmes `view`, `level_id`, `screen_filters` et taille (même cadrage), à 4 pixels près, le plus récent dessiné en cas de recouvrement (un mur passe devant la pièce qu'il borde) ; `category` = catégorie dessinée (`wall`, `opening`, `room`…) ; `point` = point cliqué en mm ; rien hors des objets ; sans GPU ; enregistrée avec le rendu
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `image_too_large`
- Story : S02.8

## view.export

- En bref : entrée `{doc, view: "plan"|"elevation"|"section"|"3d", view_id?, level_id?, format: "svg"|"png", path, scale?, width_px?, height_px?, background?: "white"|"transparent"}` ; sortie `{path, width, height, unit, scale}` (mm pour le SVG, pixels pour le PNG) ; sans annulation (fichier écrit)
- Vue prise comme `view.render` la dessine : plan (vue ouverte ou enregistrée, `plan` par défaut), élévation ou coupe (`view_id` obligatoire), vue 3D (`3d` par défaut, PNG seulement) ; dessin entier avec une marge, sans grille ni niveau fantôme
- SVG : tracés vectoriels en mm du projet, taille physique = étendue ÷ échelle (`scale` imposée ou celle de la vue ; elle fixe aussi la taille des annotations) ; un groupe nommé par catégorie (`walls`, `dimensions`, `labels`, `rooms`…, avec son nom traduit en `<title>`) ; textes en vrais textes (police DejaVu Sans déclarée), éditables ; calques de fond non repris
- PNG : `width_px` et `height_px`, un seul : l'autre aux proportions du dessin, aucun : grand côté de 2048 pixels (3D : 16:9) ; 16 384 pixels de côté au plus, rendus par tuiles au-delà de la taille de texture du GPU ; fond blanc par défaut (ciel en 3D), `transparent` : canal alpha
- Commande longue : servie en tâche aux clients MCP qui le demandent
- Navigateur (S14.22) : fichier écrit dans la mémoire de la page puis proposé au téléchargement ; PNG dessiné par le rendu logiciel, 8192 pixels de côté au plus ; PNG de la vue 3D pas encore disponible (`render_unavailable`)
- Erreurs : `unsupported_view` (3D en SVG), `image_too_large` (chemin `/width_px` ou `/height_px`), `render_too_large` (navigateur, plus de 8192 pixels de côté, chemin `/width_px`), `invalid_input` (`view_id` manquant), `view_not_found`, `level_not_found`, `invalid_scale`, `render_unavailable`, `io_error`
- Story : S12.10, S14.22

## view.save

- En bref : entrée `{doc, name, from_view_id?, level_id?, layers?, phase?: "existing"|"demolition"|"project"|"overlay", scale?: "1:50", style_id?, bbox?: [xmin, ymin, xmax, ymax], view_id?}` ; sortie `{view_id}` ; inverse : `view.restore`
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Les réglages partent de la vue ouverte `from_view_id` (`plan` par défaut) : niveau affiché, calques non masqués (absent s'il n'y a rien de masqué : tous les calques, même ceux créés ensuite), phase, échelle, style, partie visible ; les champs donnés les remplacent. Nom unique sans tenir compte de la casse.
- Plan de toiture affiché : refusé sans `level_id` (`roof_view_not_saved`), une vue enregistrée montre un niveau
- Erreurs : `doc_not_found`, `view_not_found`, `roof_view_not_saved`, `view_name_taken`, `level_not_found`, `layer_not_found`, `style_not_found`, `invalid_scale`, `invalid_input`
- Story : S06.6

## view.update

- En bref : entrée `{doc, view_id, name?, level_id?, layers?, phase?, scale?, style_id?, bbox?}` ; `null` pour `level_id`, `layers`, `phase` ou `bbox` remet « celui de la vue où elle est appliquée », « tous les calques », « tous les objets » ; sortie `{view_id}` ; inverse : `view.restore`
- Story : S06.6

## view.delete

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `view.restore` ; refus `view_in_use` si la vue est posée sur une feuille (S11.1) : retirer d'abord la fenêtre de vue.
- Story : S06.6

## view.restore

- En bref : entrée `{doc, views}` ; remet la liste des vues enregistrées (annulation des trois commandes ci-dessus)
- Story : S06.6

## view.list

- En bref : entrée `{doc}` ; sortie `{views: [{view_id, name, kind: "plan", builtin?, level_id?, layers?, phase?, scale: "1:50", style_id, bbox?}]}`
- Story : S06.6

## view.apply

- En bref : entrée `{doc, view_id, target_view_id?}` (vue ouverte, `plan` par défaut) ; sortie `{}` ; état d'affichage seulement, hors historique
- Recopie niveau (s'il est enregistré et existe encore), calques masqués (tous les calques hors des visibles), phase, échelle, style ; cadre `bbox` s'il est enregistré. `view.get` rend aussi `phase`.
- Story : S06.6

## view.set_ghost_level

- En bref : entrée `{doc, view_id, ghost_level_id}` ; `ghost_level_id` vaut l'identifiant d'un niveau, `"below"` (niveau immédiatement inférieur au niveau affiché), `"above"` (immédiatement supérieur) ou `null` (plus de fantôme) ; le fantôme suit le niveau affiché, il disparaît s'il n'y a pas de niveau voisin ou si le niveau choisi est le niveau affiché ; dessiné en contours bleu-gris (style `ghost`), sans fonds ni repères, jamais sélectionnable ; l'outil mur s'accroche à ses extrémités et à ses faces (`wall_snap_targets`) ; `view.get` rend `ghost` et `ghost_level_id` ; `view.render` le dessine ; sortie `{view_id}` ; annulation : valeur précédente
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`
- Story : S01.8

## view.visibility.get

- En bref : entrée `{doc, view_id}` ; sortie `{trades: [{id, visible, partial, count}], hidden, shown}`, un état par métier dans l'ordre des boutons : `structure` (murs, ouvertures, planchers, escaliers, toitures), `rooms` (pièces, étiquettes, calepinages), `electricity`, `water` (réseaux, production d'eau chaude), `kitchen_bath` (aménagement : cuisine, bains, mobilier), `dimensions` (cotes, textes, repères de coupe et d'élévation) ; `count` compte les objets du niveau affiché ; `hidden` : objets masqués un à un ; `shown` : objets montrés un à un alors que leur métier ou leur mur est masqué ; `partial` : le métier n'est montré qu'en partie
- Erreurs : `doc_not_found`, `view_not_found`
- Story : S24.21

## view.visibility.set

- En bref : entrée `{doc, view_id, trades?, hide?, show?}` ; `trades` est la liste des métiers dessinés, les autres sont masqués ; `hide` et `show` masquent ou montrent des objets un à un (un mur emporte ses ouvertures, niches et doublages ; montrer un objet ne montre que lui, même si son métier ou son mur reste masqué) ; sortie `{trades, hidden}` ; hors historique et hors fichier, gardé avec les onglets de vues du projet
- Portée : la vue plan à l'écran ; `view.render` et `view.plan.pick` la suivent sur demande (`screen_filters: true`) ; `view.app`, `view.export`, les feuilles, les vues enregistrées et les aperçus de proposition ou de validation montrent toujours tout ; un appareil sanitaire se voit dès que `water` ou `kitchen_bath` est montré ; un calque masqué le reste même si son métier est montré ; terrain et désordres de visite ne sont jamais masqués
- Un objet masqué ne se choisit plus au clic et quitte la sélection ; il y revient quand il se montre de nouveau, si la sélection n'a pas été changée ni vidée entre-temps ; choisir un outil montre de nouveau son métier
- Erreurs : `doc_not_found`, `view_not_found`, `object_not_found`, `invalid_input` (métier inconnu) : rien ne change
- Story : S24.21, S24.22

## view.3d.set_camera

- En bref : vue 3D (S06.2), état d'affichage hors historique ; entrée `{doc, view_id?: "3d", position: [x, y, z], target: [x, y, z], fov_deg?}` en mm, z altitude absolue, angle de champ vertical de 10 à 120° (50 par défaut) ; sortie `{view_id}`. Chaque document ouvert a une vue 3D `3d` ; sans caméra posée, elle cadre tout le projet visible depuis le sud-ouest, en surplomb.
- Erreurs : `doc_not_found`, `view_not_found`, `invalid_input` (position et point visé confondus)
- Story : S06.2

## view.3d.mode

- En bref : entrée `{doc, view_id?, mode?: "orbit"|"walk", eye_height?: mm, visible_levels?: [id] | null, show_roof?, cut_height_mm?: mm | null, shadows?, sun_preview?: "AAAA-MM-JJTHH:MM" | null}` ; sortie `{view_id}` ; passer en `walk` pose l'œil à `eye_height` (1 600 par défaut) au-dessus du plancher du niveau affiché le plus proche de l'altitude 0, dans sa plus grande pièce : au point visé s'il y est, sinon au milieu ; le regard est horizontal, gardé s'il est dégagé, sinon tourné du côté le plus ouvert de la pièce ; sans pièce, au point visé ; en visite, changer `eye_height` garde le plancher ; `visible_levels: null` remontre tous les niveaux ; revenir à `orbit` reprend la caméra d'avant la visite
- `show_roof: false` ne dessine plus toitures, lucarnes, fenêtres de toit ni pointes de pignon ; `cut_height_mm` (altitude) retire ce qui la dépasse, murs et planchers coupés remplis, sans recalculer la maison ; `shadows: false` éteint les ombres ; `sun_preview` montre le soleil d'un instant sans rien écrire (`sun.set` l'enregistre). La caméra ne bouge pas, même automatique
- Affichage de la vue, hors historique : `view.render`, `view.export`, `render.image` et `view.3d.pick` le suivent ; `sun.study` garde ses propres heures et ses ombres
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `location_missing` (aperçu du soleil sans lieu), `invalid_input` : rien ne change
- Story : S06.2, S24.24

## view.3d.orbit

- En bref : entrée `{doc, view_id?, yaw_deg?, pitch_deg?, zoom?}` ; tourne la caméra autour du point visé (`yaw_deg` positif : sens trigonométrique vu de dessus ; élévation bornée à ±85°), puis multiplie sa distance par `zoom` (100 mm au moins) ; sortie `{view_id, position, target}`. L'interface traduit le glisser de la souris en degrés (S14.1).
- Story : S06.2

## view.3d.walk

- En bref : entrée `{doc, view_id?, forward?, right?, turn_deg?}` (mm, degrés ; `turn_deg` positif : vers la gauche, appliqué avant le pas) ; sortie `{view_id, position, target, blocked}`. En visite, la hauteur ne change pas et la marche s'arrête à 250 mm des murs du niveau sous l'œil ou glisse le long d'eux (`blocked: true`) ; une baie dont l'allège est à 200 mm au plus se franchit (portes, portes-fenêtres). En orbite, caméra et point visé glissent ensemble sans collision. L'interface traduit les touches (flèches, ZQSD/WASD) en pas (S14.1).
- Story : S06.2

## view.3d.get

- En bref : entrée `{doc, view_id?}` ; sortie `{view_id, mode, position, target, fov_deg, auto, eye_height, visible_levels?, show_roof, cut_height_mm?, height_range, shadows, sun_preview?}` ; `auto` : caméra du cadrage automatique (aucune posée), sur tout le projet même quand des niveaux sont masqués ; `height_range` : altitudes basse et haute du projet, faîtages compris
- Story : S06.2, S24.24

## view.3d.pick

- En bref : entrée `{doc, view_id?, pixel: [x, y], viewport?: [largeur, hauteur]}` (1 024 × 768 par défaut, comme `view.render`) ; lance un rayon depuis la caméra de la vue ; sortie `{object_id?, part?, point?, face?: {object_id, face?}}` : l'objet visible le plus proche (le même identifiant que dans la vue plan ; sur une zone de revêtement mural, partie `finish_zone`, celui de son mur), la partie touchée (`wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`, `stair`, `ceiling`) et le point en mm ; `face` : la face à passer à `material.pick` ou `material.apply` (le sol de la pièce au-dessus d'un plancher, le mur porteur d'un doublage) ; rien sur le ciel ou le sol ; un plafond ne se touche que par en dessous. Sans GPU ; enregistrée avec le rendu (`plancraft_render::command::registry`).
- Erreurs : `doc_not_found`, `view_not_found`
- Story : S06.2

# Domaine phase : Phases des objets

Phase de chaque objet dessiné (murs, cloisons, doublages, portes, fenêtres, planchers, trémies,
escaliers), rangée à part dans le projet : création `existing` ou `new`, démoli, provisoire. Un
objet sans phase rangée est neuf. Un objet créé reçoit la phase active du projet
(`project.set_info {active_phase}`) ; sa phase est gardée s'il est supprimé, pour qu'une annulation
le remette tel quel. Les pièces suivent leurs murs et n'ont pas de phase (`phase_not_applicable`).
Une vue enregistrée ou ouverte qui porte une phase (`phase.view`) ne dessine que ses objets : sans
le neuf en état des lieux et en démolition, sans les démolis ni les provisoires en projet. Ses
pièces sont recalculées selon les murs montrés (deux pièces séparées par un mur démoli n'en font
qu'une en projet). Démolition, projet et superposé habillent chaque objet selon son état (conservé,
démoli, neuf) avec le code graphique du projet : styles réglés par `phase.style`, sinon code du pack
pays (`data/graphics/<pays>.json`), sinon usage français (démoli en jaune tireté hachuré, neuf en
rouge sur aplat clair, conservé en noir). L'état des lieux se dessine sans code.

## phase.view

- En bref : entrée `{doc, view_id, phase: "existing"|"demolition"|"project"|"overlay"|null}` ; `view_id` = vue plan du document (`plan`) ou identifiant d'une vue enregistrée (phase rangée dans le projet) ; `null` : tous les objets, sans code ; sortie `{view_id}` ; inverse : `phase.view` avec la phase d'avant
- Erreurs : `doc_not_found`, `view_not_found`
- Story : S16.1

## phase.style

- En bref : entrée `{doc, state: "kept"|"demolished"|"new", color?, line?, hatch?}` ; `color` = `#RRGGBB`, `line` = `solid`, `dashed`, `dotted`, `hatch` = `none` (hachures des matériaux), `solid` (aplat clair), `diagonal`, `cross` ; un champ absent est inchangé, `null` rend la valeur du pays ; sortie `{}` ; inverse : `phase.style` avec les trois valeurs d'avant
- Erreurs : `doc_not_found`, `invalid_input` (couleur hors format, `/color`)
- Story : S16.1

## phase.set

- En bref : entrée `{doc, object_ids, created: "existing"|"new", temporary?}` ; sortie `{count}` (objets changés) ; un objet passé en neuf n'est plus démoli ; inverse : `phase.replace`
- Erreurs : `doc_not_found`, `object_not_found`, `phase_not_applicable`
- Story : S16.2

## phase.demolish

- En bref : entrée `{doc, object_ids}` ; sortie `{demolished, deleted}` ; un objet existant est marqué démoli, un objet neuf est supprimé (un plancher lié au niveau ou à une pièce ne se supprime pas : `phase_not_applicable`) ; inverse : `phase.replace`, ou `phase.rollback` quand des objets ont été supprimés
- Story : S16.2
- Outil Démolir de l'application (`renovation-demolish`, S24.19) : n'envoie que les éléments existants de la sélection ; un élément neuf visé seul est refusé sans appel, pour ne pas le supprimer par mégarde ; touche X, curseur hachuré à côté du pointeur

## phase.restore

- En bref : entrée `{doc, object_ids}` ; sortie `{count}` (objets qui n'étaient plus démolis) ; inverse : `phase.replace`
- Story : S16.2

## phase.replace

- En bref : entrée `{doc, phases}` ; remet les phases des objets (annulation)
- Story : S16.2

## phase.rollback

- En bref : entrée `{doc, levels, phases}` ; remet des niveaux entiers et les phases (annulation d'une démolition qui a supprimé des objets neufs)
- Story : S16.2

## phase.list

- En bref : entrée `{doc}` ; sortie `{active_phase, objects: [{object_id, kind, level_id, created, demolished?, temporary?}], works: [{kind: "partial_demolition"|"infill", opening_id, wall_id, volume_mm3}], styles: {kept, demolished, new: {color, line, hatch, source: "pack"|"project"}}}`
- `styles` : code graphique des vues de phase, complet (S16.1).
- `works` : ouverture neuve dans un mur existant conservé, volume de mur démoli (largeur × hauteur de tableau × épaisseur) ; ouverture existante démolie dans un mur conservé, rebouchage neuf du même volume. Données des métrés (S16.3).
- Story : S16.2

# Domaine asset : Ressources

Une ressource (image, PDF, modèle 3D) est identifiée par l'empreinte SHA-256 de son contenu :
le même contenu ajouté deux fois n'est stocké qu'une fois. Elle est écrite dans `assets/` de
l'archive tant que le projet la référence.

## asset.add

- En bref : entrée `{doc, media_type, name?, keep_gps?}` et une source : `path`, `base64` ou `blob` (empreinte d'une ressource déjà chargée) ; types : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf`, `model/gltf-binary` ; sortie `{asset_id}` ; inverse : `asset.remove`
- Une image PNG, JPEG ou WebP entre sans ce que l'appareil ou le logiciel y a noté (position, date, modèle, auteur, commentaire, miniature, données après la fin), ses pixels à l'identique ; restent l'orientation, les couleurs et la résolution. `asset_id` est l'empreinte de ce contenu : l'original n'est ni dans le projet, ni dans son historique. `keep_gps: true` garde la position d'un JPEG. `underlay.import`, `material.create`, `diagnostic.add` et `bcf.import` font de même, sans `keep_gps`
- Taille admise d'une image : 512 Mio une fois décodée dans son propre format, soit 178 millions de pixels en couleur, 134 avec transparence, 536 en niveaux de gris, deux fois moins en 16 bits par couleur. Au-delà, chaque commande qui lit une image répond `image_too_many_pixels` : réduire ses dimensions ou la convertir en niveaux de gris
- Limites : `name` est gardé tel quel, ne pas y mettre l'adresse ou le client ; un PDF, un SVG et les images contenues dans un modèle 3D ne changent pas, ni les ressources d'un projet déjà enregistré (`blob`)
- Erreurs : `doc_not_found`, `asset_too_large` (200 Mio par défaut), `unsupported_media_type`, `unsupported_image` (déclarée PNG, JPEG ou WebP mais illisible ou coupée), `image_too_many_pixels` (`width`, `height`, `max_megapixels`, `grey` si elle est déjà en niveaux de gris) ; `path` vide et `named: false` pour une image sans nom, `asset_not_found`, `file_not_found`, `io_error`
- Story : S01.2

## asset.thumbnail

- En bref : lecture (S24.19) ; entrée `{doc, asset_id, size_px?: 64|128|256}` (128 par défaut) ; sortie `{asset_id, png_base64, width, height}` : image réduite, grand côté à `size_px` au plus, proportions gardées, redressée d'après l'orientation notée par l'appareil photo ; une image plus petite garde sa taille
- Sert les vignettes du panneau Désordres, au bureau et dans le navigateur
- Erreurs : `asset_not_found`, `unsupported_image` (PDF, modèle 3D ou image illisible), `image_too_many_pixels` (voir `asset.add`), `invalid_input` (`size_px`)
- Story : S24.19

## asset.remove

- En bref : entrée `{doc, asset_id}` ; sortie `{}` ; inverse : `asset.add` avec `blob`
- Refus `asset_in_use` si un élément du projet s'en sert : texture, photo, fond de plan, capture d'un signalement, dans toutes les variantes
- Story : S01.2

# Domaine io : Échanges

Formats lus et écrits par PlanCraft, déclarés dans le registre de `plancraft-io` : version, sens,
niveau de prise en charge (complet, partiel avec ses manques, prévu avec sa story), extension,
bibliothèque ou outil externe et sa licence. La même table est publiée dans `docs/formats.md`,
générée par `plancraft-cli docs formats` et contrôlée en CI (`--check`).

## io.formats.list

- En bref : entrée `{direction?}` (`read` : formats lus, `write` : formats écrits, `both` : formats lus et écrits) ; sortie `{formats: [{id, name, version, direction, level, missing, extension, library, license, story, export_command?, export_input?, export_extension?}]}` ; lecture seule
- `export_command` : commande qui écrit le format (`export.pdf`, `export.dxf`, `export.ifc`, `view.export`, `export.gltf`, `export.obj`) ; `export_input` : entrée qu'elle doit recevoir pour ce format (`{"format": "svg"}`) ; `export_extension` : extension du fichier écrit (`.glb` pour glTF). Le dialogue Exporter de l'interface (S24.16) en tire sa liste de formats et ses options (schéma de la commande)
- Story : S12.8, S24.16

## io.dwg.convert

- En bref : entrée `{input, output}` ; sortie `{output, bytes}` ; le sens se lit aux extensions (`.dwg` → `.dxf` ou l'inverse) ; lecture seule du projet
- Le DWG n'est jamais lu ni écrit par PlanCraft : l'outil choisi par l'utilisateur est appelé en processus séparé `<programme> <entrée> <sortie>` (fichiers temporaires), arrêté après 120 s. Chemin de l'outil : préférence « Convertisseur DWG » de l'application, sinon la variable d'environnement `PLANCRAFT_DWG_CONVERTER`. Aucune bibliothèque DWG n'est liée (INV-4)
- Erreurs : `dwg_converter_missing` (aucun outil : le message donne la variable et la forme de l'appel), `dwg_conversion_failed` (`reason` : `spawn`, `exit_status`, `no_output`, `timeout`, `io`)
- Story : S12.4

# Domaine export : Exports

Fichiers écrits pour d'autres logiciels à partir du projet ouvert. Un export ne modifie pas le
projet et n'entre pas dans l'historique ; il écrit le fichier d'un seul coup (jamais à moitié).

## export.ifc

- En bref : entrée `{doc, path, schema?: "IFC4", phase?, include?: [wall|slab|door|window|space|stair|lining|roof|railing|covering|furniture|sanitary|electrical|pipe|hvac]}` ; sortie `{path, entities, proxies: [object_id], counts: {catégorie: n}, bytes}` ; lecture seule, tâche longue par MCP (progression par niveau, annulable)
- Contenu : projet, site, bâtiment, un `IfcBuildingStorey` par niveau ; murs (`IfcWall`, extrusion du contour, jeu de couches du type de mur), planchers (`IfcSlab` sous le plancher fini, trémies en `IfcOpeningElement`), portes et fenêtres (`IfcDoor`, `IfcWindow` dans une ouverture du mur), pièces (`IfcSpace` avec nom, usage et `Qto_SpaceBaseQuantities` en m²), escaliers (`IfcStair` sans forme). Unité de longueur : millimètre. En-tête : vue de référence IFC4 ADD2 TC1
- GlobalId : dérivé de l'identifiant PlanCraft de chaque objet (les relations, d'une empreinte de l'objet) : identique d'un export à l'autre
- Doublages : `IfcCovering` `CLADDING`, extrusion des morceaux raccordés (S12.19) ; écrits aussi sans la catégorie `wall`
- Toitures (S12.19) : `IfcRoof` agrégeant un `IfcSlab` `ROOF` par pan (solide à faces planes), fenêtres de toit en ouvertures du pan
- Murs jusqu'au toit (S12.20) : pignons et prolongements sous une lucarne pendante ajoutés au volume de l'`IfcWall` ; un mur qui suit la toiture est arasé à la sous-face des pans ; sa hauteur propre est dans `PlanCraft_Wall.Height`, relue par `import.ifc`
- Lucarnes (S12.20) : un `IfcElementAssembly` par lucarne, agrégé à l'`IfcRoof`, forme en `ObjectType` (`recessed` pour une terrasse) ; façade et jouées en `IfcWall`, toit en `IfcSlab` `ROOF`, vitrage en `IfcWindow`, porte-fenêtre d'une terrasse comprise, sol d'une terrasse en `IfcSlab` `FLOOR` et son garde-corps en `IfcRailing` ; surfaces sans épaisseur, ou solides pour les parois dont l'épaisseur est saisie (#761) ; le pan est percé de l'emprise et de ses passages jusqu'à l'égout. Comptées dans `roof`
- Fenêtres de toit (S12.20) : `IfcWindow` `SKYLIGHT` par fenêtre d'un groupe, une seule par verrière, dessinée fermée dans son percement ; type d'ouverture en `ObjectType` et dans un `IfcWindowType` (`IfcWindowPanelProperties`). Comptées dans `window` ; sans cette catégorie, seul le percement est écrit
- Garde-corps (S12.19) : autonomes et côtés protégés des trémies, `IfcRailing` `GUARDRAIL`, rampe d'escalier `HANDRAIL` qui suit la volée, clôture `USERDEFINED` ; un panneau plein par segment, sans poteaux ni barreaux ; `Pset_RailingCommon.Height`
- Mobilier et équipements (S12.19) : objets de bibliothèque et meubles de cuisine en `IfcFurniture` (boîte englobante extrudée) ; sanitaires en `IfcSanitaryTerminal` (type prédéfini d'après `data/plumbing/fixtures.json`) ; électroménager en `IfcElectricAppliance`, évier de cuisine en `IfcSanitaryTerminal` `SINK` (catégories `furniture` et `sanitary`) ; prises `IfcOutlet`, interrupteurs `IfcSwitchingDevice`, points lumineux `IfcLightFixture`, autres appareils typés `USERDEFINED` ; tronçons de canalisation `IfcPipeSegment` (diamètre nominal, longueur). Chaque équipement est contenu dans l'`IfcSpace` de sa pièce, sinon dans l'étage
- Faux plafonds (S12.19) : `IfcCovering` `CEILING`, extrusion du contour couvert de la sous-face à son épaisseur, contenu dans la pièce couverte
- Chauffage et ventilation (S12.19) : radiateurs et planchers chauffants `IfcSpaceHeater`, chaudières `IfcBoiler`, pompes à chaleur `IfcUnitaryEquipment` (IFC4 ADD2 TC1 n'a pas de classe `IfcHeatPump`), ballons `IfcTank`, caissons `IfcFan`, bouches et entrées d'air `IfcAirTerminal` ; type du projet en `ObjectType` ; puissance (W), débit (m³/s) et volume (m³) dans `PlanCraft_HvacEquipment` ; un plancher chauffant a une épaisseur de convention de 20 mm sous le sol fini
- Noms des objets sans nom propre : dans la langue des documents du projet
- `proxies` : objets du projet absents du fichier, parmi les catégories demandées : charpente avec `roof`, coffrages avec `covering`, plans de travail avec `furniture`
- Pas encore exportés : plans de travail, coffrages (#747) ; charpente (S15.2) ; isolant des faux plafonds
- Validation : la CI valide l'export du projet de référence contre `data/ids/export-ifc.ids` (IDS 1.0) et calcule chaque forme avec un outil libre (`scripts/ci/check_ifc.py`)
- Story : S12.2, S12.19, S12.20

## issue.create

- En bref : entrée `{doc, title, description?, object_ids?, comment?, author?, snapshot_asset_id?}` ; sortie `{issue_id, ifc_guids}` ; inverse : `issue.restore`
- Remarque de type `Issue`, statut `Open`, un point de vue : caméra de la vue 3D du document, objets `object_ids` (la sélection du document par défaut) désignés par leur GlobalId IFC (celui de `export.ifc`), capture facultative (ressource PNG ou JPEG déjà chargée)
- `issue` : signalement complet tel qu'il a été créé, noté dans l'historique ; rétablir le rend à l'identique, date et identifiants compris
- Story : S12.11

## issue.list

- En bref : entrée `{doc}` ; sortie `{issues: [{issue_id, title, status, topic_type, author, created_at, comments, viewpoints, object_ids, missing_guids}]}` ; lecture seule
- `object_ids` : objets du projet retrouvés par leur GlobalId ; `missing_guids` : GlobalId sans objet dans le projet (gardés)
- Story : S12.11

## issue.open

- En bref : entrée `{doc, issue_id, viewpoint_id?}` ; sortie `{view_id, camera, object_ids, missing_guids}` ; état d'affichage, sans annulation
- La vue 3D `3d` reprend la caméra du point de vue (premier par défaut ; point visé à 10 m dans la direction de visée, angle de champ) et la sélection devient les objets liés
- Story : S12.11

## issue.restore

- En bref : inverse commun des commandes de remarques : remet la liste complète des remarques
- Story : S12.11

## bcf.export

- En bref : entrée `{doc, path, topic_ids?}` ; sortie `{path, topics, bytes}` ; lecture seule
- BCF 3.0 (spécification publique BCF-XML de buildingSMART) : `bcf.version`, `project.bcfp`, `extensions.xml` (types et statuts employés), un dossier par sujet (`markup.bcf`, points de vue `.bcfv`, captures). Caméras en mètres dans le repère de l'IFC exporté ; objets sélectionnés par GlobalId IFC
- Validation : la CI valide l'export du projet de référence contre les schémas XSD BCF 3.0 et le relit avec une bibliothèque BCF libre tierce (`scripts/ci/check_bcf.py`)
- Story : S12.11

## bcf.import

- En bref : entrée `{doc, path? | issues?}` ; sortie `{topics, linked, skipped_snapshots, warnings: [{code: object_not_found, issue_id, ifc_guid}]}` ; inverse : `issue.restore`, suivi du retrait des captures que l'import a ajoutées
- `issues` (rejeu, à la place de `path`) : remarques telles qu'elles ont été lues. L'historique les note au lieu du chemin, et le fichier n'est pas relu. Une capture citée doit être une ressource du projet (`asset_not_found`), PNG ou JPEG (`unsupported_image`)
- Titre vide ou date qui n'est pas au format ISO 8601 : `invalid_bcf`. Une capture qui manque dans le fichier, qui n'est ni PNG ni JPEG, illisible ou trop grande (voir `asset.add`) est laissée de côté et la remarque reste ; `skipped_snapshots` en donne le nombre
- Annuler retire les remarques et les captures du projet, pas de son historique : tant qu'il est enregistré avec le projet, le fichier garde les remarques, leurs auteurs et leurs captures
- Sujets, commentaires, points de vue (caméra perspective ou orthogonale, sélection) et captures (PNG, JPEG : ressources du projet). Un sujet de même GUID qu'une remarque existante la remplace. GlobalId sans objet dans le projet : remarque gardée, avertissement (REQ-05)
- Ignorés : lignes, plans de coupe, images posées, couleurs, documents joints, extraits de modèle
- BCF 2.1 et autres versions : `unsupported_version` (structure différente) ; archive ou XML illisible : `invalid_bcf`
- `bcf_too_large` : au-delà de 256 Mio décompressés (16 Mio par fichier XML), 200 000 éléments XML, 64 niveaux d'imbrication ou 50 000 objets liés, tout le fichier compris
- Story : S12.11

## export.dxf

- En bref : entrée `{doc, view_id? | sheet_id?, level_id?, path, format?: dxf|dwg, version?: "R2013"}` ; sortie `{path, entities, layers, version, units}` ; lecture seule, tâche longue par MCP
- Vue : `plan` par défaut, vue ouverte ou enregistrée, élévation ou coupe (leur identifiant) en mm réels (`units: mm`) ; feuille (`sheet_id`, ou son identifiant en `view_id`) en mm papier (`units: paper_mm`)
- DXF ASCII R2013 (`AC1027`, seule version écrite), `$INSUNITS` 4 (millimètre). Un calque DXF par calque de la vue, nommé dans la langue des documents du projet (`Murs`, `Cotes`… ; `Walls`, `Dimensions`… en anglais), couleur et type de ligne du style de la vue
- Entités : contours en `LINE` et `LWPOLYLINE` ; remplissages en `HATCH` plein ; couches de murs hachurées en `HATCH` à lignes (motif utilisateur : angle, pas à l'échelle de la vue) ; textes posés en `TEXT` (leurs traits de police ne sont pas écrits) ; cotes linéaires en `DIMENSION` alignée dont le dessin (ligne, extrémités, texte) est le bloc anonyme `*Dn`
- `format: "dwg"` : le DXF est converti par l'outil externe (voir `io.dwg.convert`)
- Écrivain du projet (pur Rust, compilable pour le navigateur) : la bibliothèque `dxf` envisagée n'écrit pas les hachures. La CI relit l'export du projet de référence avec une bibliothèque DXF indépendante (`scripts/ci/check_dxf.py` : audit, version, calques, mur de 5000, textes, cotes, hachures)
- Erreurs : `view_not_found`, `sheet_not_found`, `level_not_found`, `unsupported_version`, `dwg_converter_missing`, `dwg_conversion_failed`, `io_error`
- Story : S12.4

## export.gltf

- En bref : entrée `{doc, path, levels?, phase?}` ; sortie `{path, nodes, bytes}` ; lecture seule, tâche longue par MCP
- glTF 2.0 binaire (`.glb`) de la scène 3D sans le sol : murs, doublages, menuiseries (cadre, vitrage, vantail), planchers, garde-corps, escaliers, plafonds, sols finis, pellicules de finition, mobilier et meubles de cuisine
- Hiérarchie (REQ-04) : un nœud racine par niveau (nom du niveau), un nœud enfant par catégorie (`wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`, `stair`, `ceiling`, `floor`, `finish`, `furniture`) portant une primitive par matériau
- Unités (REQ-05) : mètres, axe vertical +y, repère direct (x du projet → x, y du projet → −z)
- Matériaux PBR métal/rugosité (REQ-11) : couleur de base, rugosité, métal ; texture de couleur d'un matériau du projet (ressource PNG ou JPEG, plaquée à `texture_scale_mm`) et matériaux d'origine des objets importés (textures comprises), images dans le tampon binaire
- `levels` : niveaux exportés (tous par défaut) ; `phase` : `existing`, `demolition`, `project` ou `overlay` (tout le modèle par défaut)
- La CI valide l'export du projet de référence avec le validateur glTF officiel de Khronos (`scripts/ci/check_gltf.cjs` : aucune erreur, triangles et textures présents)
- Erreurs : `level_not_found` (pointeur `/levels/<i>`), `io_error`
- Story : S12.5

## export.obj

- En bref : entrée `{doc, path, levels?, phase?}` ; sortie `{path, mtl_path, textures?}` ; lecture seule, tâche longue par MCP
- Même scène, mêmes unités et même repère que `export.gltf` ; groupes `g <niveau>/<catégorie>`, un `usemtl` par matériau ; normales par sommet
- Matériaux dans le `.mtl` de même nom à côté (`Kd`, `d`, `Ns` approché de la rugosité, `Pr` rugosité, `Pm` métal, `map_Kd`) ; textures écrites à côté (`texture-<n>.png|jpg`)
- Erreurs : `level_not_found`, `io_error`
- Story : S12.5

## export.usdz

- En bref : entrée `{doc, path, scale?, max_bytes?, levels?, phase?}` ; sortie `{path, bytes, texture_reductions?}` ; lecture seule, tâche longue par MCP
- Même scène, mêmes matériaux et même repère que `export.gltf` (mètres, axe +y) ; couche USDA `scene.usda` en tête du paquet, textures sous `textures/`, fichiers non compressés alignés sur 64 octets
- `scale` : 1 par défaut (grandeur réelle), 50 pour une maquette au 1:50 ; le GLB de la même scène reste disponible par `export.gltf`
- `max_bytes` : 25 Mo par défaut ; les textures sont réduites de moitié tant que le paquet dépasse ; `texture_reductions` compte les réductions
- Erreurs : `level_not_found`, `invalid_input` (échelle nulle ou négative), `export_too_large` (trop lourd même textures au plus petit), `io_error`
- Story : S12.14

## export.print3d

- En bref : entrée `{doc, path, format: "stl"|"3mf", scale, min_wall_mm?, levels?}` ; sortie `{path, objects: [{name, level_id, kind, triangles, size_mm}], warnings?}` ; lecture seule, tâche longue par MCP
- Un objet par niveau (murs percés de leurs baies et niches, planchers sans leurs trémies) et un par toiture (pans et pignons) : `kind` vaut `level` ou `roof` ; un mur qui suit la toiture (`wall.attach_to_roof`) monte jusqu'à sa sous-face et s'y arrête ; chaque objet est un maillage fermé et orienté, uni par booléens 3D (Manifold)
- `scale` : dénominateur de l'échelle (100 pour le 1:100) ; coordonnées en mm de maquette depuis le coin bas de l'ensemble, les niveaux restent superposables
- `min_wall_mm` (1 mm par défaut) : un mur ou un plancher plus fin à l'échelle est épaissi ; avertissement `{code: "thickened", object_id, from_mm, to_mm}`
- STL binaire : tous les objets dans un même fichier ; 3MF : un objet nommé par élément, unité millimètre
- Application de bureau seulement (absente du navigateur)
- Erreurs : `level_not_found`, `invalid_input` (échelle nulle ou négative, épaisseur minimale négative), `io_error`
- Story : S12.17

# Domaine file : Fichiers

## file.open_any

- En bref : entrée `{path, doc?, name?, category?, license?}` (les trois derniers : objet 3D, comme `import.model`) ; sortie `{action: "opened" | "imported", format_id, doc, command, already_open?, created?, result}` ; format reconnu par les premiers octets, puis par l'extension pour un fichier texte (`plancraft_io::registry::detect`) ; `.plancraft` → `project.open` (document déjà ouvert depuis ce chemin : rendu tel quel, `already_open: true`) ; DXF, DWG → `import.dxf`, PDF et images → `underlay.import` (niveau actif de la vue plan), glTF, OBJ → `import.model` (nom du fichier, licence à donner : `license_required` sinon) ; sans `doc`, un import crée d'abord un projet vide nommé d'après le fichier (`created: true`) ; `format_unknown` (`name`) si rien ne reconnaît le fichier, `format_not_supported` (`name`, `format_id`) pour un format reconnu sans lecture livrée (IFC, E57, projet JSON) ; annulation : celle de la commande appelée, enregistrée dans l'historique
- Story : S25.9

# Domaine import : Imports

Fichiers d'autres logiciels posés dans le projet ouvert.

## import.dxf

- En bref : entrée `{doc, level_id, format?: dxf|dwg, units?, hidden_layers?, name?, opacity?}` et une source : `path` ou `asset_id` ; sortie `{underlay_id, asset_id, layers: [{name, visible, paths}], entities, skipped, mm_per_unit}` ; inverse : `underlay.delete`
- Le dessin devient un calque de fond vectoriel du niveau (`vector` du calque, format v37) : ses calques gardés dans leur ordre, avec leur couleur ; un calque éteint ou gelé dans le fichier arrive masqué. Le DXF est gardé en ressource du projet (`image/vnd.dxf`)
- Unités (REQ-07) : `units` (`mm`, `cm`, `dm`, `m`, `in`, `ft`) si donné, sinon `$INSUNITS` du fichier, sinon le millimètre ; tout est converti en mm. Le dessin garde ses coordonnées (son origine sur celle du projet) : un pixel du calque vaut un mm (`mm_per_px` 1), `underlay.calibrate` et `underlay.update` le calent ensuite
- Entités converties en traits : `LINE`, `LWPOLYLINE` et `POLYLINE` (arcs des renflements compris), `CIRCLE`, `ARC`, `ELLIPSE`, `SPLINE` (par ses points), blocs insérés (`INSERT`, 8 niveaux) et dessin des cotes ; laissées de côté et comptées dans `skipped` : textes, hachures, entités 3D, espace papier. DXF ASCII seulement
- `format: "dwg"` (ou extension `.dwg`) : converti en DXF par l'outil externe, puis importé ; c'est le DXF qui est gardé
- Affichage : traits d'un pixel sous les objets du niveau, à l'opacité du calque ; sommets et segments des calques affichés accrochables. `underlay.update {layers: {nom: bool}}` masque ou affiche chaque calque
- `underlay_id`, `mm_per_unit`, `offset`, `mm_per_px`, `rotation_deg`, `locked`, `visible` : identifiant et placement imposés (annulation de `underlay.delete`, rejeu)
- Erreurs : `invalid_dxf` (`reason` : `binary_dxf`, `unreadable_group_codes`, `no_entities_section`, `too_large` : plus de 10 millions de points ou 5 millions d'entités une fois les blocs développés, S26.2), `dwg_converter_missing`, `dwg_conversion_failed`, `level_not_found`, `asset_too_large`
- Story : S12.4

## ifc.validate

- En bref : entrée `{doc?, ifc_path?, ids_path}` (exactement un de `doc` et `ifc_path`) ; sortie `{ifc_schema, passed, specifications: [{name, passed, other_version, applicable, conforming: [guid], failed: [{guid, entity, facet, expected, found}]}]}` ; lecture seule
- Contrôle IDS 1.0 (buildingSMART) : `doc` est exporté en IFC4 en mémoire (comme `export.ifc`), `ifc_path` est lu tel quel (IFC2X3, IFC4, IFC4X3)
- Six facettes : entité (et type prédéfini, repris du type d'objet ; table de correspondance IFC2X3), attribut, classification (héritée du type, références parentes), propriété (jeux du type remplacés par ceux de l'objet, quantités, valeurs converties en unités SI), matériau (nom ou catégorie, couches, profils, constituants), partie de (agrégation, groupe, contenance, imbrication, réservation)
- Restrictions XML Schema : énumération, motif (ancré, classes `\i` `\c`), bornes, longueurs ; réels comparés à 1e-6 près
- Applicabilité : `minOccurs` ≥ 1 exige au moins un objet concerné, `maxOccurs` 0 interdit tout objet concerné
- Une spécification qui ne vise pas la version IFC du fichier est contrôlée quand même (`other_version: true`)
- Erreurs : `invalid_ids` (avec `detail`, hors schéma IDS 1.0), `invalid_ifc` (avec `line`), `unsupported_schema`, `invalid_input` (`doc_or_ifc_path`)
- Validation : la CI passe les 334 cas publics de buildingSMART (`scripts/ci/fetch_ids_suite.sh`, taux publié dans le résumé du job `ifc`)
- Story : S12.12

## import.ifc

- En bref : entrée `{path, mode: new|merge, doc?, level_map?, name?, import_id?}` ; sortie `{doc, import_id, report: {schema, mm_per_unit, by_class: {classe: {read, rebuilt, meshed, skipped}}, levels, walls, slabs, openings, rooms, meshed_objects}}` ; inverse : `project.close` (mode `new`), `import.ifc.restore` (mode `merge`)
- Lit un fichier IFC4 ou IFC 4.3 au format STEP (lecteur écrit dans le projet) ; coordonnées converties en mm (unité de longueur du projet IFC, préfixes SI et unités converties) et rapportées au repère du bâtiment (sans les décalages de géoréférencement)
- `mode: "new"` : nouveau projet (nom : `name`, sinon celui du projet IFC, sinon du fichier), sans `doc` ; `mode: "merge"` : dans le projet `doc`. Un étage rejoint le niveau désigné par `level_map` (clé : GlobalId ou nom de l'étage), sinon le niveau existant de même altitude, sinon un nouveau niveau
- Niveaux : un par `IfcBuildingStorey`, altitude de son placement ; hauteur d'étage jusqu'à l'étage suivant (le dernier : hauteur de ses murs)
- Murs (`IfcWall`) : contour en plan de la géométrie (extrusion, faces ou triangles) ; une bande droite donne axe, épaisseur et hauteur ; extrémités raccordées à l'axe du mur voisin (angles, T). Cloisons : `PredefinedType` `PARTITIONING`. Mur courbe, en L ou sans bande droite : objet maillé
- Portes et fenêtres : posées dans le mur percé (`IfcRelFillsElement` puis `IfcRelVoidsElement`), décalage, largeur, hauteur et allège mesurés sur l'ouverture
- Dalles (`IfcSlab`) : plancher du niveau si le contour est l'emprise des murs, plancher de pièce s'il est celui d'une pièce, libre sinon ; dessus et épaisseur gardés (type de plancher `Plancher importé … mm` créé pour une épaisseur autre que celle du niveau) ; trémies : ouvertures qui percent la dalle. Toiture ou dalle de plus de 600 mm : objet maillé
- Pièces : détectées depuis les murs, nommées d'après l'`IfcSpace` qui les recouvre (nom, ou nom long si le nom n'est qu'un numéro) ; un espace sans murs autour devient une pièce non fermée à son contour
- Autres objets (meubles, toitures, escaliers, proxys…) : maillage en ressource `.glb`, article de bibliothèque (catégorie `ifc`, licence `NOASSERTION`, auteur = fichier) posé à sa place. Objet sans géométrie lisible : compté dans `skipped`
- `import_id` : graine des identifiants créés, notée par l'historique : le rejeu recrée les mêmes objets (le fichier doit rester à son chemin)
- Erreurs : `invalid_ifc` (avec `line` et `detail`, fichier illisible ou tronqué), `unsupported_schema` (IFC2X3 et autres), `level_not_found` (`level_map`), `invalid_input` (`doc_required`, `doc_not_allowed`)
- Story : S12.3

## import.ifc.restore

- En bref : entrée `{doc, levels, floor_types, imported_items}` ; sortie `{}` ; inverse : `import.ifc.restore` avec l'état remplacé
- Annulation d'une fusion `import.ifc` : niveaux, types de planchers et objets importés remis tels quels ; les ressources ajoutées restent dans le projet
- Story : S12.3

# Domaine underlay : Calques de fond

Un calque de fond (décalque) est une image (PNG, JPEG, TIFF, WebP) ou une page de PDF posée sous
les objets d'un niveau pour redessiner l'existant. Son contenu est une ressource du projet
(`assets/` de l'archive ; un TIFF est stocké converti en PNG, un PDF tel quel). Un point
`[u, v]` de l'image, en pixels (u vers la droite, v vers le bas ; page de PDF mesurée à
150 points par pouce), est au point du projet `offset + mm_per_px · R(rotation_deg) · (u, −v)`.
`view.render` dessine les calques affichés du niveau sous ses objets, à leur opacité ; une page
de PDF y est rasterisée à la finesse du zoom.

## underlay.import

- En bref : entrée `{doc, level_id, page?, opacity?, lines?, name?}` et une source : `path` ou `asset_id` ; sortie `{underlay_id, asset_id, width_px, height_px}` ; inverse : `underlay.delete`
- Avant calage : 10 mm par pixel, coin haut gauche en `[0, hauteur]` (l'image occupe le quart `x ≥ 0, y ≥ 0`), opacité 0,5
- `lines: true` (page de PDF seulement) : les tracés de la page deviennent des segments accrochables (`lines` du calque, en pixels)
- `underlay_id`, `mm_per_px`, `rotation_deg`, `offset`, `locked`, `visible` : identifiant et placement imposés (annulation de `underlay.delete`, rejeu)
- Commande longue : servie en tâche aux clients MCP qui le demandent
- Une image déjà dans le projet, prise debout et trop grande pour être redressée, est refusée (`image_too_many_pixels`) plutôt que posée couchée
- Erreurs : `unsupported_media_type` (GIF, BMP…), `page_not_found`, `invalid_underlay_file`, `image_too_many_pixels` (voir `asset.add`), `level_not_found`, `asset_too_large`
- Story : S12.1

## underlay.calibrate

- En bref : entrée `{doc, underlay_id, p1_px, p2_px, distance_mm, angle_deg?, anchor?: {px, at}}` ; sortie `{underlay_id, mm_per_px}` ; inverse : `underlay.update` avec le calage d'avant
- Échelle : `distance_mm` divisée par la distance en pixels de p1 à p2 ; `angle_deg` : angle voulu du segment p1 → p2 dans le projet (0 : vers +x, sens trigonométrique) ; `anchor` : point de l'image posé à une position du projet, sinon p1 garde sa position
- Erreurs : `calibration_points_identical`, `underlay_not_found`, `underlay_locked`
- Story : S12.1

## underlay.scale

- En bref : entrée `{doc, level_id, start, end, distance_mm, underlay_id?}` ; sortie `{underlay_id, mm_per_px}` ; inverse : `underlay.update` avec le calage d'avant
- Même calage que `underlay.calibrate`, d'après deux points de la vue en mm du projet au lieu de pixels de l'image : `start` garde sa place, la rotation ne change pas
- Sans `underlay_id` : le calque affiché du dessus sous `start`, en laissant passer un calque verrouillé s'il y en a un autre dessous ; l'historique retient le calque trouvé
- Erreurs : `no_underlay_here`, `underlay_not_found`, `underlay_locked`, `calibration_points_identical`
- Story : S12.1

## underlay.update

- En bref : entrée `{doc, underlay_id, opacity?, locked?, visible?, offset?, mm_per_px?, rotation_deg?, layers?}` ; sortie `{underlay_id}` ; inverse : `underlay.update` avec les valeurs d'avant
- Verrouillé, le calque refuse calage et déplacement (`underlay_locked`), sauf s'il est déverrouillé dans le même appel
- `layers: {nom: bool}` (fond vectoriel DXF, S12.4) : affiche ou masque chaque calque du dessin ; un nom inconnu refuse tout l'appel (`underlay_layer_not_found`)
- Story : S12.1, S12.4

## underlay.delete

- En bref : entrée `{doc, underlay_id}` ; sortie `{}` ; inverse : `underlay.import` avec la ressource et le placement d'avant (fond vectoriel : `import.dxf`, calques masqués compris)
- La ressource sort du projet si plus rien ne s'en sert (autre fond, texture, photo) ; `keep_asset` la garde dans tous les cas (annulation d'un import fait depuis une ressource déjà là)
- Annuler rend d'abord la ressource, avec son nom d'origine (`command.sequence`)
- Story : S12.1

## underlay.detect_lines

- En bref : entrée `{doc, underlay_id, min_length_mm?, angle_snap_deg?}` ; sortie `{source, segments: [{a, b, confidence, kind, width_mm}], wall_candidates: [{axis, thickness_mm, confidence}]}` ; lecture seule, rien n'est créé
- Le calque doit être calé (`underlay.calibrate`, `mm_per_px` donné à l'import ou à `underlay.update`, ou fond DXF) : sinon `underlay_not_calibrated`. Coordonnées de sortie en mm dans le projet
- `source` : `vector` (traits du DXF, ou du PDF vectoriel) ou `raster` (image ou PDF numérisé : détecteur de segments a contrario, d'après Grompone von Gioi et al., *LSD: a Line Segment Detector*, IPOL 2012). `kind` : `stroke` (trait fin, axe du trait) ou `edge` (bord d'une surface pleine, mur poché)
- `min_length_mm` : longueur minimale (100 par défaut) ; `angle_snap_deg` : arrondit les directions au multiple donné (ex. 90 pour un plan orthogonal)
- Murs candidats : paires de lignes parallèles se faisant face, épaisseur 40 à 700 mm, axes raccordés aux angles. Une aide : l'agent ou l'utilisateur vérifie avant `wall.create`
- Story : S13.1

## underlay.read_dimensions

- En bref : entrée `{doc, underlay_id}` ; sortie `{dimensions: [{text, value_mm?, position, position_px, angle_deg}]}` ; lecture seule
- PDF vectoriel seulement (textes de la page) : sinon `underlay_not_vector`. Pour une image, lire les cotes sur l'image elle-même
- `value_mm` : `4,25` ou `4.25` sans unité = mètres ; `425 cm`, `4250 mm` ; exposant des centimètres `2,50⁵` = 2 505 mm ; un entier sans unité reste sans valeur (centimètres ou millimètres selon le plan)
- Story : S13.1

## titleblock.list

- En bref : entrée `{doc}` ; sortie `{titleblocks: [{titleblock_id, name, fields, free_fields, size_mm}]}` ; lecture seule
- Modèles fournis : `compact` (bandeau 180 × 60 mm) et `column` (colonne 70 × 130 mm), décrits en données dans `data/titleblocks/<id>.json` (zones et champs) ; noms dans la langue du projet
- Champs automatiques, lus dans le projet à chaque dessin : `company`, `logo`, `client`, `site_address`, `project`, `sheet_title`, `sheet_number` (`1/3`), `scale` (échelles des fenêtres, `Échelles multiples` au-delà de 3), `date` (date de l'indice en cours, sinon jour de la dernière modification), `revision`
- Story : S11.2

## titleblock.apply

- En bref : entrée `{doc, titleblock_id, sheet_ids}` ; sortie `{count}` ; inverse : `sheet.restore` (cartouches précédents)
- Le cartouche se dessine dans le coin bas droit du cadre (réduit s'il ne tient pas), le tableau des indices au-dessus ; un changement de modèle garde les champs libres que le nouveau modèle connaît
- `sheet.list` donne pour chaque feuille le cartouche résolu (`titleblock.fields` : nom, libellé traduit, valeur) et les indices
- Erreurs : `titleblock_not_found`, `sheet_not_found` (chemin `/sheet_ids/<i>`)
- Story : S11.2

## titleblock.set_fields

- En bref : entrée `{doc, sheet_id, fields: {nom: valeur}}` ; sortie `{sheet_id}` ; inverse : `sheet.restore` (valeurs précédentes)
- Seuls les champs libres du modèle posé sont acceptés (`phase`, `drawn_by`, `checked_by` selon le modèle) ; une valeur vide efface le champ
- Erreurs : `unknown_field` (champ automatique, inconnu, ou feuille sans cartouche), `sheet_not_found`
- Story : S11.2

## sheet.revision.add

- En bref : entrée `{doc, sheet_ids, description, author?, date?, scheme?}` ; sortie `{revisions: [{sheet_id, index}], date}` ; inverse : `sheet.restore` (retire les indices de toutes les feuilles)
- Le même indice (objet, auteur, date) est ajouté à chaque feuille de `sheet_ids` en une commande ; chaque feuille suit sa propre suite, donc les indices peuvent différer
- Suites : `letters` (`A`, `B`… `Z`, puis `AA`, par défaut) ou `numbers` (`01`, `02`…) ; `scheme` n'est retenu que pour une feuille sans indice
- Date `AAAA-MM-JJ`, aujourd'hui par défaut (figée pour le rejeu)
- Le cartouche affiche le dernier indice et sa date
- Erreurs : `revision_description_required` (objet vide), `revision_scheme_locked` (feuille déjà indicée dans l'autre suite), `sheet_not_found` (chemin `/sheet_ids/<i>`), `invalid_input` (date)
- Stories : S11.2, S11.8

## sheet.revision.list

- En bref : entrée `{doc, sheet_id}` ; sortie `{revisions, scheme, current?}` ; lecture seule
- Indices du plus ancien au plus récent, avec date, auteur et objet ; `current` = dernier indice
- Erreurs : `sheet_not_found`
- Story : S11.8

## revision_table.place

- En bref : entrée `{doc, sheet_id, position: [x, y], table_id?}` ; sortie `{table_id}` ; inverse : `sheet.restore` (retire la table)
- `position` = coin haut gauche de la table, en mm papier ; la table fait 130 mm de large, une ligne de 6 mm par indice plus l'en-tête
- En-tête puis indices du plus récent au plus ancien ; colonne auteur dès qu'un indice a un auteur ; redessinée depuis les indices à chaque lecture
- Une feuille qui porte une table posée ne dessine plus le tableau au-dessus du cartouche
- Erreurs : `sheet_not_found`, `invalid_input`
- Story : S11.8

## export.anonymize_preview

- En bref : entrée `{doc}` ; sortie `{fields: [{key, value_preview, replacement}], free_text_hits: [{object_id?, path, text, keys}]}` ; lecture seule
- Champs personnels (marqués `x-plancraft-personal` dans le schéma du projet) : `client_name`, `client_address`, `phone`, `email`, `site_address`, `cadastral_refs` ; une adresse donne une ligne par partie
- `value_preview` ne montre que le début de la valeur ; `replacement` = libellé neutre écrit à sa place
- `free_text_hits` : textes hors fiche du projet (notes, noms de feuilles, de pièces…) qui citent une valeur entière, ou un mot du nom ou d'une adresse du client ; `path` = chemin JSON dans `project.json`, `object_id` = objet qui le porte. Seules les reprises exactes sont remplacées à l'export : relire les autres
- Story : S11.9

## description.generate

- En bref : entrée `{doc, language?, phase?}` ; sortie `{sections: [{level_id, name, rooms: [{room_id, name, paragraphs: [{paragraph_id, rubric, text, edited?, stale?}]}]}], stale: [paragraph_id]}` ; inverse : `description.restore` (descriptif précédent)
- Texte composé par gabarits de phrases traduisibles (catalogue `phrase`), sans modèle génératif ; langue : demandée, sinon celle du descriptif, sinon celle du projet
- Par pièce, une rubrique par fait connu : `floor`, `walls`, `ceiling` (finitions affectées, S06.7), `equipment` (objets posés dans la pièce : noms de la bibliothèque, sinon nombre par sorte), `works` (murs, cloisons, portes et fenêtres démolis ou neufs qui bordent la pièce, S16.2) ; pièce sans rien : rubrique `empty` et phrase neutre
- `phase` : `projected` (par défaut) ou `existing` (état avant travaux, sans rubrique travaux)
- Régénération : un paragraphe corrigé (`description.edit`) garde son texte ; si les faits qui l'ont produit ont changé, il est signalé `stale` et listé dans `stale` ; un paragraphe non corrigé suit le modèle ; un paragraphe corrigé dont la pièce a disparu est gardé et signalé
- Identifiant de paragraphe : `<pièce>/<rubrique>`
- Erreurs : `invalid_input` (langue sans catalogue)
- Story : S11.5

## description.edit

- En bref : entrée `{doc, paragraph_id, text}` ; sortie `{paragraph_id}` ; inverse : `description.restore`
- Le paragraphe est marqué corrigé (`edited`) et n'est plus à relire (`stale` levé)
- Erreurs : `paragraph_not_found`
- Story : S11.5

## description.export

- En bref : entrée `{doc, path, format: "docx"|"odt"|"md"}` ; sortie `{path, bytes}` ; sans annulation (fichier écrit)
- Titre du document, un titre par niveau, un sous-titre par pièce, un paragraphe par rubrique ; DOCX (A4, styles de titres) et ODT écrits sans bibliothèque tierce, relus par LibreOffice en test ; Markdown CommonMark
- Sans descriptif enregistré : descriptif généré à la volée (état projeté)
- Erreurs : `write_failed`
- Story : S11.5

## description.restore

- En bref : entrée `{doc, description?}` ; sortie `{}` ; remet le descriptif (annulation de `description.generate` et `description.edit`)
- Story : S11.5

## diagnostic.add

- En bref : entrée `{doc, type, date, usage?: "sale"|"rental", result?, below_threshold?, lot_id?, file_path?, asset_id?}` ; sortie `{diagnostic_id, valid_until?, file?}` ; inverse : `diagnostic.restore` (diagnostics et ressources précédents)
- 9 types : `asbestos` (amiante), `lead` (plomb), `termites`, `electrical`, `gas`, `dpe`, `risks` (état des risques), `sanitation` (assainissement), `measurement` (mesurage) ; usage par défaut : vente
- Fin de validité calculée à la lecture avec la règle `<pays>.diagnostics.<type>` du référentiel (S18.14), jamais enregistrée : version en vigueur à la date du diagnostic, sinon celle du jour (anciens DPE). Fin **exclue** (le diagnostic n'est plus valable ce jour-là), en mois calendaires
- Plomb `below_threshold` : sans limite de durée ; amiante en vente fait avant la date du référentiel : à refaire ; amiante et mesurage : sans terme ; termites et assainissement en location : non exigés ; âge de l'installation (électricité, gaz) non contrôlé
- Rapport joint (PDF, PNG, JPEG, WebP) rangé dans les ressources du paquet sous son empreinte SHA-256 ; le rejeu le désigne par `asset_id` sans relire le fichier
- Erreurs : `unknown_diagnostic_type`, `lot_not_found`, `unsupported_media_type`, `unsupported_image`, `image_too_many_pixels` (voir `asset.add`), `asset_too_large`, `file_not_found`, `invalid_input` (date illisible)
- Story : S21.1

## diagnostic.update

- En bref : entrée `{doc, diagnostic_id, type?, date?, usage?, result?, below_threshold?, lot_id?, file_path?, asset_id?, remove_file?}` ; sortie `{diagnostic_id, file?}` ; inverse : `diagnostic.restore`
- `result` vide : effacé ; `lot_id: null` : tout le bien
- Erreurs : `diagnostic_not_found`, `unknown_diagnostic_type`, `lot_not_found`, `unsupported_media_type`
- Story : S21.1

## diagnostic.delete

- En bref : entrée `{doc, diagnostic_id}` ; sortie `{}` ; inverse : `diagnostic.restore`
- Erreurs : `diagnostic_not_found`
- Story : S21.1

## diagnostic.list

- En bref : entrée `{doc, lot_id?}` ; sortie `{today, diagnostics: [{id, type, date, usage, valid_until, status, days_left?, note?, rule_id?, result?, lot_id?, file?}], alerts: [{diagnostic_id, type, status, valid_until}]}` ; lecture seule
- Statuts à la date de l'horloge : `valid`, `expiring_soon` (fin dans moins de 30 jours), `expired` (à partir du jour de la fin), `not_required`, `unknown` (pas de règle pour ce pays)
- `alerts` : diagnostics `expiring_soon` ou `expired` ; `lot_id` : ce lot et les diagnostics de tout le bien
- Story : S21.1

## diagnostic.restore

- En bref : entrée `{doc, diagnostics, assets}` ; sortie `{}` ; remet les diagnostics et les ressources (annulation des commandes `diagnostic.*`)
- Story : S21.1

## export.pdf

- En bref : entrée `{doc, path, sheet_ids?, image_dpi?, layers?, pdfa?}` ; sortie `{path, pages, bytes}` ; sans annulation (fichier écrit)
- Une page par feuille, à la taille exacte du papier ; toutes les feuilles dans l'ordre de leur numéro par défaut, sinon celles de `sheet_ids` dans l'ordre donné
- Même dessin que l'image de la feuille (`view.render`) : traits, remplissages et hachures en tracés vectoriels, en mm papier, donc à l'échelle exacte à l'impression à 100 %
- Textes : leurs traits, comme à l'écran, et par-dessus le même texte écrit avec DejaVu Sans intégrée (transparent) : sélectionnable et extractible
- Logo du cartouche en image, réduit à `image_dpi` (300 par défaut) ; métadonnées : titre = nom du projet, auteur = société du concepteur, sujet, date
- `pdfa: true` : PDF/A-2b, validé par veraPDF en CI
- `layers: true` : un calque PDF masquable par catégorie d'objets (murs, cotes, pièces, cadre et cartouche…), nommé dans la langue du projet, tous visibles à l'ouverture ; le texte sélectionnable suit le calque de ses traits ; compatible avec `pdfa`
- Commande longue : servie en tâche aux clients MCP qui le demandent
- Erreurs : `sheet_not_found` (chemin `/sheet_ids/<i>`), `invalid_input` (aucune feuille), `io_error`
- Story : S11.3
- `anonymize: true` (S11.9) : le fichier est produit depuis une copie du projet où nom, adresse et coordonnées du client, adresse du chantier et références cadastrales sont remplacés par des libellés neutres dans la langue du projet ; les reprises exactes de ces valeurs dans les textes libres sont remplacées aussi ; métadonnées sans titre, sujet ni auteur ; la sortie ajoute `removed_fields` ; le projet n'est pas modifié

## annotation.text

- En bref : entrée `{doc, view_id, point, text, size_mm?, align?, rotation_deg?, annotation_id?}` ; sortie `{annotation_id}` ; inverse : `annotation.restore` (supprime)
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Vue : vue plan (le texte est rangé sur son niveau actif), identifiant d'élévation ou de coupe
- Plusieurs lignes séparées par `\n` ; `point` est sur la ligne de base de la première, les suivantes dessous
- `size_mm` : hauteur des capitales en mm papier (2,5 par défaut, de 0,5 à 100), la même au 1:50 et au 1:100
- Champs remplacés à l'affichage par leur valeur courante : `{project.name}`, `{level.name}` (nom du niveau, de l'élévation ou de la coupe), `{date}` (jour de la dernière modification du projet)
- Rendu dans le calque Textes : masqué avec lui ; calque « Annotations » des PDF et groupe `annotations` des SVG, texte sélectionnable
- Erreurs : `view_not_found`, `invalid_input` (texte vide, taille hors bornes)
- Story : S07.3

## annotation.leader

- En bref : entrée `{doc, view_id, target: {point?, object_id?}, text_point, text, size_mm?, annotation_id?}` ; sortie `{annotation_id}` ; inverse : `annotation.restore` (supprime)
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- `target.object_id` : la pointe se pose au centre de l'emprise de l'objet (ou sur `target.point`) et suit l'objet quand il bouge ; objet supprimé, elle reste au dernier point enregistré
- Trait du texte à la pointe, pointe pleine, texte du côté opposé à la pointe
- Erreurs : `object_not_found` (chemin `/target/object_id`), `view_not_found`, `invalid_input` (ni point ni objet)
- Story : S07.3

## legend.create

- En bref : entrée `{doc, view_id, point, count?, categories?, size_mm?, legend_id?}` ; sortie `{legend_id, entries}` ; inverse : `annotation.restore` (supprime)
- Légende vivante : une ligne par type de symbole présent dans la vue (symbole, libellé dans la langue du projet, nombre si `count`), recalculée à chaque rendu ; rien de dessiné sans symbole
- Catégories : `electrical` (appareils électriques du niveau), `plumbing` (réseaux d'eau et d'évacuation présents, trait de leur couleur), `materials` (parements des façades : un carré de couleur par matériau vu, avec `color`)
- `view_id` peut être une feuille : la légende réunit alors les plans et les façades posés sur elle
- `point` : coin haut gauche du cadre, en mm de la vue, ou en mm papier sur une feuille
- Erreurs : `view_not_found`, `invalid_input` (catégorie inconnue)
- Story : S07.3

## annotation.update

- En bref : entrée `{doc, annotation_id, point?, text?, size_mm?, align?, rotation_deg?, text_point?, target?, count?, categories?}` ; sortie `{annotation_id}` ; inverse : `annotation.restore` (valeurs précédentes)
- Texte : `point`, `text`, `size_mm`, `align`, `rotation_deg` ; repère : `text`, `size_mm`, `text_point`, `target` ; légende : `point`, `size_mm`, `count`, `categories` (liste vide : toutes)
- Un champ sans objet pour la sorte d'annotation est refusé (`invalid_input`)
- Erreurs : `annotation_not_found`, `object_not_found`, `invalid_input`
- Story : S07.3

## annotation.delete

- En bref : entrée `{doc, annotation_id}` ; sortie `{}` ; inverse : `annotation.restore` (recrée)
- Erreurs : `annotation_not_found`
- Story : S07.3

## annotation.list

- En bref : entrée `{doc, view_id?}` ; sortie `{annotations}` ; requête
- Pour chaque annotation : sorte (`text`, `leader`, `legend`), vue où elle est rangée, point, texte saisi et texte affiché (champs remplacés), pointe du repère, entrées courantes de la légende
- Sans `view_id` : toutes les vues
- Erreurs : `view_not_found`
- Story : S07.3

## annotation.restore

- En bref : entrée `{doc, annotations}` ; sortie `{}` ; inverse d'elle-même
- Inverse des commandes `annotation.*` et `legend.create` : remet les annotations de toutes les vues
- Story : S07.3

## material.list

- En bref : entrée `{doc, family?}` ; sortie `{materials, families}` ; requête
- Bibliothèque fournie (`data/materials.json`, créée par le projet, CC0-1.0) puis matériaux du projet ; chacun avec nom traduit (`name_key` pour la bibliothèque), famille, couleur, texture, rugosité, hachure, licence et origine (`builtin` ou `project`)
- `texture` (S06.9) : `{texture_id, source, side_mm, family?, license}` ; `source` = `builtin` (image de `assets/textures`, 27 textures CC0 dessinées par le projet : carrelage, parquet, brique, pierre, enduit, béton, bois, moquette, tuiles et ardoise de couverture) ou `asset` (ressource du projet) ; `side_mm` = côté du motif ; absente : couleur unie
- `families` : familles présentes, nommées dans la langue du projet
- Story : S06.7, S06.9

## material.create

- En bref : entrée `{doc, name, family, color, texture_asset?, texture_path?, texture_scale_mm?, roughness?, hatch?, license?, material_id?}` ; sortie `{material_id, texture_asset?}` ; inverse : `material.restore` (supprime), plus le retrait de la ressource créée
- Texture : ressource du projet déjà ajoutée par `asset.add` (`texture_asset`), ou image PNG ou JPEG lue sur l'hôte (`texture_path`, S06.9) enregistrée comme ressource du projet (`texture_asset` en sortie) ; une seule des deux ; la ressource ne peut plus être retirée tant qu'un matériau l'utilise (`asset_in_use`)
- Image : au plus 4096 px de côté et 16 Mio, sinon `texture_too_large` (`width`, `height`, `size`) ; autre format : `unsupported_image`
- `texture_scale_mm` : côté du motif (1000 mm par défaut)
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Licence obligatoire avec une texture : identifiant SPDX CC0-1.0 ou CC-BY-* (sans NC ni ND) et auteur ; sinon `license_required`
- Identifiant `prj-…` par défaut ; le rejeu reprend l'image depuis l'historique (`blob`)
- Erreurs : `license_required`, `asset_not_found`, `texture_too_large`, `unsupported_image`, `image_too_many_pixels`, `file_not_found`, `io_error`, `invalid_input` (couleur `#rrggbb`, rugosité de 0 à 1, hachure inconnue, deux sources de texture)
- Story : S06.7, S06.9

## material.apply

- En bref : entrée `{doc, material_id, target: {kind, id?, face?}}` ; sortie `{faces_changed}` ; inverse : `material.restore` (matériaux précédents de toutes les faces)
- `kind` : `face` (avec `face`), `object`, `room`, `level` ou `project` ; `material_id: null` retire l'affectation de la cible
- Faces nommées : `left`/`right` d'un mur ou d'une cloison (côtés de son tracé, doublages compris), `floor`/`ceiling` d'une pièce, `top`/`bottom` d'un plancher
- Pour chaque face, la cible la plus précise l'emporte : face, objet, pièce, niveau, projet. Une pièce couvre son sol, son plafond et les faces des murs tournées vers elle ; niveau et projet couvrent les faces des murs, sols et plafonds ; les faces d'un plancher ne prennent une finition que par la face ou l'objet
- `faces_changed` : faces dont le matériau effectif a changé
- Vue 3D : sol fini, plafond teinté et pellicule devant chaque face de mur finie ; le pinceau (`plancraft_render::material::BrushTool`) produit cette entrée pour la face cliquée
- Erreurs : `material_not_found`, `target_not_found`, `invalid_input`
- Story : S06.7

## material.pick

- En bref : entrée `{doc, object_id, face?}` ; sortie `{material_id, source, textures?: [{face, material_id, side_mm, scale_mm?, rotation_deg, offset_mm}]}` ; requête
- Pipette : matériau effectif de la face (ou de l'objet sans face) et cible dont il vient (`face`, `object`, `room`, `level`, `project`) ; sans finition, `construction` et le matériau de la couche extérieure (plaque de plâtre d'un doublage, couche du plancher) s'il est connu
- `textures` (S06.9) : faces de l'objet dont la finition a un motif, avec son placement ; la face `covering` désigne la couverture d'une toiture
- Erreurs : `object_not_found`, `invalid_input` (face inconnue pour l'objet)
- Story : S06.7, S06.9

## material.areas

- En bref : entrée `{doc, level_id?}` ; sortie `{materials: [{material_id, area_m2, faces}]}` ; requête
- Surface couverte par chaque matériau de finition, pour les métrés : face de mur = longueur du tracé × hauteur moins les baies, plus, dehors, le pignon et la suite du mur au-dessus d'un toit plus bas ; sol et plafond = aire de la pièce ; plancher = aire nette
- Erreurs : `level_not_found`
- Story : S06.7

## material.texture.set

- En bref : entrée `{doc, object_id, face, scale_mm?, rotation_deg?, offset_mm?: [u, v], reset?}` ; sortie `{object_id, face, texture: {scale_mm?, rotation_deg, offset_mm}}` ; inverse : `material.restore` (réglage précédent)
- Placement du motif de la texture sur une face nommée (comme `material.apply` : `left`/`right` d'un mur, `floor`/`ceiling` d'une pièce, `top`/`bottom` d'un plancher ; `covering` : toute la couverture d'une toiture, lucarnes comprises, ou une zone de revêtement mural) ; enregistré dans `project.json` (`finishes.textures`), même sans finition posée
- `scale_mm` : le motif se répète tous les `scale_mm` mm (`null` : côté du motif du matériau) ; `rotation_deg` ramené entre 0 et 360 ; `offset_mm` : origine du motif sur la face ; champs absents gardés ; `reset` repart du placement par défaut
- Coordonnées sur la face, en mm : le long du mur depuis son départ (d'une zone de revêtement : depuis son bord, sans rupture d'un mur au suivant) et en hauteur depuis le niveau (couper ou joindre un mur garde le motif en place ; la façade d'une lucarne continue celui du mur) ; en plan (x, y) pour un sol, un plafond ou un plancher ; pour une toiture, dans le plan de chaque pan, le long de l'égout puis en montant la pente
- Vue 3D : texture filtrée avec mipmaps ; image non carrée : la largeur du motif est celle réglée, la hauteur suit ses proportions ; sans texture utilisable (image illisible, GPU sans tableau de textures assez grand), couleur de base du matériau
- Erreurs : `object_not_found`, `invalid_face`, `invalid_input` (échelle ≤ 0, nombres non finis)
- Story : S06.9

## material.restore

- En bref : entrée `{doc, materials, finishes}` ; sortie `{}` ; inverse d'elle-même
- Inverse des commandes `material.create`, `material.apply` et `material.texture.set`
- Story : S06.7

## takeoff.compute

- En bref : entrée `{doc, group_by?, categories?, level_ids?, rules?, phase_filter?, locale?}` ; sortie `{lines, totals, recomputed}` ; requête
- Lignes : `line_id`, catégorie, lot de travaux (`trade`), clé de libellé, nom lisible (`name`), code de la sorte (`kind`) et matériau éventuels, quantité, unité, pièce, lot, niveau, phase, objets d'origine (`object_ids`)
- `name` (lignes et totaux) : ouvrage, sorte et matériau dans la langue `locale`, à défaut celle du projet (« Appareil électrique · Prise 16 A ») ; c'est ce texte que montrent le panneau et les tableaux exportés, `kind` garde le code qui sert aux prix
- Catégories : `wall_layer` et `partition` (une ligne par couche, m² de face = longueur du tracé × hauteur, avec le pignon jusqu'au rampant et la suite du mur qui dépasse d'un toit plus bas, même sans `wall.attach_to_roof` ; vides déduits au-delà du seuil), `lining` (une ligne par couche hors lame d'air, dans la pièce bordée), `floor_covering` et `ceiling` (m² de la pièce, matériau de finition s'il y en a un), `skirting` (ml : périmètre de la pièce moins les portes qui y donnent), `slab` (m³ net), `door`, `window`, `stair`, `electrical` (u, par sorte ; un bloc de n postes compte n), `finish` (m² par face finie, S06.7 ; le pignon ne compte que sur la face extérieure, et sur les deux faces si le mur est attaché à la toiture ; la suite du mur au-dessus d'un toit plus bas, toujours sur la seule face extérieure), `partial_demolition` (m³ de mur démoli pour une baie neuve dans un mur conservé, lot `demolition`, état `demolished`) et `infill` (m³ de rebouchage d'une baie existante démolie, état `new`), S16.3 ; volumes arrondis au millième
- Phase (S16.3) : chaque ligne d'un objet à phase porte `kept`, `demolished`, `new`, ou `temporary` pour un objet provisoire (étaiement, protection), compté à part ; `phase_filter` ne garde que les lignes des états donnés (les lignes sans phase, pièces et finitions, sont alors écartées)
- `group_by` : `level`, `room`, `lot`, `phase`, `trade`, combinables ; `totals` additionne par groupe et par ouvrage (catégorie, sorte, matériau, unité) ; sans `group_by`, totaux du projet
- Règles : `data/takeoff/rules.fr.json`, puis la copie de l'utilisateur dans le stockage de l'application (`takeoff/rules.json`, même forme, champs partiels), puis `rules` de l'appel, catégorie par catégorie
- Cache par objet : seules les lignes des objets touchés sont recalculées (`recomputed`) ; les finitions sont recalculées à chaque appel
- Formes de métré (S17.2) : une ligne par forme, nommée (`label`), dans sa catégorie, en m² (surface) ou ml (longueur), plus une ligne m² de surface verticale pour une longueur qui a une hauteur ; unité de la forme, lot de travaux de la forme, sinon de la règle de la catégorie, sinon `other` ; les totaux séparent les ouvrages par nom
- Toitures (S15.3) : `roofing` (lot `roofing`) : une ligne m² par pan (`kind` `pan`, surface rampante dessus compris débords, lucarnes et fenêtres de toit déduites au-delà de `deduct_openings_over_m2`), une ligne m² par lucarne, de toute forme (`kind` `pan`, surface rampante de son toit, seulement si son percement est déduit du pan), une ligne ml par sorte de ligne de toiture (`ridge`, `hip`, `valley`, `rake`, `eave`, longueurs sur la pente ; lucarnes comprises : `valley` compte aussi leur raccord avec le pan, `rake` le bord haut d'un chien-assis) et, si la règle donne `units_per_m2` (produit de couverture choisi), une ligne `element` en u (surface nette × éléments par m², arrondi à l'unité supérieure) ; `flashing` (lot `roofing`) : gouttières `gutter` (ml d'égout) et descentes `downpipe` (u : une par tranche commencée de `downpipe_every_m` mètres de chaque longueur continue d'égout, 12 par défaut ; un tronçon de moins de 3 m coupé par une lucarne se raccorde à son voisin), et pour un toit d'annexe (S15.15) le solin `wall_flashing` (ml, tout le raccord contre la maison) et, là où l'eau y arrive, le chéneau `box_gutter` (ml), avec ses descentes ; une lucarne qui atteint l'égout interrompt l'égout et la gouttière sur sa largeur ; `framing` (lot `framing`) : bois de charpente S15.2 en ml et en m³ par type et section (`kind` `rafter:63x175`)
- Parois de lucarne (#761) : `dormer_panel` (lot `roofing`), seulement pour une épaisseur saisie : par lucarne et par sorte (`cheek`, `front`, `roof`), une ligne m² (surface moyenne) et une ligne m³ (volume dessiné, baies déduites), nommées par l'épaisseur ; s'ajoutent à la couverture `roofing`. Derrière un fronton, `roofing` change un peu : le petit toit commence au dos de la façade épaisse
- Sanitaires et meubles : comptés quand ils existeront dans le modèle (E09, S14.4)
- Erreurs : `level_not_found`, `invalid_input` (unité inconnue, seuil négatif, `downpipe_every_m` ou `units_per_m2` non positif)
- Story : S17.1, S17.2, S16.3, S15.3, S15.7, S15.15

## takeoff.rules

- En bref : entrée `{doc}` ; sortie `{rules: [{category, unit, trade, deduct_openings_over_m2?, deduct_door_widths?}]}` ; requête
- Règles en vigueur : fichier fourni complété par celui de l'utilisateur
- Story : S17.1

## takeoff.shape.create

- En bref : entrée `{doc, level_id, points, closed, name, category, trade?, lot_id?, phase?, height?}` ; sortie `{shape_id, quantity, unit, vertical_area?, room_id?}` ; annulation : supprime la forme
- Surface : polygone fermé d'au moins 3 sommets (le premier peut être répété à la fin), en m² ; longueur : polyligne ouverte d'au moins 2 sommets, en ml ; `height` (longueur seulement) donne aussi la surface verticale en m²
- Rattachement : pièce qui contient le centre de gravité de la surface ou le milieu de la polyligne, retrouvée à chaque calcul ; lot donné, sinon celui de la pièce ; phase `kept`, `demolished` ou `new`
- Les formes ne sont pas des objets du bâtiment : seuls `takeoff.compute` et la vue fournie « Métrés » les montrent
- Erreurs : `level_not_found`, `lot_not_found`, `invalid_polygon` (polygone qui se recoupe ou de surface nulle), `invalid_input` (polyligne de longueur nulle, nom ou catégorie vides, hauteur sur une surface)
- Story : S17.2

## takeoff.shape.update

- En bref : entrée `{doc, shape_id, points?, closed?, name?, category?, trade?, lot_id?, phase?, height?}` ; sortie comme `takeoff.shape.create` ; annulation : valeurs précédentes
- `null` sur `trade`, `lot_id`, `phase` ou `height` retire la valeur ; fermer une polyligne oublie sa hauteur
- Erreurs : `shape_not_found`, `lot_not_found`, `invalid_polygon`, `invalid_input`
- Story : S17.2

## takeoff.shape.delete

- En bref : entrée `{doc, shape_id}` ; sortie `{}` ; annulation : recrée la forme
- Erreurs : `shape_not_found`
- Story : S17.2

## takeoff.shape.restore

- En bref : entrée `{doc, level_id, shapes}` ; sortie `{}` ; remet les formes d'un niveau telles quelles (inverse des trois commandes précédentes)
- Erreurs : `level_not_found`
- Story : S17.2

## schedule.categories

- En bref : entrée `{doc}` ; sortie `{categories: [{category, label, properties: [{prop, label, kind}], default_columns}]}` ; requête
- Catégories : `rooms`, `doors`, `windows`, `electrical`, `plumbing`, `furniture`, `appliances`, `hvac`
- `furniture` : objets de la bibliothèque (hors sanitaires) et meubles de cuisine ; `plumbing` : sanitaires posés et évier de cuisine, avec type et raccordements ; `appliances` : électroménager avec sa puissance ; `hvac` : radiateurs, générateurs, ballons, ventilation et bouches avec puissance, débit et volume (S17.9)
- Les quatre catégories d'objets ont au moins `mark`, `level`, `room`, `name`, `width`, `depth`, `height`, `reference`, `quantity` ; la pièce est celle qui contient le point d'insertion (celle que regarde un équipement mural), sinon « Hors pièce » ; dimensions posées (après `object.resize`)
- `kind` : `text`, `length` (mm, affichée dans l'unité du projet), `area` (m²), `count`, `power` (W), `airflow` (m³/h)
- Story : S17.3, S17.9

## schedule.create

- En bref : entrée `{doc, category, name?, columns?: [{prop, label?}], sort?: [{prop, descending?}], group?, level_ids?, numbering?: {pattern}}` ; sortie `{schedule_id}` ; annulation : supprime la nomenclature et les repères posés
- Colonnes absentes : colonnes par défaut de la catégorie ; libellé absent : nom de la propriété dans la langue du projet, avec l'unité des longueurs (`Largeur (cm)`) et des surfaces
- Numérotation : `{level}` (0 pour le premier niveau hors sol, négatif en dessous), `{n}` ou `{n:02}` (compteur sur 2 chiffres, par niveau si `{level}` est présent) ; `P{level}{n:02}` donne `P001` ; les repères sont posés sur les objets qui n'en ont pas ; en plan, un repère s'écarte de 70 cm au plus pour ne pas croiser un trait
- Erreurs : `unknown_category` (catégorie absente, projet inchangé), `unknown_column` (colonne ou clé de tri), `level_not_found`, `invalid_input` (modèle sans compteur, nom vide)
- Story : S17.3, S17.9

## schedule.update

- En bref : entrée `{doc, schedule_id, name?, columns?, sort?, group?, level_ids?, numbering?}` ; sortie `{schedule_id}` ; annulation : valeurs et repères précédents
- `null` sur `level_ids` : tous les niveaux ; sur `numbering` : plus de numérotation (les repères posés restent) ; `columns: []` : colonnes par défaut
- Pose les repères des objets ajoutés depuis la dernière commande de la nomenclature
- Erreurs : `schedule_not_found`, `unknown_column`, `level_not_found`, `invalid_input`
- Story : S17.3

## schedule.delete

- En bref : entrée `{doc, schedule_id}` ; sortie `{}` ; annulation : recrée la nomenclature et ses tableaux
- Ses tableaux posés sur les feuilles partent avec elle ; les repères des objets restent
- Erreurs : `schedule_not_found`
- Story : S17.3

## schedule.compute

- En bref : entrée `{doc, schedule_id}` ; sortie `{title, columns: [{prop, label}], rows: [{mark?, values, quantity, object_ids}]}` ; requête
- Lignes lues dans le modèle à chaque appel ; tri par les clés données, sinon par repère puis niveau ; avec `group`, les objets aux mêmes valeurs affichées (hors repère) font une ligne avec leur quantité et leurs repères ; meubles, sanitaires, électroménager et équipements de chauffage doivent aussi avoir le même modèle et les mêmes dimensions, même si ces colonnes ne sont pas affichées, et leur colonne `quantity` donne ce total (S17.9)
- Un objet ajouté après la numérotation reçoit le numéro suivant le plus grand déjà posé : les trous laissés par une suppression restent
- `object_ids` : objets à sélectionner dans le plan quand on clique la ligne
- Erreurs : `schedule_not_found`
- Story : S17.3, S17.9

## schedule.renumber

- En bref : entrée `{doc, schedule_id}` ; sortie `{count}` ; annulation : repères précédents
- Renumérote tous les objets de la catégorie à partir de 1, sans trou (seule façon de combler les trous)
- Erreurs : `schedule_not_found`, `schedule_not_numbered`
- Story : S17.3

## schedule.place

- En bref : entrée `{doc, schedule_id, sheet_id, position: [x, y], text_mm?}` ; sortie `{table_id}` ; annulation : retire le tableau
- `position` : coin haut gauche du tableau sur la feuille, en mm ; `text_mm` : hauteur des textes (2,5 mm par défaut)
- Le tableau est redessiné depuis le modèle à chaque lecture de la feuille ; calque PDF « Nomenclatures »
- Erreurs : `schedule_not_found`, `sheet_not_found`, `invalid_input`
- Story : S17.3

## schedule.unplace

- En bref : entrée `{doc, table_id}` ; sortie `{}` ; annulation : remet le tableau
- Erreurs : `table_not_found`
- Story : S17.3

## schedule.restore

- En bref : entrée `{doc, schedules, marks, sheets?}` ; sortie `{}` ; remet nomenclatures, repères et feuilles (inverse des commandes `schedule.*`)
- Story : S17.3

## pricebook.set

- En bref : entrée `{doc?, scope: "user"|"project", code, label?, unit?, unit_price_cents?, vat_rate?, category?, material_id?, kind?}` ; sortie `{code, price}` ; annulation : bordereau précédent (`pricebook.restore`)
- `copied_on` : date de copie imposée (`AAAA-MM-JJ`), notée dans l'historique pour que rétablir garde celle d'origine
- Deux bordereaux : la bibliothèque de l'utilisateur (`scope: "user"`, stockage de l'application `pricebook/prices.json`, hors du fichier projet, commune à tous les projets) et les prix copiés dans le projet (`scope: "project"`, `doc` requis, champ `prices` du format, avec la date de copie `copied_on`)
- Un nouveau prix demande `label`, `unit` (`m2`, `ml`, `m3`, `u`), `unit_price_cents` (centimes HT) et `vat_rate` (pour cent, au centième) ; en portée `project`, un code seul copie le prix de la bibliothèque, daté du jour, et les champs donnés le modifient
- `category` lie le prix aux lignes de métré de cette catégorie, `material_id` et `kind` le restreignent ; l'unité doit être celle de la règle de métré de la catégorie (`unit_mismatch`)
- Aucune règle fiscale codée : le taux de TVA est celui saisi
- En portée `user`, l'opération n'est pas enregistrée dans le fichier du projet : elle s'annule tant qu'il reste ouvert
- Erreurs : `invalid_input` (champ manquant, taux hors de 0 à 100, `doc` absent en portée projet), `unit_mismatch`, `io_error`
- Story : S17.4

## pricebook.freeze

- En bref : entrée `{doc, codes?}` ; sortie `{frozen: [{code, unit_price_cents, copied_on}], skipped: [code]}` ; annulation : bordereau du projet précédent (`pricebook.restore`), une seule opération
- Copie dans le projet, datés du jour, les prix de la bibliothèque de l'utilisateur ; sans `codes`, ceux des codes cités par les lignes de `estimate.build` ; un prix déjà figé est remplacé par celui de la bibliothèque
- `skipped` : codes sans prix dans la bibliothèque, laissés tels quels
- Les prix ne se figent que sur demande : bouton « Figer les prix » du panneau Métrés (S24.12)
- Erreurs : `nothing_to_freeze` (aucun code à copier, projet inchangé), `doc_not_found`
- Story : S24.12

## pricebook.import

- En bref : entrée `{doc?, scope, path?, content?}` (fichier de l'hôte ou texte, l'un des deux) ; sortie `{created, updated, rejected: [{line, code}]}` ; annulation : bordereau précédent
- CSV avec en-tête, séparateur `;`, `,` ou tabulation (celui de l'en-tête), guillemets doubles ; colonnes `code`, `label`, `unit`, `unit_price`, `vat_rate`, et facultatives `category`, `material_id`, `kind` (noms français admis : libellé, unité, prix_ht, tva, catégorie…)
- En portée `user`, l'opération n'est pas enregistrée dans le fichier du projet, qui n'emporte donc pas les prix personnels : elle s'annule tant que le projet reste ouvert, plus après réouverture. De même pour `pricebook.set`
- Prix en euros, virgule ou point décimal, deux décimales au plus, `€` et espaces ignorés ; unités `m²`/`m³` admises
- Crée ou met à jour les prix par code ; en portée `project`, chaque prix importé est daté du jour, ou de `copied_on` (rejeu)
- Le rejeu ne relit pas le fichier : l'historique note son texte (`content`) à la place de `path`
- Lignes refusées, numérotées dans le fichier (en-tête = 1) : `invalid_row`, `invalid_code`, `duplicate_code`, `invalid_label`, `invalid_unit`, `invalid_price`, `invalid_vat_rate`, `unit_mismatch`
- Erreurs : `invalid_csv` (fichier vide, colonne requise absente, non UTF-8), `io_error`, `invalid_input`
- Story : S17.4

## pricebook.list

- En bref : entrée `{doc?, scope, category?}` ; sortie `{items}` triés par code ; requête
- Story : S17.4

## pricebook.restore

- En bref : entrée `{doc?, scope, prices}` ; sortie `{count}` ; annulation des commandes de prix : remet le bordereau tel quel
- Story : S17.4

## estimate.build

- En bref : entrée `{doc, margin_pct?, overrides?: [{line_id?|trade?, margin_pct?, code?}], group_by?: ["lot"|"phase"|"trade"], locale?}` ; sortie `{lines, totals: {ht_cents, vat_by_rate: [{vat_rate, base_ht_cents, vat_cents}], ttc_cents}, groups?, warnings}` ; requête
- Une ligne par ligne de métré (`takeoff.compute`, lu sans rien changer) : `line_id`, nom lisible (`name`, langue `locale`), code et libellé du prix (`price_label`, absent quand c'est celui que l'application avait rempli : `name` s'affiche), provenance (`project` puis `user`), quantité, unité, prix unitaire, marge, total HT (`total_ht_cents`), taux de TVA, lot de travaux, phase, lot
- Prix d'une ligne : celui de `overrides[].code` pour la ligne, sinon le prix de la catégorie de la ligne le plus précis (matériau, sorte), d'abord parmi les prix du projet, puis dans la bibliothèque
- Marge en pour cent : globale (`margin_pct`, 0 par défaut), remplacée par celle du lot de travaux (`overrides[].trade`) puis par celle de la ligne (`overrides[].line_id`) ; coefficient sur le déboursé : total = quantité × prix × (1 + marge)
- Calcul en entiers : quantité au millième, centimes, marge au centième de pour cent ; chaque total de ligne arrondi au centime (moitié vers le haut) ; TVA par taux sur la somme HT du groupe, arrondie au centime ; TTC = HT + TVA
- `groups` : totaux par lot (copropriété), phase et lot de travaux, combinables
- Avertissements `{code, message_key, line_id?, price_code?}` : `price_missing` (ligne gardée à prix zéro), `price_not_found`, `unit_mismatch` (prix d'une autre unité, ligne à zéro), `price_from_library` (prix pas encore copié dans le projet : `pricebook.set` en portée projet le copie)
- Le métré change : l'estimation suivante suit, avec les prix copiés dans le projet
- Erreurs : `invalid_input` (marge hors de -100 à 1 000 %, réglage sans cible ou à deux cibles, `code` sans `line_id`)
- Story : S17.4

## estimate.export

- En bref : entrée `{doc, path, format: "xlsx"|"ods"|"csv", group_by?: ["lot"|"phase"|"trade"], locale?, margin_pct?, overrides?}` ; sortie `{path, sheets?, rows}` ; requête (le projet n'est pas modifié, seul le fichier est écrit)
- Lignes et marges comme `estimate.build` ; colonnes : code, libellé, lot de travaux, phase, pièce, quantité, unité, prix unitaire HT, marge, total HT, puis taux de TVA
- XLSX (Office Open XML) et ODS (OpenDocument) : une feuille par regroupement (une seule feuille de lignes sans `group_by`) avec sa ligne Total HT, puis une feuille de synthèse (total HT de chaque feuille, total HT, base et TVA par taux, total TTC)
- Quantités et montants écrits comme nombres avec format d'affichage (décimales selon l'unité, euros, pourcentages) ; total de ligne `ROUND(quantité × prix × (1 + marge), 2)`, totaux de feuille et de synthèse en formules (`SUM`, `SUMIF` par taux), chacune avec la valeur calculée par le logiciel ; le XLSX demande un recalcul à l'ouverture
- CSV : UTF-8 avec BOM, une ligne par ligne d'estimation ; en français `;` et virgule décimale, en anglais `,` et point
- Langue des en-têtes, libellés et nombres : `locale`, sinon celle des documents du projet
- Erreurs : `write_failed` (fichier impossible à écrire, avec `path`), `invalid_input`
- Story : S17.6

## takeoff.export

- En bref : entrée `{doc, path, format, group_by?, locale?}` ; sortie `{path, sheets?, rows}` ; requête
- Lignes de métré sans prix : libellé, lot de travaux, phase, pièce, niveau, quantité, unité ; une feuille par regroupement en XLSX et ODS
- Erreurs : `write_failed`
- Story : S17.6

# Domaine variant : Variantes d'aménagement

Options A/B/C d'un même projet (cuisine ouverte ou fermée…), sans le dupliquer. La variante
principale est le projet lui-même : son identifiant est celui du projet. Une autre variante ne
garde que ses différences avec la principale, élément par élément (mur, ouverture, pièce, tout
objet à identifiant rangé dans une liste), le reste champ par champ. Une modification de la
principale passe dans les autres variantes, sauf aux éléments qu'elles ont modifiés (décision
de Cédric, 2026-12-05). Toutes les commandes éditent la variante courante. Ressources, dates et
identifiant du projet sont communs. 10 variantes au plus, principale comprise.

## variant.create

- En bref : entrée `{doc, name, from?, proposal_id?, variant_id?, overrides?}` ; sortie `{variant_id, changes}` ; inverse : `variant.delete`
- Part de la variante courante, ou de `from` ; ne bascule pas : `variant.switch` ensuite
- `proposal_id` (S13.2) : la variante est la variante courante avec la proposition appliquée ; la courante ne change pas. L'historique enregistre les différences obtenues (`overrides`), pas la proposition, qui est un état de session
- `changes` : nombre d'entrées qui diffèrent de la principale
- Erreurs : `too_many_variants` (`max`), `variant_name_taken`, `variant_not_found` (`from`), `proposal_not_found`
- Story : S13.3

## variant.switch

- En bref : entrée `{doc, variant_id, back?}` ; sortie `{variant_id}` ; inverse : `variant.switch` vers la variante d'avant, avec `back` : suivi des variantes et ordre des éléments remis à l'identique (rien n'y est gardé des variantes que la bascule ne touche pas)
- La variante devient celle qui est montrée et éditée ; les pièces et planchers sont recalculés si ses murs diffèrent
- Story : S13.3

## variant.delete

- En bref : entrée `{doc, variant_id}` ; sortie `{}` ; inverse : `variant.restore`
- Variante courante : bascule d'abord sur la principale. La principale ne se supprime pas (`cannot_delete_main`)
- Story : S13.3

## variant.restore

- En bref : entrée `{doc, variant, index, activate, back?}` ; sortie `{variant_id}` ; inverse : `variant.delete`
- Annulation de `variant.delete` : remet la variante avec ses différences, à son rang, et la remet courante si elle l'était
- Story : S13.3

## variant.list

- En bref : entrée `{doc}` ; sortie `{variants: [{variant_id, name, main, active, changes}]}` ; lecture seule
- La principale en tête (nom « Principale » dans la langue du projet si aucun nom n'est donné)
- Story : S13.3

## variant.compare

- En bref : entrée `{doc, variant_ids, level_id?, width?, height?}` ; sortie `{variants: [{variant_id, name, habitable_mm2?, floor_mm2, rooms, estimate_ht_cents?, plan_png?}], warnings}` ; lecture seule
- Surfaces de l'état projeté (`surface.report`), pièces de tous les niveaux, coût hors taxes sans marge (`estimate.build`, absent sans prix), plan du niveau (le premier par défaut) en PNG base64 au même cadrage pour toutes les variantes, 640 × 480 par défaut
- Sans moteur de rendu : indicateurs seuls, `warnings: ["render_unavailable"]`
- Story : S13.3

# Domaine model : Modèle

Contrôles qui portent sur le modèle entier.

## model.compare

- En bref : entrée `{doc, reference_path, level_id?}` ; sortie `{pairs: [{object_id, reference_id, kind, max_deviation_mm, height_deviation_mm?}], unmatched: {ours, reference}, max_deviation_mm}` ; lecture seule
- Compare les murs et les ouvertures d'un niveau (le premier par défaut) à ceux d'un projet de référence (`.plancraft` ou `project.json`) : niveau homologue par altitude, sinon par rang
- Murs appariés s'ils sont parallèles (5°), proches (écart latéral au plus l'épaisseur) et se recouvrent d'au moins la moitié du plus court ; écart = plus grand écart des extrémités d'axe ou d'épaisseur. Ouvertures : même famille (porte ou fenêtre), centres à moins d'une largeur ; écart = distance des centres ou différence de largeur ; écart de hauteur à part
- Sert à mesurer un décalque (banc `tests/eval/trace/`) ou deux variantes d'un projet
- Erreurs : `file_not_found`, `file_corrupted`, `schema_too_new`, `invalid_project`, `level_not_found`, `io_error`
- Story : S13.1

# Domaine i18n : Textes traduits

## i18n.catalog

- En bref : entrée `{lang}` ; sortie `{lang, messages: {clé: texte}, completeness}` : messages de la langue, variables laissées `{$nom}`, `completeness` = part des clés du français (langue source) traduites, entre 0 et 1
- Catalogues Fluent `crates/plancraft-i18n/locales/<langue>/<domaine>.ftl`, embarqués ; clé absente : texte français, clé journalisée
- Erreur : `unknown_language` (langue sans catalogue)
- Story : S22.1

## import.sh3d

- En bref : entrée `{path, furniture?: match|box|skip, name?}` ; sortie `{doc, report: {levels, walls, rooms, openings, furniture: {matched, boxed, skipped}, ignored}}` ; nouveau document (sans annulation), tâche longue par MCP
- Lecture de l'entrée `Home.xml` de l'archive, d'après la description XML publique du format (centimètres convertis en mm, axe Y inversé) ; les modèles 3D et textures du fichier ne sont pas lus (licences inconnues)
- Niveaux (altitude, hauteur, épaisseur de plancher), murs (tracé, épaisseur, hauteur ; courbes ramenés à la corde, en pente à leur plus grande hauteur), pièces (nom repris par la pièce détectée qui les recouvre), portes et fenêtres dans le mur le plus proche du même niveau (largeur, hauteur, allège ; fenêtre d'après le nom, sinon allège > 300 mm)
- Meubles : `match` (défaut) prend l'objet de la bibliothèque désigné par un mot du nom (français ou anglais), de dimensions les plus proches, sinon une boîte aux mêmes dimensions (objet du projet) ; `box` : toujours une boîte ; `skip` : ignorés
- `ignored` compte ce qui n'est pas repris : murs nuls, portes et fenêtres sans mur, lignes, cotes, textes, caméras…
- Erreurs : archive ou XML illisible, `Home.xml` absent : `invalid_sh3d` ; `file_not_found`, `io_error`
- Story : S12.6

## import.model

- En bref : entrée `{doc, name, category, license: {spdx, author, source_url?}}` et une source : `path` ou `asset_id` ; sortie `{library_item_id, size_mm: [x, y, z], triangles, asset_id}` ; inverse : `library.imported.delete`, puis `asset.remove` si l'import a ajouté la ressource ; tâche longue par MCP
- Formats : glTF 2.0 (`.glb`, ou `.gltf` avec tampons et images embarqués ou voisins) et OBJ (`.mtl` et textures voisins), reconnus par leur contenu. Les noms de fichiers voisins sont relatifs au fichier, sans remontée (`..`) ni chemin absolu
- Unités : mètres, axe vertical +y (convention glTF, supposée pour l'OBJ). Transformations des nœuds appliquées, primitives non triangulaires ignorées
- Normalisation : origine au centre de l'emprise en plan, au sol ; le maillage normalisé est gardé en ressource `.glb` du projet (`model/gltf-binary`), matériaux PBR et textures de couleur compris
- L'objet entre dans la bibliothèque du projet (`imported_items`, format v42) : identifiant `imported-<uuid>`, sous-catégorie `imported`, posé au sol, redimensionnable. Il se pose par `library.place` (`scale` uniforme ou par axe, REQ-07), se modifie par `object.*` et se dessine en plan par son contour vu de dessus (enveloppe convexe, REQ-08), en 3D par son maillage
- Licence (REQ-09) : identifiant SPDX libre (`CC0-1.0`, `CC-BY-*` sans NC ni ND) et auteur obligatoires, sinon `license_required` ; les objets sous CC-BY posés apparaissent dans les crédits des documents
- Taille (REQ-10) : au-delà de `max_model_triangles` triangles (réglage de la session, 200 000 par défaut), `model_too_complex` (`triangles`, `max`)
- `asset_id`, `library_item_id` : source et identifiant imposés (rejeu, annulation de `library.imported.delete`)
- Erreurs : `license_required`, `model_too_complex`, `unsupported_media_type`, `invalid_model` (`detail`), `file_not_found` (fichier ou voisin absent), `asset_not_found`, `asset_too_large`, `invalid_input` (`category` inconnue, nom vide)
- Story : S12.5

## library.imported.delete

- En bref : entrée `{doc, library_item_id}` ; sortie `{library_item_id}` ; inverse : `import.model` depuis la ressource gardée
- Retire un objet importé de la bibliothèque du projet ; la ressource reste dans le projet
- Erreurs : `item_not_found`, `item_in_use` (`count` objets posés)
- Story : S12.5
# Domaine locale : Formats régionaux

## locale.format

- En bref : entrée `{locale, kind: number|date|currency, value, currency?, style?}` ; sortie `{text}` ; lecture seule
- Données CLDR compilées (ICU4X, version CLDR notée dans `plancraft_i18n::format::CLDR_VERSION`) ; locale BCP 47 d'une langue livrée (`fr`, `en`), toute région : `fr-FR`, `fr-BE`, `fr-CH`, `fr-CA`, `fr-LU`, `en-US`, `en-GB`
- `number` : `value` nombre JSON ou texte décimal, chiffres gardés sans arrondi (`1234.5` → `1 234,5` en fr-FR, `1'234,5` en fr-CH, `1,234.5` en en-US). Séparateurs CLDR exacts : espace fine insécable U+202F en fr-FR et fr-BE, espace insécable U+00A0 en fr-CA
- `date` : `value` date ISO 8601 `AAAA-MM-JJ` ; `style` `short` (par défaut, année entière : `05/12/2026`, `12/5/2026`) ou `long` (`5 décembre 2026`)
- `currency` : `currency` ISO 4217 obligatoire ; arrondi à l'unité mineure de la devise (demi loin de zéro), symbole placé selon la locale (`1 234,50 €`, `€1,234.50`)
- Les valeurs du projet restent neutres (INV-9) : seul le texte dépend de la locale
- Erreurs : `unknown_locale` (étiquette invalide ou langue sans catalogue), `invalid_value` (`path` : `/value` ou `/currency`)
- Story : S22.3

## locale.parse

- En bref : entrée `{locale, text}` ; sortie `{value}` : nombre saisi, rendu sous forme neutre exacte (`2,5` → `"2.5"`) ; lecture seule
- Accepte le séparateur décimal de la locale, et le point quand il ne sert pas aux milliers ; séparateur de milliers et espaces seulement entre groupes de trois chiffres (`2,5` refusé en en-US)
- Erreurs : `unknown_locale`, `invalid_value`
- Story : S22.3

# Domaine selection : Sélection partagée

## selection.set

- En bref : entrée `{doc, object_ids, mode?}` (`mode` : `replace` par défaut, `add`, `remove`, `toggle` : ajoute ou retire selon le cas, comme Maj+clic) ; sortie `{object_ids, selection: [{id, category, level_id, update_command?}]}`
- Sélection du document tenue par la session (hors historique) : l'interface, la CLI et un client MCP connecté voient la même
- `update_command` : commande `*.update` dont le schéma construit l'inspecteur de l'objet (absente pour une catégorie sans modification)
- Un repère de désordre se sélectionne aussi (catégorie `defect`, S24.19)
- Erreur : `object_not_found` (pointeur `/object_ids/<i>`, rien n'est changé)
- Story : S14.1

## selection.get

- En bref : entrée `{doc}` ; sortie identique à `selection.set`
- Les objets supprimés depuis sont retirés de la réponse
- Story : S14.1

# Domaine tool : Outil actif

L'outil actif est un état de l'application (hors projet et hors historique), partagé par
l'interface, la CLI et un client MCP connecté (`mcp --connect`). La barre de commande de
l'application de bureau (`apps/shared/ui/commandbar/`) le montre : pastille et nom traduit de
l'outil, une pastille par paramètre tirée du schéma d'entrée de sa commande, nom de la commande
tel qu'au registre.

## tool.set

- En bref : entrée `{tool, params?}` ; sortie `{tool, command?, params}` ; état d'application, sans annulation
- `tool` : identifiant d'un outil déclaré au registre (`command.list`, bloc `tools`), ou `select` (aucune commande)
- `params` : valeurs de l'entrée de la commande de l'outil (longueurs en mm), ajoutées aux valeurs propres de l'outil (`kind` des fenêtres, des prises…) ; validées contre le schéma de la commande sans ses champs obligatoires (le tracé fournit points et cible)
- Erreurs : `tool_not_found` (`/tool`), `invalid_input` (`/params/<champ>`, ou `/params` pour un champ inconnu) ; dans les deux cas l'outil actif ne change pas
- Story : S14.10

## tool.get

- En bref : entrée `{}` ; sortie `{tool?, command?, params}` (`tool` absent tant qu'aucun outil n'a été choisi) ; lecture seule
- Story : S14.10
# Domaine mode : Modes simple et avancé

## mode.set

- En bref : entrée `{mode}` (`simple` ou `advanced`) ; sortie `{mode}` ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- La préférence est gardée dans les données de l'utilisateur (`preferences/mode.json`) et reprise à la session suivante ; sans préférence, le mode est `advanced`
- Le mode ne change que l'interface : les commandes, la CLI et le serveur MCP restent complets dans les deux modes
- Erreur : `invalid_input` (mode inconnu)
- Story : S14.3

## mode.get

- En bref : entrée `{}` ; sortie `{mode, profile: {mode, marks, tools, hidden_tools, hidden_commands, hidden_properties, defaults}}`
- Le profil vient des données `data/modes/profiles.json` ; les marques de `data/modes/marks.json` sont posées sur chaque schéma d'entrée (`x-plancraft-mode` sur la commande et sur chaque propriété)
- `defaults` : valeurs que l'interface envoie pour les propriétés masquées (alignement des murs au centre en mode simple)
- Story : S14.3
# Domaine ui : Panneaux de l'interface

## ui.panels.list

- En bref : entrée `{mode?, lang?}` ; sortie `{panels: [{id, component, name, icon, slot, refresh}]}` ; lecture
- Les panneaux sont déclarés dans `data/ui/panels.json` (schéma `data/ui/panels.schema.json`) ; sans `mode`, celui de `mode.get` ; un panneau `advanced` n'est pas listé en mode simple ; `name` traduit par la clé `panel-<id>-name` (`fr` par défaut)
- Le contrôle `scripts/checks/panels_check.py` vérifie en CI que chaque panneau déclaré a son composant dans `apps/shared/ui/panels/registry.js`, son icône et ses noms traduits
- Story : S24.2

## ui.layout.get

- En bref : entrée `{}` ; sortie `{slots: {left, right, bottom}, active: {slot: id}, sizes: {slot: px}, fan_corner, form}` ; lecture
- Disposition enregistrée par `ui.layout.set` (données de l'utilisateur `ui/layout.json`), sinon panneaux déclarés `open` ; un panneau inconnu d'une disposition enregistrée est ignoré
- `fan_corner` : coin de l'éventail d'outils de la tablette (`bottom_left` par défaut) ; `form` : `desktop`, `tablet` ou `phone`, déduite de la taille de l'écran et du type de pointeur, `desktop` hors de l'application
- Story : S24.2, S14.15

## ui.layout.set

- En bref : entrée `{slots?, active?, sizes?, fan_corner?}` (`form`, rendue par `ui.layout.get`, est acceptée sans effet), un champ ou un emplacement absent garde sa valeur ; un panneau donné quitte l'emplacement où il était ; sortie la disposition gardée, onglet actif complété ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- Erreur : `invalid_input` (panneau inconnu, chemin `/slots/<emplacement>` ; coin inconnu)
- Interface : appui long sur la pastille de coin, puis le coin voulu
- Les panneaux appellent le registre par `ui_call(command, args)` (bureau : commande Tauri ; navigateur : `app.call`), jamais par une fonction propre au panneau
- Story : S24.2, S14.15

# Domaine snap : Accrochages

## snap.get

- En bref : entrée `{doc}` ; sortie `{modes: {endpoint, midpoint, perpendicular, intersection, grid, angle, guide, ghost}, grid_mm, angle_deg, grid_visible}` ; lecture
- Défauts d'un projet neuf : tous les modes actifs sauf la grille, grille 100 mm, angle 15°, grille masquée ; réglages enregistrés dans le projet (`Project.snap`, format v56)
- Priorité quand plusieurs accroches sont à portée (8 px) : extrémité, intersection, milieu, perpendiculaire, repère, grille ; sans accroche, l'angle contraint la direction depuis le point précédent ; Alt maintenu suspend tout
- Story : S24.18

## snap.set

- En bref : entrée `{doc, modes?, grid_mm?, angle_deg?, grid_visible?}` ; sortie comme `snap.get` ; un mode absent garde sa valeur ; annulation : `snap.restore` remet les réglages précédents
- Erreur : `invalid_input` (pas de grille sous 1 mm, pas d'angle hors de 1° à 90°)
- Interface : F9 bascule la grille (affichée et accrochée), F10 l'accrochage d'angle
- Story : S24.18

## snap.restore

- En bref : entrée `{doc, snap}` ; remet des réglages d'accrochage (inverse de `snap.set`)
- Story : S24.18

# Domaine guide : Repères de construction

## guide.create

- En bref : entrée `{doc, level_id, from, to?, angle_deg?}` (deux points, ou un point et un angle en degrés depuis l'axe x) ; sortie `{guide_id}` ; annulation : `guide.restore`
- Un repère est une droite infinie rangée dans `Level.guides` ; il s'accroche (mode `guide`) et se dessine en trait mixte sur la vue, jamais dans les exports ni les feuilles (surimpression, hors scène)
- Erreurs : `level_not_found`, `invalid_input` (ni `to` ni `angle_deg`, points confondus)
- Story : S24.18

## guide.delete

- En bref : entrée `{doc, guide_ids}` (un ou plusieurs niveaux) ; sortie `{deleted}` ; annulation : `guide.restore` par niveau touché
- Erreur : `object_not_found`
- Story : S24.18

## guide.list

- En bref : entrée `{doc, level_id}` ; sortie `{guides: [{id, from, direction}]}` (direction unitaire) ; lecture
- Story : S24.18

## guide.restore

- En bref : entrée `{doc, level_id, guides}` ; sortie `{restored}` ; remet la liste des repères d'un niveau (inverse des `guide.*`)
- Story : S24.18

## ui.views.list

- En bref : entrée `{doc}` ; sortie `{tabs: [{tab_id, kind, id?, title, pane}], split, ratio, active: {left, right?}}` ; lecture
- `kind` : `plan`, `3d`, `section`, `elevation` ou `sheet` ; le plan du niveau actif est toujours le premier onglet et ne se ferme pas
- Onglets de la session, sinon ceux gardés pour ce projet dans les données de l'utilisateur (`ui/tabs/<empreinte du chemin>.json`, projet enregistré seulement), sinon le plan seul ; un onglet dont la vue n'existe plus est retiré (REQ-12)
- Story : S24.3

## ui.views.open

- En bref : entrée `{doc, view: {kind, id?}, pane?}` ; sortie `{tab_id, title}` ; hors historique (affichage)
- Une vue déjà ouverte est activée sans second onglet ; `pane: "right"` l'ouvre dans la moitié droite et partage la zone de dessin
- Erreurs : `view_not_found` (vue absente du projet, onglets inchangés) ; `invalid_input` (`/view/id` manquant pour une coupe, une élévation, une feuille ou un plan de masse)
- `site_plan` : plan de masse (S20.3) ; le panneau Terrain ouvre ainsi celui qu'il vient de créer (S24.15)
- Les outils Coupe et Élévation de l'application ouvrent la vue créée par cette commande (REQ-09, REQ-10)
- Story : S24.3

## ui.views.close

- En bref : entrée `{doc, tab_id}` ; sortie `{tabs}` (onglets restants) ; hors historique, le projet ne change pas
- Erreurs : `tab_not_found` ; `tab_not_closable` (le plan)
- Story : S24.3

## ui.views.split

- En bref : entrée `{doc, split, ratio?}` ; sortie `{split, ratio}` ; hors historique
- `ratio` : part de la moitié gauche, ramenée entre 0,2 et 0,8 ; dans la moitié 3D, la souris pilote `view.3d.orbit` (sans historique)
- Story : S24.3

# Domaine block : Bibliothèque de l'utilisateur

Un bloc est un mini-projet rangé hors de tout projet, dans le stockage de l'application
(`blocks/<block_id>.plancraft-block`) : objets de bibliothèque, appareils électriques et meubles de
cuisine d'une sélection, à leurs positions relatives au point d'insertion, avec les objets importés
(S12.5) qu'ils utilisent et leurs maillages. Le fichier est une archive ZIP : `block.json` (format
`plancraft-block`, version 1) et `assets/<asset_id>` ; c'est aussi le fichier d'export.

## block.save

- En bref : entrée `{doc, object_ids, name, insertion_point: [x, y], overwrite?}` ; sortie `{block_id, count}` ; hors historique : le projet ne change pas
- Éléments acceptés : objets posés (`library.place`), appareils électriques, meubles de cuisine, d'un même niveau ; les accroches aux murs sont retirées et notées (`hosted`) pour la pose
- Nom unique dans la bibliothèque, casse et espaces autour ignorés : `block_name_taken` (`name`), sauf `overwrite`, qui remplace le bloc en gardant son identifiant
- Erreurs : `doc_not_found`, `object_not_found` (`object_id`, pointeur `/object_ids/<i>` : identifiant inconnu ou élément d'une autre nature, mur par exemple), `block_name_taken`, `asset_not_found`, `invalid_input` (nom vide, éléments de plusieurs niveaux), `io_error`
- Story : S14.5

## block.list

- En bref : entrée `{}` ; sortie `{blocks: [{block_id, name, thumbnail, created_at, count}]}`, triés par nom ; `thumbnail` = SVG des emprises vues de dessus ; un fichier illisible est ignoré
- Story : S14.5

## block.place

- En bref : entrée `{doc, block_id, level_id, point: [x, y], rotation_deg?, object_ids?, item_ids?, block?}` ; sortie `{object_ids, item_ids?, warnings}` ; inverse : `command.sequence` qui retire les éléments posés, puis les objets importés et les ressources ajoutés
- Chaque élément est posé par sa commande (`library.place`, `elec.place`, `kitchen.cabinet.place`) avec un nouvel identifiant : les éléments posés sont des copies indépendantes du bloc. `point` reçoit le point d'insertion ; `rotation_deg` tourne le bloc autour de lui
- Éléments muraux (REQ-05) : ils s'accrochent au mur le plus proche comme une pose à la main ; sans mur assez proche, avertissement `block_no_host` (`object_id`, `kind` : `object`, `elec` ou `cabinet`) et élément posé libre. Les avertissements des poses (`elec_outside_room`, `cabinet_conflict`) suivent
- Objets importés (REQ-06) : un objet du projet au même maillage est repris, sinon l'objet entre dans la bibliothèque du projet avec sa ressource ; `item_ids` donne l'identifiant d'origine et celui du projet
- `object_ids`, `item_ids` : identifiants imposés (rejeu) ; `block` : le bloc posé, noté dans l'historique. Le rejeu ne relit pas la bibliothèque : un bloc modifié ou supprimé depuis revient tel qu'il a été posé. Une opération enregistrée avant ce champ relit la bibliothèque
- Un bloc, lu dans la bibliothèque ou donné par `block`, est contrôlé contre son format : champ hors format ou maillage dont l'empreinte ne correspond pas, `invalid_block`
- Erreurs : `doc_not_found`, `level_not_found`, `block_not_found`, `invalid_block`, `item_not_found` (article du catalogue absent de cette version), `invalid_input`
- Story : S14.5

## block.delete

- En bref : entrée `{block_id}` ; sortie `{}` ; hors historique ; les projets où le bloc est posé ne changent pas
- Erreurs : `block_not_found`, `io_error`
- Story : S14.5

## block.export

- En bref : entrée `{block_id, path}` ; sortie `{path, bytes}` ; écrit le fichier `.plancraft-block`
- Erreurs : `block_not_found`, `invalid_block`, `io_error`
- Story : S14.5

## block.import

- En bref : entrée `{path, overwrite?}` ; sortie `{block_id, name, count}` ; hors historique
- Le bloc garde son identifiant : réimporter le même fichier le remplace. Un autre bloc du même nom : `block_name_taken`, sauf `overwrite` (l'autre bloc est retiré)
- Erreurs : `file_not_found`, `invalid_block` (`detail` : pas une archive, `block.json` absent ou invalide, version plus récente, ressource absente), `block_name_taken`, `io_error`
- Story : S14.5
# Domaine app : Application

Réglages de l'application propres à l'utilisateur, gardés dans ses préférences et jamais dans le
projet.

## app.about

- En bref : entrée `{}` ; sortie `{name, version, system?, summary, publisher, license, site}` ; lecture
- `summary` est la ligne à joindre à un signalement (« PlanCraft 0.0.4 (macos aarch64) ») ; `system` manque dans un navigateur
- Affiché par « À propos de PlanCraft » : menu PlanCraft sur Mac, menu Aide ailleurs, barre des fichiers de la page web

## app.language.set

- En bref : entrée `{lang}` (langue livrée : `fr`, `en` ; casse indifférente) ; sortie `{lang}` ; hors historique (préférence `language` de l'utilisateur, `preferences/app.json`, S25.2) ; pour revenir en arrière, rappeler la commande avec la langue précédente
- Les hôtes reprennent la langue tout de suite, sans redémarrer : textes des panneaux, menus, messages d'erreur, étiquettes du plan (cache vidé) ; la langue des documents produits ne change pas (S22.6)
- Erreur : `unknown_language` (langue non livrée, la langue ne change pas)
- Story : S22.2

## app.language.get

- En bref : entrée `{}` ; sortie `{lang, available}` ; sans langue choisie, `lang` est la langue livrée la plus proche des langues du système (négociation `fluent-langneg`, `en-GB` → `en`), sinon le français
- Story : S22.2

# Domaine prefs : Préférences de l'application

Préférences du poste de travail (S25.2), décrites par un schéma unique et rangées dans
`preferences/app.json` (`{version: 1, values}`) du stockage de l'application, jamais dans le
projet. `mode.*`, `theme.*` et `app.language.*` lisent et écrivent les mêmes valeurs ; les anciens
fichiers `preferences/mode.json`, `theme.json`, `language.json` sont repris une fois. Les hôtes
appliquent au démarrage la sauvegarde automatique (`autosave.configure`). `prefs.set` et
`prefs.reset` ne sont pas offertes aux agents MCP (outils absents, `command_not_found`) : un agent
lit les préférences sans régler le poste.

## prefs.schema

- En bref : entrée `{}` ; sortie `{schema, groups: [{id, label_key, keys}]}` ; 16 préférences (dont `country`, pays des nouveaux projets, S25.1), chacune avec `default` et `x-plancraft-label` (clé `prefs-<clé>`) ; groupes Général, Unités, Apparence, Sauvegarde, Dessin, Fichiers
- Story : S25.2

## prefs.get

- En bref : entrée `{keys?}` ; sortie `{values, defaults}` ; `defaults` liste les clés qui ont leur valeur par défaut ; la langue par défaut est la langue livrée la plus proche du système
- Erreur : `invalid_input` (clé inconnue)
- Story : S25.2

## prefs.set

- En bref : entrée `{values: {clé: valeur}}` ; sortie `{values, defaults}` des clés écrites ; hors historique et hors projet ; une valeur hors schéma refuse tout l'appel sans rien enregistrer ; mode, thème et langue s'appliquent tout de suite
- Erreurs : `invalid_input`, `storage_failed` (stockage de l'application indisponible)
- Story : S25.2

## prefs.reset

- En bref : entrée `{keys?}` (absentes ou vides : toutes) ; remet les clés à leur valeur par défaut ; sortie `{values, defaults}`
- Erreurs : `invalid_input`, `storage_failed`
- Story : S25.2

# Domaine keymap : Raccourcis clavier

Raccourcis des outils et des menus (S25.3). Les actions viennent des outils déclarés au registre
(`tool:<outil>`, contexte `plan`) et de la table des menus de `keymap.rs` (`menu:<entrée>`, contexte
`global`, qui gêne tous les autres). La vue 3D et les feuilles n'ont pas de raccourci à changer : elles
n'ont pas de contexte. Un raccourci a une seule écriture : `M`, `F2`, `CmdOrCtrl+Shift+S` ; la touche
est le caractère produit, pas sa place sur le clavier. Seule la surcharge est enregistrée, sous
`keymap` dans `preferences/app.json`. À la lecture, les choix de l'utilisateur passent avant les
raccourcis par défaut, et deux actions qui se gênent n'ont jamais la même touche. `keymap.set` et
`keymap.reset` ne sont pas offertes aux agents MCP, comme `prefs.set`.

## keymap.get

- En bref : entrée `{actions?}` (absentes : toutes) ; sortie `{actions: [{id, context, label_key, group_key, default?, effective?}]}`, outils dans l'ordre du rail puis menus ; `effective` absent : aucun raccourci
- Erreur : `action_not_found`
- Story : S25.3

## keymap.set

- En bref : entrée `{action, shortcut}` ; sortie `{action, effective}` ; `null` retire le raccourci ; reprendre la valeur par défaut retire la surcharge ; un outil prend une lettre seule, Ctrl (Cmd) avec une lettre, ou une touche de fonction ; un menu prend Ctrl avec une lettre, un chiffre ou un signe, ou une touche de fonction ; R, F1, F6, F9 et F10 ont un rôle fixe ; Alt est refusé, il compose des signes sur certains claviers
- Erreurs : `action_not_found`, `invalid_input` (pas un raccourci, ou pas pour cette action), `shortcut_conflict` (`action` et `name` : l'action en place), `shortcut_reserved` (système, touches fixes de l'application), `storage_failed`
- Story : S25.3

## keymap.reset

- En bref : entrée `{actions?}` (absentes ou vides : toutes) ; sortie `{reset}`, les actions dont la surcharge a été retirée ; rien n'est retiré si la touche par défaut a été donnée à une autre action
- Erreurs : `action_not_found`, `shortcut_conflict`, `storage_failed`
- Story : S25.3

## keymap.cheatsheet

- En bref : entrée `{path, language?, platform?}` ; sortie `{path, pages}` ; PDF A4 à deux colonnes, une rubrique par métier, puis les menus et les touches fixes ; `platform` : `mac` (Cmd) ou `other` (Ctrl), absent : la machine
- Erreurs : `invalid_input` (langue non livrée), `write_failed`
- Story : S25.3

# Domaine recent : Projets récents

Projets récents du poste (S25.1), rangés dans `preferences/recent.json` du stockage de
l'application (`{version: 1, items: [{path, name, opened_at}]}`), jamais dans le projet : un chemin
récent est une donnée personnelle locale. `project.open` et `project.save` mettent le projet en
tête, sans doublon ; au-delà de 20, le plus ancien sort. La vignette de chaque récent
(`thumbnail.png` de l'archive, 256 × 192 pixels) est copiée sous `preferences/recent/`. Dans le
navigateur, la page garde ces entrées dans le stockage local de l'origine et un récent existe s'il
est parmi les projets gardés. La préférence `files.recent_max` (S25.2) règle seulement la longueur
du menu Fichier > Récents ; l'écran d'accueil montre les 20.

## recent.list

- En bref : entrée `{}` ; sortie `{items: [{path, name, opened_at, exists, thumbnail?}]}`, au plus 20, du plus récent au plus ancien ; `exists: false` quand le fichier n'est plus à son chemin ; `thumbnail` = PNG en base64
- Story : S25.1

## recent.forget

- En bref : entrée `{path}` ; sortie `{removed}` ; retire le chemin, sa vignette et les réglages d'affichage gardés pour lui (onglets, filtres du plan) ; préférence du poste, offerte à l'interface et à la CLI mais pas aux agents MCP (`command_not_found`)
- Erreurs : `invalid_input` (chemin vide), `storage_failed`
- Story : S25.1

# Domaine theme : Thème et jetons de design

Jetons de design : fichier unique `design/tokens.json` (couleurs claires et sombres des métiers, des
phases, de l'encre, de la sélection et des surfaces ; polices ; rayons ; espacements). Les variables
de style des interfaces en sont générées à la construction (`apps/shared/tokens`), et le contrôle
`scripts/checks/tokens_check.py` vérifie les couleurs des icônes, les contrastes et les polices.

## theme.set

- En bref : entrée `{theme}` (`light`, `dark` ou `system`) ; sortie `{theme}` ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- La préférence est gardée dans les données de l'utilisateur (`preferences/theme.json`) et reprise à la session suivante ; sans préférence, le thème est `system`
- Erreur : `invalid_input` (thème inconnu, le thème ne change pas)
- Story : S14.7

## theme.get

- En bref : entrée `{}` ; sortie `{theme, resolved, tokens}` ; `resolved` = `light` ou `dark` (pour `system`, celui que l'hôte a lu du système, clair par défaut) ; `tokens` = arbre de `design/tokens.json` avec la valeur du thème appliqué pour chaque couleur et la famille pour chaque police (`tokens.trade.electricity` = `#C2410C` en clair)
- Story : S14.7
# Domaine roof : Toitures

Toitures simples à une, deux ou quatre pentes posées sur les murs extérieurs (hors cloisons) d'un niveau.
Seuls les paramètres sont enregistrés (`Level.roofs`) ; pans, faîtage et pignons sont recalculés
depuis les murs à chaque lecture : la toiture suit les murs qui bougent et la hauteur des pignons
n'est jamais écrite dans les murs. Rendu en 3D (catégorie `roof`), en façade, en coupe et en plan
(traits tiretés au-dessus de la coupe ; plan de toiture : style `toiture`).

Toitures par pans (S15.1) : le premier `roof.edge.set` ou `roof.plane.update` fait suivre à la
toiture le vrai contour des murs (plan en L ou en T), un réglage par côté (`Roof.edges`). Les côtés
se numérotent depuis le sommet le plus bas puis le plus à gauche, sens trigonométrique, de la même
façon en toiture simple ; le pan `plane_id` est celui que porte le côté de même numéro. Le dessus
est le squelette droit pondéré du contour élargi des débords (une vitesse par pente, les pignons
immobiles) : faîtages, arêtiers et noues en découlent.

Toit d'annexe (S15.15) : `Roof.rooms` nomme les pièces couvertes (garage accolé, véranda, appentis).
Le contour est celui de leurs murs, arrêté à la face extérieure des murs communs avec le reste du
niveau. Ces côtés (`against_house`) n'ont ni débord, ni rive, ni gouttière, et ne portent jamais de
croupe.

## roof.generate

- En bref : entrée `{doc, level_id, shape: "gable"|"hip"|"shed", pitch_deg? | pitch_pct?, ridge_direction_deg?, eave_overhang?, verge_overhang?, thickness?, base_height?, wall_ids? | room_ids?, fall? | high_side?, roof_id?}` (défauts : 35°, ou 15° pour `shed`, égout 400, rive 200, complexe 250 mm, base = haut du plus haut mur extérieur du bâtiment couvert) ; contour non rectangulaire : toiture sur le rectangle englobant orienté et avertissement `roof_simplified`, avec `roof_sides_ignored` si des réglages par côté ne s'appliquent pas ; deux pans : faîtage parallèle au plus grand côté sauf direction donnée, murs pignons prolongés jusqu'à la sous-face ; sortie `{roof_id, warnings}` ; inverse : `roof.restore`
- `shed` : un seul pan (S15.15). `high_side` choisit son côté haut ; sans lui, c'est le côté contre la maison, à défaut le plus long. La hauteur de base est celle du côté bas
- `room_ids` : pièces fermées d'une annexe, qui se touchent toutes. Le toit s'arrête contre la maison. À une pente, `fall` donne le sens de l'eau : `outward` (vers l'extérieur, d'office) ou `inward` (vers la maison, la façade de l'annexe est alors plus haute que le raccord). À deux pentes, le faîtage part de la maison à angle droit
- `roof_hides_opening` : le toit d'annexe passe devant une ouverture de la maison, nommée dans `hidden_openings` ; rien n'est bloqué. `roof_drains_to_house` : l'eau arrive contre la maison, conseil de prévoir un chéneau. `roof_rooms_apart` : les pièces ne se touchent plus, ou tous les murs de l'annexe sont supprimés, et le toit n'est plus dessiné. S'il ne manque qu'un mur, à l'annexe ou contre la maison, le toit garde sa place, avec `roof_building_open`
- Deux annexes accolées, un toit chacune : ils se rejoignent à l'axe du mur commun (`against_annex`). Seule la maison donne la pente et le sens du faîtage. Le mur commun monte au plus haut des deux toits ; un seul solin entre eux, sur le plus bas, et seulement là où leurs hauteurs diffèrent ; un seul chéneau si l'eau des deux y arrive. Tant que la voisine n'a pas de toit, elle compte comme la maison
- Hors périmètre : un toit d'annexe qui entre dans le toit de la maison, avec des noues entre les deux
- Bâtiment couvert : celui des murs `wall_ids` s'ils sont donnés (un seul suffit ; ni un muret, ni des murs de deux bâtiments), sinon le plus grand bâtiment fermé du niveau encore sans toiture ; à surface égale, le plus à gauche, puis le plus bas. S'ils sont tous couverts, le plus grand, avec l'avertissement `roof_overlap`. Sans bâtiment fermé (deux pignons seuls, un auvent), tous les murs extérieurs portent le toit. Un muret, un mur ou une annexe détachés ne l'agrandissent pas, un mur de jardin accolé non plus : un mur qui ne borde aucune pièce fermée n'est pas du bâtiment
- La toiture retient les murs de son bâtiment (`walls`, rendus à la pose dans `wall_ids`) : elle le garde quand un autre devient plus grand. Un jeu entre murs d'au plus 50 mm, l'accrochage par défaut du dessin, n'ouvre pas le bâtiment ; au-delà, ou après la suppression d'un mur, la toiture reste en place avec `roof_building_open`
- Murs du bâtiment tous supprimés : la toiture n'est plus calculée (`no_exterior_walls` dans `roof.list`, avis `roof_walls_missing` dans l'interface). Elle ne va jamais d'elle-même sur un autre bâtiment ; elle revient, avec ses lucarnes, quand une maison se referme à l'endroit retenu dans `Roof.place`
- `roof_walls_uncovered`, sur la toiture la plus récente du niveau : un bâtiment fermé n'est sous aucune toiture, ou une maison ouverte plus grande que ce qui est couvert ; un muret ou un mur isolé ne donne pas d'avis
- Un mur mitoyen qui continue derrière la maison s'arrête à la dernière pièce : la toiture ne couvre pas la cour. Une petite pièce dans une maison ouverte bien plus grande n'est qu'un placard (moins de 6 m²) ou un bureau dans l'angle d'un hangar (moins de 12 m², si ses murs vont bien plus loin) ; ces seuils sont un choix du projet
- Murs accolés qui ne ferment aucune pièce (porche, auvent) : ils sont couverts s'ils sont nommés dans `wall_ids` avec un mur de la maison, à la pose ou par `roof.update`
- `roof_small_part` : la toiture ne couvre qu'une petite pièce fermée, quand les murs accolés, aussi hauts qu'elle, entourent une fois refermés un bâtiment dont elle fait moins de 40 %, et moins de 40 m² ; le bâtiment refermé, elle le couvre en entier
- L'inspecteur propose de couvrir un porche ou un auvent (« Les couvrir aussi ») si ses murs ont au moins 1,80 m et entourent avec la maison une surface qui ne dépasse pas la sienne, ou 40 m² ; un mur de jardin seul n'est pas proposé, mais reste accepté dans `wall_ids`
- Projets d'avant ce choix : une toiture qui ne retient aucun mur (`walls` vide) couvre tous les murs extérieurs du niveau, comme avant, à l'ouverture et quand un mur change. `roof.update` avec `wall_ids` lui donne un bâtiment ; l'inspecteur le propose (« Suivre ce bâtiment »), sauf si une maison ouverte plus grande attend un toit
- La pente se donne en degrés ou en pourcentage, jamais les deux ; l'épaisseur se mesure perpendiculairement au pan ; la sous-face passe par la face extérieure des murs à la hauteur de base
- Erreurs : `doc_not_found`, `level_not_found`, `no_exterior_walls`, `invalid_input` (pente hors de 1 à 80°, deux pentes, débord négatif, épaisseur sous 1 mm, hauteur de base non positive, pièces inconnues, ouvertes ou séparées, `fall` sans une pente ni maison à côté, `high_side` inconnu)
- Bureau : outil « Toit d'annexe », un clic dans la pièce à couvrir ; outil « Toiture » de la palette Structure, sur le niveau actif (forme, pente et débords dans la barre de commande)
- Story : S15.4, S15.15

## roof.update

- En bref : entrée `{doc, roof_id, shape?, pitch_deg? | pitch_pct?, ridge_direction_deg?, eave_overhang?, verge_overhang?, thickness?, base_height?, wall_ids? | room_ids?, fall? | high_side?, reset?: ["ridge_direction"|"base_height"]}` ; sortie `{roof_id, warnings, wall_ids?}` ; inverse : `roof.restore`
- Avec `wall_ids`, le contour change : chaque côté reprend les réglages de l'ancien côté le plus proche qui regarde du même côté, et les lucarnes et fenêtres de toit restent sur leur pan. Il en va de même quand les murs du bâtiment changent, par exemple un auvent supprimé
- Une maison tournée se comporte comme une maison d'aplomb. Limites connues : deux bâtiments d'orientations différentes dont les rectangles englobants se touchent, et une façade arrière en biais ou des mitoyens inclinés (ticket #751)
- `wall_ids` change le bâtiment couvert, avec les mêmes règles que `roof.generate`
- `room_ids` change les pièces couvertes ; une liste vide rend à la toiture tout son bâtiment. `fall` et `high_side` tournent un toit à une pente (S15.15). Passer d'une pente à plusieurs, ou l'inverse, oublie les réglages par côté
- Erreurs : `doc_not_found`, `roof_not_found`, `no_exterior_walls`, `invalid_input`
- Story : S15.4

## roof.check

- En bref : entrée `{doc, level_id?}` ; sortie `{issues: [{kind, value?, object_ids, dormer_id?, level_id}]}` ; `opening_above_wall` : ouverture qui dépasse de `value` mm le haut de son mur (`object_ids` : l'ouverture), coffre extérieur et linteau comptés comme à la pose ; le haut du mur compte son pignon, la toiture qu'il suit et la lucarne pendante qui le prolonge ; `dormer_wall_missing` : lucarne pendante `dormer_id` sans mur de façade sous elle (`object_ids` : la toiture) ; repris par `checks.run`
- L'ouverture n'est jamais supprimée : la lucarne ne l'a pas créée
- Erreurs : `doc_not_found`, `level_not_found`

## roof.delete

- En bref : entrée `{doc, roof_id}` ; sortie `{}` ; les murs pignons reprennent leur hauteur ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `roof_not_found`
- Story : S15.4

## roof.restore

- En bref : entrée `{doc, level_id, roofs, walls?: [{wall_id, openings}]}` ; remet les toitures du niveau telles quelles, et les ouvertures des murs données dans `walls` (annulation commune des commandes `roof.*`) ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S15.4

## roof.list

- En bref : entrée `{doc, level_id?}` ; sortie `{roofs: [{roof_id, level_id, roof, computed?, error?}]}` ; `computed` = `{rectangle, edges: [{segment, kind, slope_deg, eave_overhang, verge_overhang}], pans: [{plane_id, slope_deg, pieces: [{outline, heights}], tucked?: [{outline, heights}]}], lines: [{kind, a, b}], dormers: [{id, footprint}], windows: [{id, footprint}], ridge, eave_z, vertical_thickness, gables: [{wall_id, base, top}], ceiling_planes, warnings}` ; `error` = `no_exterior_walls` quand les murs extérieurs ont disparu
- `lines.kind` : `ridge` (faîtage), `hip` (arêtier), `valley` (noue), `rake` (rive), `eave` (égout) ; avertissements `dormer_out_of_plane` et `opening_out_of_plane` quand une lucarne ou une fenêtre sort de son pan après un changement (elle n'est plus dessinée) ; `dormer_panels_too_thick` quand les parois d'une lucarne ne laissent plus la place à sa fenêtre, `dormer_window_reduced` quand elles lui prennent plus de la moitié de sa surface ; `dormer_wall_missing` quand une lucarne pendante n'a plus de mur de façade sous elle (elle reste dessinée), `terrace_below_level` quand le sol d'une terrasse rentrante est à 1,80 m ou plus sous le haut du mur de façade : elle descend au plancher d'un étage plein
- `ceiling_planes` se passe tel quel à `ceiling.set` (`planes`) pour dériver le plafond rampant des combles de la sous-face (S04.4)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S15.4, S15.1

## roof.edge.set

- En bref : entrée `{doc, roof_id, edge_index, kind: "eave"|"gable"|"hip"}` ; fait du côté un égout, un pignon (vertical, mur prolongé) ou une croupe ; sortie `{roof_id, warnings}` ; inverse : `roof.restore`
- Un pignon plus haut qu'une aile voisine continue au-dessus du toit de l'aile, qui passe sous son débord jusqu'au mur ; une autre marche entre deux pans (pentes différentes sur une façade brisée) est fermée par un panneau de la couleur du toit. En 3D, façade, coupe et impression 3D ; la bande de toit sous le débord compte dans la surface de couverture (`takeoff.compute`) et figure dans `roof.list` (`tucked`), son bout d'égout n'est pas compté ; les surfaces de mur ne comptent ni le mur prolongé ni les pignons
- Erreurs : `doc_not_found`, `roof_not_found`, `edge_not_found`, `no_exterior_walls`
- Story : S15.1

## roof.plane.update

- En bref : entrée `{doc, roof_id, plane_id, slope_deg?, eave_overhang_mm?, verge_overhang_mm?}` ; pente du pan (plus de 0, au plus 75°), débord d'égout, débord de rive aux pignons voisins (le plus grand réglé l'emporte) ; sortie `{roof_id, warnings}` ; inverse : `roof.restore`
- Les égouts restent à la même altitude au droit des murs quelles que soient les pentes ; le pan plat (0°) est hors périmètre
- Erreurs : `doc_not_found`, `roof_not_found`, `edge_not_found`, `invalid_slope`, `no_exterior_walls`, `invalid_input`
- Story : S15.1

# Domaine dormer : Lucarnes

Lucarnes posées sur un pan de toiture, qu'elles percent (S15.1). La position est le milieu du pied
de la façade, en plan ; la façade est verticale, parallèle à l'égout du pan.

Lucarne pendante, à cheval sur l'égout : quand une fenêtre ou une porte du mur de façade monte dans
la lucarne, elle en est la baie. La façade de la lucarne est percée à son droit, et la lucarne n'a
plus de vitrage propre dès que la baie y monte de 5 cm. Le débord, l'égout, la gouttière et la
sablière s'arrêtent de part et d'autre du mur qui porte la baie ; ce mur doit monter au moins
jusqu'au haut de celle-ci. Si la lucarne est en retrait, le pan continue entre le mur et elle.

`placement: "hanging"` fait tout cela en une commande (S15.6) : la façade se met au nu extérieur du
mur de façade et y reste si le mur bouge ; le mur monte jusqu'à la lucarne sur la largeur de
celle-ci, sans que sa hauteur enregistrée change ; il est compté dans les métrés de mur. La baie
(`bay`) est une vraie ouverture du mur : elle se règle par `opening.update`, suit la lucarne et
disparaît avec elle. Quand le mur bouge, la lucarne suit sa baie. Une façade en plusieurs murs
alignés à 10 mm près monte tout entière jusqu'à la lucarne. Sans `bay` et sans baie qui y monte, le
mur reste plein derrière la lucarne : sa fenêtre est posée devant lui et n'éclaire rien. Une porte
(`kind: "door"`) part du plancher : `sill_mm` y est refusé (`invalid_input`).

## dormer.create

- En bref : entrée `{doc, roof_id, plane_id, kind: "gable"|"shed"|"reverse"|"hip"|"half_hip"|"trapezoid"|"pediment"|"arched"|"oculus"|"vent", position: [x, y], width_mm, height_mm?, slope_deg?, placement?: "roof"|"wall"|"hanging"|"recessed", depth_mm?, floor_mm?, guard_height_mm?, front_overhang_mm?, pediment?: "triangular"|"segmental", rise_mm?, cheek_thickness_mm?, front_thickness_mm?, roof_thickness_mm?, bay?: {kind: "window"|"door", width_mm, height_mm, sill_mm?, opening_id?}, dormer_id?}` ; `gable` jacobine (deux versants, 45° par défaut), `shed` rampante (un tiers de la pente du pan, 5° au moins), `reverse` chien-assis (15°, pente inverse), `hip` capucine (deux versants et une croupe au-dessus de la façade, 45°), `half_hip` normande (45°, demi-croupe qui déborde de `front_overhang_mm` devant la façade, 300 par défaut), `trapezoid` trapèze (un pan et deux joues à 60°, couvertes), `pediment` à fronton (30°, façade plus haute que le toit, fronton triangulaire ou cintré), `arched` bombée (toit en arc de cercle, flèche `rise_mm` d'un quart de la largeur par défaut, la moitié au plus), `oculus` œil-de-bœuf (baie ronde ou ovale de `width_mm` × `height_mm`, entourée de 100 mm de façade), `vent` outeau (triangle ouvert sans vitrage, sous deux versants) ; le toit de chaque forme compte dans les métrés de couverture ; `front_overhang_mm`, `pediment`, `rise_mm`, et `slope_deg` pour une forme sans pente à régler, sont refusés (`invalid_input`) pour une autre forme ; `placement: "wall"` ramène la façade sur la face extérieure du mur de façade, sans couper l'égout tant qu'aucune baie du mur ne monte dans la lucarne ; `placement: "recessed"` creuse une terrasse dans le pan, de `position` (milieu de son bord bas) vers le haut : `width_mm` × `depth_mm` (1500 par défaut), sol à `floor_mm` du plancher du niveau (0 par défaut), garde-corps de `guard_height_mm` au-dessus du sol (0 ou absent : aucun, hauteur non contrôlée), à l'intérieur des murs extérieurs plus hauts que ce sol (sinon `dormer_out_of_plane`), façade au fond percée de `bay` ; `kind` et `height_mm` sont alors sans effet, `rise_mm` est refusé et s'efface, et la pièce sous la terrasse garde sa surface au sol ; sortie `{dormer_id, opening_id?}` ; inverse : `roof.restore`
- Hauteur : sans `height_mm`, une lucarne pendante monte 200 mm au-dessus de la plus haute baie du mur qui entre dans elle (davantage sous un petit toit épais, ou dans un mur épais où le toit de la maison couperait les coins de la baie à la face intérieure) et la suit : baie, mur ou toit modifiés, tout s'annule d'un geste. Celle qui ne tiendrait plus dans son pan garde sa hauteur, et la baie trop haute est refusée. Sans baie, sur le toit, et pour `oculus` et `vent` : la hauteur de départ de la forme (`roof_opening.types`). Les 200 mm sont un choix du projet, d'après les croquis cotés de la fiche conseil C11 (2020), indicative, de l'UDAP de Savoie et Haute-Savoie : https://www.culture.gouv.fr/Media/Regions/Drac-Auvergne-Rhone-Alpes/Files/services-patrimoniaux/UDAP-73-74/Fiche-C11-Couvertures-proportion-lucarne-en-Savoie-et-Haute-Savoie
- Épaisseurs (#761) : `cheek_thickness_mm` (joues, moins de la moitié de la largeur), `front_thickness_mm` (façade) et `roof_thickness_mm` (petit toit, moins que la hauteur), de 1 à 1000 mm, sans valeur d'office (`null`) : une paroi sans épaisseur saisie reste une surface. Prises vers l'intérieur, la forme extérieure ne change pas ; reprises par la 3D, les coupes, les métrés (`dormer_panel`), l'impression 3D et l'export IFC. La baie d'office reste entière et garde sa forme : réduite d'un seul rapport entre les joues et sous le petit toit, jamais plus bas que son appui. `dormer_panels_too_thick` si elle perdrait plus de la moitié de sa largeur et de sa hauteur (moins du quart de sa surface), ou si la façade est aussi épaisse que la lucarne est profonde ; c'est un avis de `roof.list` quand un autre changement y mène. Avis `dormer_window_reduced`, sans refus, dès qu'elle perd plus de la moitié de sa surface. Une baie saisie n'est jamais retaillée : `bay_out_of_dormer` si elle ne tient pas entre les parois. Les autres baies du mur suivent la même règle ; une baie déjà cachée en partie se modifie tant qu'elle ne l'est pas davantage. Le mur d'une lucarne pendante est coupé suivant la pente du petit toit. `invalid_input` pour une paroi que la lucarne n'a pas : joues d'un trapèze ou d'un outeau, façade d'un outeau, toit d'une terrasse creusée
- Recouvrement : seules comptent les emprises percées dans le pan. Le débord d'une normande passe au-dessus du pan : une fenêtre de toit peut se poser dessous
- Fronton `segmental` : arc jusqu'à 45° de pente ; au-delà, demi-cercle porté par deux montants, jamais plus large que la lucarne
- Erreurs : `doc_not_found`, `roof_not_found`, `dormer_out_of_plane` (emprise hors du pan ou toit qui ne rejoint pas le pan), `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `facade_wall_not_found` (aucun mur de façade sous la lucarne pendante ou à l'aplomb du mur), `dormer_panels_too_thick` (parois qui ne laissent plus la place à la fenêtre), `bay_out_of_dormer` (baie plus large ou plus haute que la place libre dans la lucarne), `opening_out_of_wall`, `opening_overlap`, `invalid_slope`, `no_exterior_walls`, `invalid_input`
- Story : S15.1

## dormer.update

- En bref : entrée `{doc, dormer_id, plane_id?, kind?, position?, width_mm?, height_mm?, slope_deg?, placement?, front_overhang_mm?, pediment?, rise_mm?, depth_mm?, floor_mm?, guard_height_mm?, cheek_thickness_mm?, front_thickness_mm?, roof_thickness_mm?}` ; une épaisseur à `null` est retirée, et part avec la paroi que la nouvelle forme n'a plus ; un changement de `kind` efface les réglages propres à l'ancienne forme ; `placement` prend les mêmes valeurs qu'à la création ; `placement: "roof"` ou `"wall"` retire du mur la baie d'une lucarne pendante ; `height_mm: null` : une lucarne pendante suit de nouveau sa baie, une valeur l'arrête, et `object.get` le dit par `height_follows_bay` ; `slope_deg: null` rend la pente d'office du type, et changer `kind` sans donner `slope_deg` la rend aussi (`slope_reset: true` si une pente réglée est ainsi effacée) ; sortie `{dormer_id, slope_reset?}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `dormer_not_found`, `dormer_out_of_plane`, `dormer_panels_too_thick`, `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `facade_wall_not_found`, `bay_out_of_dormer`, `opening_out_of_wall`, `opening_overlap`, `invalid_slope`, `no_exterior_walls`, `invalid_input`
- Story : S15.1

## dormer.delete

- En bref : entrée `{doc, dormer_id}` ; sortie `{}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `dormer_not_found`
- Story : S15.1

# Domaine framing : Charpente

Charpente d'une toiture (S15.2), une par toiture, rangée dans la toiture (`Roof.framing`) :
système, entraxe, portée des chevrons entre appuis, sections saisies. Les pièces sont recalculées
à chaque lecture (`roof.list` : `computed.framing`) et suivent pentes, murs, lucarnes et fenêtres
de toit. **Aucune section n'est dimensionnée** : chaque sortie porte l'avertissement
`framing_not_sized` ; les sections par défaut sont des valeurs courantes de départ, à faire valider
par un professionnel. Rendu en 3D (catégorie `framing`). Annulation commune : `roof.restore`.

Traditionnelle : sablière sur chaque mur d'égout, faîtière, arêtiers et noues sous les lignes de
même nom, pannes intermédiaires pour que la portée horizontale des chevrons ne dépasse pas
`purlin_span_mm` (3 000 par défaut), chevrons à l'entraxe (le premier et le dernier au nu des
rives, d'où 18 chevrons par pan de 10 m à 600), interrompus au droit des lucarnes et fenêtres de
toit, avec deux chevêtres par trémie (un seul, en haut, si elle atteint l'égout). Fermettes : en W, perpendiculaires au faîtage principal,
arbalétriers sous la sous-face (débords compris), entrait entre les faces extérieures des murs,
quatre diagonales ; une travée dont le profil n'est pas un toit à deux versants (aile en retour,
pignon) n'en reçoit pas et la charpente est signalée `framing_partial`.

## framing.generate

- En bref : entrée `{doc, roof_id, system: "traditional"|"trusses", spacing_mm, sections?: {wall_plate|ridge|purlin|rafter|hip|valley|trimmer|top_chord|bottom_chord|web: {w_mm, h_mm}}, purlin_span_mm?, framing_id?}` ; remplace la charpente existante de la toiture ; sortie `{framing_id, members, warnings}` (`members` = nombre de pièces) ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `roof_not_found`, `no_exterior_walls`, `invalid_input` (entraxe hors de 200 à 1 500 mm, portée sous 500 mm, section non positive)
- Story : S15.2

## framing.update

- En bref : entrée `{doc, framing_id, system?, spacing_mm?, sections?, purlin_span_mm?}` ; les sections non données sont gardées ; sortie `{framing_id, members, warnings}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `framing_not_found`, `no_exterior_walls`, `invalid_input`
- Story : S15.2

## framing.delete

- En bref : entrée `{doc, framing_id}` ; sortie `{}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `framing_not_found`
- Story : S15.2

## framing.bom

- En bref : entrée `{doc, framing_id?}` (toutes les charpentes par défaut) ; sortie `{members: [{type, label, section, w_mm, h_mm, length_mm, qty, volume_mm3}], volume_mm3, warnings}` ; pièces regroupées par type, section et longueur d'axe arrondie au mm ; `label` dans la langue du projet ; volume total = somme des lignes
- Erreurs : `doc_not_found`, `framing_not_found`
- Story : S15.2

# Domaine roof_window : Fenêtres de toit

Fenêtres posées dans la pente d'un pan, qu'elles percent (S15.1).

## roof_window.place

- En bref : entrée `{doc, roof_id, plane_id, position: [x, y], width_mm, height_mm, operation?, open_deg?, columns?, rows?, gap_mm?, mullion_mm?, window_id?}` ; `operation` = `fixed` (défaut), `pivot` (à rotation, axe à mi-hauteur), `top_hung` (à projection, axe en haut), `glazed_roof` (verrière fixe d'un seul tenant : `columns` = ses travées, d'environ 750 mm par défaut, séparées par des montants de `mullion_mm`, 50 par défaut, qui prennent moins de la moitié de la largeur) ou `balcony` (fenêtre balcon : partie haute à projection, partie basse, 40 % de la hauteur, verticale quand la fenêtre est ouverte ; garde-corps non contrôlé) ; ces deux dernières refusent `rows` > 1, et `mullion_mm` ne vaut que pour une verrière ; `open_deg` = ouvrant dessiné ouvert, de 0 à 45°, refusé sur une fenêtre fixe ; `columns` et `rows` (1 à 10) = fenêtres identiques côte à côte et superposées, séparées de `gap_mm` (100 par défaut, 10 000 au plus, refusé sur une fenêtre seule) et traitées comme un seul objet ; `position` = centre en plan, du groupe entier s'il y en a un, largeur le long de l'égout, hauteur dans la pente (emprise en plan : hauteur × cos de la pente) ; sortie `{window_id}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `roof_not_found`, `opening_out_of_plane`, `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `no_exterior_walls`, `invalid_input`
- Story : S15.1, S15.8, S15.9

## roof_window.update

- En bref : entrée `{doc, window_id, plane_id?, position?, width_mm?, height_mm?, operation?, open_deg?, columns?, rows?, gap_mm?, mullion_mm?}` (champs de `roof_window.place`, absents : inchangés) ; `open_deg: 0` ou `operation: "fixed"` referme la fenêtre ; sortie `{window_id}` ; inverse : `roof.restore`
- L'angle d'ouverture sert au dessin : ni les surfaces ni les métrés n'en dépendent
- Erreurs : `doc_not_found`, `window_not_found`, `opening_out_of_plane`, `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `no_exterior_walls`, `invalid_input`
- Story : S15.8, S15.9

## roof_window.delete

- En bref : entrée `{doc, window_id}` ; sortie `{}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `opening_not_found`
- Story : S15.1

# Domaine roof_opening : Lucarnes et fenêtres de toit

## roof_opening.types

- En bref : entrée `{}` ; sortie `{dormers: [{kind, name_key, icon, width_mm, height_mm}], placements: [{placement, name_key, icon, action_key?}], windows: [{operation, name_key, icon, width_mm, height_mm}]}` ; `name_key` = clé de traduction, `icon` = dessin du manifeste des icônes, dimensions de départ en mm ; `placement` : `roof` (sur le toit), `wall` (à l'aplomb du mur) ou `hanging` (pendante) ; `action_key` : nom de l'action qui amène une lucarne posée à cette position, qui ne se garde pas (`wall`)
- Les outils Lucarne et Fenêtre de toit lisent cette liste : un type ajouté ici apparaît dans l'interface
- Erreurs : aucune
- Story : S15.10

## roof.pick

- En bref : entrée `{doc, level_id?, point: [x, y]}` ; sortie `{roof_id?, plane_index?, opening_id?}` : toiture, pan, et lucarne ou fenêtre de toit s'il y en a une, sous le point vu de dessus, débords compris (la dernière toiture posée l'emporte) ; sans `level_id`, la toiture la plus haute de tout le projet (S24.23) ; rien hors des toitures
- L'application de bureau s'en sert pour sélectionner une toiture d'un clic en vue plan, quand le clic ne touche qu'une pièce ou rien (murs et objets gardent la priorité)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S15.5

## roof.handles

- En bref : entrée `{doc, roof_id}` ; sortie `{handles: [{kind, point, axis?, center?, command, field, step, base, scale?, range?, range_error?, unit, input, role, plane_index?, side?, value}]}`
- Contrat du moteur de poignées de l'application (`kind` `slide` ou `rotate`, `command`, `field`, `input`), avec la valeur de départ `base` : la valeur envoyée au relâchement est absolue ; `role` : `slope` (une par pan, losange), `eave` ou `verge` (une par côté du contour, carré), `ridge` (toit simple à deux pans seulement, cercle de rotation)
- Toiture simple : `roof.update` (`pitch_deg`, `eave_overhang`, `verge_overhang`, `ridge_direction_deg`) ; toiture par pans : `roof.plane.update` du côté (`slope_deg`, `eave_overhang_mm`, `verge_overhang_mm`)
- Pas : pente 1°, débord 10 mm, faîtage 15° ; pente bornée à 75° (au-delà la borne est gardée et `invalid_slope` signalé)
- Erreurs : `doc_not_found`, `roof_not_found`, `no_exterior_walls`
- Story : S15.5


# Domaine icon : Jeu d'icônes

Jeu d'icônes de l'application : `assets/icons` (règles de dessin dans `assets/icons/README.md`),
décrit par `assets/icons/manifest.json`, embarqué à la compilation. Les interfaces chargent une
icône par identifiant (composant `apps/shared/ui/Icon.svelte`) et lisent son nom dans la clé de
traduction `icon-<id>-name`. Le contrôle `scripts/checks/icons_lint.py` vérifie en CI le manifeste,
la grille `0 0 32 32`, l'absence de texte et les couleurs (valeurs de `design/tokens.json`).

## icon.list

- En bref : entrée `{style?, family?}` (`style` = `calque`, `pastille` ou `volume` ; `family` telle qu'écrite dans le manifeste) ; sortie `{icons: [{id, style, file, family, accent}]}` dans l'ordre du manifeste ; lecture seule
- Le libellé français du manifeste n'est pas renvoyé : le nom affiché vient de la clé `icon-<id>-name` de la langue choisie
- Erreur : `invalid_input` (style ou famille inconnus)
- Story : S14.8

# Domaine edit : Copier, coller, symétrie, réseau

Les commandes d'édition travaillent sur une sélection d'identifiants d'un même niveau : murs (avec
leurs baies, niches et doublages), objets posés et appareils électriques. Une baie, une niche ou
un doublage ne se copie qu'avec son mur. Les éléments accrochés à un mur copié suivent la copie ;
ceux dont le mur n'est pas copié deviennent libres et sont listés dans `detached`. Les liaisons
électriques internes à la sélection sont copiées, pas l'affectation aux circuits. Les pièces se
redétectent : les pièces des copies reprennent le nom, l'usage et la couleur de la pièce copiée.
Le presse-papiers vit dans la session (pas dans le document) ; il porte aussi les types de murs,
matériaux et calques utilisés, ajoutés au document cible s'il ne les a pas. Toutes les commandes
d'écriture s'annulent par `edit.restore` et se rejouent sans presse-papiers (l'extrait et les
nouveaux identifiants sont enregistrés dans l'historique).

## edit.copy

- En bref : entrée `{doc, ids}` ; remplit le presse-papiers de session ; sortie `{count, kinds}` ; murs et leurs parties, objets, appareils électriques, équipements de chauffage et de ventilation (S19.1)
- Erreurs : `doc_not_found`, `element_not_found`, `invalid_input` (niveaux différents, baie sans son mur)
- Story : S01.9

## edit.clipboard

- En bref : sortie `{empty, count?, kinds?, source_doc?}` : contenu du presse-papiers de session
- Story : S01.9

## edit.paste

- En bref : entrée `{doc, level_id?, offset: [dx, dy]}` ; sans `level_id`, niveau d'origine s'il existe dans le document, sinon premier niveau ; sortie `{created, detached}`
- Erreurs : `doc_not_found`, `clipboard_empty`, `level_not_found`, `layer_locked`
- Story : S01.9

## edit.duplicate

- En bref : entrée `{doc, ids, offset}` ; copie et colle sans toucher au presse-papiers ; sortie `{created, detached}`
- Story : S01.9

## edit.mirror

- En bref : entrée `{doc, ids, axis: [[x, y], [x, y]], copy?}` ; sur place (défaut) ou en copie ; les murs gardent leur côté extérieur, les portes changent de côté de charnière ; sur place, les découpes et appareils de cuisine passent de l'autre côté de leur meuble ; sur place, la toiture d'une maison retournée en entier est retournée avec elle ; sortie `{created, changed, detached}`
- Erreurs : `degenerate_axis` (deux points confondus)
- Story : S01.9

## edit.array

- En bref : entrée `{doc, ids, kind: "linear"|"polar", count, step?, center?, angle?}` ; `count` compte l'original (2 à 500) ; linéaire : décalage `step` entre deux exemplaires ; polaire : rotation `angle` (degrés) autour de `center` ; sortie `{created, detached}`
- Erreurs : `array_too_large` (plus de 500 exemplaires)
- Story : S01.9

## edit.move

- En bref : entrée `{doc, ids, vector: [dx, dy], level_id?}` (mm) ; déplace un ensemble en une seule opération ; sortie `{moved, detached}` ; un mur emporte ses baies, ses niches et ses doublages, et ce qui lui est accroché ; une baie ou une niche seule glisse le long de son mur ; un élément accroché garde son accroche s'il glisse le long du mur, sinon il est détaché (`detached`) ; un meuble de cuisine emporte ses appareils et leurs découpes ; la toiture suit les murs, et les lucarnes et fenêtres de toit gardent leur place quand tous les murs qu'elle couvre bougent ensemble ; si l'un de ces appareils est sur un calque verrouillé, le déplacement est refusé (`layer_locked`) ; `level_id` change de niveau les murs, objets, appareils et équipements de chauffage et de ventilation
- Erreurs : `object_not_found`, `layer_locked`, `bay_out_of_dormer` (cachée par une joue épaisse de lucarne pendante), `opening_out_of_wall` (baie sortie de son mur), `invalid_input` (pièce, toiture, plan de travail ou dalle du niveau, qui ne se déplacent pas seuls)
- Story : S24.17

## edit.rotate

- En bref : entrée `{doc, ids, center: [x, y], angle_deg}` (sens trigonométrique) ; tourne un ensemble en une seule opération ; la toiture d'une maison tournée en entier tourne avec elle : réglages par côté, faîtage, lucarnes et fenêtres de toit ; un faîtage automatique peut devenir fixe pour garder son sens (maison carrée) : `roof.update` avec `reset: ["ridge_direction"]` le rend automatique ; sortie `{rotated, detached}`
- Erreurs : `object_not_found`, `layer_locked`, `invalid_input` (élément qui ne tourne pas seul : baie, niche, pièce)
- Story : S24.17

## edit.delete

- En bref : entrée `{doc, ids}` ; supprime un ensemble en une seule opération par la commande de suppression de chaque élément ; sortie `{deleted}` ; un mur porteur demande confirmation, comme `wall.delete` ; une pièce encore fermée par ses murs est refusée (`invalid_input`) ; une pièce ouverte, dont les murs ont disparu, se retire avec son calepinage, son état chauffé, ses matériaux et son calque ; son plancher et ses faux plafonds deviennent libres, avec leur dernier contour
- Erreurs : `object_not_found`, `layer_locked`, `invalid_input`
- Story : S24.17

## edit.restore

- En bref : remet le niveau touché (murs, pièces, objets, appareils, meubles), les liaisons, les calques, les finitions, les types de murs et matériaux ; inverse des commandes d'édition
- Story : S01.9
# Domaine defect : Désordres de visite

Désordres constatés lors d'une visite (S21.3) : repères numérotés posés sur le plan d'un niveau,
avec type, gravité (1 à 3), commentaire, photos et direction de prise de vue. Les photos sont
rangées telles quelles dans le paquet du projet (ressources, empreinte SHA-256) ; seuls les
exports en retirent les métadonnées. Repères dessinés en rouge dans toutes les vues en plan et
les feuilles (catégories `defect`, `defect_mark`, calque PDF « Désordres »).

## defect.add

- En bref : entrée `{doc, level_id, position: [x, y], kind, severity: 1|2|3, wall_id?, comment?, photos?: [chemin], photos_base64?: [contenu], keep_gps?, asset_ids?: [ressource], asset_names?: {ressource: nom}, view_dir_deg?, defect_id?}` ; sortie `{defect_id, number, photos, photos_without_gps?, wall_id?}`
- `kind` : `crack`, `damp`, `alignment`, `mould`, `wood`, `equipment`, `other` ; numéro = plus grand du projet + 1
- Photos PNG, JPEG, WebP ou TIFF, par fichier (`photos`) ou par contenu en base64 (`photos_base64`, le navigateur) ; le rejeu désigne les photos par leur ressource (`asset_ids`), avec leur nom (`asset_names`), sans relire les fichiers
- Une photo jointe entre dans le projet sans ce que l'appareil y a noté (position, date, modèle), redressée, réduite à 3508 px et sous un nom neutre (« Désordre 2, photo 1.jpg ») : transmettre le projet ne donne pas l'adresse. `keep_gps: true` garde la seule position, pour `visit.report`. `keep_gps` ne lit la position que dans un JPEG ; `photos_without_gps` compte les photos ajoutées qui n'en ont pas
- Une ressource donnée par `asset_ids` est prise telle quelle : `asset.add` en a déjà retiré la position, sauf avec son propre `keep_gps`. Sans nom, elle en prend un neutre ; un nom donné à `asset.add` reste
- Une ressource est désignée par son contenu : la même image jointe à deux désordres garde le nom donné par le premier
- Chaque photo est décodée à l'ajout, par fichier, contenu ou ressource : une image illisible ou coupée est refusée au lieu de manquer au rapport de visite ; une ressource JPEG coupée après son en-tête reste lisible, sa fin en gris. Rétablir et rejouer ne refont pas ce contrôle (S24.19)
- `view_dir_deg` : degrés, sens trigonométrique depuis l'axe +X, ramenés dans `[0, 360)` ; flèche dessinée depuis le repère
- Erreurs : `unsupported_image` ou `image_too_many_pixels` (`/photos/i`, `/photos_base64/i`, `/asset_ids/i`), `level_not_found`, `asset_not_found`, `asset_too_large`, `file_not_found`, `invalid_input` (gravité hors 1 à 3)
- `wall_id` (S24.19) : mur auquel le désordre est rattaché ; absent, le mur dont l'épaisseur est à moins de 200 mm du point ; `null`, aucun. La position donnée n'est pas déplacée. Erreurs : `wall_not_found` ; `invalid_input` (`/wall_id`) si le point est au-delà des bouts du mur
- Un désordre rattaché suit son mur : déplacé, tourné ou retourné (la direction de prise de vue tourne aussi, même quand le mur pivote parce que `wall.offset` décale son voisin), changé de niveau, épaissi (il reste à la même distance de la face) ; étiré, il garde sa distance au départ du mur, comme les ouvertures, et reste au bout d'un mur devenu plus court ; coupé, il va au morceau qui le porte ; réuni, au mur gardé ; mur supprimé, il reste noté à sa place, libre. L'annulation rend l'état d'avant
- Copier un mur ne copie pas ses désordres : ils restent sur le mur d'origine
- Un désordre d'un projet au format v69 ou antérieur reste libre et garde sa position ; `defect.update` avec `wall_id` ou `position` le rattache. Rejouer une opération enregistrée avant le rattachement donne un désordre libre
- Annulation : `defect.restore`
- Outil Désordre de l'application (`defect-add`, S24.19) : un clic pose le repère au point visé, sans accrochage, rattaché au mur cliqué, puis le sélectionne
- Story : S21.3

## defect.update

- En bref : entrée `{doc, defect_id, position?, wall_id?, kind?, severity?, comment?, add_photos?, add_photos_base64?, keep_gps?, asset_ids?, asset_names?, remove_photos?, view_dir_deg?}` ; sortie `{defect_id, photos, photos_without_gps?, wall_id?}`
- `wall_id` comme dans `defect.add` ; absent, une nouvelle `position` choisit le mur le plus proche, sinon rien ne change ; `null` détache
- `comment` vide efface le commentaire, `view_dir_deg: null` efface la direction ; le numéro ne change pas
- Erreurs : `defect_not_found`, `unsupported_image`, `image_too_many_pixels`, `invalid_input`
- Story : S21.3

## defect.delete

- En bref : entrée `{doc, defect_id}` ; sortie `{}` ; les photos restent dans le paquet (`asset.remove` les retire une fois plus aucun désordre ne s'en sert)
- Erreur : `defect_not_found`
- Story : S21.3

## defect.list

- En bref : entrée `{doc, level_id?}` ; sortie `{defects: [{defect_id, number, level_id, position, wall_id?, room_id?, room_name?, kind, kind_label, severity, comment?, photos: [{asset_id, media_type, name?}], view_dir_deg?}]}` par numéro ; ce que l'interface montre au clic d'un repère
- `room_id`, `room_name` (S24.19) : pièce calculée d'après la position ; un repère sur un mur va à la pièce la plus proche à moins de 500 mm
- Story : S21.3

## defect.restore

- En bref : annulation des commandes `defect.*` (désordres et ressources du projet remis)
- Story : S21.3

# Domaine visit : Rapport de visite

## visit.report

- En bref : entrée `{doc, path, keep_gps?}` ; sortie `{path, pages, photos_without_gps?}` ; tâche longue par MCP
- PDF : une page A4 paysage par niveau repéré (plan à la plus grande échelle qui le fait tenir), puis une fiche A4 portrait par désordre (type, gravité, direction, commentaire, photos deux par ligne, pages de suite si besoin)
- Les photos ne sont reprises que par leurs pixels : métadonnées EXIF et position GPS absentes du PDF ; `keep_gps: true` écrit sur la fiche la position des photos ajoutées avec `keep_gps` (`defect.add`, `defect.update`) ; pour les autres, la fiche dit que la position n'a pas été gardée et `photos_without_gps` les compte
- Erreur : `write_failed`
- Story : S21.3

## review.export

- En bref : entrée `{doc, dir, sheets?, language?}` ; sortie `{dir, size_bytes}` ; tâche longue par MCP
- Dossier : un seul fichier `index.html`, qui s'ouvre d'un double-clic, sans logiciel, compte ni réseau ; `dir` est créé s'il manque, son dossier parent doit exister
- Page : un plan par niveau, tel qu'affiché (phase, calques), filtres par métier, mesure accrochée aux angles des murs, remarques épinglées, feuilles choisies en PDF (toutes par défaut, `[]` pour aucune)
- La page contient des dessins, pas le projet : ni son fichier, ni son historique, ni aucune commande. Le cartouche des feuilles et les textes du plan y figurent tels quels
- Les fonds de plan importés (image, PDF) n'y sont pas
- Remarques : gardées dans le navigateur du lecteur, puis enregistrées en BCF 3.0 ; `bcf.import` les relit, chacune à sa place et liée à l'objet touché
- `language` : langue de la page ; les textes du plan restent dans celle du projet
- Erreurs : `sheet_not_found`, `write_failed` (dossier non inscriptible)
- Story : S14.17

# Domaine dossier : Dossier acquéreur

Dossier de vente d'un bien rénové (S11.4) : un PDF qui assemble, dans l'ordre, la page de garde,
le sommaire, les plans de chaque niveau, les surfaces par lot, le descriptif des travaux, les
visuels et les diagnostics. Lecture seule : le projet n'est pas modifié.

## dossier.generate

- En bref : entrée `{doc, path, template_id?, sections?, renders?, lot_ids?, language?}` ; sortie `{path, pages, missing_sections, warnings}` ; tâche longue par MCP
- Sections : `cover`, `plans`, `surfaces`, `description`, `renders`, `diagnostics` (toutes par défaut) ; une section sans donnée est omise et listée dans `missing_sections`
- Plans : une feuille A4 paysage par niveau, existant puis projeté quand le projet a des phases, légendée au-dessus du cadre ; signets PDF pour chaque partie
- Surfaces : habitable et Carrez par lot (ou pour l'ensemble du bien), méthode et règle citées sous le tableau ; une règle non vérifiée donne l'avertissement `rule_unverified`
- Visuels : images PNG ou JPEG lues sur le disque ; une image marquée comme produite par IA porte une mention visible et donne `ai_generated_render`
- Diagnostics : validité appréciée au jour de génération ; un diagnostic expiré est signalé dans le PDF et donne `diagnostic_expired`
- Gabarit : `standard` seul pour l'instant
- Erreurs : `doc_not_found`, `template_not_found`, `write_failed`, `file_not_found`, `unsupported_image`, `io_error`
- Story : S11.4

# Domaine render : Rendus haute définition

Images du moteur 3D seul (S06.5) : ombres portées, lumière ambiante et lissage des bords par
multiéchantillonnage, rendu hors écran par tuiles, sans fenêtre (CLI, MCP). Aucun modèle
génératif n'intervient : les fichiers ne portent aucune métadonnée d'IA. Une image produite ou
retouchée plus tard par un modèle génératif devra porter le type de source IPTC
(`Iptc4xmpExt:DigitalSourceType` = `trainedAlgorithmicMedia` ou
`compositeWithTrainedAlgorithmicMedia`) dans son paquet XMP : `plancraft_render::hd::png_with_metadata`.

## render.image

- En bref : entrée `{doc, view_id?, camera?: {position, target, fov_deg?}, width_px, height_px, path, watermark?}` ; sortie `{path, width_px, height_px, ai_generated: false}` ; tâche longue par MCP
- Sans `camera`, celle de la vue 3D (`3d` par défaut) ; les niveaux montrés sont ceux de la vue
- Taille jusqu'à 7680 × 4320, paysage ou portrait ; `watermark: true` écrit « image non contractuelle » (langue du projet) dans le coin bas droit
- Erreurs : `render_too_large`, `render_unavailable`, `write_failed`, `view_not_found`
- Story : S06.5

## render.panorama

- En bref : entrée `{doc, position: [x, y], level_id?, height_mm?, width_px, path, view_id?}` ; sortie `{path, width_px, height_px, ai_generated: false}` ; tâche longue par MCP
- Image équirectangulaire `width_px × width_px/2` (8192 au plus) : milieu de l'image vers `+Y` du plan, longitude croissante vers la droite ; œil à `height_mm` (1 600 par défaut) au-dessus du plancher du niveau (premier niveau par défaut)
- Six faces de cube rendues avec un pixel de marge, rééchantillonnées en bilinéaire : pas de couture
- Erreurs : `render_too_large`, `level_not_found`, `invalid_input` (largeur < 64), `render_unavailable`, `write_failed`
- Story : S06.5

# Domaine sketch : Esquisse par blocs de pièces

Esquisse d'un niveau en blocs de pièces (`Level.sketch_blocks`) : chaque bloc est le contour
intérieur d'une future pièce (côtés horizontaux ou verticaux), avec un nom et un usage. Les blocs se
posent en s'accrochant aux blocs voisins, puis `sketch.convert` les remplace par des murs
extérieurs, des cloisons et des pièces nommées. Le domaine s'appelle `sketch` parce que `block.*`
désigne la bibliothèque de l'utilisateur (S14.5).

## sketch.create

- En bref : entrée `{doc, level_id, points, name, usage?, snap?, block_id?}` ; les côtés à moins de `snap` mm (défaut 100, 0 : sans) des côtés d'un bloc voisin s'y posent (translation du bloc) ; sortie `{block_id, points, area_mm2}` ; inverse : `sketch.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_polygon` (moins de 4 sommets, côté oblique ou nul), `invalid_input` (nom vide après retrait des espaces, identifiant déjà pris, `snap` négatif)
- Story : S13.6

## sketch.update

- En bref : entrée `{doc, block_id, points?, name?, usage?, snap?}` (`usage: null` efface l'usage) ; le nouveau contour s'accroche comme à la création ; sortie `{block_id, points, area_mm2}` ; inverse : `sketch.restore`
- Erreurs : `doc_not_found`, `block_not_found`, `invalid_polygon`, `invalid_input`
- Story : S13.6

## sketch.delete

- En bref : entrée `{doc, block_id}` ; sortie `{}` ; inverse : `sketch.restore`
- Erreurs : `doc_not_found`, `block_not_found`
- Story : S13.6

## sketch.restore

- En bref : entrée `{doc, level_id, blocks}` ; remet les blocs du niveau tels quels (annulation commune des commandes `sketch.*`) ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S13.6

## sketch.list

- En bref : entrée `{doc, level_id?}` ; sortie `{blocks: [{block_id, level_id, name, usage?, points, area_mm2}], total_mm2}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S13.6

## sketch.recognize

- En bref : entrée `{doc, level_id, points, kind?, snap?}` : un trait à main levée ; sortie `{command, input, length_mm, snapped: {start, end}}` : le segment redressé, prêt à créer par la commande `command` avec l'entrée `input` ; lecture seule, rien n'est créé
- Le segment suit le trait au plus près (moindres carrés), rejoint l'extrémité de mur montrée dans le plan à moins de `snap` (150 mm par défaut, et au plus), se cale sur l'angle le plus proche en tournant autour du bout accroché, et sa longueur est arrondie au centimètre. L'angle suit les réglages d'accrochage du projet (`snap.set`) : pas `angle_deg` (15° par défaut) si `modes.angle` est actif ; coupé, le segment garde l'angle et les bouts tracés, sans rejoindre aucun mur. `modes.endpoint` coupé, rien n'est rejoint non plus, mais l'angle se cale. `snap` à 0 suspend l'accroche et l'angle. Accroché aux deux bouts, il garde la distance exacte entre les deux murs
- Refusé (`not_recognized`) : un trait de moins de 100 mm, qui s'écarte du segment de plus de 8 % de sa longueur (30 mm pour un trait court), ou qui revient sur ses pas
- `kind` : `wall` (défaut, `wall.create`) ou `partition` (`partition.create`, sans autre accroche)
- Erreurs : `doc_not_found`, `level_not_found`, `not_recognized`, `invalid_input`
- Story : S14.16

## sketch.convert

- En bref : entrée `{doc, level_id, block_ids?, exterior_type_id?, partition_type_id?, wall_ids?}` ; sortie `{walls, rooms}` (murs extérieurs puis cloisons ; pièces dans l'ordre des blocs) ; inverse : `command.sequence` qui retire murs et pièces et rend les blocs, en une étape
- Les blocs gardent leurs dimensions intérieures : le contour extérieur devient la face intérieure des murs extérieurs (corps vers l'extérieur) ; deux blocs voisins sont écartés de l'épaisseur de la cloison, posée sur l'axe de l'écart ; les pièces détectées prennent le nom et l'usage de leur bloc ; les blocs convertis quittent l'esquisse ; les murs déjà présents ne changent pas
- Erreurs : `doc_not_found`, `level_not_found`, `block_not_found`, `blocks_overlap` (paramètre `block_ids` : les blocs en cause), `invalid_polygon`, `walltype_not_found`, `wall_too_short`
- Story : S13.6

# Domaine survey : Relevé de chantier

Relevé guidé d'une pièce, mur après mur (S14.19). Le relevé en cours est un brouillon gardé dans le
projet (`Project.surveys`) : il survit à une fermeture de l'application, n'entre pas dans
l'historique et ne change rien au plan avant `survey.finish`. Les longueurs sont des cotes
intérieures finies, prises d'angle à angle.

## survey.start

- En bref : entrée `{doc, level_id, room_name?, direction?, wall_thickness_mm?}` ; sortie `{survey_id}` ; hors historique
- `direction` : `cw` (défaut, sens des aiguilles d'une montre vu de dessus : la pièce est à droite des murs parcourus) ou `ccw` ; épaisseur par défaut : celle des préférences du projet
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S14.19

## survey.measure

- En bref : entrée `{doc, survey_id, length_mm, angle_deg?, openings?: [{kind, offset_mm, width_mm}], photo? | photo_base64?}` ; sortie `{wall_index, closure_gap_mm}` ; hors historique
- `angle_deg` : angle intérieur de la pièce entre le mur précédent et celui-ci (90 par défaut, 270 dans un angle rentrant, 180 dans l'alignement) ; refusé sur le premier mur, qui n'en a pas
- `openings` : `door` ou `window`, repérées depuis l'angle de départ du mur, contrôlées tout de suite ; `closure_gap_mm` : distance entre le bout du mur et le point de départ
- La photo devient une ressource du projet ; elle suit le mur créé (`Wall.photos`). Seule son image est gardée, redressée, sur 3508 pixels au plus : ni position GPS, ni date, ni nom de fichier (elle s'appelle `mur-2.jpg`)
- Tour revenu à son départ : un mur de plus est refusé (`survey_closed`)
- Erreurs : `doc_not_found`, `survey_not_found`, `survey_closed`, `opening_out_of_wall`, `opening_overlap`, `unsupported_image`, `image_too_many_pixels`, `asset_too_large`, `file_not_found`, `io_error`, `invalid_input`
- Story : S14.19

## survey.retake

- En bref : entrée `{doc, survey_id}` ; retire la dernière mesure et sa photo ; sortie `{removed, walls, closure_gap_mm}` ; hors historique
- Erreurs : `doc_not_found`, `survey_not_found`, `survey_empty`
- Story : S14.19

## survey.cancel

- En bref : entrée `{doc, survey_id}` ; supprime le relevé et ses photos, sans toucher au plan ; sortie `{}` ; hors historique
- Erreurs : `doc_not_found`, `survey_not_found`
- Story : S14.19

## survey.list

- En bref : entrée `{doc}` ; sortie `{surveys: [{survey_id, level_id, room_name?, direction, wall_thickness_mm, walls: [{length_mm, angle_deg, openings?, photos?, start, end}], closure_gap_mm, can_finish}], closure_limit_mm, unit}` ; `unit` (`m` ou `ft`) : unité d'une longueur tapée sans unité ; `start` et `end` placent chaque mur sur le croquis
- Erreurs : `doc_not_found`
- Story : S14.19

## survey.interpret

- En bref : entrée `{doc, text, language?}` ; sortie `{length_mm?, action?: "accept" | "retake"}` ; lecture seule
- Lit « 3,20 » (en mètres, ou en pieds dans un projet en pieds et pouces), « 3,20 m », « 3 m 20 », « 320 cm », suivis ou non d'un mot de commande (clés `survey-voice-accept` et `survey-voice-retake`) ; un texte ambigu (« 3 m 5 ») ne rend pas de longueur
- Erreurs : `doc_not_found`
- Story : S14.19

## survey.finish

- En bref : entrée `{doc, survey_id, survey?, asset_names?, wall_ids?, opening_ids?}` (les quatre derniers : rejeu) ; sortie `{room_id, wall_ids, closure_gap_mm}` ; inverse : `command.sequence` qui retire les murs et la pièce et remet le relevé en cours, en une étape
- Murs créés par `wall.create`, corps vers l'extérieur de la pièce ; portes battantes de 2040 mm de haut et fenêtres à deux vantaux (allège 950 mm, hauteur 1150 mm), à ajuster ensuite ; la pièce se pose à l'origine d'un niveau vide, sinon à 1 m à droite de ses murs
- Écart de fermeture de 20 mm au plus : réparti sur les murs au prorata de leur longueur, sans changer les angles ; au-delà : `survey_not_closed` avec `gap_mm`
- Erreurs : `doc_not_found`, `level_not_found`, `survey_not_found`, `survey_not_closed`, `survey_crosses` (murs qui se croisent, ou angles pris du mauvais côté), `opening_out_of_wall`, `opening_overlap`, `asset_not_found`, `invalid_input`
- Story : S14.19

## survey.restore

- En bref : entrée `{doc, survey_id, survey?}` ; remet le relevé en cours, ou le retire si `survey` est absent (annulation de `survey.finish`) ; sortie `{}`
- Erreurs : `doc_not_found`, `invalid_input`
- Story : S14.19

# Domaine help : Aide

Le guide utilisateur (`docs/user/<langue>/`, S25.5) est embarqué dans l'application, converti en
HTML à la construction : l'aide s'affiche sans réseau et un agent peut la lire.

## help.topic

- En bref : entrée `{id, language?}` ; `id` : `tool:<outil>`, `panel:<panneau>`, `command:<commande>` (première page du sommaire qui la cite), `help_id` du guide (`guide.walls`) ou nom de page (`murs`) ; sortie `{help_id, title, html, url, language}` ; page dans la langue demandée, sinon en français ; HTML sans script, libellés traduits, liens entre pages en `help:<help_id>`, captures intégrées, lien final vers `url` (guide en ligne)
- Erreurs : `help_not_found`
- Story : S25.4

## help.search

- En bref : entrée `{text, language?, limit?: 1..20}` (10 par défaut) ; sortie `{results: [{help_id, title, excerpt, score}]}` classées par score (occurrences des mots, titre × 3 ; accents et majuscules indifférents, début de mot) puis dans l'ordre du sommaire
- Erreurs : `invalid_input` (texte vide, limite hors 1..20)
- Story : S25.4

## help.context

- En bref : entrée `{panel?, language?}` ; sortie `{topic, help_id, title, html, url, language}` : la page de `help.topic` et le sujet retenu
- Ordre (touche F1) : outil actif (`tool.get`, hors `select`), sinon le panneau qui a le focus (zone fixe ou panneau déclaré de `data/ui/panels.json`, champ `help_id`), sinon le sommaire `guide.index`
- Un panneau inconnu ne fait pas d'erreur : le sommaire est rendu
- Story : S25.4

# Domaine sample : Projet d'exemple

Le projet d'exemple (`assets/samples/maison-plain-pied.plancraft`) est une maison de plain-pied
d'environ 93 m² dessinée par le projet, sous la licence du dépôt et sans objet tiers : murs,
cloisons, portes et fenêtres, 5 pièces, cotes automatiques, cuisine, électricité et une feuille A3.
Il est produit par le script `scripts/samples/make_sample.json` (`plancraft-cli run`) ; le test
`cargo test -p plancraft-cli --test sample` le rejoue et le compare au fichier fourni
(`PLANCRAFT_UPDATE_SAMPLE=1` pour le régénérer après un changement de format).

Un second exemple, `assets/samples/maison-de-ville.plancraft`, est une maison de ville à rénover :
cave, rez-de-chaussée et étage, murs existants doublés, trois escaliers, toiture avec lucarnes,
mobilier, cuisine, eau et évacuations, tableau et circuits, chauffage réversible, trois planches A0.
C'est le projet à ouvrir par défaut pour développer et essayer une fonction sur un cas complet. Il
est produit par `scripts/samples/make_maison_de_ville.json` et gardé à jour par le même test. Les
projets du banc de performance (`plancraft-bench`) restent distincts.

## sample.open

- En bref : entrée `{language?, sample?}` ; sortie `{doc, project_id}` ; ouvre une copie sans chemin de fichier
- La copie reçoit un identifiant de projet et des dates propres ; son historique est vide
- Enregistrer la copie demande un chemin (`project.save` sans `path` : `path_required`) : le fichier fourni reste intact
- `sample` : `single_storey` (par défaut, maison de plain-pied) ou `townhouse` (maison de ville)
- Sans exemple dans la langue demandée, l'exemple français est ouvert
- Annulation : `project.close`
- Erreur : `sample_unavailable` (exemple illisible)
- Story : S25.6

# Domaine tour : Visite guidée

Visite de l'interface en 6 étapes, déclarées dans `data/ui/tour.json` (rail des métiers, vue, barre
de commande, inspecteur, journal, exporter) ; chaque étape vise une zone marquée `data-tour="<id>"`
et ses textes sont les clés `tour-*` de `locales/<langue>/tour.ftl`. Composant partagé
`apps/shared/ui/tour/Tour.svelte`.

## tour.status

- En bref : entrée `{}` ; sortie `{state, step?, offer, steps}` ; `state` = `new`, `done` ou `skipped`
- `offer` est vrai tant que la visite n'a été ni terminée ni passée : l'écran d'accueil propose alors la visite et le projet d'exemple
- `steps` : étapes de la visite dans l'ordre, avec `id`, `target`, `title_key` et `body_key`
- Story : S25.6

## tour.set

- En bref : entrée `{state, step?}` ; sortie `{state}` ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- L'état est gardé dans les données de l'utilisateur (`preferences/tour.json`) ; `new` fait reproposer la visite
- Erreur : `invalid_input` (`step` hors de 1 au nombre d'étapes)
- Story : S25.6
