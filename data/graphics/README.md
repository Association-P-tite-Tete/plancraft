# Codes graphiques par pays

Un fichier par pays (`<code pays en minuscules>.json`), lu par `plancraft-commands`
(`phase::packs`). Champ `phases` : style de chaque état d'une vue de phase (S16.1),
`kept` (existant conservé), `demolished` (démoli), `new` (neuf), avec `color` (`#RRGGBB`),
`line` (`solid`, `dashed`, `dotted`) et `hatch` (`none`, `solid`, `diagonal`, `cross`).

Le fichier lu est celui de la convention graphique du projet (`locale.graphic_conventions`,
S23.5), déclarée par le pack de règles de la juridiction (`defaults.graphic_conventions`, sinon
celle du parent, sinon le code du pays). Une convention sans fichier prend le code français. Un
style réglé dans le projet (`phase.style`) l'emporte sur le pack.

Symboles de plan : `data/symbols/<convention>/` (S23.5), un fichier `SOURCES.md` par jeu ; un
symbole absent d'un jeu est repris du jeu français, avec l'avertissement `symbol_fallback` dans
`elec.list`.
