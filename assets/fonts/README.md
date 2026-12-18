# Polices embarquées

Polices de l'interface (S14.7), embarquées dans les applications : aucune n'est chargée par le
réseau. Rôles et familles : `design/tokens.json` (`font.title`, `font.text`, `font.mono`).

| Dossier | Police | Rôle | Licence | Source |
| --- | --- | --- | --- | --- |
| `space-grotesk/` | Space Grotesk (variable, graisses 300 à 700) | titres | SIL Open Font License 1.1 (`OFL.txt`) | https://github.com/floriankarsten/space-grotesk, via https://github.com/google/fonts/tree/main/ofl/spacegrotesk |
| `inter/` | Inter (variable, graisses 100 à 900) | libellés et textes | SIL Open Font License 1.1 (`OFL.txt`) | https://github.com/rsms/inter, via https://github.com/google/fonts/tree/main/ofl/inter |
| `jetbrains-mono/` | JetBrains Mono (variable, graisses 100 à 800) | noms de commande et cotes | SIL Open Font License 1.1 (`OFL.txt`) | https://github.com/JetBrains/JetBrainsMono, via https://github.com/google/fonts/tree/main/ofl/jetbrainsmono |

Les fichiers sont redistribués tels quels, avec leur licence, comme l'OFL le permet. Ils ne sont pas
vendus seuls. Le contrôle `scripts/checks/tokens_check.py` vérifie que chaque police des jetons a
son fichier et sa licence.
