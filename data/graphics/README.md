# Codes graphiques par pays

Un fichier par pays (`<code pays en minuscules>.json`), lu par `plancraft-commands`
(`phase::packs`). Champ `phases` : style de chaque état d'une vue de phase (S16.1),
`kept` (existant conservé), `demolished` (démoli), `new` (neuf), avec `color` (`#RRGGBB`),
`line` (`solid`, `dashed`, `dotted`) et `hatch` (`none`, `solid`, `diagonal`, `cross`).

Un projet dont le pays n'a pas de fichier prend le code français. Un style réglé dans le
projet (`phase.style`) l'emporte sur le pack. Symboles par pays : S23.5.
