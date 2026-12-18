# Décalquer un plan existant (PDF, scan, photo)

Procédure recommandée pour recréer les murs et les ouvertures d'un plan existant dans PlanCraft.
PlanCraft mesure ; c'est toi, l'agent, qui décides de ce que tu traces. Les cotes écrites sur le
plan priment toujours sur ce que l'image laisse mesurer.

## 1. Poser le fond

1. Ouvre ou crée le projet (`project.open`, `project.new`) et choisis le niveau (`level.list`).
2. Importe le plan : `underlay.import` avec `path` (PDF, PNG, JPEG, TIFF, WebP) et `page` pour un
   PDF de plusieurs pages. Pour un PDF vectoriel (exporté d'un logiciel de dessin), ajoute
   `"lines": true` : ses traits deviennent exacts et accrochables. Un DXF s'importe avec
   `import.dxf` : il est déjà à l'échelle.
3. Regarde le plan : `view.render` montre le niveau avec son fond ; repère l'échelle graphique,
   les cotes et le nord.

## 2. Lire les cotes

- PDF vectoriel : `underlay.read_dimensions` rend chaque texte de cote, sa valeur en mm
  (« 4,25 » = 4 250) et sa position, en pixels de l'image (`position_px`) et dans le projet. Un
  entier sans unité (« 425 ») reste sans valeur : selon le plan, ce sont des centimètres ou des
  millimètres ; tranche avec l'échelle.
- Scan ou photo : lis les cotes sur l'image toi-même. Note pour chacune la valeur et les deux
  traits d'attache qu'elle mesure.

## 3. Caler le fond

`underlay.calibrate` : deux points de l'image (`p1_px`, `p2_px`, en pixels) et leur distance
réelle (`distance_mm`), de préférence la plus longue cote du plan. Donne `angle_deg` (souvent 0
ou 90) pour redresser un scan penché, et `anchor` pour poser un angle du bâtiment à l'origine
(`{"px": [u, v], "at": [0, 0]}`). Tant que le fond n'est pas calé, la détection refuse
(`underlay_not_calibrated`).

Contrôle le calage avec une deuxième cote : si l'écart dépasse 1 %, recale.

## 4. Détecter les traits

`underlay.detect_lines` avec `angle_snap_deg: 90` (ou 45 pour un plan à pans coupés) rend :

- `segments` : les traits rectilignes en mm du projet (`stroke` = axe d'un trait dessiné,
  `edge` = bord d'une zone pleine), avec une confiance ;
- `wall_candidates` : les murs probables (deux traits parallèles proches), avec leur axe, leur
  épaisseur et une confiance. Les axes voisins sont déjà joints aux angles.

Sur un scan ou une photo, la détection est une aide bruitée : écarte les candidats peu sûrs, les
cotes et le mobilier, et complète à la main ce qui manque.

## 5. Tracer

1. Murs : `wall.create` avec les points d'axe (`points`) et l'épaisseur (`thickness`) ; enchaîne
   le périmètre en une seule polyligne (`closed: true`), puis les murs intérieurs. Arrondis les
   épaisseurs aux valeurs usuelles (200, 100, 70 mm…) et ajuste les longueurs pour respecter les
   cotes, pas l'image.
2. Ouvertures : une interruption des faces d'un mur est une baie. `door.place` ou `window.place`
   avec `offset` (distance depuis le départ du mur jusqu'au tableau) et `width` lus sur les cotes.
   Hauteurs : celles du plan si elles sont écrites, sinon les valeurs usuelles (porte 2 150,
   fenêtre 1 250) en le disant à l'utilisateur.
3. Pour un gros décalque, prépare la suite de commandes avec `proposal.create`, montre-la
   (`proposal.preview`) et applique-la après l'accord de l'utilisateur.

## 6. Vérifier

- Compare chaque cote du plan au modèle (`wall.list`, `dimension.temporary`) : l'écart doit rester
  sous 2 cm.
- Si un relevé de référence existe, `model.compare` avec son chemin (`reference_path`) rend l'écart
  de chaque mur et ouverture appariés et les éléments sans correspondant.
- Atténue ou masque le fond (`underlay.update` : `opacity`, `visible`), puis enregistre
  (`project.save`).

Signale à l'utilisateur ce qui reste incertain (cote illisible, mur supposé, hauteur par défaut)
plutôt que de l'inventer.
