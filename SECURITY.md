# Sécurité de PlanCraft

## Signaler une vulnérabilité

**Ne publiez pas de ticket public pour une faille de sécurité.**

Utilisez le signalement privé de GitHub : onglet **Security** du dépôt, puis
**Report a vulnerability** (https://github.com/Association-P-tite-Tete/plancraft/security/advisories/new).
Seuls les responsables du projet voient votre message.

Indiquez si possible : la version ou le commit, le système, les étapes pour reproduire, l'impact
supposé et, s'il existe, un fichier de projet minimal qui déclenche le problème (sans données
personnelles).

## Délais de réponse

PlanCraft est maintenu par une association loi 1901, avec des bénévoles. Nous nous engageons à :

| Étape | Délai |
| --- | --- |
| Accusé de réception | 7 jours |
| Première évaluation (confirmée ou non, gravité) | 30 jours |
| Correctif ou mesure de contournement pour une faille grave | 90 jours au plus, avec vous |

Nous publions un avis de sécurité GitHub (avec identifiant CVE si nécessaire) quand le correctif
est disponible, et nous vous créditons si vous le souhaitez.

## Versions suivies

| Version | Correctifs de sécurité |
| --- | --- |
| Dernière version publiée | oui |
| Branche `main` | oui |
| Versions précédentes | non (avant la version 1.0) |

Après la version 1.0, la version majeure précédente recevra les correctifs de sécurité pendant
6 mois après la sortie de la suivante.

## Vérifier un fichier téléchargé

Chaque version GitHub contient, pour chaque fichier publié :

- `*.sigstore.json` : signature sigstore sans clé, liée au workflow `release.yml` de ce dépôt ;
- une attestation de provenance (SLSA) enregistrée par GitHub ;
- `*.cdx.json` : la nomenclature logicielle (SBOM CycloneDX) de chaque crate, et
  `plancraft-desktop-<version>.cdx.json` pour l'application de bureau (dépendances Rust et npm) ;
- `SHA256SUMS` : les sommes de contrôle de tous les fichiers.

Fichiers publiés (S25.7) : archives de la CLI, installateurs de l'application de bureau (Windows
`.msi` et `-setup.exe`, macOS `.dmg` universel, Linux `.deb` et `.AppImage`) et archive de
l'application navigateur (`plancraft-web-<version>.tar.gz`, fichiers statiques à servir tels quels).

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

Avec [cosign](https://docs.sigstore.dev/cosign/system_config/installation/) :

```sh
cosign verify-blob --bundle plancraft-cli-v0.1.0-x86_64-unknown-linux-gnu.tar.gz.sigstore.json \
  --certificate-identity-regexp '^https://github.com/Association-P-tite-Tete/plancraft/\.github/workflows/release\.yml@' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  plancraft-cli-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
```

Avec la [CLI GitHub](https://cli.github.com/) (provenance) :

```sh
gh attestation verify plancraft-cli-v0.1.0-x86_64-unknown-linux-gnu.tar.gz \
  --repo Association-P-tite-Tete/plancraft
```

Les installateurs Windows et macOS sont en plus signés par les mécanismes des systèmes
(Authenticode ; signature Apple et notarisation) quand les certificats sont disponibles. Sinon, ils
sont publiés non signés et les notes de la version le disent : Windows SmartScreen ou macOS
Gatekeeper avertissent alors à l'ouverture, et l'intégrité se vérifie par sigstore comme ci-dessus.
Sur macOS, après un premier essai d'ouverture, l'application s'autorise dans Réglages Système,
Confidentialité et sécurité, bouton « Ouvrir quand même », affiché pendant environ une heure.

## Mises à jour de l'application

L'application de bureau lit au démarrage `latest.json`, publié avec chaque version, et n'installe un
paquet qu'après un clic et si sa signature correspond à la clé publique qu'elle contient
(`plugins.updater.pubkey` de `apps/desktop/tauri.conf.json`). La signature porte aussi le numéro de
version : un ancien paquet ne peut pas être présenté comme une nouveauté. `latest.json` lui-même a une
signature sigstore, comme les autres fichiers. Qui contrôle les versions publiées sans avoir la clé peut
cacher une mise à jour, pas en faire installer une fausse.

La requête ne contient que la version, le système et l'architecture ; GitHub voit l'adresse IP, comme
pour tout téléchargement. La préférence `updates.check` coupe toute requête.

### Clé de signature (mainteneur)

La clé privée n'est jamais dans le dépôt. À faire une seule fois, sur un ordinateur de confiance :

1. Fabriquer la paire : `npx @tauri-apps/cli@2 signer generate -w plancraft-maj.key`.
   `plancraft-maj.key` est la clé privée, `plancraft-maj.key.pub` la clé publique.
2. Garder deux copies de la clé privée, et de son mot de passe si elle en a un, hors de GitHub :
   gestionnaire de mots de passe de l'association et support hors ligne.
3. Mettre la clé privée dans le secret GitHub `TAURI_SIGNING_PRIVATE_KEY` (et le mot de passe dans
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
4. Mettre la clé publique dans `plugins.updater.pubkey`, par une PR.

**Clé perdue** : plus aucune mise à jour ne peut atteindre les applications installées, et un secret
GitHub ne se relit pas. Il faut une nouvelle paire, et chaque utilisateur réinstalle une version à la
main. **Clé divulguée** : retirer le secret, publier une version avec une nouvelle clé publique et
demander la réinstallation à la main.

Sans le secret ou sans la clé publique, `release.yml` publie sans `latest.json`, avec un avertissement,
et l'application n'annonce rien. Sur une PR, il signe avec une clé d'essai fabriquée pendant
l'exécution, jamais avec le secret.

## Dépendances

La CI refuse une dépendance à vulnérabilité connue (base RustSec) ou de licence incompatible avec
MIT OR Apache-2.0 (`deny.toml`, workflows `securite.yml` et `pr-checks.yml`). Une exception est
écrite dans `deny.toml` avec sa raison et une date de revue.

## Fuzzing des lecteurs de fichiers

Chaque lecteur de fichier reçu de l'extérieur (archive `.plancraft`, `project.json`, DXF, glTF,
OBJ, calque PDF ou image, bloc `.plancraft-block`) a une cible de fuzzing dans `fuzz/`
(`cargo +nightly fuzz run <cible>`). Le workflow `fuzz.yml` lance chaque cible 10 minutes chaque
nuit (03 h 00 UTC) et 60 secondes sur une PR qui touche un lecteur.

Un plantage trouvé la nuit ouvre un avis de sécurité privé brouillon, avec l'entrée minimisée,
grâce au secret `FUZZ_ADVISORY_TOKEN` (jeton à grain fin limité à ce dépôt, permission
« Repository security advisories : write »). Sans ce secret, le job échoue en ne donnant que la
cible et l'empreinte de l'entrée : un responsable rejoue alors le fuzzing en local. Le journal
public ne montre jamais l'entrée. Une fois corrigée, l'entrée entre dans `tests/fuzz-regressions/`
et `cargo test` la relit.

Les lecteurs refusent avant d'allouer une archive de plus de 1 Gio décompressé et un DXF qui
dépasse 10 millions de points ou 5 millions d'entités une fois ses blocs développés.

## Règlement européen sur la cyber-résilience

Évaluation : [docs/security/cra.md](docs/security/cra.md).
