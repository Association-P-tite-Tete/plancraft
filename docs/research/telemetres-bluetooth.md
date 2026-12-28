# Télémètres laser Bluetooth : appareils admissibles (spike S14.20)

Recherche sur sources publiques, faite le 2026-12-19 pour lever les inconnues de S14.20.
Aucun appareil n'a été piloté ni observé ; aucune application de fabricant n'a été étudiée.

## Question

Quels télémètres laser publient leur protocole Bluetooth, et sous quelles conditions, pour que
PlanCraft les prenne en charge sans rétro-ingénierie (INV-4) ?

## Constats

1. **Aucun profil Bluetooth normalisé « télémètre ».** Aucune spécification publique du Bluetooth
   SIG décrivant un service GATT de mesure de distance n'a été trouvée. Chaque fabricant utilise un
   service propriétaire.
2. **Aucun fabricant consulté ne publie son protocole GATT.** Pour les gammes grand public et
   professionnelles les plus répandues (Leica DISTO, Bosch GLM, Hilti PD, Stabila LD), aucune
   documentation développeur publique n'a été trouvée. Le kit de développement Leica n'est diffusé
   que sur demande ; la demande de l'association (ticket Topocenter 02160632) est sans réponse
   (voir la mémoire du projet, contacts fournisseurs).
3. **Les descriptions publiques existantes viennent de la rétro-ingénierie.** Des projets libres
   décrivent les services de certains modèles (par exemple le crate Rust `disto`, des dépôts pour
   le GLM 50 C), mais leurs auteurs indiquent avoir capturé les échanges de l'application du
   fabricant. INV-4 interdit de s'en servir : ces sources ne sont pas admissibles.
4. **Le mode clavier est une voie standard.** Certains télémètres (au moins le Leica DISTO X4,
   d'après sa fiche produit publique) savent se présenter comme un clavier Bluetooth (profil HID,
   spécification publique du Bluetooth SIG) et « tapent » la mesure suivie d'Entrée dans le champ
   actif. Aucun protocole propriétaire n'est alors en jeu : le système d'exploitation gère
   l'appairage et l'application reçoit du texte.

## Règle d'admissibilité retenue

Un appareil est pris en charge :

- **en mode clavier** sans condition, puisque seul le profil HID standard est utilisé ;
- **par un profil GATT** seulement si son fabricant a publié la description du protocole, ou l'a
  remise par écrit avec le droit de l'utiliser dans un logiciel libre. La source est citée dans le
  fichier de profil et archivée dans `docs/research/`.

À ce jour, aucun profil GATT n'est admissible : la story livre le mode clavier, le mécanisme de
profils et un appareil simulé ; le premier profil réel viendra avec une autorisation écrite.

## Extension Bluetooth pour l'application Tauri

| Bibliothèque | Version (2026-12-19) | Licence | Plateformes |
| --- | --- | --- | --- |
| `tauri-plugin-blec` | 0.20.0 | MIT OR Apache-2.0 | Windows, macOS, Linux par `btleplug` ; Android par extension native ; iOS (CoreBluetooth) |
| `btleplug` | 0.13.6 | MIT, Apache-2.0 ou BSD-3-Clause | bureau ; mobile expérimental |

Retenu : `tauri-plugin-blec`, seul à couvrir bureau et mobile ; il fournit aussi un faux appareil
`btleplug` pour les tests. À reconfirmer (version, iOS) au moment de coder. Dans le navigateur, Web
Bluetooth n'existe pas partout : la version web n'offre que le mode clavier.

## Sources

- Fiche produit Leica DISTO X4 (transfert de données en simulant un clavier) :
  https://cdn.shopify.com/s/files/1/0832/3658/5768/files/DISTO_X4_InfoSheet.pdf, consultée le 2026-12-19.
- `tauri-plugin-blec` : https://crates.io/crates/tauri-plugin-blec et
  https://github.com/MnlPhlp/tauri-plugin-blec, consultés le 2026-12-19.
- `btleplug` : https://crates.io/crates/btleplug, consulté le 2026-12-19.
- Spécification Bluetooth HID over GATT (HOGP), Bluetooth SIG : https://www.bluetooth.com/specifications/specs/
