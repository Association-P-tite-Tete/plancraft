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

## Mises à jour de l'application

L'application de bureau vérifie au démarrage s'il existe une version plus récente (désactivable dans
Préférences > Mises à jour). La requête vise l'adresse fixe
`https://github.com/Association-P-tite-Tete/plancraft/releases/latest/download/latest.json` et
n'envoie que la version, le système et l'architecture. Une mise à jour ne s'installe qu'après un
clic, et seulement si la signature minisign du paquet correspond à la clé publique intégrée à
l'application ; sinon rien n'est installé.

Clé de mise à jour (une paire minisign propre au projet, distincte des signatures sigstore) :

1. La générer hors du dépôt : `npx @tauri-apps/cli signer generate -w plancraft-updates.key`
   (avec un mot de passe).
2. Secrets du dépôt : `TAURI_SIGNING_PRIVATE_KEY` (contenu de `plancraft-updates.key`) et
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` ; variable du dépôt : `TAURI_UPDATER_PUBKEY` (contenu de
   `plancraft-updates.key.pub`).
3. Garder deux copies chiffrées hors ligne de la clé privée et de son mot de passe (par exemple
   dans deux gestionnaires de mots de passe de deux membres du bureau). **Perdre cette clé empêche
   toute mise à jour automatique** : les utilisateurs devraient réinstaller à la main une version
   portant une nouvelle clé.
4. Ne jamais mettre la clé privée dans le dépôt (il est public). La clé de test de
   `crates/plancraft-desktop/tests/fixtures/update/` ne sert qu'aux tests.

Sans ces secrets, une version publiée n'a pas de `latest.json` et l'application n'annonce rien.

## Dépendances

La CI refuse une dépendance à vulnérabilité connue (base RustSec) ou de licence incompatible avec
MIT OR Apache-2.0 (`deny.toml`, workflows `securite.yml` et `pr-checks.yml`). Une exception est
écrite dans `deny.toml` avec sa raison et une date de revue.

## Règlement européen sur la cyber-résilience

Évaluation : [docs/security/cra.md](docs/security/cra.md).
