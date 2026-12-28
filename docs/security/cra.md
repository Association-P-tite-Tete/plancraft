# Règlement européen sur la cyber-résilience (CRA) : applicabilité à PlanCraft

> Évaluation préliminaire rédigée le 2026-12-07 pour la story S00.6 (REQ-08). Ce n'est pas un avis
> juridique : à valider par l'association, et à revoir à chaque changement de modèle de
> distribution ou de financement.

## Le texte

- Règlement (UE) 2024/2847 du 23 octobre 2024, « Cyber Resilience Act » :
  https://eur-lex.europa.eu/eli/reg/2024/2847/oj
- Page de la Commission sur le logiciel libre et le CRA :
  https://digital-strategy.ec.europa.eu/en/policies/cra-open-source
- Calendrier : entrée en vigueur le 10 décembre 2024 ; obligations de signalement des
  vulnérabilités activement exploitées à partir du 11 septembre 2026 ; application complète le
  11 décembre 2027.

## Les trois situations possibles

| Situation | Condition | Obligations |
| --- | --- | --- |
| Hors champ | Logiciel libre non mis à disposition dans le cadre d'une activité commerciale (non monétisé par celui qui le publie) | aucune |
| Fabricant | Logiciel « mis sur le marché » : vendu, monétisé, ou fourni contre des données personnelles utilisées à d'autres fins que la sécurité | toutes les exigences essentielles, marquage CE, signalement en 24 h |
| Intendant de logiciel libre (*open-source software steward*, art. 3 point 14, art. 24) | Personne morale qui soutient durablement un logiciel libre destiné à un usage commercial, sans le mettre elle-même sur le marché | politique de cybersécurité, coopération avec les autorités, signalement des vulnérabilités exploitées ; pas d'amende administrative (art. 64, paragraphe 10) |

## Situation de PlanCraft (au 2026-12-07)

- Publié gratuitement sous MIT OR Apache-2.0 par une association loi 1901, sans vente, sans
  abonnement, sans publicité, sans collecte de données personnelles à des fins commerciales.
- Financé par des dons (campagne en cours) qui couvrent des coûts (normes, signature de code), sans
  but lucratif.
- Destiné aussi à des professionnels (artisans, marchands de biens, architectes) : un usage
  commercial par des tiers est raisonnablement prévisible.

**Conclusion provisoire** : PlanCraft n'est pas « mis sur le marché » par l'association, qui
n'en est donc pas fabricant au sens du CRA. Comme une utilisation commerciale par des tiers est
prévisible et que l'association soutient durablement son développement, elle pourrait être
qualifiée d'**intendant de logiciel libre** à partir du 11 décembre 2027.

## Ce que le projet fait déjà (compatible avec le rôle d'intendant)

- Politique de signalement et de traitement des vulnérabilités : `SECURITY.md`, signalement privé
  GitHub.
- SBOM CycloneDX, signatures sigstore et attestation de provenance à chaque version (`release.yml`).
- Mises à jour signées de l'application de bureau, installées avec l'accord de l'utilisateur (S25.8).
- Contrôle des vulnérabilités et des licences des dépendances en CI (`deny.toml`, `securite.yml`).

## Points à faire vérifier

- Question ouverte : les dons reçus pour financer des coûts du projet restent-ils compatibles avec
  l'absence d'activité commerciale ? Le sens des considérants sur les dons et les organismes sans
  but lucratif est à relire dans le texte officiel, puis dans les lignes directrices de la
  Commission sur le logiciel libre.
- Si l'association propose un jour un service payant (hébergement, support, version payante),
  elle deviendrait fabricant pour ce produit : réévaluer avant.
- Avant le 11 décembre 2027 : désigner qui reçoit et traite les signalements, et décrire la
  procédure de notification au CSIRT désigné (en France, l'ANSSI / CERT-FR) si le statut
  d'intendant est retenu.
