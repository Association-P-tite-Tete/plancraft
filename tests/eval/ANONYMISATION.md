# Liste de contrôle d'anonymisation d'un cas réel (S13.5)

À joindre, cochée, à toute PR qui ajoute ou modifie des fichiers de `tests/eval/maison-reelle/`
(REQ-13). Elle est remplie par le propriétaire des plans, jamais par un agent. Dans ce fichier, les
cases restent vides : c'est le modèle à copier dans la PR.

## Avant de commencer

Les sources restent dans l'espace privé de leur propriétaire. Le dépôt est public et garde
l'historique : un fichier retiré après coup reste lisible. Rien n'est importé avant que le
propriétaire déclare les plans finis et conformes, et le demande.

```
pip install pypdf pillow
python3 scripts/anonymize_case.py <dossier privé> --out <dossier de relecture>
```

Le script retire les métadonnées, ramène les coordonnées à une origine locale, remplace les textes
libres et les noms de fichiers par des noms génériques, et refuse tout champ qu'il ne connaît pas.
Il ne lit pas ce qui est dessiné : une adresse écrite dans une image ou tracée en courbes lui échappe.
Seule la relecture ci-dessous la trouve.

## À copier dans la PR

- [ ] Les plans sont finis et conformes, et je demande leur ajout au dépôt public.
- [ ] Chaque fichier ajouté sort de `scripts/anonymize_case.py` ; aucune source n'a été copiée telle quelle.
- [ ] J'ai ouvert chaque fichier produit et je l'ai regardé en entier, cartouches et marges compris.
- [ ] Aucune adresse : rue, commune, code postal, lieu-dit, nom de résidence.
- [ ] Aucun nom : propriétaire, occupant, voisin, architecte, géomètre, artisan, entreprise.
- [ ] Aucune référence cadastrale, ni numéro de permis, de lot, de dossier ou de devis.
- [ ] Aucune coordonnée géographique, ni plan de situation ou de masse qui permet de retrouver le bien.
- [ ] Aucune photo du bien, de sa façade, de ses occupants ou de ses alentours.
- [ ] Aucun téléphone, courriel, signature, tampon, logo ou code QR.
- [ ] Les noms de fichiers et de pièces sont génériques.
- [ ] Le cahier des charges et le scénario, écrits à la main, respectent les points ci-dessus.
- [ ] Les cotes n'ont pas changé : j'en ai comparé trois par niveau avec mes plans.
