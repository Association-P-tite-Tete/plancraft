# Scénario : du plan existant au dossier de rénovation

Demandes faites à l'agent, une par une et dans l'ordre. Le banc (`scripts/eval/house_bench.py`) lit
ce fichier : chaque titre `## n. …` est une étape et le texte qui le suit est la demande envoyée.
L'agent reçoit aussi les plans (`plans/*.pdf`), le cahier des charges et le bilan des étapes
précédentes. `${doc}` est le document ouvert, `${level}` son rez-de-chaussée, `${plans}` le dossier
des plans et `${out}` le dossier des livrables.

## 1. Tracer l'existant

Le projet `${doc}` est vide, avec un seul niveau (RDC, `${level}`). Passe la phase active à
« existant », crée la cave et l'étage aux altitudes écrites sur les plans, puis trace les murs, les
cloisons, les portes, les fenêtres, les deux escaliers et leurs trémies, puis la composition des
murs, la toiture, le terrain et ses raccordements décrits dans le cahier des charges. Les plans sont dans
`${plans}` (`cave.pdf`, `rdc.pdf`, `etage.pdf`), au 1:50. Pose-les en fond de plan. Ajuste-toi aux
cotes écrites, à moins de 20 mm.

## 2. Nommer les pièces

Donne à chaque pièce le nom écrit sur le plan et son usage, puis vérifie la surface habitable de
l'existant.

## 3. Créer la salle d'eau

Passe la phase active à « neuf » et crée la salle d'eau de l'étage décrite au point 1 du cahier des
charges. Garde les noms des autres pièces.

## 4. Aménager la cuisine

Pose les meubles, les plans de travail et les appareils décrits au point 2 du cahier des charges.
Contrôle la cuisine et corrige ce qui est bloquant.

## 5. Raccorder l'eau

Pose les appareils sanitaires et le ballon, puis dessine les évacuations, l'eau froide et l'eau
chaude décrites au point 3 du cahier des charges. Contrôle la plomberie et corrige les
contre-pentes et les pentes trop faibles.

## 6. Équiper en électricité

Pose les prises, les points lumineux et leurs commandes, les équipements, le tableau et les circuits
décrits au point 4 du cahier des charges. Chaque point qui consomme est rattaché à un circuit.

## 7. Préparer les vues

Enregistre une vue cotée, une vue électrique et une vue de plomberie par niveau, au 1:50, et crée
les élévations cotées de la cuisine, au 1:20. Ajoute les quatre façades, deux coupes dont une dans
l'escalier, une coupe sur la chute d'eau, le plan de toiture et le plan de masse avec les distances
aux limites.

## 8. Livrer le dossier

Mets les vues en page avec un cartouche et exporte les fichiers du tableau « Dossier attendu » du
cahier des charges dans `${out}`, avec ces noms exacts. Titres des feuilles : « Plan coté Cave »,
« Plan coté RDC », « Plan coté R+1 », « Plan électrique », « Schéma unifilaire », « Plan de
plomberie », « Élévations de cuisine », « Façades », « Coupes », « Plan de masse »,
« Dossier 1 : architecture » et « Dossier 2 : réseaux ». Pose les légendes d'électricité, d'eau et de
matériaux, numérote les portes et les fenêtres, et montre les réseaux sur les plans et les coupes
techniques.
