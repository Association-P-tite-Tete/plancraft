# Catalogue des commandes

<!-- Fichier généré par `plancraft-cli docs commands` : ne pas modifier à la main. -->

Toutes les fonctions de PlanCraft sont des commandes du registre (`crates/plancraft-commands`),
appelées de la même façon par l'interface, la CLI et le serveur MCP (INV-1, INV-2).
En ligne de commande : [`docs/guides/cli.md`](guides/cli.md). Par un assistant IA (MCP) : [`docs/guides/mcp.md`](guides/mcp.md).

Ce fichier est **généré** depuis le registre par `plancraft-cli docs commands` (S02.5) et vérifié
en CI : ne pas le modifier à la main. Les textes d'introduction et les remarques viennent de
[`docs/commands-notes.md`](commands-notes.md) ; résumés, champs, sorties, erreurs et exemples
viennent du registre. Schéma JSON de chaque commande : [`docs/commands/`](commands/).

## Conventions

- Nom : `domaine.verbe` en minuscules ASCII (`wall.create`, `room.label.update`) ; les segments après le domaine peuvent commencer par un chiffre (`view.3d.set_camera`).
- Nature : `read` (lecture seule), `write` (modifie un projet, rend son inverse pour l'annulation)
  ou `session` (agit sur l'espace de travail : créer, ouvrir, fermer, enregistrer ; hors historique).
  Une commande `write` ou `session` qui échoue laisse tout dans l'état d'avant l'appel.
- Entrée et sortie : objets JSON décrits par JSON Schema 2020-12 ; l'entrée est validée avant
  l'appel.
- Erreur : `{code, message_key, params, path}` ; `path` est un pointeur JSON (RFC 6901) vers le
  champ fautif, vide sinon ; `message_key` se traduit (français par défaut).
- Erreurs possibles pour toute commande : `command_not_found`, `invalid_input`.
- Validation par l'utilisateur (S02.7) : une commande peut déclarer des points de validation
  (`confirms` dans `command.describe`). Sans réponse, elle s'arrête sur l'erreur `input_required`
  (question, choix, choix par défaut, aperçu) sans rien modifier, puis elle est relancée depuis
  le début avec la réponse ; un refus rend `confirmation_declined`. En MCP, la demande devient un
  résultat `input_required` (élicitation et `requestState` signé) et l'argument `confirm: "auto"`
  applique le choix par défaut ; en CLI, `run` pose la question sur le terminal (`--confirm auto`
  pour les scripts). Annuler, rétablir et rejouer ne redemandent jamais.
- Historique : chaque commande `write` réussie est enregistrée dans l'historique du document
  visé par son champ `doc`, avec son origine (`ui`, `cli`, `mcp`). Une commande qui génère des
  identifiants les ajoute à l'entrée enregistrée pour que le rejeu les réutilise. Annuler, rétablir,
  rejouer et `command.sequence` ne lancent que des commandes `write` (`step_not_allowed`) et ne
  touchent qu'au projet (`outside_project`). L'essai d'une proposition peut lire un fichier de
  l'hôte et la bibliothèque de l'utilisateur, sans rien y écrire.
- Exemples : exécutés en CI sur un espace de travail neuf, avec une horloge et un aléa fixes ;
  une entrée qui vise `doc-1` trouve ouvert un projet neuf « Maison » (`maison.plancraft` dans
  l'appel CLI), avec l'image, le mur, l'équipement, la toiture ou la fenêtre de toit que
  l'exemple vise. Les identifiants affichés sont donc fixes, ceux d'un vrai appel diffèrent.

## Domaines

| Domaine | Commandes |
| --- | --- |
| Annotation (`annotation.*`) | [`annotation.delete`](#annotationdelete), [`annotation.leader`](#annotationleader), [`annotation.list`](#annotationlist), [`annotation.restore`](#annotationrestore), [`annotation.text`](#annotationtext), [`annotation.update`](#annotationupdate) |
| Application (`app.*`) | [`app.language.get`](#applanguageget), [`app.language.set`](#applanguageset) |
| Archives (`archive.*`) | [`archive.list`](#archivelist), [`archive.restore`](#archiverestore) |
| Ressources (`asset.*`) | [`asset.add`](#assetadd), [`asset.remove`](#assetremove), [`asset.thumbnail`](#assetthumbnail) |
| Assistant intégré (`assistant.*`) | [`assistant.ask`](#assistantask), [`assistant.configure`](#assistantconfigure) |
| Sauvegarde automatique (`autosave.*`) | [`autosave.configure`](#autosaveconfigure), [`autosave.tick`](#autosavetick) |
| Bcf (`bcf.*`) | [`bcf.export`](#bcfexport), [`bcf.import`](#bcfimport) |
| Bibliothèque de l'utilisateur (`block.*`) | [`block.delete`](#blockdelete), [`block.export`](#blockexport), [`block.import`](#blockimport), [`block.list`](#blocklist), [`block.place`](#blockplace), [`block.save`](#blocksave) |
| Coffrages (`boxing.*`) | [`boxing.create`](#boxingcreate), [`boxing.delete`](#boxingdelete), [`boxing.list`](#boxinglist), [`boxing.restore`](#boxingrestore), [`boxing.update`](#boxingupdate) |
| Cadastre (`cadastre.*`) | [`cadastre.search`](#cadastresearch) |
| Surface privative (loi Carrez) (`carrez.*`) | [`carrez.certificate`](#carrezcertificate), [`carrez.report`](#carrezreport) |
| Plafonds (`ceiling.*`) | [`ceiling.below`](#ceilingbelow), [`ceiling.check`](#ceilingcheck), [`ceiling.height_at`](#ceilingheight_at), [`ceiling.set`](#ceilingset) |
| Contrôles réunis (`checks.*`) | [`checks.run`](#checksrun) |
| Registre (`command.*`) | [`command.audit`](#commandaudit), [`command.describe`](#commanddescribe), [`command.list`](#commandlist), [`command.sequence`](#commandsequence) |
| Rapports d'incident (`crash.*`) | [`crash.report`](#crashreport) |
| Décence et habitabilité (`decency.*`) | [`decency.check`](#decencycheck) |
| Désordres de visite (`defect.*`) | [`defect.add`](#defectadd), [`defect.delete`](#defectdelete), [`defect.list`](#defectlist), [`defect.restore`](#defectrestore), [`defect.update`](#defectupdate) |
| Description (`description.*`) | [`description.edit`](#descriptionedit), [`description.export`](#descriptionexport), [`description.generate`](#descriptiongenerate), [`description.restore`](#descriptionrestore) |
| Diagnostic (`diagnostic.*`) | [`diagnostic.add`](#diagnosticadd), [`diagnostic.delete`](#diagnosticdelete), [`diagnostic.list`](#diagnosticlist), [`diagnostic.restore`](#diagnosticrestore), [`diagnostic.update`](#diagnosticupdate) |
| Cotes (`dimension.*`) | [`dimension.anchor_at`](#dimensionanchor_at), [`dimension.auto`](#dimensionauto), [`dimension.auto_style`](#dimensionauto_style), [`dimension.create`](#dimensioncreate), [`dimension.delete`](#dimensiondelete), [`dimension.list`](#dimensionlist), [`dimension.restore`](#dimensionrestore), [`dimension.temporary`](#dimensiontemporary), [`dimension.update`](#dimensionupdate) |
| Portes (`door.*`) | [`door.place`](#doorplace) |
| Lucarnes (`dormer.*`) | [`dormer.create`](#dormercreate), [`dormer.delete`](#dormerdelete), [`dormer.update`](#dormerupdate) |
| Dossier acquéreur (`dossier.*`) | [`dossier.generate`](#dossiergenerate) |
| Faux plafonds (`dropceiling.*`) | [`dropceiling.create`](#dropceilingcreate), [`dropceiling.delete`](#dropceilingdelete), [`dropceiling.list`](#dropceilinglist), [`dropceiling.restore`](#dropceilingrestore), [`dropceiling.update`](#dropceilingupdate) |
| Copier, coller, symétrie, réseau (`edit.*`) | [`edit.array`](#editarray), [`edit.clipboard`](#editclipboard), [`edit.copy`](#editcopy), [`edit.delete`](#editdelete), [`edit.duplicate`](#editduplicate), [`edit.mirror`](#editmirror), [`edit.move`](#editmove), [`edit.paste`](#editpaste), [`edit.restore`](#editrestore), [`edit.rotate`](#editrotate) |
| Électricité (`elec.*`) | [`elec.autoplace`](#elecautoplace), [`elec.bom`](#elecbom), [`elec.check`](#eleccheck), [`elec.circuit.assign`](#eleccircuitassign), [`elec.circuit.create`](#eleccircuitcreate), [`elec.circuit.delete`](#eleccircuitdelete), [`elec.circuit.list`](#eleccircuitlist), [`elec.circuit.unassign`](#eleccircuitunassign), [`elec.circuit.update`](#eleccircuitupdate), [`elec.delete`](#elecdelete), [`elec.link`](#eleclink), [`elec.link_restore`](#eleclink_restore), [`elec.list`](#eleclist), [`elec.panel.add_device`](#elecpaneladd_device), [`elec.panel.create`](#elecpanelcreate), [`elec.panel.delete`](#elecpaneldelete), [`elec.panel.diagram`](#elecpaneldiagram), [`elec.panel.list`](#elecpanellist), [`elec.panel.remove_device`](#elecpanelremove_device), [`elec.panel.restore`](#elecpanelrestore), [`elec.panel.update`](#elecpanelupdate), [`elec.place`](#elecplace), [`elec.restore`](#elecrestore), [`elec.route.list`](#elecroutelist), [`elec.unlink`](#elecunlink), [`elec.update`](#elecupdate) |
| Élévations (`elevation.*`) | [`elevation.create`](#elevationcreate), [`elevation.delete`](#elevationdelete), [`elevation.drawing`](#elevationdrawing), [`elevation.list`](#elevationlist), [`elevation.restore`](#elevationrestore), [`elevation.update`](#elevationupdate) |
| Estimate (`estimate.*`) | [`estimate.build`](#estimatebuild), [`estimate.export`](#estimateexport) |
| Exports (`export.*`) | [`export.anonymize_preview`](#exportanonymize_preview), [`export.dxf`](#exportdxf), [`export.gltf`](#exportgltf), [`export.ifc`](#exportifc), [`export.obj`](#exportobj), [`export.pdf`](#exportpdf), [`export.print3d`](#exportprint3d), [`export.usdz`](#exportusdz) |
| Fichiers (`file.*`) | [`file.open_any`](#fileopen_any) |
| Calepinage des sols (`floor.*`) | [`floor.layout.clear`](#floorlayoutclear), [`floor.layout.report`](#floorlayoutreport), [`floor.layout.restore`](#floorlayoutrestore), [`floor.layout.set`](#floorlayoutset) |
| Types de planchers (`floortype.*`) | [`floortype.create`](#floortypecreate), [`floortype.delete`](#floortypedelete), [`floortype.list`](#floortypelist) |
| Charpente (`framing.*`) | [`framing.bom`](#framingbom), [`framing.delete`](#framingdelete), [`framing.generate`](#framinggenerate), [`framing.update`](#framingupdate) |
| Repères de construction (`guide.*`) | [`guide.create`](#guidecreate), [`guide.delete`](#guidedelete), [`guide.list`](#guidelist), [`guide.restore`](#guiderestore) |
| Aide (`help.*`) | [`help.context`](#helpcontext), [`help.search`](#helpsearch), [`help.topic`](#helptopic) |
| Historique (`history.*`) | [`history.begin_group`](#historybegin_group), [`history.end_group`](#historyend_group), [`history.list`](#historylist), [`history.redo`](#historyredo), [`history.replay`](#historyreplay), [`history.undo`](#historyundo) |
| Hvac (`hvac.*`) | [`hvac.delete`](#hvacdelete), [`hvac.list`](#hvaclist), [`hvac.place`](#hvacplace), [`hvac.restore`](#hvacrestore), [`hvac.update`](#hvacupdate) |
| Textes traduits (`i18n.*`) | [`i18n.catalog`](#i18ncatalog) |
| Jeu d'icônes (`icon.*`) | [`icon.list`](#iconlist) |
| Ifc (`ifc.*`) | [`ifc.validate`](#ifcvalidate) |
| Imports (`import.*`) | [`import.dxf`](#importdxf), [`import.ifc`](#importifc), [`import.ifc.restore`](#importifcrestore), [`import.model`](#importmodel), [`import.sh3d`](#importsh3d) |
| Échanges (`io.*`) | [`io.dwg.convert`](#iodwgconvert), [`io.formats.list`](#ioformatslist) |
| Issue (`issue.*`) | [`issue.create`](#issuecreate), [`issue.list`](#issuelist), [`issue.open`](#issueopen), [`issue.restore`](#issuerestore) |
| Raccourcis clavier (`keymap.*`) | [`keymap.cheatsheet`](#keymapcheatsheet), [`keymap.get`](#keymapget), [`keymap.reset`](#keymapreset), [`keymap.set`](#keymapset) |
| Cuisine (`kitchen.*`) | [`kitchen.appliance.delete`](#kitchenappliancedelete), [`kitchen.appliance.place`](#kitchenapplianceplace), [`kitchen.appliance.restore`](#kitchenappliancerestore), [`kitchen.appliance.update`](#kitchenapplianceupdate), [`kitchen.backsplash.create`](#kitchenbacksplashcreate), [`kitchen.backsplash.delete`](#kitchenbacksplashdelete), [`kitchen.cabinet.delete`](#kitchencabinetdelete), [`kitchen.cabinet.place`](#kitchencabinetplace), [`kitchen.cabinet.update`](#kitchencabinetupdate), [`kitchen.check`](#kitchencheck), [`kitchen.cutout.add`](#kitchencutoutadd), [`kitchen.cutout.delete`](#kitchencutoutdelete), [`kitchen.elevations`](#kitchenelevations), [`kitchen.list`](#kitchenlist), [`kitchen.restore`](#kitchenrestore), [`kitchen.run.create`](#kitchenruncreate), [`kitchen.services.sync`](#kitchenservicessync), [`kitchen.worktop.create`](#kitchenworktopcreate), [`kitchen.worktop.delete`](#kitchenworktopdelete), [`kitchen.worktop.restore`](#kitchenworktoprestore), [`kitchen.worktop.update`](#kitchenworktopupdate) |
| Calques (`layer.*`) | [`layer.create`](#layercreate), [`layer.delete`](#layerdelete), [`layer.list`](#layerlist), [`layer.restore`](#layerrestore), [`layer.update`](#layerupdate) |
| Legend (`legend.*`) | [`legend.create`](#legendcreate) |
| Niveaux (`level.*`) | [`level.create`](#levelcreate), [`level.delete`](#leveldelete), [`level.list`](#levellist), [`level.update`](#levelupdate) |
| Repères d'altitude (`level_mark.*`) | [`level_mark.create`](#level_markcreate) |
| Bibliothèque d'objets (`library.*`) | [`library.imported.delete`](#libraryimporteddelete), [`library.list`](#librarylist), [`library.place`](#libraryplace), [`library.search`](#librarysearch), [`library.thumbnail`](#librarythumbnail) |
| Doublages (`lining.*`) | [`lining.check`](#liningcheck), [`lining.create`](#liningcreate), [`lining.delete`](#liningdelete), [`lining.list`](#lininglist), [`lining.refit`](#liningrefit) |
| Formats régionaux (`locale.*`) | [`locale.format`](#localeformat), [`locale.parse`](#localeparse) |
| Lots (`lot.*`) | [`lot.assign_rooms`](#lotassign_rooms), [`lot.create`](#lotcreate), [`lot.delete`](#lotdelete), [`lot.report`](#lotreport), [`lot.restore`](#lotrestore), [`lot.update`](#lotupdate) |
| Material (`material.*`) | [`material.apply`](#materialapply), [`material.areas`](#materialareas), [`material.create`](#materialcreate), [`material.list`](#materiallist), [`material.pick`](#materialpick), [`material.restore`](#materialrestore), [`material.set_thermal`](#materialset_thermal), [`material.texture.set`](#materialtextureset) |
| Modes simple et avancé (`mode.*`) | [`mode.get`](#modeget), [`mode.set`](#modeset) |
| Modèle (`model.*`) | [`model.compare`](#modelcompare) |
| Niches (`niche.*`) | [`niche.delete`](#nichedelete), [`niche.list`](#nichelist), [`niche.place`](#nicheplace), [`niche.restore`](#nicherestore), [`niche.update`](#nicheupdate) |
| Objets (`object.*`) | [`object.delete`](#objectdelete), [`object.get`](#objectget), [`object.move`](#objectmove), [`object.replace_all`](#objectreplace_all), [`object.resize`](#objectresize), [`object.restore`](#objectrestore), [`object.rotate`](#objectrotate), [`object.set_layer`](#objectset_layer), [`object.update`](#objectupdate) |
| Ouvertures (`opening.*`) | [`opening.delete`](#openingdelete), [`opening.free.place`](#openingfreeplace), [`opening.handles`](#openinghandles), [`opening.list`](#openinglist), [`opening.restore`](#openingrestore), [`opening.set_air_transfer`](#openingset_air_transfer), [`opening.set_thermal`](#openingset_thermal), [`opening.update`](#openingupdate) |
| Cloisons (`partition.*`) | [`partition.create`](#partitioncreate) |
| Phases des objets (`phase.*`) | [`phase.demolish`](#phasedemolish), [`phase.list`](#phaselist), [`phase.replace`](#phasereplace), [`phase.restore`](#phaserestore), [`phase.rollback`](#phaserollback), [`phase.set`](#phaseset), [`phase.style`](#phasestyle), [`phase.view`](#phaseview) |
| Surfaces d'urbanisme (`planning_area.*`) | [`planning_area.report`](#planning_areareport) |
| Plomberie (`plumb.*`) | [`plumb.bom`](#plumbbom), [`plumb.check`](#plumbcheck), [`plumb.fixture.delete`](#plumbfixturedelete), [`plumb.fixture.list`](#plumbfixturelist), [`plumb.fixture.place`](#plumbfixtureplace), [`plumb.fixture.update`](#plumbfixtureupdate), [`plumb.pipe.create`](#plumbpipecreate), [`plumb.pipe.delete`](#plumbpipedelete), [`plumb.pipe.list`](#plumbpipelist), [`plumb.pipe.restore`](#plumbpiperestore), [`plumb.pipe.update`](#plumbpipeupdate) |
| Préférences de l'application (`prefs.*`) | [`prefs.get`](#prefsget), [`prefs.reset`](#prefsreset), [`prefs.schema`](#prefsschema), [`prefs.set`](#prefsset) |
| Pricebook (`pricebook.*`) | [`pricebook.freeze`](#pricebookfreeze), [`pricebook.import`](#pricebookimport), [`pricebook.list`](#pricebooklist), [`pricebook.restore`](#pricebookrestore), [`pricebook.set`](#pricebookset) |
| Projet (`project.*`) | [`project.close`](#projectclose), [`project.describe`](#projectdescribe), [`project.describe_schema`](#projectdescribe_schema), [`project.get_locale`](#projectget_locale), [`project.new`](#projectnew), [`project.open`](#projectopen), [`project.regulatory.get`](#projectregulatoryget), [`project.regulatory.set`](#projectregulatoryset), [`project.restore_locale`](#projectrestore_locale), [`project.save`](#projectsave), [`project.set_info`](#projectset_info), [`project.set_locale`](#projectset_locale), [`project.tree`](#projecttree) |
| Propositions (`proposal.*`) | [`proposal.apply`](#proposalapply), [`proposal.create`](#proposalcreate), [`proposal.discard`](#proposaldiscard), [`proposal.preview`](#proposalpreview) |
| Garde-corps (`railing.*`) | [`railing.check`](#railingcheck), [`railing.create`](#railingcreate), [`railing.delete`](#railingdelete), [`railing.list`](#railinglist), [`railing.restore`](#railingrestore), [`railing.update`](#railingupdate) |
| Projets récents (`recent.*`) | [`recent.forget`](#recentforget), [`recent.list`](#recentlist) |
| Reprise après plantage (`recovery.*`) | [`recovery.discard`](#recoverydiscard), [`recovery.list`](#recoverylist), [`recovery.open`](#recoveryopen) |
| Rendus haute définition (`render.*`) | [`render.image`](#renderimage), [`render.panorama`](#renderpanorama) |
| Revision_table (`revision_table.*`) | [`revision_table.place`](#revision_tableplace) |
| Toitures (`roof.*`) | [`roof.check`](#roofcheck), [`roof.delete`](#roofdelete), [`roof.edge.set`](#roofedgeset), [`roof.generate`](#roofgenerate), [`roof.handles`](#roofhandles), [`roof.list`](#rooflist), [`roof.pick`](#roofpick), [`roof.plane.update`](#roofplaneupdate), [`roof.restore`](#roofrestore), [`roof.update`](#roofupdate) |
| Lucarnes et fenêtres de toit (`roof_opening.*`) | [`roof_opening.types`](#roof_openingtypes) |
| Fenêtres de toit (`roof_window.*`) | [`roof_window.delete`](#roof_windowdelete), [`roof_window.place`](#roof_windowplace), [`roof_window.update`](#roof_windowupdate) |
| Pièces (`room.*`) | [`room.detect`](#roomdetect), [`room.list`](#roomlist), [`room.restore`](#roomrestore), [`room.set_heated`](#roomset_heated), [`room.update`](#roomupdate) |
| Étiquettes de pièces (`room_label.*`) | [`room_label.list`](#room_labellist), [`room_label.move`](#room_labelmove), [`room_label.restore`](#room_labelrestore), [`room_label.style`](#room_labelstyle) |
| Règles (`rules.*`) | [`rules.check`](#rulescheck), [`rules.explain`](#rulesexplain), [`rules.get`](#rulesget), [`rules.list`](#ruleslist), [`rules.packs.list`](#rulespackslist), [`rules.packs.load`](#rulespacksload) |
| Projet d'exemple (`sample.*`) | [`sample.open`](#sampleopen) |
| Schedule (`schedule.*`) | [`schedule.categories`](#schedulecategories), [`schedule.compute`](#schedulecompute), [`schedule.create`](#schedulecreate), [`schedule.delete`](#scheduledelete), [`schedule.place`](#scheduleplace), [`schedule.renumber`](#schedulerenumber), [`schedule.restore`](#schedulerestore), [`schedule.unplace`](#scheduleunplace), [`schedule.update`](#scheduleupdate) |
| Coupes (`section.*`) | [`section.create`](#sectioncreate), [`section.delete`](#sectiondelete), [`section.drawing`](#sectiondrawing), [`section.list`](#sectionlist), [`section.restore`](#sectionrestore), [`section.update`](#sectionupdate) |
| Sélection partagée (`selection.*`) | [`selection.get`](#selectionget), [`selection.set`](#selectionset) |
| Tantièmes (`shares.*`) | [`shares.compute`](#sharescompute), [`shares.export`](#sharesexport) |
| Feuilles de mise en page (`sheet.*`) | [`sheet.create`](#sheetcreate), [`sheet.delete`](#sheetdelete), [`sheet.list`](#sheetlist), [`sheet.restore`](#sheetrestore), [`sheet.revision.add`](#sheetrevisionadd), [`sheet.revision.list`](#sheetrevisionlist), [`sheet.table.move`](#sheettablemove), [`sheet.update`](#sheetupdate) |
| Terrain (`site.*`) | [`site.feature.delete`](#sitefeaturedelete), [`site.feature.place`](#sitefeatureplace), [`site.get`](#siteget), [`site.parcel.import_cadastre`](#siteparcelimport_cadastre), [`site.parcel.set`](#siteparcelset), [`site.parcel.update`](#siteparcelupdate), [`site.restore`](#siterestore), [`site.set_altitude`](#siteset_altitude), [`site.set_location`](#siteset_location), [`site.set_north`](#siteset_north) |
| Plan de masse (`siteplan.*`) | [`siteplan.create`](#siteplancreate), [`siteplan.delete`](#siteplandelete), [`siteplan.setback_dims`](#siteplansetback_dims) |
| Esquisse par blocs de pièces (`sketch.*`) | [`sketch.convert`](#sketchconvert), [`sketch.create`](#sketchcreate), [`sketch.delete`](#sketchdelete), [`sketch.list`](#sketchlist), [`sketch.restore`](#sketchrestore), [`sketch.update`](#sketchupdate) |
| Planchers (`slab.*`) | [`slab.create`](#slabcreate), [`slab.delete`](#slabdelete), [`slab.list`](#slablist), [`slab.restore`](#slabrestore), [`slab.update`](#slabupdate) |
| Trémies (`slab_opening.*`) | [`slab_opening.create`](#slab_openingcreate), [`slab_opening.delete`](#slab_openingdelete), [`slab_opening.list`](#slab_openinglist), [`slab_opening.restore`](#slab_openingrestore), [`slab_opening.update`](#slab_openingupdate) |
| Accrochages (`snap.*`) | [`snap.get`](#snapget), [`snap.restore`](#snaprestore), [`snap.set`](#snapset) |
| Escaliers (`stair.*`) | [`stair.check`](#staircheck), [`stair.create`](#staircreate), [`stair.delete`](#stairdelete), [`stair.list`](#stairlist), [`stair.restore`](#stairrestore), [`stair.update`](#stairupdate) |
| Outils du métier Structure (`structure.*`) | [`structure.room_outline`](#structureroom_outline) |
| Ensoleillement (`sun.*`) | [`sun.set`](#sunset), [`sun.study`](#sunstudy) |
| Surfaces (`surface.*`) | [`surface.methods.list`](#surfacemethodslist), [`surface.report`](#surfacereport) |
| Takeoff (`takeoff.*`) | [`takeoff.compute`](#takeoffcompute), [`takeoff.export`](#takeoffexport), [`takeoff.rules`](#takeoffrules), [`takeoff.shape.create`](#takeoffshapecreate), [`takeoff.shape.delete`](#takeoffshapedelete), [`takeoff.shape.restore`](#takeoffshaperestore), [`takeoff.shape.update`](#takeoffshapeupdate) |
| Gabarits (`template.*`) | [`template.list`](#templatelist), [`template.save`](#templatesave) |
| Thème et jetons de design (`theme.*`) | [`theme.get`](#themeget), [`theme.set`](#themeset) |
| Thermal (`thermal.*`) | [`thermal.check`](#thermalcheck), [`thermal.report`](#thermalreport), [`thermal.restore`](#thermalrestore) |
| Titleblock (`titleblock.*`) | [`titleblock.apply`](#titleblockapply), [`titleblock.list`](#titleblocklist), [`titleblock.set_fields`](#titleblockset_fields) |
| Outil actif (`tool.*`) | [`tool.get`](#toolget), [`tool.set`](#toolset) |
| Visite guidée (`tour.*`) | [`tour.set`](#tourset), [`tour.status`](#tourstatus) |
| Panneaux de l'interface (`ui.*`) | [`ui.layout.get`](#uilayoutget), [`ui.layout.set`](#uilayoutset), [`ui.panels.list`](#uipanelslist), [`ui.views.close`](#uiviewsclose), [`ui.views.list`](#uiviewslist), [`ui.views.open`](#uiviewsopen), [`ui.views.split`](#uiviewssplit) |
| Calques de fond (`underlay.*`) | [`underlay.calibrate`](#underlaycalibrate), [`underlay.delete`](#underlaydelete), [`underlay.detect_lines`](#underlaydetect_lines), [`underlay.import`](#underlayimport), [`underlay.read_dimensions`](#underlayread_dimensions), [`underlay.scale`](#underlayscale), [`underlay.update`](#underlayupdate) |
| Variantes d'aménagement (`variant.*`) | [`variant.compare`](#variantcompare), [`variant.create`](#variantcreate), [`variant.delete`](#variantdelete), [`variant.list`](#variantlist), [`variant.restore`](#variantrestore), [`variant.switch`](#variantswitch) |
| Ventilation (`ventilation.*`) | [`ventilation.check`](#ventilationcheck), [`ventilation.restore`](#ventilationrestore) |
| Vue (`view.*`) | [`view.3d.get`](#view3dget), [`view.3d.mode`](#view3dmode), [`view.3d.orbit`](#view3dorbit), [`view.3d.pick`](#view3dpick), [`view.3d.set_camera`](#view3dset_camera), [`view.3d.walk`](#view3dwalk), [`view.app`](#viewapp), [`view.apply`](#viewapply), [`view.delete`](#viewdelete), [`view.export`](#viewexport), [`view.fit`](#viewfit), [`view.get`](#viewget), [`view.list`](#viewlist), [`view.pan`](#viewpan), [`view.plan.pick`](#viewplanpick), [`view.plan.set`](#viewplanset), [`view.render`](#viewrender), [`view.restore`](#viewrestore), [`view.save`](#viewsave), [`view.set_ghost_level`](#viewset_ghost_level), [`view.show_level`](#viewshow_level), [`view.update`](#viewupdate), [`view.visibility.get`](#viewvisibilityget), [`view.visibility.set`](#viewvisibilityset), [`view.zoom`](#viewzoom) |
| Fenêtres de vue (`viewport.*`) | [`viewport.add`](#viewportadd), [`viewport.delete`](#viewportdelete), [`viewport.update`](#viewportupdate) |
| Rapport de visite (`visit.*`) | [`visit.report`](#visitreport) |
| Murs (`wall.*`) | [`wall.attach_to_roof`](#wallattach_to_roof), [`wall.create`](#wallcreate), [`wall.delete`](#walldelete), [`wall.detach_from_roof`](#walldetach_from_roof), [`wall.edit_restore`](#walledit_restore), [`wall.extend`](#wallextend), [`wall.finish_zone.create`](#wallfinish_zonecreate), [`wall.finish_zone.delete`](#wallfinish_zonedelete), [`wall.finish_zone.list`](#wallfinish_zonelist), [`wall.finish_zone.restore`](#wallfinish_zonerestore), [`wall.finish_zone.update`](#wallfinish_zoneupdate), [`wall.join`](#walljoin), [`wall.list`](#walllist), [`wall.offset`](#walloffset), [`wall.restore`](#wallrestore), [`wall.roof_links.restore`](#wallroof_linksrestore), [`wall.roof_outline`](#wallroof_outline), [`wall.set_type`](#wallset_type), [`wall.split`](#wallsplit), [`wall.update`](#wallupdate) |
| Types de murs (`walltype.*`) | [`walltype.create`](#walltypecreate), [`walltype.delete`](#walltypedelete), [`walltype.list`](#walltypelist), [`walltype.restore`](#walltyperestore), [`walltype.update`](#walltypeupdate) |
| Pondération des surfaces (`weighting.*`) | [`weighting.restore`](#weightingrestore), [`weighting.set`](#weightingset) |
| Fenêtres (`window.*`) | [`window.place`](#windowplace) |

## Annotation (`annotation.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `annotation.delete` | write | Supprime un texte, un repère ou une légende. |
| `annotation.leader` | write | Pose un repère fléché : une flèche vers un point ou un objet (elle suit l'objet), et un texte. |
| `annotation.list` | read | Renvoie les textes, repères et légendes d'une vue, champs remplacés et légendes recalculées. |
| `annotation.restore` | write | Remet les textes, repères et légendes des vues (annulation des commandes d'annotation). |
| `annotation.text` | write | Pose un texte libre sur une vue (plan, élévation, coupe) : plusieurs lignes, taille en mm papier, alignement, rotation, champs nom du projet, nom du niveau et date. |
| `annotation.update` | write | Modifie un texte, un repère ou une légende. |

### `annotation.delete`

**write** : Supprime un texte, un repère ou une légende.

- En bref : entrée `{doc, annotation_id}` ; sortie `{}` ; inverse : `annotation.restore` (recrée)
- Erreurs : `annotation_not_found`
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotation_id` | texte | oui | Texte, repère ou légende. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `annotation_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`.

Schéma : [`commands/annotation.delete.schema.json`](commands/annotation.delete.schema.json)

### `annotation.leader`

**write** : Pose un repère fléché : une flèche vers un point ou un objet (elle suit l'objet), et un texte.

- En bref : entrée `{doc, view_id, target: {point?, object_id?}, text_point, text, size_mm?, annotation_id?}` ; sortie `{annotation_id}` ; inverse : `annotation.restore` (supprime)
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- `target.object_id` : la pointe se pose au centre de l'emprise de l'objet (ou sur `target.point`) et suit l'objet quand il bouge ; objet supprimé, elle reste au dernier point enregistré
- Trait du texte à la pointe, pointe pleine, texte du côté opposé à la pointe
- Erreurs : `object_not_found` (chemin `/target/object_id`), `view_not_found`, `invalid_input` (ni point ni objet)
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotation_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `size_mm` | nombre ou `null` | non | Hauteur des capitales en mm papier (2,5 par défaut). |
| `target` | TargetInput | oui |  |
| `text` | texte | oui |  |
| `text_point` | tableau de nombre | oui | Point du texte, en mm de la vue. |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif), identifiant d'élévation, de coupe ou de feuille (points en mm papier, origine en bas à gauche). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotation_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `object_not_found`, `view_not_found`.

Schéma : [`commands/annotation.leader.schema.json`](commands/annotation.leader.schema.json)

### `annotation.list`

**read** : Renvoie les textes, repères et légendes d'une vue, champs remplacés et légendes recalculées.

- En bref : entrée `{doc, view_id?}` ; sortie `{annotations}` ; requête
- Pour chaque annotation : sorte (`text`, `leader`, `legend`), vue où elle est rangée, point, texte saisi et texte affiché (champs remplacés), pointe du repère, entrées courantes de la légende
- Sans `view_id` : toutes les vues
- Erreurs : `view_not_found`
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte ou `null` | non | Vue : vue plan (son niveau actif), identifiant d'élévation ou de coupe ; absente : toutes les vues. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotations` | tableau de ListedAnnotation | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/annotation.list.schema.json`](commands/annotation.list.schema.json)

### `annotation.restore`

**write** : Remet les textes, repères et légendes des vues (annulation des commandes d'annotation).

- En bref : entrée `{doc, annotations}` ; sortie `{}` ; inverse d'elle-même
- Inverse des commandes `annotation.*` et `legend.create` : remet les annotations de toutes les vues
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotations` | objet | oui | Annotations des vues à remettre. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`.

Schéma : [`commands/annotation.restore.schema.json`](commands/annotation.restore.schema.json)

### `annotation.text`

**write** : Pose un texte libre sur une vue (plan, élévation, coupe) : plusieurs lignes, taille en mm papier, alignement, rotation, champs nom du projet, nom du niveau et date.

- En bref : entrée `{doc, view_id, point, text, size_mm?, align?, rotation_deg?, annotation_id?}` ; sortie `{annotation_id}` ; inverse : `annotation.restore` (supprime)
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Vue : vue plan (le texte est rangé sur son niveau actif), identifiant d'élévation ou de coupe
- Plusieurs lignes séparées par `\n` ; `point` est sur la ligne de base de la première, les suivantes dessous
- `size_mm` : hauteur des capitales en mm papier (2,5 par défaut, de 0,5 à 100), la même au 1:50 et au 1:100
- Champs remplacés à l'affichage par leur valeur courante : `{project.name}`, `{level.name}` (nom du niveau, de l'élévation ou de la coupe), `{date}` (jour de la dernière modification du projet)
- Rendu dans le calque Textes : masqué avec lui ; calque « Annotations » des PDF et groupe `annotations` des SVG, texte sélectionnable
- Erreurs : `view_not_found`, `invalid_input` (texte vide, taille hors bornes)
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `align` | `left`, `center`, `right` ou `null` | non |  |
| `annotation_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `point` | tableau de nombre | oui | Point d'accroche (ligne de base de la première ligne), en mm de la vue. |
| `rotation_deg` | nombre ou `null` | non | Rotation en degrés, sens trigonométrique. |
| `size_mm` | nombre ou `null` | non | Hauteur des capitales en mm papier (2,5 par défaut). |
| `text` | texte | oui | Texte, plusieurs lignes séparées par `\n` ; champs `{project.name}`, `{level.name}`, `{date}`. |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif), identifiant d'élévation, de coupe ou de feuille (points en mm papier, origine en bas à gauche). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotation_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `view_not_found`.

Schéma : [`commands/annotation.text.schema.json`](commands/annotation.text.schema.json)

### `annotation.update`

**write** : Modifie un texte, un repère ou une légende.

- En bref : entrée `{doc, annotation_id, point?, text?, size_mm?, align?, rotation_deg?, text_point?, target?, count?, categories?}` ; sortie `{annotation_id}` ; inverse : `annotation.restore` (valeurs précédentes)
- Texte : `point`, `text`, `size_mm`, `align`, `rotation_deg` ; repère : `text`, `size_mm`, `text_point`, `target` ; légende : `point`, `size_mm`, `count`, `categories` (liste vide : toutes)
- Un champ sans objet pour la sorte d'annotation est refusé (`invalid_input`)
- Erreurs : `annotation_not_found`, `object_not_found`, `invalid_input`
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `align` | `left`, `center`, `right` ou `null` | non | Texte. |
| `annotation_id` | texte | oui | Texte, repère ou légende. |
| `categories` | tableau de texte ou `null` | non | Légende ; liste vide : toutes les catégories. |
| `count` | booléen ou `null` | non | Légende. |
| `doc` | texte | oui | Document visé. |
| `point` | tableau de nombre ou `null` | non | Point du texte ou coin de la légende. |
| `rotation_deg` | nombre ou `null` | non | Texte. |
| `size_mm` | nombre ou `null` | non |  |
| `target` | TargetInput ou `null` | non | Repère : nouveau point visé. |
| `text` | texte ou `null` | non | Texte ou repère. |
| `text_point` | tableau de nombre ou `null` | non | Repère : point du texte. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `annotation_id` | texte | oui |  |

Erreurs : `annotation_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `object_not_found`.

Schéma : [`commands/annotation.update.schema.json`](commands/annotation.update.schema.json)

## Application (`app.*`)

Réglages de l'application propres à l'utilisateur, gardés dans ses préférences et jamais dans le
projet.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `app.language.get` | read | Donne la langue active de l'interface et les langues livrées. |
| `app.language.set` | session | Change la langue de l'interface, appliquée tout de suite et gardée dans les préférences de l'utilisateur (jamais dans le projet). |

### `app.language.get`

**read** : Donne la langue active de l'interface et les langues livrées.

- En bref : entrée `{}` ; sortie `{lang, available}` ; sans langue choisie, `lang` est la langue livrée la plus proche des langues du système (négociation `fluent-langneg`, `en-GB` → `en`), sinon le français
- Story : S22.2

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `available` | tableau de texte | oui | Langues livrées. |
| `lang` | texte | oui | Langue active de l'interface. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command app.language.get '{}'
```

Sortie de la commande :

```json
{
  "available": [
    "en",
    "fr"
  ],
  "lang": "fr"
}
```

Schéma : [`commands/app.language.get.schema.json`](commands/app.language.get.schema.json)

### `app.language.set`

**session** : Change la langue de l'interface, appliquée tout de suite et gardée dans les préférences de l'utilisateur (jamais dans le projet).

- En bref : entrée `{lang}` (langue livrée : `fr`, `en` ; casse indifférente) ; sortie `{lang}` ; hors historique (préférence `language` de l'utilisateur, `preferences/app.json`, S25.2) ; pour revenir en arrière, rappeler la commande avec la langue précédente
- Les hôtes reprennent la langue tout de suite, sans redémarrer : textes des panneaux, menus, messages d'erreur, étiquettes du plan (cache vidé) ; la langue des documents produits ne change pas (S22.6)
- Erreur : `unknown_language` (langue non livrée, la langue ne change pas)
- Story : S22.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lang` | texte | oui | Code de langue livrée (`fr`, `en`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lang` | texte | oui | Langue désormais active. |

Erreurs : `command_not_found`, `invalid_input`, `unknown_language`.

Exemple :

```sh
plancraft-cli run --command app.language.set '{"lang":"en"}'
```

Sortie de la commande :

```json
{
  "lang": "en"
}
```

Schéma : [`commands/app.language.set.schema.json`](commands/app.language.set.schema.json)

## Archives (`archive.*`)

Voir aussi le domaine `autosave` : même stockage.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `archive.list` | read | Liste les versions précédentes du projet (archives datées) avec date et taille. |
| `archive.restore` | session | Ouvre une archive datée ou la sauvegarde de récupération comme nouveau document. |

### `archive.list`

**read** : Liste les versions précédentes du projet (archives datées) avec date et taille.

- En bref : entrée `{doc}` ; sortie `{archives: [{archive_id, at, bytes}]}` de la plus récente à la plus ancienne
- Story : S01.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document dont on liste les archives. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `archives` | tableau de ListedArchive | oui | Archives datées, de la plus récente à la plus ancienne. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/archive.list.schema.json`](commands/archive.list.schema.json)

### `archive.restore`

**session** : Ouvre une archive datée ou la sauvegarde de récupération comme nouveau document.

- En bref : entrée `{doc, archive_id}` (`recovery` pour la récupération) ; sortie `{doc, warnings}` : nouveau document ; une archive datée s'ouvre sans fichier, la récupération reprend le fichier du projet ; `io_error` si le stockage refuse la lecture
- Story : S01.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `archive_id` | texte | oui | Archive (`archive.list`) ou `recovery` pour la sauvegarde de récupération. |
| `doc` | texte | oui | Document dont on ouvre une archive. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Nouveau document ouvert depuis l'archive. |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `archive_not_found`, `command_not_found`, `doc_not_found`, `file_corrupted`, `invalid_input`, `invalid_project`, `io_error`, `schema_too_new`.

Schéma : [`commands/archive.restore.schema.json`](commands/archive.restore.schema.json)

## Ressources (`asset.*`)

Une ressource (image, PDF, modèle 3D) est identifiée par l'empreinte SHA-256 de son contenu :
le même contenu ajouté deux fois n'est stocké qu'une fois. Elle est écrite dans `assets/` de
l'archive tant que le projet la référence.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `asset.add` | write | Ajoute une ressource (image, PDF, modèle) au projet, stockée une seule fois. |
| `asset.remove` | write | Retire une ressource du projet. |
| `asset.thumbnail` | read | Rend la vignette d'une image du projet (PNG dont le grand côté fait 64, 128 ou 256 px), redressée. |

### `asset.add`

**write** : Ajoute une ressource (image, PDF, modèle) au projet, stockée une seule fois.

- En bref : entrée `{doc, media_type, name?}` et une source : `path`, `base64` ou `blob` (empreinte d'une ressource déjà chargée) ; types : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf`, `model/gltf-binary` ; sortie `{asset_id}` ; inverse : `asset.remove`
- Erreurs : `doc_not_found`, `asset_too_large` (200 Mio par défaut), `unsupported_media_type`, `asset_not_found`, `file_not_found`, `io_error`
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base64` | texte ou `null` | non | Contenu encodé en base64 (RFC 4648). |
| `blob` | texte ou `null` | non | Ressource déjà chargée dans le document (son empreinte) : sert à l'annulation de `asset.remove`. |
| `doc` | texte | oui | Document visé. |
| `media_type` | texte | oui | Type de média : `image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `application/pdf` ou `model/gltf-binary`. |
| `name` | texte ou `null` | non | Nom d'origine, pour l'affichage. |
| `path` | texte ou `null` | non | Fichier de l'hôte à importer. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Identifiant de la ressource : empreinte SHA-256 du contenu. |

Erreurs : `asset_too_large`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `unsupported_media_type`.

Schéma : [`commands/asset.add.schema.json`](commands/asset.add.schema.json)

### `asset.remove`

**write** : Retire une ressource du projet.

- En bref : entrée `{doc, asset_id}` ; sortie `{}` ; inverse : `asset.add` avec `blob`
- Refus `asset_in_use` si un élément du projet s'en sert : texture, photo, fond de plan, capture d'un signalement, dans toutes les variantes
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Ressource à retirer. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `asset_in_use`, `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/asset.remove.schema.json`](commands/asset.remove.schema.json)

### `asset.thumbnail`

**read** : Rend la vignette d'une image du projet (PNG dont le grand côté fait 64, 128 ou 256 px), redressée.

- En bref : lecture (S24.19) ; entrée `{doc, asset_id, size_px?: 64|128|256}` (128 par défaut) ; sortie `{asset_id, png_base64, width, height}` : image réduite, grand côté à `size_px` au plus, proportions gardées, redressée d'après l'orientation notée par l'appareil photo ; une image plus petite garde sa taille
- Sert les vignettes du panneau Désordres, au bureau et dans le navigateur
- Erreurs : `asset_not_found`, `unsupported_image` (PDF, modèle 3D ou image illisible), `invalid_input` (`size_px`)
- Story : S24.19

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Image du projet : empreinte de la ressource. |
| `doc` | texte | oui | Document visé. |
| `size_px` | entier ou `null` (min 0) | non | Grand côté de la vignette en pixels : 64, 128 (défaut) ou 256. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui |  |
| `height` | entier (min 0) | oui | Hauteur de la vignette, en pixels. |
| `png_base64` | texte | oui | Image PNG en base64, aux proportions de l'original et redressée (orientation EXIF). |
| `width` | entier (min 0) | oui | Largeur de la vignette, en pixels. |

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `unsupported_image`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command asset.thumbnail '{"asset_id":"61792fd055799a0df9e7ad0d7464c28f15a152fcd02aaa337d62bbd61ae2110d"}'
```

Sortie de la commande :

```json
{
  "asset_id": "61792fd055799a0df9e7ad0d7464c28f15a152fcd02aaa337d62bbd61ae2110d",
  "height": 2,
  "png_base64": "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAHUlEQVR4AQESAO3/AICAgP+AgID/AICAgP+AgID/VvQJ/d2Kfl8AAAAASUVORK5CYII=",
  "width": 2
}
```

Schéma : [`commands/asset.thumbnail.schema.json`](commands/asset.thumbnail.schema.json)

## Assistant intégré (`assistant.*`)

Assistant intégré à l'application (S14.13) : l'utilisateur écrit une demande, un modèle de langage lit le projet et prépare une proposition (`proposal.create`). Il n'a que les commandes de lecture et `proposal.create` : rien ne change sans `proposal.apply`. Un agent externe n'en a pas besoin, il appelle `proposal.create` lui-même par le serveur MCP.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `assistant.ask` | session | Demande une modification à l'assistant intégré : rend une proposition à valider ou une question, sans jamais changer le projet. |
| `assistant.configure` | session | Règle l'assistant intégré : fournisseur, modèle et clé d'API, rangée dans le trousseau du système. |

### `assistant.ask`

**session** : Demande une modification à l'assistant intégré : rend une proposition à valider ou une question, sans jamais changer le projet.

- En bref : entrée `{doc, text, language?}` ; sortie `{proposal_id?}` ou `{question?}` (question de précision) ; ne modifie ni le projet ni l'historique ; commande longue (progression et annulation)
- Ce que le modèle peut faire : décrire les commandes, exécuter les commandes de lecture qui prennent un document (et les catalogues livrés), créer une proposition. Refusés : écrire directement, lire ou écrire un fichier, le réseau, les commandes longues, `command.sequence`
- Données envoyées au fournisseur : le texte, la langue, le niveau actif et les réponses des commandes de lecture que le modèle demande
- L'échange tourne sur une copie de l'espace de travail : l'application et les agents continuent de servir ; 24 allers-retours au plus
- Erreurs : `doc_not_found`, `assistant_not_configured`, `assistant_failed` (`reason` : `auth`, `network`, `rate_limited`, `refused`, `too_long`, `provider`), `cancelled`
- Story : S14.13

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `language` | texte ou `null` | non | Langue de la réponse, BCP 47 ; par défaut celle de l'interface. |
| `text` | texte | oui | Demande de l'utilisateur, en une phrase (« ajoute une cloison entre la cuisine et le séjour »). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `proposal_id` | texte ou `null` | non | Proposition créée (`proposal.preview`, `proposal.apply`, `proposal.discard`). |
| `question` | texte ou `null` | non | Précision demandée par l'assistant, ou raison pour laquelle il ne propose rien. |

Erreurs : `assistant_failed`, `assistant_not_configured`, `cancelled`, `command_not_found`, `doc_not_found`, `invalid_input`, `keychain_unavailable`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command assistant.ask '{"text":"ajoute une cloison"}'
```

Sortie de la commande :

```json
{
  "question": "Entre quelles pièces ?"
}
```

Schéma : [`commands/assistant.ask.schema.json`](commands/assistant.ask.schema.json)

### `assistant.configure`

**session** : Règle l'assistant intégré : fournisseur, modèle et clé d'API, rangée dans le trousseau du système.

- En bref : entrée `{provider: "anthropic", api_key?, model?}` ; sortie `{provider, model, configured}` ; hors historique, réglage de l'utilisateur
- Clé : rangée dans le trousseau du système (Windows, macOS, Secret Service sous Linux), jamais dans le projet, les préférences ni un journal ; absente, la clé rangée est gardée ; vide, elle est retirée
- Modèle : `auto` (défaut) prend le plus récent de la gamme conseillée du fournisseur
- Exposition : interface et CLI seulement ; absente du serveur MCP, une clé ne passe pas par un agent
- Erreurs : `invalid_input`, `keychain_unavailable`, `storage_failed`
- Story : S14.13

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `api_key` | texte ou `null` | non | Clé d'API de l'utilisateur, rangée au trousseau du système. Absente : la clé déjà rangée est gardée ; vide : elle est retirée du trousseau. |
| `model` | texte ou `null` | non | Modèle du fournisseur ; `auto` (défaut) : le plus récent de sa gamme conseillée. |
| `provider` | `anthropic` | oui | Fournisseur du modèle. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `configured` | booléen | oui | Une clé est rangée au trousseau : `assistant.ask` peut servir. |
| `model` | texte | oui |  |
| `provider` | texte | oui |  |

Erreurs : `command_not_found`, `invalid_input`, `keychain_unavailable`, `storage_failed`.

Exemple :

```sh
plancraft-cli run --command assistant.configure '{"model":"auto","provider":"anthropic"}'
```

Sortie de la commande :

```json
{
  "configured": false,
  "model": "auto",
  "provider": "anthropic"
}
```

Schéma : [`commands/assistant.configure.schema.json`](commands/assistant.configure.schema.json)

## Sauvegarde automatique (`autosave.*`)

Rangées dans le stockage de l'application fourni par l'hôte (`Env::data_*` ; dossier de données
de l'application sur le bureau, `PLANCRAFT_DATA_DIR` pour le changer), par projet :
`projects/<project_id>/recovery.plancraft` et `projects/<project_id>/archives/<ms>.plancraft`.
Une récupération mise de côté sans être reprise devient `archives/<ms>-kept.plancraft` : elle ne
compte pas dans la limite et n'est jamais effacée. PlanCraft efface ou remplace ces fichiers lui-même :
ouvert à la main, un tel fichier donne un projet sans chemin (`save_path_unknown`), et `project.save`
refuse d'y écrire (`path_reserved`).
Le fichier du projet n'est jamais écrit par la sauvegarde automatique.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `autosave.configure` | session | Règle la sauvegarde automatique : activation, intervalle, nombre d'archives gardées. |
| `autosave.tick` | session | Écrit la sauvegarde de récupération des projets modifiés dont l'intervalle est écoulé. |

### `autosave.configure`

**session** : Règle la sauvegarde automatique : activation, intervalle, nombre d'archives gardées.

- En bref : entrée `{enabled?, interval_s?, keep_archives?}` (1 à 86 400 s ; 0 à 1 000 archives, sans compter les récupérations mises de côté) ; sortie `{enabled, interval_s, keep_archives}` (défaut : activée, 120 s, 10)
- Story : S01.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `enabled` | booléen ou `null` | non |  |
| `interval_s` | entier ou `null` (min 1, max 86400) | non | Intervalle en secondes (1 à 86 400). |
| `keep_archives` | entier ou `null` (min 0, max 1000) | non | Archives gardées par projet (0 à 1 000), sans compter les récupérations mises de côté. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `enabled` | booléen | oui | Sauvegarde de récupération active (REQ-09). |
| `interval_s` | entier (min 0) | oui | Intervalle entre deux sauvegardes de récupération, en secondes (2 minutes par défaut). |
| `keep_archives` | entier (min 0) | oui | Nombre d'archives datées gardées par projet (REQ-06, 10 par défaut ; 0 : aucune). |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/autosave.configure.schema.json`](commands/autosave.configure.schema.json)

### `autosave.tick`

**session** : Écrit la sauvegarde de récupération des projets modifiés dont l'intervalle est écoulé.

- En bref : entrée `{}` ; appelée par la minuterie du serveur MCP ; l'application de bureau a la sienne, qui fait le même travail sans arrêter le dessin ; un groupe d'opérations ouvert est attendu, un intervalle de plus au maximum ; sortie `{written: [doc], warnings}` : récupération écrite pour chaque document modifié depuis au moins l'intervalle ; `autosave_failed` en avertissement, le travail continue
- Story : S01.7

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `warnings` | tableau de Warning | oui | `autosave_failed` par écriture échouée (REQ-10) ; le travail continue. |
| `written` | tableau de texte | oui | Documents dont la récupération vient d'être écrite. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/autosave.tick.schema.json`](commands/autosave.tick.schema.json)

## Bcf (`bcf.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `bcf.export` | read | Exporte les remarques en BCF 3.0 (sujets, commentaires, points de vue, captures). |
| `bcf.import` | write | Importe un fichier BCF 3.0 : crée les remarques et les relie aux objets de même GlobalId IFC. |

### `bcf.export`

**read** : Exporte les remarques en BCF 3.0 (sujets, commentaires, points de vue, captures).

- En bref : entrée `{doc, path, topic_ids?}` ; sortie `{path, topics, bytes}` ; lecture seule
- BCF 3.0 (spécification publique BCF-XML de buildingSMART) : `bcf.version`, `project.bcfp`, `extensions.xml` (types et statuts employés), un dossier par sujet (`markup.bcf`, points de vue `.bcfv`, captures). Caméras en mètres dans le repère de l'IFC exporté ; objets sélectionnés par GlobalId IFC
- Validation : la CI valide l'export du projet de référence contre les schémas XSD BCF 3.0 et le relit avec une bibliothèque BCF libre tierce (`scripts/ci/check_bcf.py`)
- Story : S12.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `path` | texte | oui | Fichier `.bcf` écrit. |
| `topic_ids` | tableau de texte ou `null` | non | Remarques exportées ; absent : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui |  |
| `path` | texte | oui |  |
| `topics` | entier (min 0) | oui | Nombre de sujets écrits. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `issue_not_found`.

Schéma : [`commands/bcf.export.schema.json`](commands/bcf.export.schema.json)

### `bcf.import`

**write** : Importe un fichier BCF 3.0 : crée les remarques et les relie aux objets de même GlobalId IFC.

- En bref : entrée `{doc, path? | issues?}` ; sortie `{topics, linked, warnings: [{code: object_not_found, issue_id, ifc_guid}]}` ; inverse : `issue.restore`, suivi du retrait des captures que l'import a ajoutées
- `issues` (rejeu, à la place de `path`) : remarques telles qu'elles ont été lues. L'historique les note au lieu du chemin, et le fichier n'est pas relu. Une capture citée doit être une ressource du projet (`asset_not_found`), PNG ou JPEG (`unsupported_image`)
- Titre vide ou date qui n'est pas au format ISO 8601 : `invalid_bcf`. Une capture qui manque dans le fichier, ou qui n'est ni PNG ni JPEG, est ignorée et la remarque reste
- Annuler retire les remarques et les captures du projet, pas de son historique : tant qu'il est enregistré avec le projet, le fichier garde les remarques, leurs auteurs et leurs captures
- Sujets, commentaires, points de vue (caméra perspective ou orthogonale, sélection) et captures (PNG, JPEG : ressources du projet). Un sujet de même GUID qu'une remarque existante la remplace. GlobalId sans objet dans le projet : remarque gardée, avertissement (REQ-05)
- Ignorés : lignes, plans de coupe, images posées, couleurs, documents joints, extraits de modèle
- BCF 2.1 et autres versions : `unsupported_version` (structure différente) ; archive ou XML illisible : `invalid_bcf`
- Story : S12.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `issues` | tableau de Issue ou `null` | non | Remarques déjà lues, à la place de `path` (rejeu). Leurs captures sont des ressources gardées avec le projet. |
| `path` | texte ou `null` | non | Fichier `.bcf` lu (BCF 3.0). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `linked` | entier (min 0) | oui | Liens résolus vers des objets du projet. |
| `topics` | entier (min 0) | oui | Remarques créées ou remplacées (même GUID de sujet). |
| `warnings` | tableau de ImportWarning | oui |  |

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_bcf`, `invalid_input`, `io_error`, `unsupported_image`, `unsupported_version`.

Schéma : [`commands/bcf.import.schema.json`](commands/bcf.import.schema.json)

## Bibliothèque de l'utilisateur (`block.*`)

Un bloc est un mini-projet rangé hors de tout projet, dans le stockage de l'application
(`blocks/<block_id>.plancraft-block`) : objets de bibliothèque, appareils électriques et meubles de
cuisine d'une sélection, à leurs positions relatives au point d'insertion, avec les objets importés
(S12.5) qu'ils utilisent et leurs maillages. Le fichier est une archive ZIP : `block.json` (format
`plancraft-block`, version 1) et `assets/<asset_id>` ; c'est aussi le fichier d'export.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `block.delete` | session | Retire un bloc de la bibliothèque de l'utilisateur, sans toucher les projets où il a été posé. |
| `block.export` | read | Écrit un bloc dans un fichier .plancraft-block. |
| `block.import` | session | Ajoute à la bibliothèque de l'utilisateur le bloc d'un fichier .plancraft-block. |
| `block.list` | read | Liste les blocs de la bibliothèque de l'utilisateur : nom, vignette, date. |
| `block.place` | write | Pose une copie indépendante d'un bloc au point et à l'orientation donnés ; les éléments muraux s'accrochent au mur le plus proche. |
| `block.save` | session | Enregistre des objets, appareils et meubles du projet comme bloc de la bibliothèque de l'utilisateur, réutilisable dans tous ses projets. |

### `block.delete`

**session** : Retire un bloc de la bibliothèque de l'utilisateur, sans toucher les projets où il a été posé.

- En bref : entrée `{block_id}` ; sortie `{}` ; hors historique ; les projets où le bloc est posé ne changent pas
- Erreurs : `block_not_found`, `io_error`
- Story : S14.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `block_not_found`, `command_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/block.delete.schema.json`](commands/block.delete.schema.json)

### `block.export`

**read** : Écrit un bloc dans un fichier .plancraft-block.

- En bref : entrée `{block_id, path}` ; sortie `{path, bytes}` ; écrit le fichier `.plancraft-block`
- Erreurs : `block_not_found`, `invalid_block`, `io_error`
- Story : S14.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte | oui |  |
| `path` | texte | oui | Fichier écrit (`.plancraft-block`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui | Taille du fichier, en octets. |
| `path` | texte | oui |  |

Erreurs : `block_not_found`, `command_not_found`, `invalid_block`, `invalid_input`, `io_error`.

Schéma : [`commands/block.export.schema.json`](commands/block.export.schema.json)

### `block.import`

**session** : Ajoute à la bibliothèque de l'utilisateur le bloc d'un fichier .plancraft-block.

- En bref : entrée `{path, overwrite?}` ; sortie `{block_id, name, count}` ; hors historique
- Le bloc garde son identifiant : réimporter le même fichier le remplace. Un autre bloc du même nom : `block_name_taken`, sauf `overwrite` (l'autre bloc est retiré)
- Erreurs : `file_not_found`, `invalid_block` (`detail` : pas une archive, `block.json` absent ou invalide, version plus récente, ressource absente), `block_name_taken`, `io_error`
- Story : S14.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `overwrite` | booléen ou `null` | non | Remplace le bloc de la bibliothèque qui porte déjà ce nom. |
| `path` | texte | oui | Fichier `.plancraft-block` lu. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte | oui |  |
| `count` | entier (min 0) | oui |  |
| `name` | texte | oui |  |

Erreurs : `block_name_taken`, `command_not_found`, `file_not_found`, `invalid_block`, `invalid_input`, `io_error`.

Schéma : [`commands/block.import.schema.json`](commands/block.import.schema.json)

### `block.list`

**read** : Liste les blocs de la bibliothèque de l'utilisateur : nom, vignette, date.

- En bref : entrée `{}` ; sortie `{blocks: [{block_id, name, thumbnail, created_at, count}]}`, triés par nom ; `thumbnail` = SVG des emprises vues de dessus ; un fichier illisible est ignoré
- Story : S14.5

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `blocks` | tableau de Listed | oui |  |

Erreurs : `command_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/block.list.schema.json`](commands/block.list.schema.json)

### `block.place`

**write** : Pose une copie indépendante d'un bloc au point et à l'orientation donnés ; les éléments muraux s'accrochent au mur le plus proche.

- En bref : entrée `{doc, block_id, level_id, point: [x, y], rotation_deg?, object_ids?, item_ids?, block?}` ; sortie `{object_ids, item_ids?, warnings}` ; inverse : `command.sequence` qui retire les éléments posés, puis les objets importés et les ressources ajoutés
- Chaque élément est posé par sa commande (`library.place`, `elec.place`, `kitchen.cabinet.place`) avec un nouvel identifiant : les éléments posés sont des copies indépendantes du bloc. `point` reçoit le point d'insertion ; `rotation_deg` tourne le bloc autour de lui
- Éléments muraux (REQ-05) : ils s'accrochent au mur le plus proche comme une pose à la main ; sans mur assez proche, avertissement `block_no_host` (`object_id`, `kind` : `object`, `elec` ou `cabinet`) et élément posé libre. Les avertissements des poses (`elec_outside_room`, `cabinet_conflict`) suivent
- Objets importés (REQ-06) : un objet du projet au même maillage est repris, sinon l'objet entre dans la bibliothèque du projet avec sa ressource ; `item_ids` donne l'identifiant d'origine et celui du projet
- `object_ids`, `item_ids` : identifiants imposés (rejeu) ; `block` : le bloc posé, noté dans l'historique. Le rejeu ne relit pas la bibliothèque : un bloc modifié ou supprimé depuis revient tel qu'il a été posé. Une opération enregistrée avant ce champ relit la bibliothèque
- Un bloc, lu dans la bibliothèque ou donné par `block`, est contrôlé contre son format : champ hors format ou maillage dont l'empreinte ne correspond pas, `invalid_block`
- Erreurs : `doc_not_found`, `level_not_found`, `block_not_found`, `invalid_block`, `item_not_found` (article du catalogue absent de cette version), `invalid_input`
- Story : S14.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block` | objet ou `null` | non | Bloc tel qu'il était à la pose (rejeu), au format de `block.json` : la bibliothèque n'est pas relue. |
| `block_id` | texte | oui |  |
| `doc` | texte | oui |  |
| `item_ids` | objet ou `null` | non | Identifiants imposés des objets importés ajoutés au projet (rejeu), par identifiant d'origine. |
| `level_id` | texte | oui | Niveau qui reçoit les éléments. |
| `object_ids` | tableau de texte ou `null` | non | Identifiants imposés des éléments posés, dans l'ordre de la sortie (rejeu). |
| `point` | tableau de nombre | oui | Point `[x, y]` en mm où va le point d'insertion du bloc. |
| `rotation_deg` | nombre ou `null` | non | Rotation du bloc autour de son point d'insertion, en degrés (sens trigonométrique). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `item_ids` | objet | non | Objets importés ajoutés à la bibliothèque du projet : identifiant d'origine → identifiant dans le projet. |
| `object_ids` | tableau de texte | oui | Éléments posés : objets, puis appareils électriques, puis meubles. |
| `warnings` | tableau de valeur JSON | oui | `block_no_host` (élément mural sans mur proche), et les avertissements des poses (`elec_outside_room`, `cabinet_conflict`). |

Erreurs : `block_not_found`, `command_not_found`, `doc_not_found`, `invalid_block`, `invalid_input`, `item_not_found`, `level_not_found`.

Schéma : [`commands/block.place.schema.json`](commands/block.place.schema.json)

### `block.save`

**session** : Enregistre des objets, appareils et meubles du projet comme bloc de la bibliothèque de l'utilisateur, réutilisable dans tous ses projets.

- En bref : entrée `{doc, object_ids, name, insertion_point: [x, y], overwrite?}` ; sortie `{block_id, count}` ; hors historique : le projet ne change pas
- Éléments acceptés : objets posés (`library.place`), appareils électriques, meubles de cuisine, d'un même niveau ; les accroches aux murs sont retirées et notées (`hosted`) pour la pose
- Nom unique dans la bibliothèque, casse et espaces autour ignorés : `block_name_taken` (`name`), sauf `overwrite`, qui remplace le bloc en gardant son identifiant
- Erreurs : `doc_not_found`, `object_not_found` (`object_id`, pointeur `/object_ids/<i>` : identifiant inconnu ou élément d'une autre nature, mur par exemple), `block_name_taken`, `asset_not_found`, `invalid_input` (nom vide, éléments de plusieurs niveaux), `io_error`
- Story : S14.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document d'où viennent les éléments. |
| `insertion_point` | tableau de nombre | oui | Point d'insertion `[x, y]` en mm, dans le repère du niveau : il devient l'origine du bloc. |
| `name` | texte | oui | Nom du bloc, unique dans la bibliothèque (casse ignorée). |
| `object_ids` | tableau de texte | oui | Objets de bibliothèque, appareils électriques et meubles de cuisine d'un même niveau. |
| `overwrite` | booléen ou `null` | non | Remplace le bloc qui porte déjà ce nom (il garde son identifiant). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte | oui |  |
| `count` | entier (min 0) | oui | Éléments enregistrés. |

Erreurs : `asset_not_found`, `block_name_taken`, `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `object_not_found`.

Schéma : [`commands/block.save.schema.json`](commands/block.save.schema.json)

## Coffrages (`boxing.*`)

Un coffrage (S04.6) file une section `{width, height}` le long d'un tracé (`points`, au moins deux
points, sinon `invalid_path`), sous le plafond porteur : `against: "wall"` le loge dans l'angle
du mur et du plafond, à gauche du tracé (tracé sur la face du mur ; deux faces vues : dessous et
côté) ; `against: "ceiling"` le centre sous le plafond (retombée ; trois faces vues). Son haut
est au plafond porteur le plus bas le long du tracé. Plan : emprise en trait interrompu ; coupe
et 3D : volume ; métrés : `boxing` en ml et `boxing_face` en m² (longueur × faces vues).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `boxing.create` | write | Crée un coffrage ou une retombée de section donnée le long d'un tracé, contre un mur ou sous le plafond. |
| `boxing.delete` | write | Retire un coffrage. |
| `boxing.list` | read | Liste les coffrages avec leur longueur, leurs faces vues et leur altitude. |
| `boxing.restore` | write | Remet un coffrage tel qu'il était (annulation). |
| `boxing.update` | write | Modifie un coffrage (tracé, section, appui). |

### `boxing.create`

**write** : Crée un coffrage ou une retombée de section donnée le long d'un tracé, contre un mur ou sous le plafond.

- En bref : entrée `{doc, level_id, points, section: {width, height}, against: "wall" | "ceiling", boxing_id?}` ; sortie `{boxing_id}` ; inverse : `boxing.delete`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_path`, `invalid_input` (section ≤ 0)
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `against` | `wall`, `ceiling` | oui | `wall` : dans l'angle mur-plafond, à gauche du tracé ; `ceiling` : centré sous le plafond. |
| `boxing_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `points` | tableau de tableau de nombre | oui | Tracé `[[x, y], …]` en mm (au moins deux points). |
| `section` | Section | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `boxing_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_path`, `level_not_found`.

Schéma : [`commands/boxing.create.schema.json`](commands/boxing.create.schema.json)

### `boxing.delete`

**write** : Retire un coffrage.

- En bref : entrée `{doc, boxing_id}` ; sortie `{}` ; inverse : `boxing.restore` au même rang
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `boxing_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `boxing_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/boxing.delete.schema.json`](commands/boxing.delete.schema.json)

### `boxing.list`

**read** : Liste les coffrages avec leur longueur, leurs faces vues et leur altitude.

- En bref : entrée `{doc, level_id?}` ; sortie `{boxings: [{boxing_id, level_id, points, width, height, against, length_m, face_area_m2, z, outline}]}` ; `z` = `[bas, haut]` au-dessus du plancher fini, `outline` = un rectangle par segment
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `boxings` | tableau de ListedBoxing | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/boxing.list.schema.json`](commands/boxing.list.schema.json)

### `boxing.restore`

**write** : Remet un coffrage tel qu'il était (annulation).

- En bref : entrée `{doc, level_id, index?, boxing}` (coffrage complet) ; sert d'annulation ; sortie `{}`
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `boxing` | Boxing | oui | Coffrage complet : remplace celui de même identifiant, ou est remis au rang donné. |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non |  |
| `level_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_path`, `level_not_found`.

Schéma : [`commands/boxing.restore.schema.json`](commands/boxing.restore.schema.json)

### `boxing.update`

**write** : Modifie un coffrage (tracé, section, appui).

- En bref : entrée `{doc, boxing_id, points?, section?, against?}` ; sortie `{boxing_id}` ; inverse : `boxing.restore`
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `against` | `wall`, `ceiling` ou `null` | non |  |
| `boxing_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `points` | tableau de tableau de nombre ou `null` | non |  |
| `section` | Section ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `boxing_id` | texte | oui |  |

Erreurs : `boxing_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_path`.

Schéma : [`commands/boxing.update.schema.json`](commands/boxing.update.schema.json)

## Cadastre (`cadastre.*`)

Recherche dans le plan cadastral ouvert français (S20.2), par des services publics sans clé
d'API : géocodage de la Base Adresse Nationale et parcelles du PCI Express, servis par la
Géoplateforme de l'IGN (Licence Ouverte Etalab 2.0). Les requêtes passent par l'hôte ; sans
réseau, `cadastre_unreachable`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `cadastre.search` | read | Cherche les parcelles du cadastre d'une adresse ou d'une référence cadastrale (commune, section, numéro). |

### `cadastre.search`

**read** : Cherche les parcelles du cadastre d'une adresse ou d'une référence cadastrale (commune, section, numéro).

- En bref : entrée `{query: "adresse" | "identifiant cadastral" | {insee, section, number}}` ; sortie `{parcels: [{id, address, city, section, number, area_m2, distance_m?}]}` ; lecture seule
- Adresse : géocodée, puis jusqu'à 5 parcelles les plus proches du point trouvé, de la plus proche à la plus lointaine (`distance_m`), avec l'adresse trouvée. Identifiant cadastral à 14 caractères (espaces et minuscules tolérés) ou référence décomposée : la parcelle elle-même ; section complétée à 2 caractères, numéro à 4 chiffres.
- `area_m2` : contenance cadastrale. Aucune parcelle : `parcel_not_found` ; service injoignable : `cadastre_unreachable`.
- Story : S20.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `query` | texte ou ParcelReference | oui | Adresse postale, identifiant cadastral (`21231000AB0123`) ou `{insee, section, number}`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `parcels` | tableau de Candidate | oui | Parcelles candidates, la plus probable en premier. |

Erreurs : `cadastre_unreachable`, `command_not_found`, `invalid_input`, `parcel_not_found`.

Schéma : [`commands/cadastre.search.schema.json`](commands/cadastre.search.schema.json)

## Surface privative (loi Carrez) (`carrez.*`)

Surface privative des lots de copropriété, pièce par pièce, avec la règle `<pays>.surface.carrez`
du référentiel, et attestation PDF par lot.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `carrez.certificate` | read | Écrit l'attestation de surface privative d'un lot en PDF : bien, tableau des pièces, total, date du mesurage, mesureur et mention de méthode. Refusée si la règle n'est pas vérifiée. |
| `carrez.report` | read | Calcule la surface privative (loi Carrez) de chaque lot, pièce par pièce, avec la règle du pays du projet : surface comptée ou motif d'exclusion, déductions et total en m² à deux décimales. |

### `carrez.certificate`

**read** : Écrit l'attestation de surface privative d'un lot en PDF : bien, tableau des pièces, total, date du mesurage, mesureur et mention de méthode. Refusée si la règle n'est pas vérifiée.

- En bref : entrée `{doc, lot_id, surveyor: {name, company?}, survey_date: "AAAA-MM-JJ", output_path, phase?}` ; sortie `{path, pages, bytes, total_m2}`
- PDF/A-2b A4 : projet, adresse du chantier, lot, règle et texte source, tableau des pièces (au sol, comptée, motif), total, date du mesurage et mesureur, mention de méthode (surfaces tirées du modèle, à confirmer par un mesurage sur place), ligne de signature. Texte en traits doublé du texte sélectionnable.
- Refusée tant que la règle de surface privative n'est pas vérifiée (`rule_unverified`, paramètre `rule_id`).
- Erreurs : `doc_not_found`, `lot_not_found`, `lot_not_concerned`, `rule_missing_for_country`, `rule_unverified`, `invalid_input` (date, mesureur vide), `io_error`
- Story : S05.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_id` | texte | oui |  |
| `output_path` | texte | oui | Fichier `.pdf` écrit. |
| `phase` | `existing`, `projected` | non | État mesuré : projeté (par défaut) ou existant. |
| `survey_date` | texte | oui | Date du mesurage `AAAA-MM-JJ`. |
| `surveyor` | Surveyor | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui |  |
| `pages` | entier (min 0) | oui |  |
| `path` | texte | oui |  |
| `total_m2` | nombre | oui | Surface Carrez attestée, en m² à deux décimales. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `lot_not_concerned`, `lot_not_found`, `rule_missing_for_country`, `rule_unverified`.

Schéma : [`commands/carrez.certificate.schema.json`](commands/carrez.certificate.schema.json)

### `carrez.report`

**read** : Calcule la surface privative (loi Carrez) de chaque lot, pièce par pièce, avec la règle du pays du projet : surface comptée ou motif d'exclusion, déductions et total en m² à deux décimales.

- En bref : entrée `{doc, lot_ids?, phase?: "projected"|"existing"}` ; sortie `{rule: {id, verified}, phase, lots: [{lot_id, number, name?, kind, concerned, reason_key?, measured_mm2, total_mm2, total_m2, rooms: [{room_id, name, level_id, level_name, floor_mm2, area_mm2, area_m2, included, reason_key?, deductions: [{reason_key, area_mm2}]}]}], warnings: [{code, rule_id?, room_id?}]}`
- Base : contour de la pièce au nu intérieur (S05.1) : murs, cloisons et embrasures de portes et fenêtres sont déjà hors du contour. Déductions de la règle : escaliers et trémies d'escalier (`reason.stairs`), gaines (`reason.ducts`), trémies de vide ; puis parties de hauteur sous `min_height` (`reason.height_below_min`).
- Exclusions : pièce d'usage exclu par la règle (cave, garage : `reason.carrez.excluded_use`), pièce non fermée (`reason.carrez.not_closed`), lot sous `min_lot_area` (`reason.carrez.small_lot`, total 0, `measured_mm2` garde la somme), lot ni logement ni local professionnel (`concerned: false`, `reason.carrez.not_concerned`).
- `total_m2` et `area_m2` : arrondis au centième de m².
- `warnings` : `rule_unverified`, `height_assumed` (pièce sans plafond : hauteur du niveau), `room_not_closed`.
- Erreurs : `doc_not_found`, `lot_not_found`, `rule_missing_for_country`
- Story : S05.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_ids` | tableau de texte ou `null` | non | Lots à mesurer ; absent : tous. |
| `phase` | `existing`, `projected` | non | État mesuré : projeté (par défaut) ou existant. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lots` | tableau de CarrezLot | oui |  |
| `phase` | `existing`, `projected` | oui |  |
| `rule` | RuleRef | oui |  |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`, `rule_missing_for_country`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command carrez.report '{}'
```

Sortie de la commande :

```json
{
  "lots": [],
  "phase": "projected",
  "rule": {
    "id": "fr.surface.carrez",
    "verified": true
  },
  "warnings": []
}
```

Schéma : [`commands/carrez.report.schema.json`](commands/carrez.report.schema.json)

## Plafonds (`ceiling.*`)

Plafond d'une pièce : un ou plusieurs pans inclinés. Un pan part d'une ligne basse (deux points)
à une hauteur basse et monte du côté **gauche** de la ligne (du premier vers le second point),
avec une pente en degrés ou une hauteur haute atteinte à une distance donnée de la ligne basse.
En chaque point, la hauteur est celle du pan le plus bas, plafonnée par `max_height` (partie
plate). Sans plafond, la pièce a un plafond plat à la hauteur sous plafond du niveau. Le seuil des
surfaces (1,80 m en France) vient du référentiel : règle `<pays>.surface.habitable`, paramètre
`min_height`, à la date de dernière modification du projet ; la vue plan trace la ligne de ce
seuil (pointillés) dans les pièces à plafond incliné.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `ceiling.below` | read | Renvoie la partie d'une pièce sous un seuil de hauteur (par défaut celui du référentiel) et sa surface. |
| `ceiling.check` | read | Liste les fenêtres, portes, lucarnes et fenêtres de toit coupées par le plafond de leur pièce, avec la hauteur de plafond qui les dégage. |
| `ceiling.height_at` | read | Renvoie la hauteur sous plafond d'une pièce en un point. |
| `ceiling.set` | write | Définit le plafond d'une pièce : pans inclinés (ligne basse, hauteur basse, pente ou hauteur haute) et hauteur maximale. |

### `ceiling.below`

**read** : Renvoie la partie d'une pièce sous un seuil de hauteur (par défaut celui du référentiel) et sa surface.

- En bref : entrée `{doc, room_id, threshold?}` ; partie de la pièce dont la hauteur est sous le seuil (par défaut celui du référentiel) ; sortie `{room_id, threshold, rule_id?, polygon, area, warnings}` ; `polygon` = anneaux remplis pair-impair, `area` en mm² ; sert aux surfaces habitable et Carrez (S05.2, S05.6)
- Erreurs : `doc_not_found`, `room_not_found`, `rule_missing_for_country`, `invalid_input`
- Story : S04.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `room_id` | texte | oui |  |
| `threshold` | nombre ou `null` | non | Seuil en mm ; par défaut celui du référentiel (`<pays>.surface.habitable`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area` | nombre | oui | Surface de cette partie en mm². |
| `polygon` | tableau de tableau de tableau de nombre | oui | Partie de la pièce sous le seuil : anneaux remplis pair-impair, en mm. |
| `room_id` | texte | oui |  |
| `rule_id` | texte ou `null` | non | Règle qui donne le seuil (absente si le seuil est fourni). |
| `threshold` | nombre | oui | Seuil retenu en mm. |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified` si le seuil vient d'une règle non vérifiée. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `room_not_found`, `rule_missing_for_country`.

Schéma : [`commands/ceiling.below.schema.json`](commands/ceiling.below.schema.json)

### `ceiling.check`

**read** : Liste les fenêtres, portes, lucarnes et fenêtres de toit coupées par le plafond de leur pièce, avec la hauteur de plafond qui les dégage.

- En bref : entrée `{doc, level_id?}` ; sortie `{issues: [{kind, value, limit, object_ids, room_id, level_id}]}` ; `opening_cut` : le plafond de la pièce `room_id`, ou son faux plafond, passe à `limit` mm devant l'ouverture (`object_ids`), dont le haut est à `value` mm, la plus petite hauteur qui la dégage ; `above_roof` : le plafond de la pièce monte à `value` mm là où le dessous du toit (`object_ids`), rangé dans ce niveau ou un autre, n'est qu'à `limit` mm, lucarnes à part ; repris par `checks.run`
- Le plafond n'est jamais déplacé : c'est à l'utilisateur de le monter ou de baisser l'ouverture. En 3D, un plafond en pente s'arrête de lui-même au bord des lucarnes et des fenêtres de toit
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `issues` | tableau de Issue | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command ceiling.check '{}'
```

Sortie de la commande :

```json
{
  "issues": []
}
```

Schéma : [`commands/ceiling.check.schema.json`](commands/ceiling.check.schema.json)

### `ceiling.height_at`

**read** : Renvoie la hauteur sous plafond d'une pièce en un point.

- En bref : entrée `{doc, room_id, point: [x, y]}` ; sortie `{height}` en mm
- Erreurs : `doc_not_found`, `room_not_found`, `point_outside_room`
- Story : S04.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `point` | tableau de nombre | oui | Point `[x, y]` en mm dans le repère du niveau. |
| `room_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `height` | nombre | oui | Hauteur sous plafond en mm. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `point_outside_room`, `room_not_found`.

Schéma : [`commands/ceiling.height_at.schema.json`](commands/ceiling.height_at.schema.json)

### `ceiling.set`

**write** : Définit le plafond d'une pièce : pans inclinés (ligne basse, hauteur basse, pente ou hauteur haute) et hauteur maximale.

- En bref : entrée `{doc, room_id, planes: [{low_line: [[x, y], [x, y]], low_height, slope_deg? | high_height? + high_line_offset?}], max_height?}` ; `planes` vide : plafond plat ; sortie `{room_id, min_height, max_height}` ; inverse : `room.restore`
- Erreurs : `doc_not_found`, `room_not_found`, `invalid_input` (hauteur négative, pente hors de 0 à 89°, ligne basse de longueur nulle, ni pente ni hauteur haute)
- Story : S04.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `max_height` | nombre ou `null` | non | Hauteur maximale en mm (partie plate, REQ-05). |
| `planes` | tableau de PlaneInput | oui | Pans du plafond ; vide : plafond plat à la hauteur sous plafond du niveau. |
| `room_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `max_height` | nombre | oui | Hauteur sous plafond maximale dans la pièce, en mm. |
| `min_height` | nombre | oui | Hauteur sous plafond minimale dans la pièce, en mm. |
| `room_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `room_not_found`.

Schéma : [`commands/ceiling.set.schema.json`](commands/ceiling.set.schema.json)

## Contrôles réunis (`checks.*`)

Tous les contrôles du projet dans une seule liste (S24.13) : chaque commande de contrôle se
déclare par la marque `x-plancraft-check` de son schéma d'entrée (`output` : forme de sa sortie,
`findings`, `issues` ou `checks` ; `each` : champ d'identifiant itéré sur une catégorie d'objets ;
`severity` : gravité d'un contrôle en échec). Aujourd'hui : `rules.check`, `stair.check` (pour
chaque escalier), `plumb.check`, `kitchen.check` (conseils). Un contrôle ajouté plus tard n'a
qu'à poser la marque.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `checks.run` | read | Exécute tous les contrôles du projet (règles, escaliers, réseaux, ergonomie) et rend leurs résultats dans une liste commune : source, gravité, message, objets, règle, valeur et limite. |

### `checks.run`

**read** : Exécute tous les contrôles du projet (règles, escaliers, réseaux, ergonomie) et rend leurs résultats dans une liste commune : source, gravité, message, objets, règle, valeur et limite.

- En bref : entrée `{doc, sources?: [commande], severity_min?: "advice"|"warning"|"error", level_id?}` ; sortie `{findings: [{source, severity, message_key, params, object_ids, level_id?, rule_id?, rule_status?, value?, limit?, unit?}], failed_checks: [{source, code}], ran: [commande], warnings: [{code, jurisdiction?, source?, rule_ids?, edition?}], rules?: {evaluated, not_evaluated, out_of_profile}}` ; requête
- Gravités : `error`, `warning`, sinon conseil (`info` des règles, `recommendation` de la cuisine) ; résultats triés des erreurs aux conseils
- Messages : clé du contrôle (`finding-below-min`…) ou `checks-<domaine>-<code>` (`checks-stair-riser-too-high`, `checks-plumb-counter-slope`…) ; valeurs et limites relayées, aucun seuil dans la commande
- `rule_status` : statut de la règle citée au référentiel (`verified`, `unverified`)
- Un contrôle en erreur va dans `failed_checks` ; les autres résultats restent
- `level_id` : passé aux contrôles qui le prennent, escaliers de ce niveau seulement, résultats d'autres niveaux écartés
- `warnings` : `no_regulatory_check` quand le projet est sans pays (ses conseils ne sont pas un contrôle réglementaire) ou que le référentiel n'a aucune règle pour sa juridiction ; `nothing_evaluated` quand aucun objet n'a été comparé à une règle, sinon `profile_missing` quand toutes les règles ont servi faute de profil réglementaire ; avec `source`, avertissements repris d'un contrôle qui a quelque chose à contrôler (`elec.check` : `rule_unverified`, `edition_to_determine`, `rule_missing_for_country`), un par code
- `rules` : règles évaluées, non évaluées et hors profil de `rules.check`, quand il a été exécuté
- Erreurs : `doc_not_found`, `invalid_input`
- Story : S24.13

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau : transmis aux contrôles qui le prennent, résultats d'autres niveaux écartés. |
| `severity_min` | `warning`, `error` ou `advice` ou `null` | non | Gravité minimale gardée. |
| `sources` | tableau de texte ou `null` | non | Seulement ces commandes de contrôle (`stair.check`…). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `failed_checks` | tableau de FailedCheck | oui |  |
| `findings` | tableau de Finding | oui |  |
| `ran` | tableau de texte | oui | Contrôles exécutés. |
| `rules` | RulesCoverage ou `null` | non | Présent quand `rules.check` a été exécuté. |
| `warnings` | tableau de RunWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command checks.run '{"sources":["stair.check"]}'
```

Sortie de la commande :

```json
{
  "failed_checks": [],
  "findings": [],
  "ran": [
    "stair.check"
  ],
  "warnings": []
}
```

Schéma : [`commands/checks.run.schema.json`](commands/checks.run.schema.json)

## Registre (`command.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `command.audit` | read | Contrôle la complétude des commandes du registre : exemples, exemples rejoués, messages d'erreur traduits, mode, annulation et résumés ; rend les manques de chaque commande. |
| `command.describe` | read | Décrit une commande : schémas d'entrée et de sortie, codes d'erreur. |
| `command.list` | read | Liste toutes les commandes du registre, triées par nom. |
| `command.sequence` | write | Exécute une suite de commandes dans l'ordre (annulation d'une commande suivie de la détection des pièces). |

### `command.audit`

**read** : Contrôle la complétude des commandes du registre : exemples, exemples rejoués, messages d'erreur traduits, mode, annulation et résumés ; rend les manques de chaque commande.

- En bref : entrée `{names?, checks?}` ; sortie `{commands: [{name, missing: [{check, detail, excepted}]}], total, failing}` ; contrôles `example`, `example_run` (sortie validée contre le schéma), `error_key` et `summary` (fr, en), `mode` (`data/modes/marks.json`), `inverse` (exemple puis inverse : projet identique) ; manques admis listés dans `data/registry/audit_exceptions.json` (raison et story de suivi obligatoires) ; `plancraft docs audit --check` échoue en CI sur tout manque hors exceptions
- Story : S26.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `checks` | tableau de texte ou `null` | non | Contrôles faits (`example`, `example_run`, `error_key`, `mode`, `inverse`, `summary`) ; absents : tous. |
| `names` | tableau de texte ou `null` | non | Commandes contrôlées ; absentes : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `commands` | tableau de Audited | oui | Une ligne par commande contrôlée, dans l'ordre des noms. |
| `failing` | entier (min 0) | oui | Commandes qui ont au moins un manque hors exceptions. |
| `total` | entier (min 0) | oui | Nombre de commandes contrôlées. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command command.audit '{"checks":["summary","mode"],"names":["command.list"]}'
```

Sortie de la commande :

```json
{
  "commands": [
    {
      "missing": [],
      "name": "command.list"
    }
  ],
  "failing": 0,
  "total": 1
}
```

Schéma : [`commands/command.audit.schema.json`](commands/command.audit.schema.json)

### `command.describe`

**read** : Décrit une commande : schémas d'entrée et de sortie, codes d'erreur.

- En bref : entrée `{name}` ; sortie `{name, kind, summary_key, input_schema, output_schema, errors, long_running, examples, confirms}` ; `confirms` : points de validation `{id, question_key, choices: [{id, label_key}], default, preview}` (S02.7)
- Story : S02.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `name` | texte | oui | Nom de la commande à décrire. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `confirms` | tableau de DescribedConfirm | non | Points où la commande demande une validation (S02.7/REQ-08). |
| `errors` | tableau de texte | oui |  |
| `examples` | tableau de DescribedExample | non | Exemples d'appel (S02.5) : entrée et sortie attendue. |
| `input_schema` | valeur JSON | oui |  |
| `kind` | `read`, `write`, `session` | oui |  |
| `long_running` | booléen | non | Commande longue, servie en tâche aux clients MCP qui le demandent (S02.6/REQ-02). |
| `name` | texte | oui |  |
| `output_schema` | valeur JSON | oui |  |
| `summary_key` | texte | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/command.describe.schema.json`](commands/command.describe.schema.json)

### `command.list`

**read** : Liste toutes les commandes du registre, triées par nom.

- En bref : entrée `{trade?, tools?}` ; sortie `{commands: [{name, kind, summary_key, tools?}], tools?}` triées par nom ; `tools` : outils de l'interface qui exécutent la commande `{id, trade, icon, rank, level, shortcut?, defaults?, gesture, host?, fills}` (S14.9, S24.1) ; `gesture` : `point`, `host`, `segment`, `polyline`, `polygon`, `rectangle` ou `apply` ; `fills` : champs du schéma d'entrée remplis par le geste ; avec `tools: true`, la sortie ajoute la liste plate des outils `{command, id, …}` triée par métier puis rang, absent si aucun ; `trade` ne garde que les commandes ayant un outil de ce métier (`structure`, `openings`, `rooms`, `electricity`, `water`, `kitchen_bath`, `dimensions`, `layout`)
- Story : S02.1, S14.9, S24.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `tools` | booléen | non | Rend aussi la liste à plat des outils, avec leur commande et leur geste (S24.1/REQ-02). |
| `trade` | texte ou `null` | non | Seulement les commandes qui déclarent un outil de ce métier (S14.9/REQ-02) : `structure`, `openings`, `rooms`, `electricity`, `water`, `kitchen_bath`, `dimensions`, `layout`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `commands` | tableau de ListedCommand | oui |  |
| `tools` | tableau de ListedTool | non | Outils déclarés, triés par métier puis rang ; seulement avec `tools: true`. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/command.list.schema.json`](commands/command.list.schema.json)

### `command.sequence`

**write** : Exécute une suite de commandes dans l'ordre (annulation d'une commande suivie de la détection des pièces).

- En bref : entrée `{doc, steps: [{command, input}]}` ; exécute les étapes dans l'ordre sur le document `doc` (qui remplace celui de chaque étape), hors historique ; sert d'annulation à une commande modifiante suivie de la détection des pièces (inverse de la commande, puis `room.restore`) ; sortie `{steps}`
- Story : S05.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé ; remplace le document de chaque étape. |
| `steps` | tableau de Inverse | oui | Commandes à exécuter dans l'ordre, chacune `{command, input}`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `steps` | entier (min 0) | oui | Nombre d'étapes exécutées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `outside_project`, `step_not_allowed`.

Schéma : [`commands/command.sequence.schema.json`](commands/command.sequence.schema.json)

## Rapports d'incident (`crash.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `crash.report` | read | Liste les rapports d'incident écrits sur cet ordinateur (rien n'est envoyé). |

### `crash.report`

**read** : Liste les rapports d'incident écrits sur cet ordinateur (rien n'est envoyé).

- En bref : entrée `{}` ; sortie `{reports: [{path, created_at, version}], issue_url}` ; rapports `crash/<ms>.txt` écrits par le crochet de panique de l'application et de la CLI (version, système, message nettoyé, pile d'appel sans chemins, 50 dernières commandes sans arguments), du plus récent au plus ancien ; `issue_url` : formulaire de ticket prérempli (version, système), le rapport est joint à la main ; rien n'est envoyé ; lecture seule
- Story : S25.10

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `issue_url` | texte | oui | Formulaire de ticket à préremplir pour signaler (le rapport est joint à la main). |
| `reports` | tableau de CrashReport | oui | Rapports écrits sur cet ordinateur, du plus récent au plus ancien. Rien n'est envoyé. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/crash.report.schema.json`](commands/crash.report.schema.json)

## Décence et habitabilité (`decency.*`)

Contrôle du logement décent, pièce principale par pièce principale, avec la règle de décence du
pays du projet (référentiel, INV-7) et, s'il y en a, la règle plus stricte d'un pack régional.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `decency.check` | read | Contrôle, logement par logement, qu'une pièce principale atteint les seuils de surface et de hauteur, ou de volume, de la règle de décence du pays (règle locale plus stricte comprise), avec la valeur mesurée et le seuil de chaque critère. |

### `decency.check`

**read** : Contrôle, logement par logement, qu'une pièce principale atteint les seuils de surface et de hauteur, ou de volume, de la règle de décence du pays (règle locale plus stricte comprise), avec la valeur mesurée et le seuil de chaque critère.

- En bref : entrée `{doc, lot_id?, phase?: "projected"|"existing"}` ; sortie `{rule_ids, sources: [{rule_id, jurisdiction, verified}], thresholds?: {min_area, min_ceiling_height, min_volume}, dwellings: [{lot_id?, number?, ok, main_room_id?, rooms: [{room_id, name, ok, criteria: [{key, unit, measured, threshold, ok}]}]}], warnings: [{code, rule_id?, room_id?, name?}]}`
- Logements : un par lot d'habitation (`dwelling`), ou le projet entier s'il n'est pas divisé ; avec `lot_id`, ce lot seul. Pièces principales possibles : séjour, salle à manger, chambre, bureau et pièces sans usage ; les pièces non fermées sont ignorées et signalées.
- Critères (`area` en m², `ceiling_height` en mm, `volume` en m³) mesurés sur la partie habitable de la pièce : surface habitable de `surface.report` ; plus basse hauteur sous plafond de la partie à au moins la hauteur minimale de la surface habitable ; volume intégré sous le plafond (rampants compris, pas surface × hauteur maximale). Pièce conforme : surface et hauteur atteintes, ou volume atteint. Seuils compris (marge de 0,001 m² ou m³ et 0,01 mm pour l'arrondi des contours de pièces), les trois critères sur une même pièce. Logement conforme : une pièce principale conforme au moins (`main_room_id`, la plus grande).
- Règle locale (REQ-03) : pour chaque seuil, la valeur la plus stricte des packs de la juridiction du projet et de ses parents (`sources`).
- `warnings` : `rule_unverified` (décence ou surface habitable), `rule_missing_for_country` (sans règle : pas de logements), `profile_not_rental` (profil réglementaire autre que `rental`, ou absent ; résultats donnés quand même), `local_rules_to_check` (critère national seul, aucune règle locale dans les packs : règlement sanitaire départemental à vérifier), `individual_leases_not_covered` (colocation à baux individuels : critères propres, non contrôlés) ; par pièce principale possible : `height_assumed` (sans plafond défini, hauteur du niveau retenue : à mesurer sur place) et `room_not_closed` (pièce ignorée).
- Erreurs : `doc_not_found`, `lot_not_found`
- Story : S05.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_id` | texte ou `null` | non | Un seul lot ; absent : tous les logements. |
| `phase` | `existing`, `projected` | non | État contrôlé : projeté (par défaut) ou existant. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dwellings` | tableau de Dwelling | oui |  |
| `rule_ids` | tableau de texte | oui |  |
| `sources` | tableau de RuleSource | oui |  |
| `thresholds` | Thresholds ou `null` | non | Absents sans règle de décence pour le pays. |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command decency.check '{}'
```

Sortie de la commande :

```json
{
  "dwellings": [
    {
      "ok": false,
      "rooms": []
    }
  ],
  "rule_ids": [
    "fr.decence.main_room",
    "fr.surface.habitable"
  ],
  "sources": [
    {
      "jurisdiction": "FR",
      "rule_id": "fr.decence.main_room",
      "verified": true
    }
  ],
  "thresholds": {
    "min_area": 9.0,
    "min_ceiling_height": 2200.0,
    "min_volume": 20.0
  },
  "warnings": [
    {
      "code": "profile_not_rental"
    },
    {
      "code": "local_rules_to_check"
    },
    {
      "code": "individual_leases_not_covered"
    }
  ]
}
```

Schéma : [`commands/decency.check.schema.json`](commands/decency.check.schema.json)

## Désordres de visite (`defect.*`)

Désordres constatés lors d'une visite (S21.3) : repères numérotés posés sur le plan d'un niveau,
avec type, gravité (1 à 3), commentaire, photos et direction de prise de vue. Les photos sont
rangées telles quelles dans le paquet du projet (ressources, empreinte SHA-256) ; seuls les
exports en retirent les métadonnées. Repères dessinés en rouge dans toutes les vues en plan et
les feuilles (catégories `defect`, `defect_mark`, calque PDF « Désordres »).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `defect.add` | write | Pose sur le plan un repère de désordre numéroté (type, gravité, commentaire, photos, direction de prise de vue). |
| `defect.delete` | write | Retire un désordre ; les autres gardent leur numéro. |
| `defect.list` | read | Liste les désordres par numéro, avec leurs photos et leur commentaire. |
| `defect.restore` | write | Remet les désordres et les ressources du projet (annulation). |
| `defect.update` | write | Modifie un désordre : position, type, gravité, commentaire, photos ou direction de prise de vue. |

### `defect.add`

**write** : Pose sur le plan un repère de désordre numéroté (type, gravité, commentaire, photos, direction de prise de vue).

- En bref : entrée `{doc, level_id, position: [x, y], kind, severity: 1|2|3, wall_id?, comment?, photos?: [chemin], asset_ids?: [ressource], asset_names?: {ressource: nom}, view_dir_deg?, defect_id?}` ; sortie `{defect_id, number, photos, wall_id?}`
- `kind` : `crack`, `damp`, `alignment`, `mould`, `wood`, `equipment`, `other` ; numéro = plus grand du projet + 1
- Photos PNG, JPEG, WebP ou TIFF ; le rejeu désigne les photos par leur ressource (`asset_ids`), avec leur nom de fichier (`asset_names`), sans relire les fichiers
- Chaque photo est décodée à l'ajout, par fichier ou par ressource : une image que le décodeur ne lit pas (PNG coupé, par exemple) est refusée au lieu de manquer au rapport de visite ; un JPEG coupé après son en-tête reste lisible, sa fin en gris. Rétablir et rejouer ne refont pas ce contrôle (S24.19)
- `view_dir_deg` : degrés, sens trigonométrique depuis l'axe +X, ramenés dans `[0, 360)` ; flèche dessinée depuis le repère
- Erreurs : `unsupported_image` (`/photos/i`, `/asset_ids/i`), `level_not_found`, `asset_not_found`, `asset_too_large`, `file_not_found`, `invalid_input` (gravité hors 1 à 3)
- `wall_id` (S24.19) : mur auquel le désordre est rattaché ; absent, le mur dont l'épaisseur est à moins de 200 mm du point ; `null`, aucun. La position donnée n'est pas déplacée. Erreurs : `wall_not_found` ; `invalid_input` (`/wall_id`) si le point est au-delà des bouts du mur
- Un désordre rattaché suit son mur : déplacé, tourné ou retourné (la direction de prise de vue tourne aussi, même quand le mur pivote parce que `wall.offset` décale son voisin), changé de niveau, épaissi (il reste à la même distance de la face) ; étiré, il garde sa distance au départ du mur, comme les ouvertures, et reste au bout d'un mur devenu plus court ; coupé, il va au morceau qui le porte ; réuni, au mur gardé ; mur supprimé, il reste noté à sa place, libre. L'annulation rend l'état d'avant
- Copier un mur ne copie pas ses désordres : ils restent sur le mur d'origine
- Un désordre d'un projet au format v69 ou antérieur reste libre et garde sa position ; `defect.update` avec `wall_id` ou `position` le rattache. Rejouer une opération enregistrée avant le rattachement donne un désordre libre
- Annulation : `defect.restore`
- Outil Désordre de l'application (`defect-add`, S24.19) : un clic pose le repère au point visé, sans accrochage, rattaché au mur cliqué, puis le sélectionne
- Story : S21.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_ids` | tableau de texte | non | Photos déjà dans le projet (`asset.add`), jointes avant celles de `photos`. |
| `asset_names` | objet | non | Nom de fichier des photos de `asset_ids`, par ressource (rejeu). |
| `comment` | texte ou `null` | non |  |
| `defect_id` | texte ou `null` | non | Identifiant imposé (rejeu). |
| `doc` | texte | oui | Document visé. |
| `kind` | `crack`, `damp`, `alignment`, `mould`, `wood`, `equipment`, `other` | oui |  |
| `level_id` | texte | oui |  |
| `photos` | tableau de texte | non | Photos à joindre : fichiers de l'hôte (PNG, JPEG, WebP, TIFF). |
| `position` | tableau de nombre | oui | Position en plan `[x, y]`, en mm. |
| `severity` | entier (min 0, max 255) | oui | Gravité : 1 (mineure), 2 (moyenne), 3 (grave). |
| `view_dir_deg` | nombre ou `null` | non | Direction de prise de vue en plan, en degrés, sens trigonométrique depuis l'axe +X. |
| `wall_id` | texte ou `null` | non | Mur auquel rattacher le désordre : il le suivra. Absent : le mur le plus proche, à moins de 200 mm ; `null` : aucun, le désordre garde sa position. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defect_id` | texte | oui |  |
| `number` | entier (min 0) | oui | Numéro du repère. |
| `photos` | tableau de texte | oui | Photos jointes (ressources du projet). |
| `wall_id` | texte ou `null` | non | Mur auquel le désordre est rattaché ; absent : désordre libre. |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `level_not_found`, `unsupported_image`, `wall_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command defect.add '{"kind":"crack","level_id":"01a24f84-4c00-7000-8000-000000000002","position":[1000,1000],"severity":2}'
```

Sortie de la commande :

```json
{
  "defect_id": "01a24f84-4c00-7000-8000-000000000003",
  "number": 1,
  "photos": []
}
```

Schéma : [`commands/defect.add.schema.json`](commands/defect.add.schema.json)

### `defect.delete`

**write** : Retire un désordre ; les autres gardent leur numéro.

- En bref : entrée `{doc, defect_id}` ; sortie `{}` ; les photos restent dans le paquet (`asset.remove` les retire une fois plus aucun désordre ne s'en sert)
- Erreur : `defect_not_found`
- Story : S21.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defect_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `defect_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/defect.delete.schema.json`](commands/defect.delete.schema.json)

### `defect.list`

**read** : Liste les désordres par numéro, avec leurs photos et leur commentaire.

- En bref : entrée `{doc, level_id?}` ; sortie `{defects: [{defect_id, number, level_id, position, wall_id?, room_id?, room_name?, kind, kind_label, severity, comment?, photos: [{asset_id, media_type, name?}], view_dir_deg?}]}` par numéro ; ce que l'interface montre au clic d'un repère
- `room_id`, `room_name` (S24.19) : pièce calculée d'après la position ; un repère sur un mur va à la pièce la plus proche à moins de 500 mm
- Story : S21.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau ; absent : tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defects` | tableau de ListedDefect | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command defect.list '{}'
```

Sortie de la commande :

```json
{
  "defects": []
}
```

Schéma : [`commands/defect.list.schema.json`](commands/defect.list.schema.json)

### `defect.restore`

**write** : Remet les désordres et les ressources du projet (annulation).

- En bref : annulation des commandes `defect.*` (désordres et ressources du projet remis)
- Story : S21.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `assets` | objet | oui | Ressources du projet à remettre. |
| `defects` | tableau de Defect | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command defect.restore '{"assets":{},"defects":[]}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/defect.restore.schema.json`](commands/defect.restore.schema.json)

### `defect.update`

**write** : Modifie un désordre : position, type, gravité, commentaire, photos ou direction de prise de vue.

- En bref : entrée `{doc, defect_id, position?, wall_id?, kind?, severity?, comment?, add_photos?, asset_ids?, asset_names?, remove_photos?, view_dir_deg?}` ; sortie `{defect_id, photos, wall_id?}`
- `wall_id` comme dans `defect.add` ; absent, une nouvelle `position` choisit le mur le plus proche, sinon rien ne change ; `null` détache
- `comment` vide efface le commentaire, `view_dir_deg: null` efface la direction ; le numéro ne change pas
- Erreurs : `defect_not_found`, `unsupported_image`, `invalid_input`
- Story : S21.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `add_photos` | tableau de texte | non | Photos à ajouter : fichiers de l'hôte. |
| `asset_ids` | tableau de texte | non | Photos à ajouter, déjà dans le projet. |
| `asset_names` | objet | non | Nom de fichier des photos de `asset_ids`, par ressource (rejeu). |
| `comment` | texte ou `null` | non | Commentaire ; vide : effacé. |
| `defect_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `kind` | `crack`, `damp`, `alignment`, `mould`, `wood`, `equipment`, `other` ou `null` | non |  |
| `position` | tableau de nombre ou `null` | non |  |
| `remove_photos` | tableau de texte | non | Photos à retirer du repère (ressources). |
| `severity` | entier ou `null` (min 0, max 255) | non |  |
| `view_dir_deg` | nombre ou `null` | non | Direction de prise de vue ; `null` l'efface. |
| `wall_id` | texte ou `null` | non | Mur auquel rattacher le désordre : il le suivra. Absent : inchangé, ou le mur le plus proche si `position` est donnée ; `null` : détaché. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defect_id` | texte | oui |  |
| `photos` | tableau de texte | oui | Photos du repère après modification (ressources). |
| `wall_id` | texte ou `null` | non | Mur auquel le désordre est rattaché ; absent : désordre libre. |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `defect_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `unsupported_image`, `wall_not_found`.

Schéma : [`commands/defect.update.schema.json`](commands/defect.update.schema.json)

## Description (`description.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `description.edit` | write | Corrige un paragraphe du descriptif ; il est marqué corrigé et gardé aux régénérations. |
| `description.export` | read | Écrit le descriptif des travaux en DOCX, ODT ou Markdown. |
| `description.generate` | write | Compose le descriptif des travaux depuis le modèle, par niveau et par pièce (finitions, équipements, travaux), en gardant les paragraphes corrigés et en signalant ceux dont la source a changé. |
| `description.restore` | write | Remet le descriptif des travaux (annulation de la génération et des corrections). |

### `description.edit`

**write** : Corrige un paragraphe du descriptif ; il est marqué corrigé et gardé aux régénérations.

- En bref : entrée `{doc, paragraph_id, text}` ; sortie `{paragraph_id}` ; inverse : `description.restore`
- Le paragraphe est marqué corrigé (`edited`) et n'est plus à relire (`stale` levé)
- Erreurs : `paragraph_not_found`
- Story : S11.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `paragraph_id` | texte | oui | Paragraphe corrigé (`description.generate`). |
| `text` | texte | oui | Nouveau texte. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `paragraph_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `paragraph_not_found`.

Schéma : [`commands/description.edit.schema.json`](commands/description.edit.schema.json)

### `description.export`

**read** : Écrit le descriptif des travaux en DOCX, ODT ou Markdown.

- En bref : entrée `{doc, path, format: "docx"|"odt"|"md"}` ; sortie `{path, bytes}` ; sans annulation (fichier écrit)
- Titre du document, un titre par niveau, un sous-titre par pièce, un paragraphe par rubrique ; DOCX (A4, styles de titres) et ODT écrits sans bibliothèque tierce, relus par LibreOffice en test ; Markdown CommonMark
- Sans descriptif enregistré : descriptif généré à la volée (état projeté)
- Erreurs : `write_failed`
- Story : S11.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `docx`, `odt`, `md` | oui | `docx`, `odt` ou `md`. |
| `path` | texte | oui | Fichier écrit. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui |  |
| `path` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `write_failed`.

Schéma : [`commands/description.export.schema.json`](commands/description.export.schema.json)

### `description.generate`

**write** : Compose le descriptif des travaux depuis le modèle, par niveau et par pièce (finitions, équipements, travaux), en gardant les paragraphes corrigés et en signalant ceux dont la source a changé.

- En bref : entrée `{doc, language?, phase?}` ; sortie `{sections: [{level_id, name, rooms: [{room_id, name, paragraphs: [{paragraph_id, rubric, text, edited?, stale?}]}]}], stale: [paragraph_id]}` ; inverse : `description.restore` (descriptif précédent)
- Texte composé par gabarits de phrases traduisibles (catalogue `phrase`), sans modèle génératif ; langue : demandée, sinon celle du descriptif, sinon celle du projet
- Par pièce, une rubrique par fait connu : `floor`, `walls`, `ceiling` (finitions affectées, S06.7), `equipment` (objets posés dans la pièce : noms de la bibliothèque, sinon nombre par sorte), `works` (murs, cloisons, portes et fenêtres démolis ou neufs qui bordent la pièce, S16.2) ; pièce sans rien : rubrique `empty` et phrase neutre
- `phase` : `projected` (par défaut) ou `existing` (état avant travaux, sans rubrique travaux)
- Régénération : un paragraphe corrigé (`description.edit`) garde son texte ; si les faits qui l'ont produit ont changé, il est signalé `stale` et listé dans `stale` ; un paragraphe non corrigé suit le modèle ; un paragraphe corrigé dont la pièce a disparu est gardé et signalé
- Identifiant de paragraphe : `<pièce>/<rubrique>`
- Erreurs : `invalid_input` (langue sans catalogue)
- Story : S11.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `language` | texte ou `null` | non | Langue des phrases (`fr`, `en`) ; par défaut celle du descriptif, sinon du projet. |
| `phase` | `existing`, `projected` ou `null` | non | `projected` (par défaut, avec les travaux) ou `existing` (état avant travaux). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `sections` | tableau de LevelSection | oui | Paragraphes par niveau et par pièce. |
| `stale` | tableau de texte | oui | Paragraphes corrigés dont la source a changé : à relire (REQ-05). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command description.generate '{}'
```

Sortie de la commande :

```json
{
  "sections": [],
  "stale": []
}
```

Schéma : [`commands/description.generate.schema.json`](commands/description.generate.schema.json)

### `description.restore`

**write** : Remet le descriptif des travaux (annulation de la génération et des corrections).

- En bref : entrée `{doc, description?}` ; sortie `{}` ; remet le descriptif (annulation de `description.generate` et `description.edit`)
- Story : S11.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `description` | Description ou `null` | non | Descriptif à remettre ; absent : aucun. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command description.restore '{}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/description.restore.schema.json`](commands/description.restore.schema.json)

## Diagnostic (`diagnostic.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `diagnostic.add` | write | Rattache au projet un diagnostic (type, date, usage, résultat, lot, rapport joint) et rend sa fin de validité. |
| `diagnostic.delete` | write | Retire un diagnostic du projet. |
| `diagnostic.list` | read | Liste les diagnostics avec leur fin de validité, leur statut et les alertes d'expiration. |
| `diagnostic.restore` | write | Remet les diagnostics et les ressources du projet (annulation). |
| `diagnostic.update` | write | Modifie un diagnostic : type, date, usage, résultat, lot ou rapport joint. |

### `diagnostic.add`

**write** : Rattache au projet un diagnostic (type, date, usage, résultat, lot, rapport joint) et rend sa fin de validité.

- En bref : entrée `{doc, type, date, usage?: "sale"|"rental", result?, below_threshold?, lot_id?, file_path?, asset_id?}` ; sortie `{diagnostic_id, valid_until?, file?}` ; inverse : `diagnostic.restore` (diagnostics et ressources précédents)
- 9 types : `asbestos` (amiante), `lead` (plomb), `termites`, `electrical`, `gas`, `dpe`, `risks` (état des risques), `sanitation` (assainissement), `measurement` (mesurage) ; usage par défaut : vente
- Fin de validité calculée à la lecture avec la règle `<pays>.diagnostics.<type>` du référentiel (S18.14), jamais enregistrée : version en vigueur à la date du diagnostic, sinon celle du jour (anciens DPE). Fin **exclue** (le diagnostic n'est plus valable ce jour-là), en mois calendaires
- Plomb `below_threshold` : sans limite de durée ; amiante en vente fait avant la date du référentiel : à refaire ; amiante et mesurage : sans terme ; termites et assainissement en location : non exigés ; âge de l'installation (électricité, gaz) non contrôlé
- Rapport joint (PDF, PNG, JPEG, WebP) rangé dans les ressources du paquet sous son empreinte SHA-256 ; le rejeu le désigne par `asset_id` sans relire le fichier
- Erreurs : `unknown_diagnostic_type`, `lot_not_found`, `unsupported_media_type`, `asset_too_large`, `file_not_found`, `invalid_input` (date illisible)
- Story : S21.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte ou `null` | non | Rapport déjà dans le projet (`asset.add`), à la place de `file_path`. |
| `below_threshold` | booléen | non | Aucune valeur au-dessus des seuils (plomb : validité sans limite de durée). |
| `date` | texte | oui | Date de réalisation `AAAA-MM-JJ`. |
| `diagnostic_id` | texte ou `null` | non | Identifiant imposé (rejeu). |
| `doc` | texte | oui | Document visé. |
| `file_path` | texte ou `null` | non | Rapport à joindre : fichier de l'hôte (PDF, PNG, JPEG, WebP). |
| `lot_id` | texte ou `null` | non | Lot concerné ; absent : tout le bien. |
| `result` | texte ou `null` | non | Résultat résumé, en texte libre. |
| `type` | texte | oui | Type de diagnostic : `asbestos`, `lead`, `termites`, `electrical`, `gas`, `dpe`, `risks`, `sanitation` ou `measurement` ; un autre type est refusé (`unknown_diagnostic_type`). |
| `usage` | `sale`, `rental` | non | Usage ; absent : vente. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `diagnostic_id` | texte | oui |  |
| `file` | texte ou `null` | non | Rapport joint (ressource du projet). |
| `valid_until` | texte ou `null` | non | Fin de validité (exclue) à la date du jour ; absente : sans limite de durée, non exigé pour cet usage ou sans règle pour ce pays. |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `lot_not_found`, `unknown_diagnostic_type`, `unsupported_media_type`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command diagnostic.add '{"date":"2025-01-10","type":"electrical","usage":"sale"}'
```

Sortie de la commande :

```json
{
  "diagnostic_id": "01a24f84-4c00-7000-8000-000000000003",
  "valid_until": "2028-01-10"
}
```

Schéma : [`commands/diagnostic.add.schema.json`](commands/diagnostic.add.schema.json)

### `diagnostic.delete`

**write** : Retire un diagnostic du projet.

- En bref : entrée `{doc, diagnostic_id}` ; sortie `{}` ; inverse : `diagnostic.restore`
- Erreurs : `diagnostic_not_found`
- Story : S21.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `diagnostic_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `diagnostic_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/diagnostic.delete.schema.json`](commands/diagnostic.delete.schema.json)

### `diagnostic.list`

**read** : Liste les diagnostics avec leur fin de validité, leur statut et les alertes d'expiration.

- En bref : entrée `{doc, lot_id?}` ; sortie `{today, diagnostics: [{id, type, date, usage, valid_until, status, days_left?, note?, rule_id?, result?, lot_id?, file?}], alerts: [{diagnostic_id, type, status, valid_until}]}` ; lecture seule
- Statuts à la date de l'horloge : `valid`, `expiring_soon` (fin dans moins de 30 jours), `expired` (à partir du jour de la fin), `not_required`, `unknown` (pas de règle pour ce pays)
- `alerts` : diagnostics `expiring_soon` ou `expired` ; `lot_id` : ce lot et les diagnostics de tout le bien
- Story : S21.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_id` | texte ou `null` | non | Seulement les diagnostics de ce lot et ceux de tout le bien. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `alerts` | tableau de Alert | oui | Diagnostics expirés ou dont la fin est dans moins de 30 jours. |
| `diagnostics` | tableau de ListEntry | oui | Diagnostics par type puis par date. |
| `today` | texte | oui | Date du jour utilisée pour les statuts. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command diagnostic.list '{}'
```

Sortie de la commande :

```json
{
  "alerts": [],
  "diagnostics": [],
  "today": "2026-12-07"
}
```

Schéma : [`commands/diagnostic.list.schema.json`](commands/diagnostic.list.schema.json)

### `diagnostic.restore`

**write** : Remet les diagnostics et les ressources du projet (annulation).

- En bref : entrée `{doc, diagnostics, assets}` ; sortie `{}` ; remet les diagnostics et les ressources (annulation des commandes `diagnostic.*`)
- Story : S21.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `assets` | objet | oui | Ressources du projet à remettre. |
| `diagnostics` | tableau de Diagnostic | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command diagnostic.restore '{"assets":{},"diagnostics":[]}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/diagnostic.restore.schema.json`](commands/diagnostic.restore.schema.json)

### `diagnostic.update`

**write** : Modifie un diagnostic : type, date, usage, résultat, lot ou rapport joint.

- En bref : entrée `{doc, diagnostic_id, type?, date?, usage?, result?, below_threshold?, lot_id?, file_path?, asset_id?, remove_file?}` ; sortie `{diagnostic_id, file?}` ; inverse : `diagnostic.restore`
- `result` vide : effacé ; `lot_id: null` : tout le bien
- Erreurs : `diagnostic_not_found`, `unknown_diagnostic_type`, `lot_not_found`, `unsupported_media_type`
- Story : S21.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte ou `null` | non | Nouveau rapport, déjà dans le projet. |
| `below_threshold` | booléen ou `null` | non |  |
| `date` | texte ou `null` | non |  |
| `diagnostic_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `file_path` | texte ou `null` | non | Nouveau rapport : fichier de l'hôte. |
| `lot_id` | texte ou `null` | non | Lot ; `null` : tout le bien. |
| `remove_file` | booléen | non | Retire le rapport joint. |
| `result` | texte ou `null` | non | Résultat résumé ; vide : effacé. |
| `type` | texte ou `null` | non | Type de diagnostic (voir `diagnostic.add`). |
| `usage` | `sale`, `rental` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `diagnostic_id` | texte | oui |  |
| `file` | texte ou `null` | non | Rapport joint après modification (ressource du projet). |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `diagnostic_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `lot_not_found`, `unknown_diagnostic_type`, `unsupported_media_type`.

Schéma : [`commands/diagnostic.update.schema.json`](commands/diagnostic.update.schema.json)

## Cotes (`dimension.*`)

Cotation automatique (S07.1). Le projet garde, par niveau (vue plan) ou par élévation, les options
de la cotation automatique et le style des cotes (`dimensions` du projet) ; les cotes sont
recalculées depuis les murs et les ouvertures à chaque lecture : elles suivent toujours le modèle,
et relancer `dimension.auto` ne remplace que les cotes automatiques. `view_id` désigne une vue plan
de la session (son niveau actif) ou une élévation. En plan, quatre côtés selon les axes principaux
du bâtiment, trois chaînes par côté de l'intérieur vers l'extérieur (ouvertures, décrochements,
hors tout), une face de biais cotée parallèlement à elle-même ; en élévation, hauteurs des niveaux
et allège et hauteur de chaque baie vue. Les textes sont placés sans se recouvrir : glissés le long
de la cote, passés de l'autre côté de la ligne ou au-delà d'une extrémité, sinon éloignés avec une
ligne de rappel.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `dimension.anchor_at` | read | Donne l'accroche d'objet la plus proche du curseur (extrémité, coin ou milieu d'un mur, bord ou milieu d'une ouverture) dans la tolérance, sinon le point libre. |
| `dimension.auto` | write | Cote automatiquement un niveau en plan ou une élévation (chaînes extérieures, pièces, ouvertures, hauteurs) ; relancée, elle ne remplace que les cotes automatiques. |
| `dimension.auto_style` | write | Règle le style des cotes d'une vue : extrémités, taille des textes, unité, arrondi, écart des chaînes. |
| `dimension.create` | write | Pose une cote manuelle (linéaire, angulaire ou de rayon) accrochée aux objets ou à des points libres ; elle suit les objets. |
| `dimension.delete` | write | Supprime une cote manuelle ou un repère d'altitude. |
| `dimension.list` | read | Renvoie les cotes automatiques d'une vue, calculées depuis le modèle. |
| `dimension.restore` | write | Remet la cotation des vues (annulation des commandes de cotation). |
| `dimension.temporary` | read | Donne les cotes temporaires d'un mur (longueur, distances aux murs parallèles voisins) ou d'une ouverture (largeur, distances aux extrémités du mur), sans rien enregistrer. |
| `dimension.update` | write | Modifie le décalage, le texte forcé ou l'orientation d'une cote manuelle. |

### `dimension.anchor_at`

**read** : Donne l'accroche d'objet la plus proche du curseur (extrémité, coin ou milieu d'un mur, bord ou milieu d'une ouverture) dans la tolérance, sinon le point libre.

- En bref : entrée `{doc, view_id, point, tolerance_mm, screen_filters?}` ; sortie `{anchor?: {object_id, ref}, point}` : accroche d'objet la plus proche du point dans la tolérance (extrémités, coins et milieu des murs ; bords et milieu des ouvertures), au point exact de l'objet ; au-delà, pas d'`anchor` et le point donné revient tel quel (point libre). `screen_filters: true` ignore les objets masqués à l'écran (S24.21). Élévation : points libres seulement. L'interface convertit sa tolérance de 10 px écran en mm selon le zoom. Lecture seule
- Outils du métier Cotation (S24.10) : `dimension` (linéaire, Tab change l'orientation), `dimension-angular` (deux murs non parallèles), `dimension-radius` (trois points), `annotation-text` (champ de texte en place), `annotation-leader` (cible puis texte), `level-mark` ; geste `anchors`. Le décalage d'une cote posée à la souris est la distance du troisième clic, ramenée en mm papier à l'échelle de la vue
- Story : S24.10

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `point` | tableau de nombre | oui | Point sous le curseur, en mm de la vue (`[u, z]` dans une élévation). |
| `screen_filters` | booléen | non | Ignore les objets masqués à l'écran (`view.visibility.set`) ; sans ce choix, tout objet du niveau peut servir d'accroche. |
| `tolerance_mm` | nombre (min 0.0) | oui | Distance maximale entre le curseur et le point d'accroche, en mm du projet. |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif) ou identifiant d'élévation. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `anchor` | PickedAnchor ou `null` | non | Accroche d'objet la plus proche dans la tolérance ; absente : point libre. |
| `point` | tableau de nombre | oui | Point d'accroche (celui de l'objet) ou point libre donné. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command dimension.anchor_at '{"point":[3980.0,1500.0],"tolerance_mm":100.0,"view_id":"plan"}'
```

Sortie de la commande :

```json
{
  "point": [
    3980.0,
    1500.0
  ]
}
```

Schéma : [`commands/dimension.anchor_at.schema.json`](commands/dimension.anchor_at.schema.json)

### `dimension.auto`

**write** : Cote automatiquement un niveau en plan ou une élévation (chaînes extérieures, pièces, ouvertures, hauteurs) ; relancée, elle ne remplace que les cotes automatiques.

- En bref : entrée `{doc, view_id, exterior?, interior?, openings?, opening_heights?}` (options vraies par défaut) ; sortie `{created, removed}` (cotes et notes automatiques après et avant) ; inverse : `dimension.restore`
- `opening_heights` écrit près de chaque fenêtre « largeur × hauteur / all. allège » (`120 × 125 / all. 95`).
- Story : S07.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `exterior` | booléen ou `null` | non | Chaînes extérieures (défaut : oui). |
| `interior` | booléen ou `null` | non | Deux dimensions intérieures par pièce (défaut : oui). |
| `opening_heights` | booléen ou `null` | non | Largeur × hauteur et allège près des fenêtres (défaut : oui). |
| `openings` | booléen ou `null` | non | Largeur et position des ouvertures (défaut : oui). |
| `view_id` | texte | oui | Vue cotée : vue plan (son niveau actif) ou identifiant d'élévation. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | entier (min 0) | oui | Cotes et notes automatiques de la vue après la commande. |
| `removed` | entier (min 0) | oui | Cotes et notes automatiques remplacées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `view_not_found`, `wall_not_found`.

Schéma : [`commands/dimension.auto.schema.json`](commands/dimension.auto.schema.json)

### `dimension.auto_style`

**write** : Règle le style des cotes d'une vue : extrémités, taille des textes, unité, arrondi, écart des chaînes.

- En bref : entrée `{doc, view_id, arrow?: "tick"|"arrow"|"dot", text_mm?, unit?: "cm"|"mm"|"m", precision?, offset_mm?}` ; sortie `{view_id, style}` ; inverse : `dimension.restore`
- Style par défaut : traits obliques, textes de 2,5 mm, chaînes tous les 8 mm (mm papier), unité d'affichage du projet (centimètres en France) au pas de 1. `precision` est le pas d'arrondi dans l'unité ; une demi-unité s'arrondit au-dessus (3425 mm au centimètre : `343`).
- Story : S07.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `arrow` | `tick`, `arrow`, `dot` ou `null` | non | Extrémités des lignes de cote : `tick` (trait oblique), `arrow`, `dot`. |
| `doc` | texte | oui | Document visé. |
| `offset_mm` | nombre ou `null` | non | Distance entre le bâtiment et la première chaîne, puis entre chaînes, en mm papier. |
| `precision` | nombre ou `null` | non | Pas d'arrondi dans l'unité (1 : au centimètre près en `cm`). |
| `text_mm` | nombre ou `null` | non | Hauteur des textes en mm sur le papier. |
| `unit` | `mm`, `cm`, `m` ou `null` | non | Unité des valeurs : `cm`, `mm` ou `m`. |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif) ou identifiant d'élévation. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `style` | DimensionStyle | oui | Style appliqué. |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `view_not_found`.

Schéma : [`commands/dimension.auto_style.schema.json`](commands/dimension.auto_style.schema.json)

### `dimension.create`

**write** : Pose une cote manuelle (linéaire, angulaire ou de rayon) accrochée aux objets ou à des points libres ; elle suit les objets.

- En bref : entrée `{doc, view_id, kind: "linear"|"angular"|"radius", anchors: [{object_id, ref?} | {point}], orientation?: "aligned"|"horizontal"|"vertical", offset_mm?, override_text?}` ; sortie `{dimension_id, value}` (mm, ou degrés pour une cote angulaire) ; inverse : `dimension.restore`
- Cote manuelle (S07.2) : deux accroches (linéaire), deux murs (angulaire, `object_id` sans `ref`), trois points d'un arc (rayon). `ref` d'un mur : `start`, `end` (ligne tracée), `start_left`, `start_right`, `end_left`, `end_right` (coins des faces, raccords compris), `center` ; d'une ouverture : `start`, `end`, `center`. Un point libre ne suit pas les objets. Valeur et position recalculées à chaque lecture ; supprimer un objet accroché supprime la cote dans la même opération (une annulation remet les deux). Dans une élévation, accroches par points libres `[u, z]` seulement.
- `offset_mm` : décalage de la ligne de cote en mm papier (8 par défaut ; positif à gauche de la direction de cote), rayon de l'arc d'une cote angulaire. `override_text` s'affiche souligné à la place de la valeur.
- Story : S07.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `anchors` | tableau de Anchor | oui | Deux accroches (linéaire), deux murs (angulaire), trois points d'un arc (rayon). Chaque accroche : `{object_id, ref?}` ou `{point: [x, y]}`. |
| `dimension_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `kind` | `linear`, `angular`, `radius` | oui |  |
| `offset_mm` | nombre ou `null` | non | Décalage de la ligne de cote en mm papier (défaut 8 ; signé) ; rayon de l'arc d'une cote angulaire. |
| `orientation` | `aligned`, `horizontal`, `vertical` ou `null` | non | Cote linéaire : `aligned` (défaut), `horizontal`, `vertical`. |
| `override_text` | texte ou `null` | non | Texte affiché à la place de la valeur (REQ-09). |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif) ou identifiant d'élévation. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimension_id` | texte | oui |  |
| `value` | nombre | oui | Valeur mesurée : mm (linéaire, rayon) ou degrés (angulaire). |

Erreurs : `anchor_not_found`, `command_not_found`, `dimension_empty`, `doc_not_found`, `invalid_input`, `layer_locked`, `view_not_found`.

Schéma : [`commands/dimension.create.schema.json`](commands/dimension.create.schema.json)

### `dimension.delete`

**write** : Supprime une cote manuelle ou un repère d'altitude.

- En bref : entrée `{doc, dimension_id}` (cote manuelle ou repère d'altitude) ; sortie `{}` ; inverse : `dimension.restore`
- Story : S07.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimension_id` | texte | oui | Cote manuelle ou repère d'altitude. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `dimension_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`.

Schéma : [`commands/dimension.delete.schema.json`](commands/dimension.delete.schema.json)

### `dimension.list`

**read** : Renvoie les cotes automatiques d'une vue, calculées depuis le modèle.

- En bref : entrée `{doc, view_id}` ; sortie `{target_id, auto?, style, dimensions: {dimensions: [{kind, a, b, line, value, label: {text, at, angle, height, width, leader?, forced?}, objects, id?, arc?}], notes: [{object_id, label}]}, manual: {dimensions, marks: [{id, at, elevation, label}]}}`
- `kind` : `exterior_openings`, `exterior_steps`, `exterior_overall`, `interior`, `opening`, `level_heights`, `opening_heights` ; cotes manuelles (S07.2) : `linear`, `angular`, `radius`. Points en mm du niveau, ou `[u, z]` du dessin d'une élévation.
- Story : S07.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif) ou identifiant d'élévation. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `auto` | AutoDimensions ou `null` | non | Options de la cotation automatique ; absentes : pas de cotation automatique. |
| `dimensions` | Dimensions | oui | Cotes automatiques calculées, en mm du plan (ou `[u, z]` du dessin d'une élévation). |
| `manual` | Dimensions | oui | Cotes manuelles et repères d'altitude (S07.2), calculés depuis leurs accroches. |
| `style` | DimensionStyle | oui |  |
| `target_id` | texte | oui | Niveau ou élévation coté. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`, `wall_not_found`.

Schéma : [`commands/dimension.list.schema.json`](commands/dimension.list.schema.json)

### `dimension.restore`

**write** : Remet la cotation des vues (annulation des commandes de cotation).

- En bref : inverse commun des commandes `dimension.*` : remet la cotation de toutes les vues
- Story : S07.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimensions` | objet | oui | Cotation des vues du projet à remettre. |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`.

Schéma : [`commands/dimension.restore.schema.json`](commands/dimension.restore.schema.json)

### `dimension.temporary`

**read** : Donne les cotes temporaires d'un mur (longueur, distances aux murs parallèles voisins) ou d'une ouverture (largeur, distances aux extrémités du mur), sans rien enregistrer.

- En bref : entrée `{doc, object_id}` (mur ou ouverture) ; sortie `{level_id, dimensions: [{id, value, from, to, other_id?}]}` ; lecture seule, rien n'est enregistré
- `id` : mur `length` (ligne tracée), `neighbor_left`, `neighbor_right` (distance libre, face à face, au mur parallèle le plus proche de chaque côté du tracé, mesurée au milieu de la partie commune ; `other_id` : ce mur) ; ouverture `width`, `offset_start`, `offset_end` (du début du mur au tableau, du tableau à la fin du mur). Valeurs en mm, points en mm du niveau.
- Pour piloter une cote, l'interface appelle `wall.update` ou `opening.update` avec la valeur voulue (outil `TemporaryTool` de la vue plan) : longueur → fin du mur déplacée, début fixe ; distance à un voisin → mur sélectionné déplacé parallèlement ; largeur → bord de départ fixe ; distance à une extrémité → ouverture déplacée.
- Story : S07.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `object_id` | texte | oui | Objet sélectionné : mur ou ouverture. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimensions` | tableau de TemporaryDimension | oui |  |
| `level_id` | texte | oui | Niveau de l'objet. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/dimension.temporary.schema.json`](commands/dimension.temporary.schema.json)

### `dimension.update`

**write** : Modifie le décalage, le texte forcé ou l'orientation d'une cote manuelle.

- En bref : entrée `{doc, dimension_id, offset_mm?, override_text?: texte|null, orientation?}` ; sortie `{dimension_id}` ; inverse : `dimension.restore`
- Une orientation qui mesurerait zéro est refusée (`dimension_empty`) : la cote ne se verrait plus
- Calque des cotes verrouillé : poser, modifier, supprimer une cote ou un repère et régler la cotation automatique sont refusés (`layer_locked`) ; une cote part quand même avec le mur qu'elle mesure. De même, calque des textes verrouillé, pour les textes, repères fléchés et légendes
- Story : S07.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimension_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `offset_mm` | nombre ou `null` | non | Décalage de la ligne de cote en mm papier. |
| `orientation` | `aligned`, `horizontal`, `vertical` ou `null` | non | Cote linéaire : `aligned`, `horizontal`, `vertical`. |
| `override_text` | texte ou `null` | non | Texte forcé ; `null` : la valeur revient. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimension_id` | texte | oui |  |

Erreurs : `command_not_found`, `dimension_empty`, `dimension_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`.

Schéma : [`commands/dimension.update.schema.json`](commands/dimension.update.schema.json)

## Portes (`door.*`)

Une porte est une ouverture rangée dans son mur hôte (voir `opening.*` pour la modifier, la
retirer ou la lister). `offset` = distance entre le départ de la ligne tracée du mur et le bord du
tableau ; la porte suit le mur quand il est modifié. Le mur est percé sur toute son épaisseur,
toutes couches, entre `offset` et `offset + width` ; un doublage s'y interrompt. Types : `swing`
(battante), `double_swing` (deux vantaux égaux), `sliding_surface` (coulissante en applique, le
long de la face `opens_to`), `pocket` (galandage : logement dans le mur, long d'un vantail, du côté
`hinge_side`, mur d'au moins 100 mm). `hinge_side` : `start` ou `end`, le bord du tableau côté
paumelles ; `opens_to` : `left` ou `right`, la face vers laquelle la porte s'ouvre. Passage libre =
largeur de tableau − 2 × huisserie (`frame`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `door.place` | write | Pose une porte (battante simple ou double, coulissante en applique, à galandage) dans un mur. |

### `door.place`

**write** : Pose une porte (battante simple ou double, coulissante en applique, à galandage) dans un mur.

- En bref : entrée `{doc, wall_id, offset, width, height, kind, hinge_side?, opens_to?, frame?, opening_id?, index?}` (défauts : `start`, `left`, huisserie 0) ; sortie `{opening_id, clear_width}` ; inverse : `opening.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `opening_out_of_wall` (tableau ou logement hors du mur), `opening_overlap` (tableau ou logement sur une autre ouverture du mur ; bord à bord accepté), `wall_too_thin` (galandage dans un mur de moins de 100 mm), `invalid_input` (cotes ≤ 0, huisserie plus large que la moitié du tableau, type inconnu)
- Story : S03.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `frame` | nombre ou `null` (min 0.0) | non | Huisserie en mm de chaque côté du tableau (défaut 0). |
| `height` | nombre | oui | Hauteur de tableau en mm. |
| `hinge_side` | `start`, `end` ou `null` | non | Côté des paumelles ou du logement : `start` (défaut) ou `end`. |
| `index` | entier ou `null` (min 0) | non | Rang parmi les ouvertures du mur (annulation) ; par défaut à la fin. |
| `kind` | `swing`, `double_swing`, `sliding_surface`, `pocket`, `single`, `double`, `tilt_turn`, `sliding`, `fixed`, `french_door`, `free` | oui | `swing`, `double_swing`, `sliding_surface` ou `pocket` (types de portes). |
| `offset` | nombre | oui | Distance en mm entre le départ du mur et le bord du tableau. |
| `opening_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation) ; par défaut un nouveau. |
| `opens_to` | `left`, `right` ou `null` | non | Face vers laquelle la porte s'ouvre ou coulisse : `left` (défaut) ou `right`. |
| `wall_id` | texte | oui | Mur hôte. |
| `width` | nombre | oui | Largeur de tableau en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `clear_width` | nombre | oui | Passage libre en mm (largeur de tableau moins l'huisserie). |
| `opening_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_out_of_wall`, `opening_overlap`, `wall_not_found`, `wall_too_thin`.

Schéma : [`commands/door.place.schema.json`](commands/door.place.schema.json)

## Lucarnes (`dormer.*`)

Lucarnes posées sur un pan de toiture, qu'elles percent (S15.1). La position est le milieu du pied
de la façade, en plan ; la façade est verticale, parallèle à l'égout du pan.

Lucarne pendante, à cheval sur l'égout : quand une fenêtre ou une porte du mur de façade monte dans
la lucarne, elle en est la baie. La façade de la lucarne est percée à son droit, et la lucarne n'a
plus de vitrage propre dès que la baie y monte de 5 cm. Le débord, l'égout, la gouttière et la
sablière s'arrêtent de part et d'autre du mur qui porte la baie ; ce mur doit monter au moins
jusqu'au haut de celle-ci. Si la lucarne est en retrait, le pan continue entre le mur et elle.

`placement: "hanging"` fait tout cela en une commande (S15.6) : la façade se met au nu extérieur du
mur de façade et y reste si le mur bouge ; le mur monte jusqu'à la lucarne sur la largeur de
celle-ci, sans que sa hauteur enregistrée change ; il est compté dans les métrés de mur. La baie
(`bay`) est une vraie ouverture du mur : elle se règle par `opening.update`, suit la lucarne et
disparaît avec elle. Quand le mur bouge, la lucarne suit sa baie. Une façade en plusieurs murs
alignés à 10 mm près monte tout entière jusqu'à la lucarne. Sans `bay` et sans baie qui y monte, le
mur reste plein derrière la lucarne : sa fenêtre est posée devant lui et n'éclaire rien. Une porte
(`kind: "door"`) part du plancher : `sill_mm` y est refusé (`invalid_input`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `dormer.create` | write | Crée une lucarne (jacobine, capucine, rampante, chien-assis, normande, trapèze, à fronton, bombée, œil-de-bœuf ou outeau) ou une terrasse rentrante, qui perce un pan de toiture. |
| `dormer.delete` | write | Supprime une lucarne ; le pan n'est plus percé. |
| `dormer.update` | write | Modifie une lucarne : pan, type, position, largeur, hauteur, pente de son toit. |

### `dormer.create`

**write** : Crée une lucarne (jacobine, capucine, rampante, chien-assis, normande, trapèze, à fronton, bombée, œil-de-bœuf ou outeau) ou une terrasse rentrante, qui perce un pan de toiture.

- En bref : entrée `{doc, roof_id, plane_id, kind: "gable"|"shed"|"reverse"|"hip"|"half_hip"|"trapezoid"|"pediment"|"arched"|"oculus"|"vent", position: [x, y], width_mm, height_mm, slope_deg?, placement?: "roof"|"wall"|"hanging"|"recessed", depth_mm?, floor_mm?, guard_height_mm?, front_overhang_mm?, pediment?: "triangular"|"segmental", rise_mm?, bay?: {kind: "window"|"door", width_mm, height_mm, sill_mm?, opening_id?}, dormer_id?}` ; `gable` jacobine (deux versants, 45° par défaut), `shed` rampante (un tiers de la pente du pan, 5° au moins), `reverse` chien-assis (15°, pente inverse), `hip` capucine (deux versants et une croupe au-dessus de la façade, 45°), `half_hip` normande (45°, demi-croupe qui déborde de `front_overhang_mm` devant la façade, 300 par défaut), `trapezoid` trapèze (un pan et deux joues à 60°, couvertes), `pediment` à fronton (30°, façade plus haute que le toit, fronton triangulaire ou cintré), `arched` bombée (toit en arc de cercle, flèche `rise_mm` d'un quart de la largeur par défaut, la moitié au plus), `oculus` œil-de-bœuf (baie ronde ou ovale de `width_mm` × `height_mm`, entourée de 100 mm de façade), `vent` outeau (triangle ouvert sans vitrage, sous deux versants) ; le toit de chaque forme compte dans les métrés de couverture ; `front_overhang_mm`, `pediment`, `rise_mm`, et `slope_deg` pour une forme sans pente à régler, sont refusés (`invalid_input`) pour une autre forme ; `placement: "wall"` ramène la façade sur la face extérieure du mur de façade, sans couper l'égout tant qu'aucune baie du mur ne monte dans la lucarne ; `placement: "recessed"` creuse une terrasse dans le pan, de `position` (milieu de son bord bas) vers le haut : `width_mm` × `depth_mm` (1500 par défaut), sol à `floor_mm` du plancher du niveau (0 par défaut), garde-corps de `guard_height_mm` au-dessus du sol (0 ou absent : aucun, hauteur non contrôlée), à l'intérieur des murs extérieurs plus hauts que ce sol (sinon `dormer_out_of_plane`), façade au fond percée de `bay` ; `kind` et `height_mm` sont alors sans effet, `rise_mm` est refusé et s'efface, et la pièce sous la terrasse garde sa surface au sol ; sortie `{dormer_id, opening_id?}` ; inverse : `roof.restore`
- Recouvrement : seules comptent les emprises percées dans le pan. Le débord d'une normande passe au-dessus du pan : une fenêtre de toit peut se poser dessous
- Fronton `segmental` : arc jusqu'à 45° de pente ; au-delà, demi-cercle porté par deux montants, jamais plus large que la lucarne
- Erreurs : `doc_not_found`, `roof_not_found`, `dormer_out_of_plane` (emprise hors du pan ou toit qui ne rejoint pas le pan), `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `facade_wall_not_found` (aucun mur de façade sous la lucarne pendante ou à l'aplomb du mur), `bay_out_of_dormer` (baie plus large ou plus haute que la lucarne), `opening_out_of_wall`, `opening_overlap`, `invalid_slope`, `no_exterior_walls`, `invalid_input`
- Story : S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bay` | BayInput ou `null` | non | Baie d'une lucarne pendante, créée dans le mur, ou de la façade du fond d'une rentrante ; au milieu de la lucarne. |
| `depth_mm` | nombre ou `null` | non | Profondeur en plan de la terrasse d'une lucarne `recessed`, en mm (1500 par défaut). |
| `doc` | texte | oui | Document visé. |
| `dormer_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `floor_mm` | nombre ou `null` (min 0.0) | non | Sol de la terrasse au-dessus du plancher du niveau, en mm (0 par défaut). |
| `front_overhang_mm` | nombre ou `null` (min 0.0, max 2000.0) | non | Débord du toit d'une normande devant sa façade, en mm (300 par défaut, 2000 au plus). |
| `guard_height_mm` | nombre ou `null` (min 0.0) | non | Hauteur du garde-corps au-dessus du sol de la terrasse, en mm ; 0 ou absente : aucun. |
| `height_mm` | nombre | oui | Hauteur de la façade au-dessus du pan, en mm. |
| `kind` | `gable`, `shed`, `reverse`, `hip`, `half_hip`, `trapezoid`, `pediment`, `arched`, `oculus`, `vent` | oui | `gable` (jacobine), `shed` (rampante), `reverse` (chien-assis), `hip` (capucine), `half_hip` (normande), `trapezoid` (trapèze), `pediment` (à fronton), `arched` (bombée), `oculus` (œil-de-bœuf : la baie a la largeur et la hauteur données) ou `vent` (outeau). |
| `pediment` | `triangular`, `segmental` ou `null` | non | Fronton d'une lucarne `pediment` : `triangular` (défaut) ou `segmental` (cintré). |
| `placement` | `roof`, `wall`, `hanging`, `recessed` ou `null` | non | `roof` (défaut) : façade posée sur le pan, à `position`. `wall` : façade ramenée à l'aplomb de la face extérieure du mur, en face de `position`. `hanging` : lucarne pendante, sa façade se met au nu extérieur du mur de façade, qui monte jusqu'à elle. `recessed` : terrasse creusée dans le pan depuis `position`, façade au fond ; `kind` et `height_mm` sont alors sans effet. |
| `plane_id` | entier (min 0) | oui | Numéro du côté qui porte le pan percé. |
| `position` | tableau de nombre | oui | Milieu du pied de la façade, en plan `[x, y]`. |
| `rise_mm` | nombre ou `null` | non | Flèche du toit d'une lucarne `arched`, en mm : un quart de la largeur par défaut, la moitié au plus. |
| `roof_id` | texte | oui |  |
| `slope_deg` | nombre ou `null` (max 75) | non | Pente du toit de la lucarne, en degrés ; par défaut 45 (jacobine, capucine, normande), 30 (à fronton), un tiers du pan (rampante et trapèze, 5 au moins) ou 15 (chien-assis). Refusée pour `arched`, `oculus` et `vent`. |
| `width_mm` | nombre | oui | Largeur de la façade, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dormer_id` | texte | oui |  |
| `opening_id` | texte ou `null` | non | Baie créée dans le mur avec une lucarne pendante. |
| `slope_reset` | booléen | non | Vrai si la pente réglée à la main a été remise d'office, le type ayant changé. |

Erreurs : `bay_out_of_dormer`, `command_not_found`, `doc_not_found`, `dormer_out_of_plane`, `facade_wall_not_found`, `invalid_input`, `invalid_slope`, `no_exterior_walls`, `opening_out_of_wall`, `opening_overlap`, `roof_not_found`, `roof_opening_overlap`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command dormer.create '{"bay":{"height_mm":1300,"kind":"window","width_mm":1000},"height_mm":1200,"kind":"gable","placement":"hanging","plane_id":0,"position":[4000,0],"roof_id":"01a24f84-4c00-7000-8000-000000000008","width_mm":1400}'
```

Sortie de la commande :

```json
{
  "dormer_id": "01a24f84-4c00-7000-8000-00000000000a",
  "opening_id": "01a24f84-4c00-7000-8000-00000000000b"
}
```

Schéma : [`commands/dormer.create.schema.json`](commands/dormer.create.schema.json)

### `dormer.delete`

**write** : Supprime une lucarne ; le pan n'est plus percé.

- En bref : entrée `{doc, dormer_id}` ; sortie `{}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `dormer_not_found`
- Story : S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `dormer_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `dormer_not_found`, `invalid_input`.

Schéma : [`commands/dormer.delete.schema.json`](commands/dormer.delete.schema.json)

### `dormer.update`

**write** : Modifie une lucarne : pan, type, position, largeur, hauteur, pente de son toit.

- En bref : entrée `{doc, dormer_id, plane_id?, kind?, position?, width_mm?, height_mm?, slope_deg?, placement?, front_overhang_mm?, pediment?, rise_mm?, depth_mm?, floor_mm?, guard_height_mm?}` ; un changement de `kind` efface les réglages propres à l'ancienne forme ; `placement` prend les mêmes valeurs qu'à la création ; `placement: "roof"` ou `"wall"` retire du mur la baie d'une lucarne pendante ; `slope_deg: null` rend la pente d'office du type, et changer `kind` sans donner `slope_deg` la rend aussi (`slope_reset: true` si une pente réglée est ainsi effacée) ; sortie `{dormer_id, slope_reset?}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `dormer_not_found`, `dormer_out_of_plane`, `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `facade_wall_not_found`, `bay_out_of_dormer`, `opening_out_of_wall`, `opening_overlap`, `invalid_slope`, `no_exterior_walls`, `invalid_input`
- Story : S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth_mm` | nombre ou `null` | non | Profondeur en plan de la terrasse d'une lucarne `recessed`, en mm (1500 par défaut). |
| `doc` | texte | oui | Document visé. |
| `dormer_id` | texte | oui |  |
| `floor_mm` | nombre ou `null` (min 0.0) | non | Sol de la terrasse au-dessus du plancher du niveau, en mm (0 par défaut). |
| `front_overhang_mm` | nombre ou `null` (min 0.0, max 2000.0) | non | Débord du toit d'une normande devant sa façade, en mm (300 par défaut, 2000 au plus). |
| `guard_height_mm` | nombre ou `null` (min 0.0) | non | Hauteur du garde-corps au-dessus du sol de la terrasse, en mm ; 0 ou absente : aucun. |
| `height_mm` | nombre ou `null` | non |  |
| `kind` | `gable`, `shed`, `reverse`, `hip`, `half_hip`, `trapezoid`, `pediment`, `arched`, `oculus`, `vent` ou `null` | non |  |
| `pediment` | `triangular`, `segmental` ou `null` | non | Fronton d'une lucarne `pediment` : `triangular` (défaut) ou `segmental` (cintré). |
| `placement` | `roof`, `wall`, `hanging`, `recessed` ou `null` | non | `hanging` : la rend pendante. `recessed` : la creuse en terrasse. `roof` : la pose sur le pan. Une lucarne qui n'est plus pendante perd la baie créée avec elle dans le mur. |
| `plane_id` | entier ou `null` (min 0) | non |  |
| `position` | tableau de nombre ou `null` | non |  |
| `rise_mm` | nombre ou `null` | non | Flèche du toit d'une lucarne `arched`, en mm : un quart de la largeur par défaut, la moitié au plus. |
| `slope_deg` | nombre ou `null` (max 75) | non | Pente du toit de la lucarne, en degrés ; `null` ou vide : pente d'office de son type. Absente : gardée, ou d'office si `kind` change. |
| `width_mm` | nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dormer_id` | texte | oui |  |
| `opening_id` | texte ou `null` | non | Baie créée dans le mur avec une lucarne pendante. |
| `slope_reset` | booléen | non | Vrai si la pente réglée à la main a été remise d'office, le type ayant changé. |

Erreurs : `bay_out_of_dormer`, `command_not_found`, `doc_not_found`, `dormer_not_found`, `dormer_out_of_plane`, `facade_wall_not_found`, `invalid_input`, `invalid_slope`, `no_exterior_walls`, `opening_out_of_wall`, `opening_overlap`, `roof_opening_overlap`.

Schéma : [`commands/dormer.update.schema.json`](commands/dormer.update.schema.json)

## Dossier acquéreur (`dossier.*`)

Dossier de vente d'un bien rénové (S11.4) : un PDF qui assemble, dans l'ordre, la page de garde,
le sommaire, les plans de chaque niveau, les surfaces par lot, le descriptif des travaux, les
visuels et les diagnostics. Lecture seule : le projet n'est pas modifié.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `dossier.generate` | read | Assemble le dossier acquéreur en un PDF : page de garde, sommaire, plans existant et projeté, surfaces par lot, descriptif, visuels et diagnostics. |

### `dossier.generate`

**read** : Assemble le dossier acquéreur en un PDF : page de garde, sommaire, plans existant et projeté, surfaces par lot, descriptif, visuels et diagnostics.

- En bref : entrée `{doc, path, template_id?, sections?, renders?, lot_ids?, language?}` ; sortie `{path, pages, missing_sections, warnings}` ; tâche longue par MCP
- Sections : `cover`, `plans`, `surfaces`, `description`, `renders`, `diagnostics` (toutes par défaut) ; une section sans donnée est omise et listée dans `missing_sections`
- Plans : une feuille A4 paysage par niveau, existant puis projeté quand le projet a des phases, légendée au-dessus du cadre ; signets PDF pour chaque partie
- Surfaces : habitable et Carrez par lot (ou pour l'ensemble du bien), méthode et règle citées sous le tableau ; une règle non vérifiée donne l'avertissement `rule_unverified`
- Visuels : images PNG ou JPEG lues sur le disque ; une image marquée comme produite par IA porte une mention visible et donne `ai_generated_render`
- Diagnostics : validité appréciée au jour de génération ; un diagnostic expiré est signalé dans le PDF et donne `diagnostic_expired`
- Gabarit : `standard` seul pour l'instant
- Erreurs : `doc_not_found`, `template_not_found`, `write_failed`, `file_not_found`, `unsupported_image`, `io_error`
- Story : S11.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `language` | texte ou `null` | non | Langue du dossier (`fr`, `en`) ; absente : celle du projet. |
| `lot_ids` | tableau de texte ou `null` | non | Lots du tableau des surfaces ; absents : tous. |
| `path` | texte | oui | Fichier `.pdf` écrit. |
| `renders` | tableau de texte | non | Visuels à joindre (fichiers PNG, JPEG ou WebP de l'hôte) ; le premier sert de visuel principal de la page de garde. |
| `sections` | tableau de `cover`, `plans`, `surfaces`, `description`, `renders`, `diagnostics` ou `null` | non | Sections voulues, dans l'ordre du modèle ; absentes : toutes. |
| `template_id` | texte ou `null` | non | Modèle de dossier ; absent : `standard`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `missing_sections` | tableau de `cover`, `plans`, `surfaces`, `description`, `renders`, `diagnostics` | oui | Sections demandées omises faute de données (REQ-09). |
| `pages` | entier (min 0) | oui | Pages du PDF, attributions comprises. |
| `path` | texte | oui |  |
| `warnings` | tableau de DossierWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `template_not_found`, `unsupported_image`, `write_failed`.

Schéma : [`commands/dossier.generate.schema.json`](commands/dossier.generate.schema.json)

## Faux plafonds (`dropceiling.*`)

Un faux plafond (S04.6) couvre une pièce (`room_id` : son contour suit la pièce tant qu'elle
existe) ou un contour libre (`level_id` + `points`), à `height` mm au-dessus du plancher fini ;
cette hauteur devient la hauteur sous plafond de la zone couverte (`ceiling.height_at`,
`ceiling.below`, surfaces). Sous-face en `type_id` (matériau, défaut `plasterboard`), épaisseur
`thickness` (défaut 50 mm). Le faux plafond, épaisseur comprise, doit rester sous le plafond
porteur le plus bas au-dessus de son contour (plafond de la pièce, rampants compris, sinon
hauteur sous plafond du niveau) : sinon `above_structural_ceiling`. Plan : contour en trait
interrompu ; coupe et 3D : volume de son épaisseur ; métrés : catégorie `drop_ceiling` en m².

| Commande | Nature | Résumé |
| --- | --- | --- |
| `dropceiling.create` | write | Pose un faux plafond sur une pièce ou un contour, à la hauteur donnée sous le plafond porteur. |
| `dropceiling.delete` | write | Retire un faux plafond. |
| `dropceiling.list` | read | Liste les faux plafonds avec leur contour, leur surface et le plafond porteur au-dessus. |
| `dropceiling.restore` | write | Remet un faux plafond tel qu'il était (annulation). |
| `dropceiling.update` | write | Modifie un faux plafond (hauteur, épaisseur, matériau, contour). |

### `dropceiling.create`

**write** : Pose un faux plafond sur une pièce ou un contour, à la hauteur donnée sous le plafond porteur.

- En bref : entrée `{doc, room_id?, level_id?, points?, height, thickness?, type_id?, insulation?, ceiling_id?}` (`room_id`, ou `level_id` et `points`) ; `insulation` : laine minérale posée dessus, 0 à 1000 mm (#696), qui doit tenir sous le plafond porteur ; sortie `{ceiling_id}` ; inverse : `dropceiling.delete`
- Erreurs : `doc_not_found`, `room_not_found`, `level_not_found`, `above_structural_ceiling`, `invalid_input` (cotes ≤ 0, contour de moins de 3 points ou d'aire nulle, matériau inconnu, `room_id` et `points` ensemble ou aucun)
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceiling_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `height` | nombre | oui | Hauteur de la sous-face en mm depuis le plancher fini. |
| `insulation` | nombre ou `null` (min 0.0, max 1000.0) | non | Épaisseur en mm d'isolant (laine minérale) posé sur le faux plafond, au plus 1000 ; 0 : aucun. Il compte dans le rapport et le contrôle thermiques. |
| `level_id` | texte ou `null` | non | Niveau d'un contour libre. |
| `points` | tableau de tableau de nombre ou `null` | non | Contour libre `[[x, y], …]` en mm (au moins trois points). |
| `room_id` | texte ou `null` | non | Pièce couverte ; sinon `level_id` et `points`. |
| `thickness` | nombre ou `null` | non | Épaisseur en mm (défaut 50). |
| `type_id` | texte ou `null` | non | Matériau de la sous-face (défaut : plaque de plâtre). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceiling_id` | texte | oui |  |

Erreurs : `above_structural_ceiling`, `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `room_not_found`.

Schéma : [`commands/dropceiling.create.schema.json`](commands/dropceiling.create.schema.json)

### `dropceiling.delete`

**write** : Retire un faux plafond.

- En bref : entrée `{doc, ceiling_id}` ; sortie `{}` ; inverse : `dropceiling.restore` au même rang
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceiling_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `ceiling_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/dropceiling.delete.schema.json`](commands/dropceiling.delete.schema.json)

### `dropceiling.list`

**read** : Liste les faux plafonds avec leur contour, leur surface et le plafond porteur au-dessus.

- En bref : entrée `{doc, level_id?}` ; sortie `{ceilings: [{ceiling_id, level_id, room_id?, polygon, height, thickness, type_id, insulation, area_m2, structural_height}]}` ; `structural_height` = plafond porteur le plus bas au-dessus du contour
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceilings` | tableau de ListedCeiling | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/dropceiling.list.schema.json`](commands/dropceiling.list.schema.json)

### `dropceiling.restore`

**write** : Remet un faux plafond tel qu'il était (annulation).

- En bref : entrée `{doc, level_id, index?, ceiling}` (faux plafond complet) ; sert d'annulation ; sortie `{}`
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceiling` | DropCeiling | oui | Faux plafond complet : remplace celui de même identifiant, ou est remis au rang donné. |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non | Rang parmi les faux plafonds du niveau ; par défaut à la fin. |
| `level_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/dropceiling.restore.schema.json`](commands/dropceiling.restore.schema.json)

### `dropceiling.update`

**write** : Modifie un faux plafond (hauteur, épaisseur, matériau, contour).

- En bref : entrée `{doc, ceiling_id, height?, thickness?, type_id?, insulation?, points?}` ; `points` remplace le contour et détache le faux plafond de sa pièce ; mêmes contrôles ; sortie `{ceiling_id}` ; inverse : `dropceiling.restore`
- Story : S04.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceiling_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` | non |  |
| `insulation` | nombre ou `null` (min 0.0, max 1000.0) | non | Épaisseur en mm d'isolant (laine minérale) posé sur le faux plafond, au plus 1000 ; 0 : aucun. Il compte dans le rapport et le contrôle thermiques. |
| `points` | tableau de tableau de nombre ou `null` | non | Nouveau contour libre (détache le faux plafond de sa pièce). |
| `thickness` | nombre ou `null` | non |  |
| `type_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ceiling_id` | texte | oui |  |

Erreurs : `above_structural_ceiling`, `ceiling_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/dropceiling.update.schema.json`](commands/dropceiling.update.schema.json)

## Copier, coller, symétrie, réseau (`edit.*`)

Les commandes d'édition travaillent sur une sélection d'identifiants d'un même niveau : murs (avec
leurs baies, niches et doublages), objets posés et appareils électriques. Une baie, une niche ou
un doublage ne se copie qu'avec son mur. Les éléments accrochés à un mur copié suivent la copie ;
ceux dont le mur n'est pas copié deviennent libres et sont listés dans `detached`. Les liaisons
électriques internes à la sélection sont copiées, pas l'affectation aux circuits. Les pièces se
redétectent : les pièces des copies reprennent le nom, l'usage et la couleur de la pièce copiée.
Le presse-papiers vit dans la session (pas dans le document) ; il porte aussi les types de murs,
matériaux et calques utilisés, ajoutés au document cible s'il ne les a pas. Toutes les commandes
d'écriture s'annulent par `edit.restore` et se rejouent sans presse-papiers (l'extrait et les
nouveaux identifiants sont enregistrés dans l'historique).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `edit.array` | write | Répète des éléments en réseau linéaire ou polaire. |
| `edit.clipboard` | read | Décrit le contenu du presse-papiers de session (nombre d'éléments, document d'origine, emprise). |
| `edit.copy` | session | Copie des murs, objets et appareils d'un niveau dans le presse-papiers de session. |
| `edit.delete` | write | Supprime un ensemble d'éléments en une seule opération. |
| `edit.duplicate` | write | Duplique des éléments (comme copier puis coller, sans toucher au presse-papiers). |
| `edit.mirror` | write | Retourne des éléments par symétrie autour d'un axe, sur place ou en copie. |
| `edit.move` | write | Déplace un ensemble d'éléments d'un niveau en une seule opération, sur place ou vers un autre niveau. |
| `edit.paste` | write | Colle le presse-papiers avec de nouveaux identifiants, décalé en plan, sur un niveau de ce document ou d'un autre. |
| `edit.restore` | write | Remet les éléments d'un niveau tels qu'ils étaient (annulation des commandes edit.*). |
| `edit.rotate` | write | Tourne un ensemble d'éléments d'un niveau autour d'un point, en une seule opération. |

### `edit.array`

**write** : Répète des éléments en réseau linéaire ou polaire.

- En bref : entrée `{doc, ids, kind: "linear"|"polar", count, step?, center?, angle?}` ; `count` compte l'original (2 à 500) ; linéaire : décalage `step` entre deux exemplaires ; polaire : rotation `angle` (degrés) autour de `center` ; sortie `{created, detached}`
- Erreurs : `array_too_large` (plus de 500 exemplaires)
- Story : S01.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle` | nombre ou `null` | non | Réseau polaire : angle entre deux exemplaires, en degrés (sens trigonométrique). |
| `center` | tableau de nombre ou `null` | non | Réseau polaire : centre de rotation, en mm. |
| `count` | entier (min 0) | oui | Nombre d'exemplaires, original compris (2 à 500). |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Murs, objets et appareils d'un même niveau. |
| `kind` | `linear`, `polar` | oui |  |
| `new_ids` | tableau de texte ou `null` | non | Rempli par l'historique : identifiants des copies. |
| `step` | tableau de nombre ou `null` | non | Réseau linéaire : vecteur entre deux exemplaires, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | tableau de texte | oui | Éléments créés, exemplaire par exemplaire. |
| `detached` | tableau de texte | oui | Copies décrochées d'un mur qui n'est pas répété. |

Erreurs : `array_too_large`, `command_not_found`, `doc_not_found`, `element_not_found`, `invalid_input`.

Schéma : [`commands/edit.array.schema.json`](commands/edit.array.schema.json)

### `edit.clipboard`

**read** : Décrit le contenu du presse-papiers de session (nombre d'éléments, document d'origine, emprise).

- En bref : sortie `{empty, count?, kinds?, source_doc?}` : contenu du presse-papiers de session
- Story : S01.9

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre ou `null` | non |  |
| `count` | entier (min 0) | oui | Nombre d'éléments dans le presse-papiers (0 s'il est vide). |
| `source_doc` | texte ou `null` | non |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command edit.clipboard '{}'
```

Sortie de la commande :

```json
{
  "count": 0
}
```

Schéma : [`commands/edit.clipboard.schema.json`](commands/edit.clipboard.schema.json)

### `edit.copy`

**session** : Copie des murs, objets et appareils d'un niveau dans le presse-papiers de session.

- En bref : entrée `{doc, ids}` ; remplit le presse-papiers de session ; sortie `{count, kinds}` ; murs et leurs parties, objets, appareils électriques, équipements de chauffage et de ventilation (S19.1)
- Erreurs : `doc_not_found`, `element_not_found`, `invalid_input` (niveaux différents, baie sans son mur)
- Story : S01.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Murs, objets et appareils d'un même niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre | oui | Emprise `[xmin, ymin, xmax, ymax]` en mm. |
| `count` | entier (min 0) | oui | Nombre d'éléments copiés (murs, baies, niches, objets, appareils). |
| `kinds` | objet | oui | Nombre par type : `wall`, `opening`, `niche`, `object`, `device`. |

Erreurs : `command_not_found`, `doc_not_found`, `element_not_found`, `invalid_input`.

Schéma : [`commands/edit.copy.schema.json`](commands/edit.copy.schema.json)

### `edit.delete`

**write** : Supprime un ensemble d'éléments en une seule opération.

- En bref : entrée `{doc, ids}` ; supprime un ensemble en une seule opération par la commande de suppression de chaque élément ; sortie `{deleted}` ; un mur porteur demande confirmation, comme `wall.delete` ; une pièce encore fermée par ses murs est refusée (`invalid_input`) ; une pièce ouverte, dont les murs ont disparu, se retire avec son calepinage, son état chauffé, ses matériaux et son calque ; son plancher et ses faux plafonds deviennent libres, avec leur dernier contour
- Erreurs : `object_not_found`, `layer_locked`, `invalid_input`
- Story : S24.17

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Éléments à supprimer, de tous les niveaux ; tous sauf les pièces encore fermées, qui se redétectent. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `deleted` | tableau de texte | oui | Éléments supprimés, dans l'ordre demandé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `object_not_found`.

Schéma : [`commands/edit.delete.schema.json`](commands/edit.delete.schema.json)

### `edit.duplicate`

**write** : Duplique des éléments (comme copier puis coller, sans toucher au presse-papiers).

- En bref : entrée `{doc, ids, offset}` ; copie et colle sans toucher au presse-papiers ; sortie `{created, detached}`
- Story : S01.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Murs, objets et appareils d'un même niveau. |
| `level_id` | texte ou `null` | non | Niveau cible ; par défaut celui des éléments. |
| `new_ids` | tableau de texte ou `null` | non | Rempli par l'historique : identifiants des copies. |
| `offset` | tableau de nombre | non | Décalage en plan, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | tableau de texte | oui | Éléments créés (murs, objets, appareils), dans l'ordre de l'extrait. |
| `detached` | tableau de texte | oui | Copies accrochées à un mur qui n'a pas été copié, posées libres (REQ-11). |

Erreurs : `command_not_found`, `doc_not_found`, `element_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/edit.duplicate.schema.json`](commands/edit.duplicate.schema.json)

### `edit.mirror`

**write** : Retourne des éléments par symétrie autour d'un axe, sur place ou en copie.

- En bref : entrée `{doc, ids, axis: [[x, y], [x, y]], copy?}` ; sur place (défaut) ou en copie ; les murs gardent leur côté extérieur, les portes changent de côté de charnière ; sur place, les découpes et appareils de cuisine passent de l'autre côté de leur meuble ; sur place, la toiture d'une maison retournée en entier est retournée avec elle ; sortie `{created, changed, detached}`
- Erreurs : `degenerate_axis` (deux points confondus)
- Story : S01.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `axis` | tableau de tableau de nombre | oui | Axe de symétrie : deux points distincts, en mm. |
| `copy` | booléen | non | Vrai : garder les originaux et créer des copies retournées (REQ-07). |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Murs, objets et appareils d'un même niveau. |
| `new_ids` | tableau de texte ou `null` | non | Rempli par l'historique : identifiants des copies. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `changed` | tableau de texte | oui | Éléments retournés sur place (sans `copy`). |
| `created` | tableau de texte | oui | Copies créées (avec `copy`). |
| `detached` | tableau de texte | oui | Éléments décrochés d'un mur qui n'est pas retourné, posés libres. |

Erreurs : `command_not_found`, `degenerate_axis`, `doc_not_found`, `element_not_found`, `invalid_input`, `layer_locked`.

Schéma : [`commands/edit.mirror.schema.json`](commands/edit.mirror.schema.json)

### `edit.move`

**write** : Déplace un ensemble d'éléments d'un niveau en une seule opération, sur place ou vers un autre niveau.

- En bref : entrée `{doc, ids, vector: [dx, dy], level_id?}` (mm) ; déplace un ensemble en une seule opération ; sortie `{moved, detached}` ; un mur emporte ses baies, ses niches et ses doublages, et ce qui lui est accroché ; une baie ou une niche seule glisse le long de son mur ; un élément accroché garde son accroche s'il glisse le long du mur, sinon il est détaché (`detached`) ; un meuble de cuisine emporte ses appareils et leurs découpes ; la toiture suit les murs, et les lucarnes et fenêtres de toit gardent leur place quand tous les murs qu'elle couvre bougent ensemble ; si l'un de ces appareils est sur un calque verrouillé, le déplacement est refusé (`layer_locked`) ; `level_id` change de niveau les murs, objets, appareils et équipements de chauffage et de ventilation
- Erreurs : `object_not_found`, `layer_locked`, `opening_out_of_wall` (baie sortie de son mur), `invalid_input` (pièce, toiture, plan de travail ou dalle du niveau, qui ne se déplacent pas seuls)
- Story : S24.17

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Éléments d'un même niveau : murs, baies et niches, objets, appareils, meubles, escaliers, planchers libres, trémies, tronçons. |
| `level_id` | texte ou `null` | non | Niveau d'arrivée, si les éléments changent de niveau : murs, objets, appareils et équipements de chauffage et de ventilation seulement. |
| `vector` | tableau de nombre | oui | Déplacement en plan, en mm. Une baie choisie sans son mur glisse le long du mur. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `detached` | tableau de texte | oui | Éléments décrochés d'un mur qui n'a pas bougé, posés libres. |
| `moved` | tableau de texte | oui | Éléments déplacés, dans l'ordre demandé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `level_not_found`, `object_not_found`, `opening_out_of_wall`, `opening_overlap`.

Schéma : [`commands/edit.move.schema.json`](commands/edit.move.schema.json)

### `edit.paste`

**write** : Colle le presse-papiers avec de nouveaux identifiants, décalé en plan, sur un niveau de ce document ou d'un autre.

- En bref : entrée `{doc, level_id?, offset: [dx, dy]}` ; sans `level_id`, niveau d'origine s'il existe dans le document, sinon premier niveau ; sortie `{created, detached}`
- Erreurs : `doc_not_found`, `clipboard_empty`, `level_not_found`, `layer_locked`
- Story : S01.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document où coller (le presse-papiers peut venir d'un autre document ouvert). |
| `extract` | Extract ou `null` | non | Rempli par l'historique : extrait collé (le presse-papiers n'est pas conservé). |
| `level_id` | texte ou `null` | non | Niveau cible ; par défaut le niveau d'origine s'il existe dans ce document, sinon le premier niveau. |
| `new_ids` | tableau de texte ou `null` | non | Rempli par l'historique : identifiants des copies, pour un rejeu à l'identique. |
| `offset` | tableau de nombre | non | Décalage en plan, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | tableau de texte | oui | Éléments créés (murs, objets, appareils), dans l'ordre de l'extrait. |
| `detached` | tableau de texte | oui | Copies accrochées à un mur qui n'a pas été copié, posées libres (REQ-11). |

Erreurs : `clipboard_empty`, `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/edit.paste.schema.json`](commands/edit.paste.schema.json)

### `edit.restore`

**write** : Remet les éléments d'un niveau tels qu'ils étaient (annulation des commandes edit.*).

- En bref : remet le niveau touché (murs, pièces, objets, appareils, meubles), les liaisons, les calques, les finitions, les types de murs et matériaux ; inverse des commandes d'édition
- Story : S01.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliances` | tableau de Appliance ou `null` | non | Présents seulement pour l'annulation de `edit.move` et `edit.rotate` (S24.17). |
| `cabinets` | tableau de Cabinet | oui |  |
| `doc` | texte | oui |  |
| `electrical_devices` | tableau de ElecDevice | oui |  |
| `electrical_links` | tableau de ElecLink | oui |  |
| `finishes` | Finishes | oui |  |
| `hvac` | tableau de HvacEquipment ou `null` | non |  |
| `layers` | tableau de DrawingLayer | oui |  |
| `level_id` | texte | oui |  |
| `materials` | tableau de ProjectMaterial | oui |  |
| `object_layers` | objet | oui |  |
| `objects` | tableau de PlacedObject | oui |  |
| `pipes` | tableau de Pipe ou `null` | non |  |
| `room_counter` | entier (min 0) | oui |  |
| `rooms` | tableau de Room | oui |  |
| `slab_openings` | tableau de SlabOpening ou `null` | non |  |
| `slabs` | tableau de Slab ou `null` | non |  |
| `stairs` | tableau de Stair ou `null` | non |  |
| `wall_types` | tableau de WallType | oui |  |
| `walls` | tableau de Wall | oui |  |
| `worktops` | tableau de Worktop ou `null` | non | Plans de travail : leurs découpes suivent un meuble déplacé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/edit.restore.schema.json`](commands/edit.restore.schema.json)

### `edit.rotate`

**write** : Tourne un ensemble d'éléments d'un niveau autour d'un point, en une seule opération.

- En bref : entrée `{doc, ids, center: [x, y], angle_deg}` (sens trigonométrique) ; tourne un ensemble en une seule opération ; la toiture d'une maison tournée en entier tourne avec elle : réglages par côté, faîtage, lucarnes et fenêtres de toit ; un faîtage automatique peut devenir fixe pour garder son sens (maison carrée) : `roof.update` avec `reset: ["ridge_direction"]` le rend automatique ; sortie `{rotated, detached}`
- Erreurs : `object_not_found`, `layer_locked`, `invalid_input` (élément qui ne tourne pas seul : baie, niche, pièce)
- Story : S24.17

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre | oui | Angle en degrés, sens trigonométrique. |
| `center` | tableau de nombre | oui | Centre de la rotation, en mm. |
| `doc` | texte | oui |  |
| `ids` | tableau de texte | oui | Éléments d'un même niveau, comme `edit.move` ; une baie ne tourne qu'avec son mur. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `detached` | tableau de texte | oui | Éléments décrochés d'un mur qui n'a pas tourné, posés libres. |
| `rotated` | tableau de texte | oui | Éléments tournés, dans l'ordre demandé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `object_not_found`.

Schéma : [`commands/edit.rotate.schema.json`](commands/edit.rotate.schema.json)

## Électricité (`elec.*`)

Appareils électriques posés en plan (S08.1), un type par ligne de la légende française des
symboles (`kind`, dans l'ordre de la légende) : commandes `switch`, `double_switch`,
`two_way_switch`, `intermediate_switch` (permutateur), `pilot_light_switch` (à voyant),
`push_button`, `dimmer`, `shutter_control` (volet roulant) ; éclairage `ceiling_light`,
`wall_light`, `spotlight` (spot encastré / projecteur), `batten_light` (réglette),
`waterproof_light` ; prises et courant faible `socket` (bloc de prises multiples : `quantity`),
`switched_socket`, `waterproof_socket`, `rj45`, `tv_socket`, `usb_socket`, `cable_outlet` ;
circuits spécialisés `socket32a`, `hob`, `oven`, `washing_machine`, `dishwasher`, `dryer`,
`water_heater`, `heating_outlet` (chauffage), `ev_charger` ; distribution et sécurité
`distribution_board` (tableau), `communication_box`, `junction_box`, `ventilation` (VMC),
`smoke_detector`, `earth_electrode` (prise de terre) ; libellés `elec-kind-<type>`. Le catalogue
`data/elec/devices.json` donne la pose (murale ou au plafond) et la hauteur de pose par défaut,
valeur usuelle sans portée réglementaire (les contrôles de hauteur relèvent du référentiel de
règles, S08.4).

Accrochage d'un appareil mural (décision du 2026-12-12) : à moins de 200 mm d'une face de mur
(`SNAP_ATTACH_DISTANCE`), ou sur le mur imposé par `wall_id`, il se colle à la face au pied de la
perpendiculaire et regarde vers la pièce (`snap: "attached"`) ; de 200 à 500 mm
(`SNAP_SUGGEST_DISTANCE`), il reste libre à son point (prise de sol, îlot) et la sortie propose la
face la plus proche (`snap: "suggested"`, `suggested_wall_id`, `suggested_point` = pied de la ligne
d'attache) : `elec.update {wall_id: suggested_wall_id}` l'y accroche ; au-delà il reste libre
(`snap: "free"`), orienté par `rotation_deg`. Accroché, il suit son mur quand le mur bouge (même
distance depuis le départ du mur, même face) ; si le mur disparaît, il reste à sa dernière
position, libre.

Hauteur d'un appareil au plafond (décision du 2026-12-12) : celle du plafond de sa pièce à son
point (pente d'un plafond rampant de S04.4 comprise ; hors pièce ou plafond plat, la hauteur sous
plafond du niveau), moins sa `suspension` (luminaire suspendu, en mm). Elle se recalcule quand
l'appareil bouge et après toute commande qui change le plafond, la pièce ou le niveau (annulation
comprise) ; une `height` donnée pour un appareil au plafond est refusée.

Sa pièce se déduit de sa position à chaque lecture. Le plan le dessine avec le symbole de son type,
pris dans le jeu du pays du projet (`data/symbols/<jeu>/elec.json`, le jeu français `fr` à défaut),
dessiné par le projet ; un bloc de plusieurs postes (`quantity` > 1) est un seul symbole suivi de
« ×N ».

Liaisons de commande (S08.2) : une liaison relie une commande à un point qu'elle pilote. Les types
compatibles sont dans `data/elec/links.json` : commandes = interrupteur, double allumage, à voyant,
variateur, va-et-vient, permutateur, bouton-poussoir ; points commandés = points lumineux et prise
commandée ; une commande de volet ne pilote que la sortie de câble d'un volet, qui n'accepte
qu'elle. Le montage d'un point se déduit de ses commandes : boutons-poussoirs = télérupteur
(`impulse`, sans mélange avec d'autres commandes), deux va-et-vient ou plus (permutateurs compris) =
`two_way`, sinon `simple`. Les liaisons sont au niveau du projet (va-et-vient d'escalier entre deux
niveaux) ; le plan dessine un trait courbe de la commande vers chaque point quand les deux sont sur
le niveau affiché. Supprimer un appareil retire ses liaisons dans la même opération ; une liaison
dont un appareil n'existe plus (niveau supprimé) est ignorée.

Circuits et tableau (S08.3) : un tableau (`elec.panel.*`) est au niveau du projet, posé en un point
d'un niveau, avec son nombre de rangées et sa gaine technique (GTL). Il porte ses équipements
(différentiels, parafoudre, recharge de véhicule, contacteur, coffret de communication) et ses
circuits. Un circuit a un usage, une section, un calibre, un différentiel éventuel et les appareils
qu'il alimente ; ses numéros (`C1`, `C2`…) viennent d'un compteur du tableau et ne sont jamais
redonnés. Section, calibre et nombre de points maximal proposés viennent de la règle
`fr.electrical.circuits` du référentiel (édition 2002/A3 avant le 2025-09-01, série 2024 ensuite),
NON vérifiée (avertissement `rule_unverified`) ; sans valeur pour l'usage, il faut les donner. Seuls
les points d'utilisation comptent (points lumineux, prises, sorties spécialisées), selon leur
quantité ; une commande ne se rattache pas à un circuit pour être comptée. Exception, le circuit de
volets, qui compte un point par volet : la sortie de câble du volet, quel que soit le nombre de
commandes qui lui sont reliées ; une commande sans liaison compte pour une sortie non reliée du
circuit, ou à défaut pour un volet non dessiné. `points_uncertain` signale un compte qui repose sur
des volets non dessinés (sauf une commande seule) : relier chaque commande à la sortie de câble de
son volet le rend exact. Le schéma écrit « à confirmer » sous ce compte, et `overloaded` ne regarde
que les volets sûrs (sorties dessinées ou reliées). Le
schéma unifilaire se
calcule à la lecture ; l'identifiant du tableau sert de vue (`view.render`, planches). Le plan
écrit le numéro du circuit près de chaque appareil rattaché, précédé du rang du tableau quand le
projet en a plusieurs (`2.C3`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `elec.autoplace` | write | Pose les prises, points lumineux et commandes qui manquent dans les pièces pour atteindre les minimums de la règle, sans toucher aux appareils existants. |
| `elec.bom` | read | Nomenclature électrique : appareils par type, protections du tableau et longueurs de câble par section, pour le chiffrage. |
| `elec.check` | read | Contrôle l'installation électrique dessinée par rapport aux règles du pays à la date du projet : équipement des pièces, circuits spécialisés, points par circuit, protections. |
| `elec.circuit.assign` | write | Rattache des appareils à un circuit ; un appareil déjà rattaché quitte son circuit. |
| `elec.circuit.create` | write | Crée un circuit dans un tableau ; sans section ni calibre, ceux du référentiel pour l'usage du circuit. |
| `elec.circuit.delete` | write | Supprime un circuit ; son numéro n'est pas redonné. |
| `elec.circuit.list` | read | Liste les circuits avec leurs points comparés au maximum du référentiel, et les points rattachés à aucun circuit. |
| `elec.circuit.unassign` | write | Détache des appareils de leur circuit. |
| `elec.circuit.update` | write | Modifie un circuit : usage, section, calibre, différentiel, repère. |
| `elec.delete` | write | Supprime un appareil électrique. |
| `elec.link` | write | Relie une commande (interrupteur, va-et-vient, permutateur, bouton-poussoir, variateur) aux points lumineux ou prises commandées qu'elle pilote, ou une commande de volet aux sorties de câble de ses volets ; des va-et-vient sur un même point forment un montage va-et-vient, des boutons-poussoirs un montage télérupteur. |
| `elec.link_restore` | write | Remet les liaisons de commande du projet telles qu'elles étaient (annulation). |
| `elec.list` | read | Liste les appareils électriques par pièce, avec type, hauteur et circuit. |
| `elec.panel.add_device` | write | Ajoute un équipement au tableau : interrupteur différentiel, parafoudre, protection de recharge de véhicule, contacteur jour/nuit, coffret de communication. |
| `elec.panel.create` | write | Crée un tableau électrique sur un niveau : position, rangées, gaine technique logement. |
| `elec.panel.delete` | write | Supprime un tableau électrique avec ses équipements et ses circuits. |
| `elec.panel.diagram` | read | Donne le schéma unifilaire d'un tableau, en vue vectorielle à poser sur une feuille. |
| `elec.panel.list` | read | Liste les tableaux électriques avec leurs équipements et leurs circuits. |
| `elec.panel.remove_device` | write | Retire un équipement du tableau ; les circuits d'un différentiel retiré n'en ont plus. |
| `elec.panel.restore` | write | Remet les tableaux électriques tels qu'ils étaient (annulation). |
| `elec.panel.update` | write | Modifie un tableau électrique : nom, niveau, position, rangées, gaine technique. |
| `elec.place` | write | Pose un appareil électrique (prise, commande, point lumineux, point spécialisé) ; un appareil mural s'accroche à la face de mur à moins de 200 mm (proposée jusqu'à 500 mm), un appareil au plafond suit la pente du plafond. |
| `elec.restore` | write | Remet les appareils électriques d'un niveau tels qu'ils étaient (annulation). |
| `elec.route.list` | read | Donne le cheminement électrique de principe : de l'arrivée au tableau, puis du tableau à chaque appareil de circuit, avec les longueurs. |
| `elec.unlink` | write | Retire une liaison de commande. |
| `elec.update` | write | Modifie le type, la position, la hauteur, la suspension ou la quantité d'un appareil électrique. |

### `elec.autoplace`

**write** : Pose les prises, points lumineux et commandes qui manquent dans les pièces pour atteindre les minimums de la règle, sans toucher aux appareils existants.

- En bref : entrée `{doc, room_ids?, kinds?: ["socket"|"light"|"switch"]}` (défaut : toutes les pièces, toutes les sortes) ; pose ce qui manque pour atteindre les minimums que contrôle `elec.check` ; sortie `{placed: [{device_id, room_id, type}], warnings}`
- Les appareils existants sont comptés, jamais déplacés ; le projet est lu dans son état projeté (rien sur un mur démoli)
- Prises : réparties le long des murs de la pièce, à 200 mm au moins d'un angle, hors baies, hors débattement des portes et hors des meubles, objets et appareils posés contre le mur à la hauteur de la prise, 500 mm entre appareils (200 mm si la place manque) ; en cuisine, celles du plan de travail d'abord, à 1 100 mm du sol, au-dessus des meubles bas (les autres aussi quand les meubles prennent le bas des murs) ; en salle d'eau, le plus loin possible des objets posés (les volumes ne sont pas contrôlés)
- Point lumineux : au plafond, au milieu de la pièce
- Commandes : à 150 mm de chaque porte, côté poignée ; dans une circulation, une commande sert les portes à moins de 2 m ; deux commandes : va-et-vient, au-delà : permutateurs. Elles ne sont pas reliées aux lampes : `elec.link`
- Avertissements : `insufficient_wall_space` (`room_id`, `room`), `room_usage_undefined` (`rooms`, pièces limitées au minimum commun), `bathroom_zones_unchecked` (`rooms`, salles d'eau qui reçoivent un appareil), `rule_unverified`, `rule_missing_for_country`
- `device_ids` : identifiants imposés à l'enregistrement, pour un rejeu exact ; refusés s'ils sont répétés ou déjà pris ; annulation en une étape
- Pour montrer la pose avant de la faire : `proposal.create` avec `elec.autoplace` pour étape ; c'est ce que fait le bouton « Compléter l'électricité »
- Erreurs : `doc_not_found`, `room_not_found` (`/room_ids/i`), `invalid_input` (`/device_ids/i`)
- Story : S08.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_ids` | tableau de texte ou `null` | non | Identifiants imposés, dans l'ordre de pose (rejeu) ; par défaut des nouveaux. |
| `doc` | texte | oui | Document visé. |
| `kinds` | tableau de `socket`, `light`, `switch` ou `null` | non | Sortes posées ; absentes : prises, points lumineux et commandes. |
| `room_ids` | tableau de texte ou `null` | non | Pièces visées ; absentes : toutes les pièces du projet. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `placed` | tableau de Placed | oui |  |
| `warnings` | tableau de Warning | oui | `insufficient_wall_space` par pièce trop petite (`room_id`, `room`) ; `rule_unverified` si la règle n'est pas vérifiée ; `rule_missing_for_country` sans règle ; `room_usage_undefined` (`rooms`) : pièces sans usage, limitées au minimum commun ; `bathroom_zones_unchecked` (`rooms`) : salles d'eau qui reçoivent un appareil, distances non contrôlées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `room_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command elec.autoplace '{"kinds":["socket","light"]}'
```

Sortie de la commande :

```json
{
  "placed": [],
  "warnings": [
    {
      "code": "rule_unverified",
      "message_key": "warning-rule-unverified",
      "params": {
        "rule_id": "fr.electrical.rooms"
      }
    }
  ]
}
```

Schéma : [`commands/elec.autoplace.schema.json`](commands/elec.autoplace.schema.json)

### `elec.bom`

**read** : Nomenclature électrique : appareils par type, protections du tableau et longueurs de câble par section, pour le chiffrage.

- En bref : entrée `{doc, group_by?: "room"|"circuit"|"project", cable_factor?}` (défaut `project`, 1,3) ; lecture seule ; sortie `{devices: [{type, range?, qty, group?: {room_id?, circuit_id?, circuit_number?}, device_ids}], protections: [{kind, rating_a?, rcd_type?, sensitivity_ma?, qty}], cables: [{section_mm2, length_mm}], circuit_cables: [{circuit_id, panel_id, number, section_mm2, length_mm}], cable_factor}` ; `qty` compte les postes (un bloc de N prises compte N) ; `protections` = disjoncteurs des circuits par calibre et équipements des tableaux (`rcd` par type, sensibilité et calibre) ; câble d'un circuit = chaînage tableau puis appareils dans l'ordre du circuit, distance de Manhattan en plan plus l'écart d'altitude des niveaux, majorée de `cable_factor`, arrondie au mm ; `range` (gamme) absente tant que le modèle n'en porte pas
- Erreurs : `doc_not_found`, `invalid_input` (`cable_factor` inférieur à 1)
- Story : S08.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cable_factor` | nombre ou `null` (min 1.0) | non | Majoration des longueurs de câble (défaut 1,3) : 1 = distance de Manhattan seule. |
| `doc` | texte | oui |  |
| `group_by` | `room`, `circuit`, `project` | non | `room`, `circuit` ou `project` (défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cable_factor` | nombre | oui |  |
| `cables` | tableau de BomCable | oui | Par section, de la plus petite à la plus grande. |
| `circuit_cables` | tableau de BomCircuitCable | oui | Détail par circuit, dans l'ordre des tableaux puis des numéros. |
| `devices` | tableau de BomDevice | oui |  |
| `protections` | tableau de BomProtection | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command elec.bom '{}'
```

Sortie de la commande :

```json
{
  "cable_factor": 1.3,
  "cables": [],
  "circuit_cables": [],
  "devices": [],
  "protections": []
}
```

Schéma : [`commands/elec.bom.schema.json`](commands/elec.bom.schema.json)

### `elec.check`

**read** : Contrôle l'installation électrique dessinée par rapport aux règles du pays à la date du projet : équipement des pièces, circuits spécialisés, points par circuit, protections.

- En bref : entrée `{doc, level_id?}` ; lecture seule, projet dans son état projeté ; sortie `{checked, edition, date, rule_ids, findings: [{rule_id, key, severity, found, required, name, message_key, level_id?, room_id?, circuit_id?, device_id?, panel_id?, lot_id?, object_ids}], warnings}` ; règles `<pays>.electrical.rooms`, `.dedicated`, `.circuits`, `.installation` dans la version en vigueur à la date de référence du projet ; `checked` = un appareil ou un tableau est dessiné ; `edition` = version de la source des règles par pièce ; `name` = pièce, circuit, tableau ou logement visé
- Clés par pièce : `sockets`, `worktop_sockets` (prises de cuisine dont l'axe est entre 1 000 et 1 800 mm), `lights`, `controls` (une commande posée ailleurs compte si elle est liée à un point lumineux de la pièce) ; par appareil : `dedicated_circuit` (une prise 32 A dans une cuisine compte comme point de cuisson) ; par cuisine : `kitchen_circuit` (prises sur un circuit « Prises plan de travail » réservé à la cuisine, contrôlé dès qu'une prise est rattachée ; dans un séjour ouvert, prises au-dessus du plan de travail et prises au-delà du minimum du séjour, en `warning`) ; par circuit : `points_per_circuit`, `section`, `breaker`, `rcd_type` ; par différentiel de 30 mA au plus : `circuits_per_rcd` ; par logement qui a un tableau (lot d'habitation, ou projet entier sans lots) : `cooking_circuits`, `appliance_circuits`, `rcd_count`, `lighting_circuits`
- Séjour où des meubles de cuisine sont posés : surface diminuée de celle que la règle déduit, et prises de la cuisine ajoutées. Salle à manger comparée à la formule du séjour, en `warning`. Pièce d'un appareil mural cherchée devant le doublage de son mur. Blocs de prises comptés selon l'édition
- `severity` : `warning` quand la règle demande une vérification sur place ou de la clause, `error` sinon ; rien de dessiné (ni appareil ni tableau) : un seul `not_drawn`, `advice`
- Conseils (`advice`) sur ce qui échappe au contrôle : `usage_undefined` (pièce sans usage, seul le minimum commun est exigé), `panel_not_drawn` (logement équipé sans tableau), `unassigned_points` (points d'utilisation sur aucun circuit, `found` rattachés sur `required`), `shutter_points` (compte incertain d'un circuit de volets, `points_uncertain` de `elec.circuit.list`) ; si ce compte incertain dépasse le maximum, `shutter_points_max` en `warning`
- `warnings` : `rule_unverified` par règle non vérifiée, `rule_missing_for_country` par règle absente, `edition_to_determine` quand le projet n'a pas de date de référence (l'édition suit sa date de création)
- Limites : volumes de la salle d'eau, prise de la hotte et prises de communication non contrôlés ; ne remplace pas l'avis d'un électricien
- Reprise par `checks.run` et le panneau Conformité
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S08.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau contrôlé ; absent : tout le projet. Avec un niveau, seules ses pièces, ses appareils et ses tableaux sont contrôlés. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `checked` | booléen | oui | Vrai si un appareil ou un tableau est dessiné : il y a une installation à contrôler. |
| `date` | texte | oui | Date de référence du projet. |
| `edition` | texte | oui | Version des règles par pièce appliquée (texte de la source), ou vide sans règle. |
| `findings` | tableau de Finding | oui |  |
| `rule_ids` | tableau de texte | oui | Règles lues. |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified` par règle non vérifiée, `rule_missing_for_country` par règle absente, `edition_to_determine` quand le projet n'a pas de date de référence (l'édition suit alors sa date de création). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command elec.check '{}'
```

Sortie de la commande :

```json
{
  "checked": false,
  "date": "2026-12-07",
  "edition": "série 2024 (à confirmer)",
  "findings": [],
  "rule_ids": [
    "fr.electrical.rooms",
    "fr.electrical.dedicated",
    "fr.electrical.circuits",
    "fr.electrical.installation"
  ],
  "warnings": [
    {
      "code": "rule_unverified",
      "rule_id": "fr.electrical.rooms"
    },
    {
      "code": "edition_to_determine",
      "rule_id": "fr.electrical.rooms"
    },
    {
      "code": "rule_unverified",
      "rule_id": "fr.electrical.dedicated"
    },
    {
      "code": "rule_unverified",
      "rule_id": "fr.electrical.circuits"
    },
    {
      "code": "rule_unverified",
      "rule_id": "fr.electrical.installation"
    }
  ]
}
```

Schéma : [`commands/elec.check.schema.json`](commands/elec.check.schema.json)

### `elec.circuit.assign`

**write** : Rattache des appareils à un circuit ; un appareil déjà rattaché quitte son circuit.

- En bref : entrée `{doc, circuit_id, device_ids}` ; rattache les appareils au circuit ; un appareil déjà sur un autre circuit le quitte ; sortie `{assigned, moved_from: [{device_id, circuit_id}]}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `circuit_not_found`, `device_not_found` (`/device_ids/i`)
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `circuit_id` | texte | oui |  |
| `device_ids` | tableau de texte | oui | Appareils électriques à rattacher (S08.1). |
| `doc` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `assigned` | tableau de texte | oui | Appareils rattachés au circuit par cet appel. |
| `moved_from` | tableau de Moved | oui |  |

Erreurs : `circuit_not_found`, `command_not_found`, `device_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.circuit.assign.schema.json`](commands/elec.circuit.assign.schema.json)

### `elec.circuit.create`

**write** : Crée un circuit dans un tableau ; sans section ni calibre, ceux du référentiel pour l'usage du circuit.

- En bref : entrée `{doc, panel_id, usage, section_mm2?, breaker_a?, rcd_id?, label?, circuit_id?}` ; `usage` parmi `lighting`, `sockets`, `worktop_sockets`, `cooking`, `oven`, `washing_machine`, `dishwasher`, `dryer`, `freezer`, `water_heater`, `heating`, `ev_charging`, `shutters`, `ventilation`, `other` ; section et calibre absents : valeurs du référentiel pour l'usage (prises en 1,5 mm² : 16 A) ; sortie `{circuit_id, number, section_mm2, breaker_a, max_points?, warnings}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`, `invalid_input` (`/section_mm2` ou `/breaker_a` sans valeur proposée pour l'usage, `/rcd_id` qui n'est pas un différentiel du tableau)
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `breaker_a` | nombre ou `null` | non | Calibre en A ; absent : celui du référentiel pour l'usage et la section (REQ-09). |
| `circuit_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; absent : nouvel identifiant. |
| `doc` | texte | oui |  |
| `label` | texte ou `null` | non |  |
| `panel_id` | texte | oui |  |
| `rcd_id` | texte ou `null` | non | Différentiel du tableau qui protège le circuit (REQ-05). |
| `section_mm2` | nombre ou `null` | non | Section en mm² ; absente : celle du référentiel pour l'usage (REQ-09). |
| `usage` | `lighting`, `sockets`, `oven`, `washing_machine`, `dishwasher`, `dryer`, `freezer`, `water_heater`, `heating`, `shutters`, `ventilation`, `other` ou `worktop_sockets` ou `cooking` ou `ev_charging` | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `breaker_a` | nombre | oui |  |
| `circuit_id` | texte | oui |  |
| `max_points` | entier ou `null` (min 0) | non | Nombre maximal de points du référentiel pour ce circuit. |
| `number` | entier (min 0) | oui |  |
| `section_mm2` | nombre | oui |  |
| `warnings` | tableau de RuleWarning | oui | Règles non vérifiées utilisées pour les valeurs proposées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `panel_not_found`.

Schéma : [`commands/elec.circuit.create.schema.json`](commands/elec.circuit.create.schema.json)

### `elec.circuit.delete`

**write** : Supprime un circuit ; son numéro n'est pas redonné.

- En bref : entrée `{doc, circuit_id}` ; ses appareils restent, sans circuit ; son numéro n'est pas redonné ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `circuit_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `circuit_id` | texte | oui |  |
| `doc` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `circuit_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.circuit.delete.schema.json`](commands/elec.circuit.delete.schema.json)

### `elec.circuit.list`

**read** : Liste les circuits avec leurs points comparés au maximum du référentiel, et les points rattachés à aucun circuit.

- En bref : entrée `{doc, panel_id?}` ; sortie `{circuits: [{circuit_id, panel_id, number, usage, section_mm2, breaker_a, rcd_id?, label?, devices, points, max_points?, overloaded, points_uncertain?}], unassigned, warnings}` ; `points` = points d'utilisation rattachés (quantité comprise) ; `overloaded` = plus de points que le maximum de la règle pour l'usage et la section ; `unassigned` = points d'utilisation sans circuit ; `warnings` porte `rule_unverified`, ou `rule_missing_for_country` sans règle pour le pays
- Erreurs : `doc_not_found`, `panel_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `panel_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `circuits` | tableau de ListedCircuit | oui |  |
| `unassigned` | tableau de texte | oui | Points d'utilisation rattachés à aucun circuit (REQ-10), par niveau puis ordre de pose. |
| `warnings` | tableau de RuleWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `panel_not_found`.

Schéma : [`commands/elec.circuit.list.schema.json`](commands/elec.circuit.list.schema.json)

### `elec.circuit.unassign`

**write** : Détache des appareils de leur circuit.

- En bref : entrée `{doc, device_ids}` ; détache les appareils de leur circuit ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_ids` | tableau de texte | oui |  |
| `doc` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `assigned` | tableau de texte | oui | Appareils rattachés au circuit par cet appel. |
| `moved_from` | tableau de Moved | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.circuit.unassign.schema.json`](commands/elec.circuit.unassign.schema.json)

### `elec.circuit.update`

**write** : Modifie un circuit : usage, section, calibre, différentiel, repère.

- En bref : entrée `{doc, circuit_id, usage?, section_mm2?, breaker_a?, rcd_id?, no_rcd?, label?}` ; `no_rcd: true` détache le circuit de son différentiel ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `circuit_not_found`, `invalid_input`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `breaker_a` | nombre ou `null` | non |  |
| `circuit_id` | texte | oui |  |
| `doc` | texte | oui |  |
| `label` | texte ou `null` | non |  |
| `no_rcd` | booléen ou `null` | non | Retire le circuit de son différentiel. |
| `rcd_id` | texte ou `null` | non | Nouveau différentiel du tableau. |
| `section_mm2` | nombre ou `null` | non |  |
| `usage` | `lighting`, `sockets`, `oven`, `washing_machine`, `dishwasher`, `dryer`, `freezer`, `water_heater`, `heating`, `shutters`, `ventilation`, `other` ou `worktop_sockets` ou `cooking` ou `ev_charging` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `circuit_id` | texte | oui |  |

Erreurs : `circuit_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.circuit.update.schema.json`](commands/elec.circuit.update.schema.json)

### `elec.delete`

**write** : Supprime un appareil électrique.

- En bref : entrée `{doc, device_id}` ; sortie `{}` ; retire aussi les liaisons de commande de l'appareil (S08.2) ; inverse : `elec.restore`
- Erreurs : `doc_not_found`, `device_not_found`
- Story : S08.1, S08.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `device_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.delete.schema.json`](commands/elec.delete.schema.json)

### `elec.link`

**write** : Relie une commande (interrupteur, va-et-vient, permutateur, bouton-poussoir, variateur) aux points lumineux ou prises commandées qu'elle pilote, ou une commande de volet aux sorties de câble de ses volets ; des va-et-vient sur un même point forment un montage va-et-vient, des boutons-poussoirs un montage télérupteur.

- En bref : entrée `{doc, control_id, target_ids, link_ids?}` ; relie la commande à chaque point ; une paire déjà reliée reprend sa liaison ; sortie `{link_ids, assembly}` ; `assembly` = montage des points (`simple`, `two_way` ou `impulse`, le plus complet s'ils diffèrent) ; tout ou rien : une cible refusée n'en relie aucune ; inverse : `elec.link_restore`
- Erreurs : `doc_not_found`, `device_not_found`, `elec_link_incompatible` (l'appareil ne commande pas, la cible n'est pas commandable, bouton-poussoir mêlé à d'autres commandes sur un même point, ou commande de volet vers autre chose qu'une sortie de câble), `invalid_input`
- Story : S08.2
- Interface (S24.8) : outil Liaison `elec-link` (raccourci L) : la commande cliquée, puis ses points, Entrée appelle `elec.link` une fois ; refusée, la commande reste choisie ; les liaisons du niveau sont tracées en arcs tant que l'outil est actif

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `control_id` | texte | oui | Commande (interrupteur, va-et-vient, permutateur, bouton-poussoir, variateur, commande de volet…). |
| `doc` | texte | oui | Document visé. |
| `link_ids` | tableau de texte ou `null` | non | Identifiants imposés des liaisons créées, dans l'ordre de `target_ids` (rejeu). |
| `target_ids` | tableau de texte | oui | Points commandés (points lumineux, prises commandées ; pour une commande de volet, sorties de câble des volets). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `assembly` | `simple`, `two_way`, `impulse` | oui | Montage des points commandés : le plus complet s'ils diffèrent (télérupteur, puis va-et-vient, puis simple). |
| `link_ids` | tableau de texte | oui | Liaisons, dans l'ordre de `target_ids` (une liaison qui existait déjà est reprise). |

Erreurs : `command_not_found`, `device_not_found`, `doc_not_found`, `elec_link_incompatible`, `invalid_input`.

Schéma : [`commands/elec.link.schema.json`](commands/elec.link.schema.json)

### `elec.link_restore`

**write** : Remet les liaisons de commande du projet telles qu'elles étaient (annulation).

- En bref : entrée `{doc, links}` ; remet les liaisons de commande du projet telles quelles ; annulation de `elec.link` et `elec.unlink`
- Erreurs : `doc_not_found`
- Story : S08.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `links` | tableau de ElecLink | oui | Liaisons du projet, telles quelles. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.link_restore.schema.json`](commands/elec.link_restore.schema.json)

### `elec.list`

**read** : Liste les appareils électriques par pièce, avec type, hauteur et circuit.

- En bref : entrée `{doc, level_id?, room_id?}` ; sortie `{symbol_set, devices: [{device_id, level_id, kind, room_id?, point, facing_deg, height, suspension?, quantity, wall_id?, circuit_id?}], links?: [{link_id, control_id, target_id, assembly}], warnings?}` ; appareils par niveau puis par pièce (ordre des pièces, hors pièce à la fin) ; `facing_deg` = direction du regard du symbole (0 = +x) ; `circuit_id` = circuit qui alimente l'appareil (S08.3) ; `symbol_set` = jeu de symboles de la convention graphique du projet (`locale.graphic_conventions`, déclarée par le pack ; jeu français à défaut, S23.5) ; `links` = liaisons de commande dont un appareil est listé, avec le montage du point (S08.2) ; `warnings` porte `elec_light_without_control` pour chaque point lumineux listé sans commande, et `symbol_fallback {set, kind}` pour chaque type listé dont le symbole manque au jeu actif (symbole français utilisé, S23.5) ; un filtre inconnu donne une liste vide
- Erreurs : `doc_not_found`
- Story : S08.1, S08.2, S08.3, S23.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |
| `room_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `devices` | tableau de ListedDevice | oui | Appareils par niveau puis par pièce (dans l'ordre des pièces, hors pièce à la fin). |
| `links` | tableau de ListedLink | oui | Liaisons de commande dont au moins un appareil est listé (S08.2). |
| `symbol_set` | texte | oui | Jeu de symboles de la convention graphique du projet (`fr` à défaut, S23.5). |
| `warnings` | tableau de Warning | oui | Avertissements : point lumineux listé sans commande (`elec_light_without_control`, S08.2/REQ-07). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.list.schema.json`](commands/elec.list.schema.json)

### `elec.panel.add_device`

**write** : Ajoute un équipement au tableau : interrupteur différentiel, parafoudre, protection de recharge de véhicule, contacteur jour/nuit, coffret de communication.

- En bref : entrée `{doc, panel_id, kind: "rcd"|"surge"|"ev"|"contactor"|"comm", rcd_type?: "AC"|"A"|"F", sensitivity_ma?, rating_a?, label?, equipment_id?}` ; un différentiel reçoit par défaut 30 mA, 40 A, type AC ; `rcd_type` et `sensitivity_ma` sont refusés pour un autre équipement ; sortie `{equipment_id}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`, `invalid_input`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `equipment_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; absent : nouvel identifiant. |
| `kind` | `rcd`, `surge`, `ev`, `contactor`, `comm` | oui |  |
| `label` | texte ou `null` | non |  |
| `panel_id` | texte | oui |  |
| `rating_a` | nombre ou `null` | non | Calibre en A (défaut 40 pour un différentiel). |
| `rcd_type` | `AC`, `A`, `F` ou `null` | non | Type d'un différentiel (défaut `AC`). |
| `sensitivity_ma` | entier ou `null` (min 0) | non | Sensibilité d'un différentiel en mA (défaut 30). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `equipment_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `panel_not_found`.

Schéma : [`commands/elec.panel.add_device.schema.json`](commands/elec.panel.add_device.schema.json)

### `elec.panel.create`

**write** : Crée un tableau électrique sur un niveau : position, rangées, gaine technique logement.

- En bref : entrée `{doc, level_id, point: [x, y], name?, rows?, gtl?, panel_id?}` ; `rows` = rangées (1 par défaut, au moins 1) ; `gtl` = tableau en gaine technique ; nom par défaut « Tableau N » ; sortie `{panel_id, name}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `gtl` | booléen ou `null` | non | Tableau en gaine technique logement. |
| `level_id` | texte | oui |  |
| `name` | texte ou `null` | non | Nom ; défaut : nom traduit « Tableau » suivi de son rang. |
| `panel_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; absent : nouvel identifiant. |
| `point` | tableau de nombre | oui | Position en plan, en mm. |
| `rows` | entier ou `null` (min 0) | non | Rangées de modules (défaut 1). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `name` | texte | oui |  |
| `panel_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/elec.panel.create.schema.json`](commands/elec.panel.create.schema.json)

### `elec.panel.delete`

**write** : Supprime un tableau électrique avec ses équipements et ses circuits.

- En bref : entrée `{doc, panel_id}` ; retire le tableau, ses équipements et ses circuits (les appareils restent, sans circuit) ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `panel_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `panel_not_found`.

Schéma : [`commands/elec.panel.delete.schema.json`](commands/elec.panel.delete.schema.json)

### `elec.panel.diagram`

**read** : Donne le schéma unifilaire d'un tableau, en vue vectorielle à poser sur une feuille.

- En bref : entrée `{doc, panel_id, width_mm?}` ; sortie `{view_id, paper_mm: [largeur, hauteur], diagram: {lines: [{a, b, object_id?}], texts: [{at, text, height_mm}], bbox}}` ; schéma unifilaire en mm papier (y vers le haut) : arrivée, rail, un groupe par différentiel puis les circuits sans différentiel, puis les autres équipements ; `width_mm` = largeur du schéma (400 par défaut, le cadre d'une A3 ; une fenêtre de feuille impose la sienne si le schéma n'y tient pas) ; au-delà, la suite passe à la rangée suivante, reliée à gauche ; par circuit : disjoncteur, numéro, calibre, section, usage (ou libellé), points sur maximum ; `object_id` = équipement ou circuit dessiné ; `view_id` = identifiant du tableau, à passer à `view.render` ou à une planche
- Erreurs : `doc_not_found`, `panel_not_found`, `invalid_input` (largeur nulle ou négative)
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `panel_id` | texte | oui |  |
| `width_mm` | nombre ou `null` | non | Largeur du schéma en mm papier : les circuits passent à la rangée suivante au-delà ; par défaut 400, le cadre d'une feuille A3 en paysage. Une rangée porte au moins un circuit. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `diagram` | Diagram | oui |  |
| `paper_mm` | tableau de nombre | oui | Taille du schéma sur le papier `[largeur, hauteur]` en mm (échelle 1:1). |
| `view_id` | texte | oui | Identifiant de vue du schéma (celui du tableau) : à poser sur une feuille ou à rendre par `view.render`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `panel_not_found`.

Schéma : [`commands/elec.panel.diagram.schema.json`](commands/elec.panel.diagram.schema.json)

### `elec.panel.list`

**read** : Liste les tableaux électriques avec leurs équipements et leurs circuits.

- En bref : entrée `{doc}` ; sortie `{panels: [{id, name, level_id, point, rows, gtl, equipment, circuits}]}` ; tableaux tels qu'enregistrés
- Erreurs : `doc_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `panels` | tableau de ElecPanel | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.panel.list.schema.json`](commands/elec.panel.list.schema.json)

### `elec.panel.remove_device`

**write** : Retire un équipement du tableau ; les circuits d'un différentiel retiré n'en ont plus.

- En bref : entrée `{doc, equipment_id}` ; les circuits d'un différentiel retiré restent, sans différentiel ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `equipment_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `equipment_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `equipment_not_found`, `invalid_input`.

Schéma : [`commands/elec.panel.remove_device.schema.json`](commands/elec.panel.remove_device.schema.json)

### `elec.panel.restore`

**write** : Remet les tableaux électriques tels qu'ils étaient (annulation).

- En bref : entrée `{doc, panels}` ; remet tous les tableaux du projet tels quels ; annulation commune de `elec.panel.*` et `elec.circuit.*` ; sortie `{}`
- Erreurs : `doc_not_found`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `panels` | tableau de ElecPanel | oui | Tableaux du projet, tels quels. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elec.panel.restore.schema.json`](commands/elec.panel.restore.schema.json)

### `elec.panel.update`

**write** : Modifie un tableau électrique : nom, niveau, position, rangées, gaine technique.

- En bref : entrée `{doc, panel_id, name?, level_id?, point?, rows?, gtl?}` ; sortie `{}` ; inverse : `elec.panel.restore`
- Erreurs : `doc_not_found`, `panel_not_found`, `level_not_found`, `invalid_input`
- Story : S08.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `gtl` | booléen ou `null` | non |  |
| `level_id` | texte ou `null` | non |  |
| `name` | texte ou `null` | non |  |
| `panel_id` | texte | oui |  |
| `point` | tableau de nombre ou `null` | non |  |
| `rows` | entier ou `null` (min 0) | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `panel_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `panel_not_found`.

Schéma : [`commands/elec.panel.update.schema.json`](commands/elec.panel.update.schema.json)

### `elec.place`

**write** : Pose un appareil électrique (prise, commande, point lumineux, point spécialisé) ; un appareil mural s'accroche à la face de mur à moins de 200 mm (proposée jusqu'à 500 mm), un appareil au plafond suit la pente du plafond.

- En bref : entrée `{doc, level_id, kind, point: [x, y], height?, suspension?, quantity?, wall_id?, rotation_deg?, device_id?}` ; `height` (appareil mural) en mm au-dessus du sol fini, par défaut celle du type ; `suspension` (appareil au plafond) en mm sous le plafond, 0 par défaut ; sortie `{device_id, room_id?, wall_id?, snap, suggested_wall_id?, suggested_point?, point, height, warnings}` ; `snap` = `attached` (collé, à moins de 200 mm ou mur imposé), `suggested` (libre, face proposée entre 200 et 500 mm) ou `free` ; `point` = point posé (sur la face du mur si accroché) ; `height` = hauteur posée (au plafond : plafond au point moins la suspension) ; `warnings` porte `elec_outside_room` si l'appareil n'est dans aucune pièce (il est posé quand même) ; inverse : `elec.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found` (mur imposé absent du niveau), `invalid_input` (type inconnu, hauteur négative, quantité nulle, `wall_id` ou `height` pour un appareil au plafond, `suspension` pour un appareil mural ou plus grande que la hauteur du plafond au point)
- Story : S08.1
- Interface (S24.8) : un outil `point` par type d'appareil de `data/elec/devices.json` (`outlet`, `switch`, `light`, puis `elec-<type>`) ; un clic à moins de 200 mm d'un mur passe ce `wall_id`, entre 200 et 500 mm l'aperçu montre l'accroche proposée en tireté ; une longueur tapée avant le clic donne `height` (mural) ou `suspension` (plafond)

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` (min 0.0) | non | Hauteur de pose en mm (appareil mural) ; par défaut celle du type. Refusée au plafond : la hauteur y suit le plafond au point de l'appareil (voir `suspension`). |
| `kind` | `socket`, `switched_socket`, `socket32a`, `switch`, `two_way_switch`, `push_button`, `ceiling_light`, `wall_light`, `cable_outlet`, `rj45`, `smoke_detector`, `hob`, `oven`, `washing_machine`, `dishwasher`, `dryer`, `water_heater`, `ev_charger`, `double_switch`, `intermediate_switch`, `pilot_light_switch`, `dimmer`, `shutter_control`, `spotlight`, `batten_light`, `waterproof_light`, `waterproof_socket`, `tv_socket`, `usb_socket`, `heating_outlet`, `distribution_board`, `communication_box`, `junction_box`, `ventilation`, `earth_electrode` | oui |  |
| `level_id` | texte | oui |  |
| `point` | tableau de nombre | oui | Point visé `[x, y]` en mm ; un appareil mural s'accroche à la face de mur la plus proche. |
| `quantity` | entier ou `null` (min 1) | non | Nombre de postes du bloc (prises multiples sous un seul symbole). |
| `rotation_deg` | nombre ou `null` | non | Orientation d'un appareil libre, en degrés. |
| `suspension` | nombre ou `null` (min 0.0) | non | Suspension d'un appareil au plafond (luminaire suspendu, tige), en mm sous le plafond ; 0 par défaut. Refusée pour un appareil mural. |
| `wall_id` | texte ou `null` | non | Mur imposé pour l'accroche (appareil mural seulement). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_id` | texte | oui |  |
| `height` | nombre | oui | Hauteur de pose en mm (au plafond : plafond au point, moins la suspension). |
| `point` | tableau de nombre | oui | Point posé (sur la face finie du mur, doublage compris, pour un appareil accroché). |
| `room_id` | texte ou `null` | non | Pièce qui contient l'appareil. |
| `snap` | `attached`, `suggested`, `free` | oui | Accrochage : `attached` (collé à la face, mur dans `wall_id`), `suggested` (libre, face proposée entre 200 et 500 mm) ou `free`. |
| `suggested_point` | tableau de nombre ou `null` | non | Pied de la ligne d'attache sur la face proposée (`snap: suggested`). |
| `suggested_wall_id` | texte ou `null` | non | Mur proposé (`snap: suggested`) : `elec.update` avec ce `wall_id` y accroche l'appareil. |
| `wall_id` | texte ou `null` | non | Mur d'accroche. |
| `warnings` | tableau de Warning | oui | `elec_outside_room` si l'appareil n'est dans aucune pièce. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `wall_not_found`.

Schéma : [`commands/elec.place.schema.json`](commands/elec.place.schema.json)

### `elec.restore`

**write** : Remet les appareils électriques d'un niveau tels qu'ils étaient (annulation).

- En bref : entrée `{doc, level_id, devices, links?}` ; remet les appareils d'un niveau tels quels, et les liaisons de commande du projet si `links` est donné ; annulation commune des commandes électriques et du suivi des murs et des plafonds
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S08.1, S08.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `devices` | tableau de ElecDevice | oui | Appareils du niveau, tels quels. |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `links` | tableau de ElecLink ou `null` | non | Liaisons de commande du projet, telles quelles (S08.2) ; absent : inchangées. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/elec.restore.schema.json`](commands/elec.restore.schema.json)

### `elec.route.list`

**read** : Donne le cheminement électrique de principe : de l'arrivée au tableau, puis du tableau à chaque appareil de circuit, avec les longueurs.

- En bref : entrée `{doc, panel_id?, circuit_id?}` ; sortie `{indicative: true, routes: [{family, panel_id, circuit_id?, device_id?, points: [[x, y, z]…], length_mm}], total_mm}` ; `family` parmi `supply` (arrivée), `lighting`, `sockets`, `special`, `control` (commande vers son point lumineux), `network` (communication) ; `z` = altitude absolue en mm
- Tracé de principe calculé à la lecture : du raccordement électrique du terrain (`site.feature.place`) au tableau, puis du tableau au plafond du niveau de chaque appareil, le long des axes du mur du tableau, et à la verticale de l'appareil. Le parcours évite les trémies et le dehors quand un détour à angle droit le permet. Une commande liée (`elec.link`) rejoint son point lumineux ; une commande de volet déjà sur le circuit de son volet n'ajoute rien ; RJ45 et télévision partent du coffret de communication, à défaut du tableau. Sans raccordement, pas de tracé d'arrivée. Ni structure, ni regroupements : il ne remplace pas l'étude d'un électricien
- Erreurs : `doc_not_found`, `panel_not_found`, `circuit_not_found`
- Story : S08.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `circuit_id` | texte ou `null` | non | Un seul circuit ; par défaut tous, arrivées comprises. |
| `doc` | texte | oui | Document visé. |
| `panel_id` | texte ou `null` | non | Un seul tableau ; par défaut tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `indicative` | booléen | oui | Toujours vrai : tracé de principe calculé, sans structure ni regroupements ; il ne remplace pas l'étude d'un électricien. |
| `routes` | tableau de Route | oui |  |
| `total_mm` | nombre | oui | Longueur cumulée des tracés listés, en mm. |

Erreurs : `circuit_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `panel_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command elec.route.list '{}'
```

Sortie de la commande :

```json
{
  "indicative": true,
  "routes": [],
  "total_mm": 0.0
}
```

Schéma : [`commands/elec.route.list.schema.json`](commands/elec.route.list.schema.json)

### `elec.unlink`

**write** : Retire une liaison de commande.

- En bref : entrée `{doc, link_id}` ; sortie `{}` ; inverse : `elec.link_restore`
- Erreurs : `doc_not_found`, `link_not_found`
- Story : S08.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `link_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `link_not_found`.

Schéma : [`commands/elec.unlink.schema.json`](commands/elec.unlink.schema.json)

### `elec.update`

**write** : Modifie le type, la position, la hauteur, la suspension ou la quantité d'un appareil électrique.

- En bref : entrée `{doc, device_id, kind?, point?, height?, suspension?, quantity?, wall_id?, rotation_deg?}` ; un nouveau type sans `height` prend la hauteur par défaut de ce type ; un nouveau `point` ou `wall_id` (ou un changement de pose) réaccroche l'appareil, avec les mêmes zones que `elec.place` ; au plafond, la hauteur se recalcule au point avec la suspension donnée ou gardée ; sortie `{device_id, room_id?, wall_id?, snap, suggested_wall_id?, suggested_point?, point, height, warnings}` ; inverse : `elec.restore`
- Erreurs : `doc_not_found`, `device_not_found`, `wall_not_found`, `invalid_input`, `elec_link_incompatible` (nouveau type qui ne peut plus tenir une liaison de l'appareil : la retirer d'abord)
- Story : S08.1, S08.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` (min 0.0) | non | Hauteur de pose en mm (appareil mural seulement). |
| `kind` | `socket`, `switched_socket`, `socket32a`, `switch`, `two_way_switch`, `push_button`, `ceiling_light`, `wall_light`, `cable_outlet`, `rj45`, `smoke_detector`, `hob`, `oven`, `washing_machine`, `dishwasher`, `dryer`, `water_heater`, `ev_charger`, `double_switch`, `intermediate_switch`, `pilot_light_switch`, `dimmer`, `shutter_control`, `spotlight`, `batten_light`, `waterproof_light`, `waterproof_socket`, `tv_socket`, `usb_socket`, `heating_outlet`, `distribution_board`, `communication_box`, `junction_box`, `ventilation`, `earth_electrode` ou `null` | non | Nouveau type ; sans `height`, la hauteur devient celle du nouveau type (au plafond : celle du plafond au point). |
| `point` | tableau de nombre ou `null` | non | Nouveau point visé ; l'appareil est réaccroché (au plafond : sa hauteur suit le plafond au nouveau point). |
| `quantity` | entier ou `null` (min 1) | non |  |
| `rotation_deg` | nombre ou `null` | non |  |
| `suspension` | nombre ou `null` (min 0.0) | non | Suspension sous le plafond en mm (appareil au plafond seulement). |
| `wall_id` | texte ou `null` | non | Mur imposé pour l'accroche. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `device_id` | texte | oui |  |
| `height` | nombre | oui |  |
| `point` | tableau de nombre | oui |  |
| `room_id` | texte ou `null` | non |  |
| `snap` | `attached`, `suggested`, `free` | oui | Accrochage, comme pour `elec.place`. |
| `suggested_point` | tableau de nombre ou `null` | non |  |
| `suggested_wall_id` | texte ou `null` | non |  |
| `wall_id` | texte ou `null` | non | Mur d'accroche. |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `command_not_found`, `device_not_found`, `doc_not_found`, `elec_link_incompatible`, `invalid_input`, `wall_not_found`.

Schéma : [`commands/elec.update.schema.json`](commands/elec.update.schema.json)

## Élévations (`elevation.*`)

Façades et élévations intérieures (S06.3). Le projet garde la définition de chaque élévation
(direction ou mur et côté, profondeur, échelle) ; le dessin est recalculé depuis le modèle à
chaque lecture et suit donc toute modification. Projection orthogonale, arêtes cachées retirées,
sortie vectorielle (`elevation.drawing`) ; l'identifiant d'une élévation sert aussi de vue pour
`view.render`. Repère du dessin : `u` en mm depuis le bord gauche, `z` altitude absolue. Un repère
(triangle et nom) est dessiné en plan pour chaque élévation.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `elevation.create` | write | Crée une façade (direction ou les quatre façades) ou l'élévation intérieure d'un mur. |
| `elevation.delete` | write | Supprime une élévation. |
| `elevation.drawing` | read | Renvoie le dessin vectoriel d'une élévation, arêtes cachées retirées. |
| `elevation.list` | read | Liste les élévations du projet. |
| `elevation.restore` | write | Remet les élévations du projet (annulation des commandes d'élévation). |
| `elevation.update` | write | Modifie la profondeur, le nom, l'échelle ou la pièce d'une élévation. |

### `elevation.create`

**write** : Crée une façade (direction ou les quatre façades) ou l'élévation intérieure d'un mur.

- En bref : entrée `{doc, kind: "facade"|"interior", direction?: "north"|"east"|"south"|"west"|degrés, all_facades?, wall_id?, side?: "left"|"right", room_id?, wall_offset?, depth?, name?, scale?}` ; sortie `{view_ids}` ; inverse : `elevation.restore`
- Direction en degrés : azimut depuis le nord (axe `+y`), sens horaire ; `wall_id` à la place de `direction` : la façade regardée de dehors, du côté du mur sans pièce, sinon de celui d'où l'on croise un nombre pair de murs, sinon de `side` ; `all_facades` crée les quatre façades selon les axes principaux des murs. Intérieure : le mur vu depuis son côté `side` (dans le sens du tracé), bornée par la pièce de ce côté : `room_id` si le mur en borde plusieurs, à défaut celle devant laquelle tombe `wall_offset` (mm depuis le départ du mur, point cliqué par l'outil Élévation), à défaut celle du milieu du mur. Si la pièce choisie n'est plus devant le mur, celle du milieu est montrée, et une note sous le dessin le dit si le mur en borde plusieurs.
- Façade : un mur et une direction ensemble, ou aucun des deux, ou `room_id` ou `wall_offset` : `invalid_input`.
- Story : S06.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `all_facades` | booléen | non | Façade : les quatre façades, selon les axes principaux du bâtiment (REQ-02). |
| `depth` | nombre ou `null` | non | Profondeur de vue en mm ; absente : sans limite (façade) ou jusqu'au mur (intérieure). |
| `direction` | `north`, `east`, `south`, `west` ou nombre ou `null` | non | Façade : point cardinal (`north`, `east`, `south`, `west`) ou azimut en degrés depuis le nord, sens horaire. |
| `doc` | texte | oui | Document visé. |
| `ids` | tableau de texte ou `null` | non | Identifiants imposés (rejeu) ; par défaut de nouveaux. |
| `kind` | `facade`, `interior` | oui |  |
| `name` | texte ou `null` | non | Nom ; par défaut « Façade sud », « Élévation 1 »… |
| `room_id` | texte ou `null` | non | Élévation intérieure : pièce d'où le mur est regardé, quand il en borde plusieurs de ce côté ; par défaut, celle du milieu du mur. |
| `scale` | entier ou `null` (min 1, max 100000) | non | Dénominateur de l'échelle (50 par défaut). |
| `side` | `left`, `right` ou `null` | non | Élévation intérieure : côté du mur d'où il est regardé (`left`, `right`, dans le sens du tracé). Façade : départage un mur dont ni les pièces ni les autres murs ne disent le dehors. |
| `wall_id` | texte ou `null` | non | Élévation intérieure : mur regardé. Façade : mur dont la façade montre le dehors, à la place de `direction`. |
| `wall_offset` | nombre ou `null` | non | Élévation intérieure sans `room_id` : endroit du mur, en mm depuis son départ, devant la pièce voulue (point cliqué par l'outil Élévation). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_ids` | tableau de texte | oui | Vues créées : identifiants des élévations. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `wall_not_found`.

Schéma : [`commands/elevation.create.schema.json`](commands/elevation.create.schema.json)

### `elevation.delete`

**write** : Supprime une élévation.

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `elevation.restore`
- Story : S06.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Élévation visée. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/elevation.delete.schema.json`](commands/elevation.delete.schema.json)

### `elevation.drawing`

**read** : Renvoie le dessin vectoriel d'une élévation, arêtes cachées retirées.

- En bref : entrée `{doc, view_id}` ; sortie `{view_id, name, scale, paper_mm: [largeur, hauteur], drawing: {lines: [{a, b, kind: "visible"|"cut"|"level", object_id?}], texts: [{at, text, height_mm}], bbox}}`
- Murs alignés : pas de trait vertical entre deux faces d'un même plan qui portent le même matériau de parement ; le trait reste au décroché de hauteur, au changement de plan ou de matériau
- Façade : altitude de chaque niveau, puis hauteurs d'égout et de faîtage de chaque toiture ; ce qui est sous le sol fini ne se dessine pas, sauf si une porte y est vue (tirets, sans couleur)
- Au rendu (image, feuille, PDF, DXF), chaque surface de façade prend la couleur de son matériau, à défaut une couleur par famille : mur, toiture, vitrage, porte
- Story : S06.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Élévation visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `drawing` | Drawing | oui | Dessin vectoriel : traits `[u, z]` en mm (u depuis le bord gauche, z altitude), textes. |
| `name` | texte | oui |  |
| `paper_mm` | tableau de nombre | oui | Taille du dessin sur le papier `[largeur, hauteur]` en mm, à l'échelle (REQ-05). |
| `scale` | texte | oui | Échelle `1:50`. |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`, `wall_not_found`.

Schéma : [`commands/elevation.drawing.schema.json`](commands/elevation.drawing.schema.json)

### `elevation.list`

**read** : Liste les élévations du projet.

- En bref : entrée `{doc}` ; sortie `{elevations: [{id, name, kind, azimuth?, wall_id?, side?, room_id?, depth?, scale}]}`
- Story : S06.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevations` | tableau de Elevation | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elevation.list.schema.json`](commands/elevation.list.schema.json)

### `elevation.restore`

**write** : Remet les élévations du projet (annulation des commandes d'élévation).

- En bref : inverse commun des commandes `elevation.*` : remet la liste complète des élévations
- Story : S06.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `elevations` | tableau de Elevation | oui | Élévations du projet à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/elevation.restore.schema.json`](commands/elevation.restore.schema.json)

### `elevation.update`

**write** : Modifie la profondeur, le nom, l'échelle ou la pièce d'une élévation.

- En bref : entrée `{doc, view_id, depth?: mm|null, name?, scale?, room_id?: pièce|null}` ; sortie `{view_id}` ; inverse : `elevation.restore`
- Story : S06.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non | Profondeur de vue en mm ; `null` : sans limite. |
| `doc` | texte | oui | Document visé. |
| `name` | texte ou `null` | non |  |
| `room_id` | texte ou `null` | non | Élévation intérieure : pièce d'où le mur est regardé ; `null` : celle du milieu du mur. |
| `scale` | entier ou `null` (min 1, max 100000) | non | Dénominateur de l'échelle. |
| `view_id` | texte | oui | Élévation visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/elevation.update.schema.json`](commands/elevation.update.schema.json)

## Estimate (`estimate.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `estimate.build` | read | Chiffre le métré du projet : prix unitaire, marge et total HT par ligne, totaux HT, TVA par taux et TTC par lot, par phase et pour le projet. |
| `estimate.export` | read | Exporte l'estimation en XLSX, ODS ou CSV : une feuille par regroupement et une synthèse, montants en nombres et totaux en formules. |

### `estimate.build`

**read** : Chiffre le métré du projet : prix unitaire, marge et total HT par ligne, totaux HT, TVA par taux et TTC par lot, par phase et pour le projet.

- En bref : entrée `{doc, margin_pct?, overrides?: [{line_id?|trade?, margin_pct?, code?}], group_by?: ["lot"|"phase"|"trade"], locale?}` ; sortie `{lines, totals: {ht_cents, vat_by_rate: [{vat_rate, base_ht_cents, vat_cents}], ttc_cents}, groups?, warnings}` ; requête
- Une ligne par ligne de métré (`takeoff.compute`, lu sans rien changer) : `line_id`, nom lisible (`name`, langue `locale`), code et libellé du prix (`price_label`, absent quand c'est celui que l'application avait rempli : `name` s'affiche), provenance (`project` puis `user`), quantité, unité, prix unitaire, marge, total HT (`total_ht_cents`), taux de TVA, lot de travaux, phase, lot
- Prix d'une ligne : celui de `overrides[].code` pour la ligne, sinon le prix de la catégorie de la ligne le plus précis (matériau, sorte), d'abord parmi les prix du projet, puis dans la bibliothèque
- Marge en pour cent : globale (`margin_pct`, 0 par défaut), remplacée par celle du lot de travaux (`overrides[].trade`) puis par celle de la ligne (`overrides[].line_id`) ; coefficient sur le déboursé : total = quantité × prix × (1 + marge)
- Calcul en entiers : quantité au millième, centimes, marge au centième de pour cent ; chaque total de ligne arrondi au centime (moitié vers le haut) ; TVA par taux sur la somme HT du groupe, arrondie au centime ; TTC = HT + TVA
- `groups` : totaux par lot (copropriété), phase et lot de travaux, combinables
- Avertissements `{code, message_key, line_id?, price_code?}` : `price_missing` (ligne gardée à prix zéro), `price_not_found`, `unit_mismatch` (prix d'une autre unité, ligne à zéro), `price_from_library` (prix pas encore copié dans le projet : `pricebook.set` en portée projet le copie)
- Le métré change : l'estimation suivante suit, avec les prix copiés dans le projet
- Erreurs : `invalid_input` (marge hors de -100 à 1 000 %, réglage sans cible ou à deux cibles, `code` sans `line_id`)
- Story : S17.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `group_by` | tableau de `lot`, `phase`, `trade` | non | Regroupements des totaux (`groups`) ; absents : totaux du projet seuls. |
| `locale` | texte ou `null` | non | Langue des noms (`fr`, `en`…) ; absente : celle du projet. |
| `margin_pct` | nombre ou `null` | non | Marge globale en pour cent ; absente : 0. |
| `overrides` | tableau de Override | non | Marges et prix par ligne ou par lot de travaux ; la ligne l'emporte sur le lot. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `groups` | tableau de GroupTotals | oui | Totaux par groupe, si `group_by` est donné. |
| `lines` | tableau de EstimateLine | oui |  |
| `totals` | Amounts | oui | Totaux du projet. |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/estimate.build.schema.json`](commands/estimate.build.schema.json)

### `estimate.export`

**read** : Exporte l'estimation en XLSX, ODS ou CSV : une feuille par regroupement et une synthèse, montants en nombres et totaux en formules.

- En bref : entrée `{doc, path, format: "xlsx"|"ods"|"csv", group_by?: ["lot"|"phase"|"trade"], locale?, margin_pct?, overrides?}` ; sortie `{path, sheets?, rows}` ; requête (le projet n'est pas modifié, seul le fichier est écrit)
- Lignes et marges comme `estimate.build` ; colonnes : code, libellé, lot de travaux, phase, pièce, quantité, unité, prix unitaire HT, marge, total HT, puis taux de TVA
- XLSX (Office Open XML) et ODS (OpenDocument) : une feuille par regroupement (une seule feuille de lignes sans `group_by`) avec sa ligne Total HT, puis une feuille de synthèse (total HT de chaque feuille, total HT, base et TVA par taux, total TTC)
- Quantités et montants écrits comme nombres avec format d'affichage (décimales selon l'unité, euros, pourcentages) ; total de ligne `ROUND(quantité × prix × (1 + marge), 2)`, totaux de feuille et de synthèse en formules (`SUM`, `SUMIF` par taux), chacune avec la valeur calculée par le logiciel ; le XLSX demande un recalcul à l'ouverture
- CSV : UTF-8 avec BOM, une ligne par ligne d'estimation ; en français `;` et virgule décimale, en anglais `,` et point
- Langue des en-têtes, libellés et nombres : `locale`, sinon celle des documents du projet
- Erreurs : `write_failed` (fichier impossible à écrire, avec `path`), `invalid_input`
- Story : S17.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `xlsx`, `ods`, `csv` | oui |  |
| `group_by` | tableau de `lot`, `phase`, `trade` | non | Une feuille par groupe (classeurs) ; absents : une seule feuille de lignes. |
| `locale` | texte ou `null` | non | Langue des libellés et des nombres (`fr`, `en`…) ; absente : celle du projet. |
| `margin_pct` | nombre ou `null` | non | Marge globale, comme `estimate.build`. |
| `overrides` | tableau de Override | non | Réglages par ligne ou lot de travaux, comme `estimate.build`. |
| `path` | texte | oui | Fichier à écrire. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui |  |
| `rows` | entier (min 0) | oui | Lignes de métré ou d'estimation écrites. |
| `sheets` | tableau de texte ou `null` | non | Feuilles du classeur ; absentes en CSV. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `write_failed`.

Schéma : [`commands/estimate.export.schema.json`](commands/estimate.export.schema.json)

## Exports (`export.*`)

Fichiers écrits pour d'autres logiciels à partir du projet ouvert. Un export ne modifie pas le
projet et n'entre pas dans l'historique ; il écrit le fichier d'un seul coup (jamais à moitié).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `export.anonymize_preview` | read | Liste les données personnelles du client qu'un export anonymisé retirera et les textes libres du plan qui les citent. |
| `export.dxf` | read | Exporte une vue (en mm réels) ou une feuille (en mm papier) en DXF R2013 : calques nommés, textes, cotes et hachures ; DWG par l'outil externe. |
| `export.gltf` | read | Exporte la maison en 3D au format glTF 2.0 binaire (.glb) : nœuds par niveau et par catégorie, en mètres, matériaux PBR et textures. |
| `export.ifc` | read | Exporte le projet en IFC4 (murs, dalles, ouvertures, espaces). |
| `export.obj` | read | Exporte la maison en 3D au format OBJ, avec son fichier de matériaux MTL et ses textures, en mètres. |
| `export.pdf` | read | Exporte des feuilles en PDF vectoriel, une page par feuille, à l'échelle exacte (polices intégrées, PDF/A-2b en option). |
| `export.print3d` | read | Exporte une maquette imprimable de la maison en STL binaire ou en 3MF, à l'échelle choisie : un objet fermé par niveau et par toiture, parois trop fines épaissies et signalées. |
| `export.usdz` | read | Exporte la maison en 3D au format USDZ pour la réalité augmentée des téléphones : grandeur réelle ou échelle de maquette, matériaux PBR et textures réduites pour tenir sous la taille maximale (25 Mo par défaut). |

### `export.anonymize_preview`

**read** : Liste les données personnelles du client qu'un export anonymisé retirera et les textes libres du plan qui les citent.

- En bref : entrée `{doc}` ; sortie `{fields: [{key, value_preview, replacement}], free_text_hits: [{object_id?, path, text, keys}]}` ; lecture seule
- Champs personnels (marqués `x-plancraft-personal` dans le schéma du projet) : `client_name`, `client_address`, `phone`, `email`, `site_address`, `cadastral_refs` ; une adresse donne une ligne par partie
- `value_preview` ne montre que le début de la valeur ; `replacement` = libellé neutre écrit à sa place
- `free_text_hits` : textes hors fiche du projet (notes, noms de feuilles, de pièces…) qui citent une valeur entière, ou un mot du nom ou d'une adresse du client ; `path` = chemin JSON dans `project.json`, `object_id` = objet qui le porte. Seules les reprises exactes sont remplacées à l'export : relire les autres
- Story : S11.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `fields` | tableau de PreviewField | oui | Champs retirés par un export anonymisé. |
| `free_text_hits` | tableau de FreeTextHit | oui | Textes libres qui citent une donnée personnelle, à relire avant d'exporter. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command export.anonymize_preview '{}'
```

Sortie de la commande :

```json
{
  "fields": [],
  "free_text_hits": []
}
```

Schéma : [`commands/export.anonymize_preview.schema.json`](commands/export.anonymize_preview.schema.json)

### `export.dxf`

**read** : Exporte une vue (en mm réels) ou une feuille (en mm papier) en DXF R2013 : calques nommés, textes, cotes et hachures ; DWG par l'outil externe.

- En bref : entrée `{doc, view_id? | sheet_id?, level_id?, path, format?: dxf|dwg, version?: "R2013"}` ; sortie `{path, entities, layers, version, units}` ; lecture seule, tâche longue par MCP
- Vue : `plan` par défaut, vue ouverte ou enregistrée, élévation ou coupe (leur identifiant) en mm réels (`units: mm`) ; feuille (`sheet_id`, ou son identifiant en `view_id`) en mm papier (`units: paper_mm`)
- DXF ASCII R2013 (`AC1027`, seule version écrite), `$INSUNITS` 4 (millimètre). Un calque DXF par calque de la vue, nommé dans la langue des documents du projet (`Murs`, `Cotes`… ; `Walls`, `Dimensions`… en anglais), couleur et type de ligne du style de la vue
- Entités : contours en `LINE` et `LWPOLYLINE` ; remplissages en `HATCH` plein ; couches de murs hachurées en `HATCH` à lignes (motif utilisateur : angle, pas à l'échelle de la vue) ; textes posés en `TEXT` (leurs traits de police ne sont pas écrits) ; cotes linéaires en `DIMENSION` alignée dont le dessin (ligne, extrémités, texte) est le bloc anonyme `*Dn`
- `format: "dwg"` : le DXF est converti par l'outil externe (voir `io.dwg.convert`)
- Écrivain du projet (pur Rust, compilable pour le navigateur) : la bibliothèque `dxf` envisagée n'écrit pas les hachures. La CI relit l'export du projet de référence avec une bibliothèque DXF indépendante (`scripts/ci/check_dxf.py` : audit, version, calques, mur de 5000, textes, cotes, hachures)
- Erreurs : `view_not_found`, `sheet_not_found`, `level_not_found`, `unsupported_version`, `dwg_converter_missing`, `dwg_conversion_failed`, `io_error`
- Story : S12.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `dxf`, `dwg` ou `null` | non | `dxf` (par défaut) ou `dwg`, converti par l'outil externe (REQ-09). |
| `level_id` | texte ou `null` | non | Niveau exporté (vue plan) ; par défaut celui de la vue. |
| `path` | texte | oui | Fichier écrit. |
| `sheet_id` | texte ou `null` | non | Feuille exportée, en mm papier (REQ-03). |
| `version` | texte ou `null` | non | Version du DXF : seule `R2013` (AC1027) est écrite (REQ-11). |
| `view_id` | texte ou `null` | non | Vue exportée : `plan` (par défaut), vue ouverte ou enregistrée, élévation ou coupe (son identifiant), ou feuille. Exclusif avec `sheet_id`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `entities` | entier (min 0) | oui | Entités écrites (blocs des cotes compris). |
| `layers` | tableau de texte | oui | Calques écrits, dans l'ordre. |
| `path` | texte | oui |  |
| `units` | texte | oui | Unités : `mm` (mm réels, vue) ou `paper_mm` (mm papier, feuille). |
| `version` | texte | oui | Version écrite (`AC1027`). |

Erreurs : `command_not_found`, `doc_not_found`, `dwg_conversion_failed`, `dwg_converter_missing`, `invalid_input`, `io_error`, `level_not_found`, `sheet_not_found`, `unsupported_version`, `view_not_found`.

Schéma : [`commands/export.dxf.schema.json`](commands/export.dxf.schema.json)

### `export.gltf`

**read** : Exporte la maison en 3D au format glTF 2.0 binaire (.glb) : nœuds par niveau et par catégorie, en mètres, matériaux PBR et textures.

- En bref : entrée `{doc, path, levels?, phase?}` ; sortie `{path, nodes, bytes}` ; lecture seule, tâche longue par MCP
- glTF 2.0 binaire (`.glb`) de la scène 3D sans le sol : murs, doublages, menuiseries (cadre, vitrage, vantail), planchers, garde-corps, escaliers, plafonds, sols finis, pellicules de finition, mobilier et meubles de cuisine
- Hiérarchie (REQ-04) : un nœud racine par niveau (nom du niveau), un nœud enfant par catégorie (`wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`, `stair`, `ceiling`, `floor`, `finish`, `furniture`) portant une primitive par matériau
- Unités (REQ-05) : mètres, axe vertical +y, repère direct (x du projet → x, y du projet → −z)
- Matériaux PBR métal/rugosité (REQ-11) : couleur de base, rugosité, métal ; texture de couleur d'un matériau du projet (ressource PNG ou JPEG, plaquée à `texture_scale_mm`) et matériaux d'origine des objets importés (textures comprises), images dans le tampon binaire
- `levels` : niveaux exportés (tous par défaut) ; `phase` : `existing`, `demolition`, `project` ou `overlay` (tout le modèle par défaut)
- La CI valide l'export du projet de référence avec le validateur glTF officiel de Khronos (`scripts/ci/check_gltf.cjs` : aucune erreur, triangles et textures présents)
- Erreurs : `level_not_found` (pointeur `/levels/<i>`), `io_error`
- Story : S12.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `levels` | tableau de texte ou `null` | non | Niveaux exportés ; par défaut tous. |
| `path` | texte | oui | Fichier écrit (`.glb` pour `export.gltf`, `.obj` pour `export.obj`). |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Phase exportée (`existing`, `demolition`, `project`, `overlay`) ; par défaut tout le modèle. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui | Taille du fichier, en octets. |
| `nodes` | entier (min 0) | oui | Nœuds écrits (niveaux et catégories). |
| `path` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `level_not_found`.

Schéma : [`commands/export.gltf.schema.json`](commands/export.gltf.schema.json)

### `export.ifc`

**read** : Exporte le projet en IFC4 (murs, dalles, ouvertures, espaces).

- En bref : entrée `{doc, path, schema?: "IFC4", phase?, include?: [wall|slab|door|window|space|stair|lining]}` ; sortie `{path, entities, proxies: [object_id], bytes}` ; lecture seule, tâche longue par MCP (progression par niveau, annulable)
- Contenu : projet, site, bâtiment, un `IfcBuildingStorey` par niveau ; murs (`IfcWall`, extrusion du contour, jeu de couches du type de mur), planchers (`IfcSlab` sous le plancher fini, trémies en `IfcOpeningElement`), portes et fenêtres (`IfcDoor`, `IfcWindow` dans une ouverture du mur), pièces (`IfcSpace` avec nom, usage et `Qto_SpaceBaseQuantities` en m²), escaliers (`IfcStair` sans forme). Unité de longueur : millimètre. En-tête : vue de référence IFC4 ADD2 TC1
- GlobalId : dérivé de l'identifiant PlanCraft de chaque objet (les relations, d'une empreinte de l'objet) : identique d'un export à l'autre
- Doublages : pas d'équivalent pris en charge, exportés en `IfcBuildingElementProxy` et listés dans `proxies`
- Validation : la CI valide l'export du projet de référence contre `data/ids/export-ifc.ids` (IDS 1.0) et calcule chaque forme avec un outil libre (`scripts/ci/check_ifc.py`)
- Story : S12.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `include` | tableau de `wall`, `slab`, `door`, `window`, `space`, `stair`, `lining` ou `null` | non | Catégories exportées ; absent : toutes. |
| `path` | texte | oui | Fichier `.ifc` écrit. |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Phase exportée (S16.2) ; absente : tout le projet. |
| `schema` | texte ou `null` | non | Schéma IFC : seul `IFC4` est écrit. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui |  |
| `entities` | entier (min 0) | oui | Nombre d'entités STEP écrites. |
| `path` | texte | oui |  |
| `proxies` | tableau de texte | oui | Objets sans équivalent IFC pris en charge, exportés en `IfcBuildingElementProxy`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `unsupported_schema`.

Schéma : [`commands/export.ifc.schema.json`](commands/export.ifc.schema.json)

### `export.obj`

**read** : Exporte la maison en 3D au format OBJ, avec son fichier de matériaux MTL et ses textures, en mètres.

- En bref : entrée `{doc, path, levels?, phase?}` ; sortie `{path, mtl_path, textures?}` ; lecture seule, tâche longue par MCP
- Même scène, mêmes unités et même repère que `export.gltf` ; groupes `g <niveau>/<catégorie>`, un `usemtl` par matériau ; normales par sommet
- Matériaux dans le `.mtl` de même nom à côté (`Kd`, `d`, `Ns` approché de la rugosité, `Pr` rugosité, `Pm` métal, `map_Kd`) ; textures écrites à côté (`texture-<n>.png|jpg`)
- Erreurs : `level_not_found`, `io_error`
- Story : S12.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `levels` | tableau de texte ou `null` | non | Niveaux exportés ; par défaut tous. |
| `path` | texte | oui | Fichier écrit (`.glb` pour `export.gltf`, `.obj` pour `export.obj`). |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Phase exportée (`existing`, `demolition`, `project`, `overlay`) ; par défaut tout le modèle. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `mtl_path` | texte | oui | Fichier de matériaux écrit à côté. |
| `path` | texte | oui |  |
| `textures` | tableau de texte | non | Textures écrites à côté. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `level_not_found`.

Schéma : [`commands/export.obj.schema.json`](commands/export.obj.schema.json)

### `export.pdf`

**read** : Exporte des feuilles en PDF vectoriel, une page par feuille, à l'échelle exacte (polices intégrées, PDF/A-2b en option).

- En bref : entrée `{doc, path, sheet_ids?, image_dpi?, layers?, pdfa?}` ; sortie `{path, pages, bytes}` ; sans annulation (fichier écrit)
- Une page par feuille, à la taille exacte du papier ; toutes les feuilles dans l'ordre de leur numéro par défaut, sinon celles de `sheet_ids` dans l'ordre donné
- Même dessin que l'image de la feuille (`view.render`) : traits, remplissages et hachures en tracés vectoriels, en mm papier, donc à l'échelle exacte à l'impression à 100 %
- Textes : leurs traits, comme à l'écran, et par-dessus le même texte écrit avec DejaVu Sans intégrée (transparent) : sélectionnable et extractible
- Logo du cartouche en image, réduit à `image_dpi` (300 par défaut) ; métadonnées : titre = nom du projet, auteur = société du concepteur, sujet, date
- `pdfa: true` : PDF/A-2b, validé par veraPDF en CI
- `layers: true` : un calque PDF masquable par catégorie d'objets (murs, cotes, pièces, cadre et cartouche…), nommé dans la langue du projet, tous visibles à l'ouverture ; le texte sélectionnable suit le calque de ses traits ; compatible avec `pdfa`
- Commande longue : servie en tâche aux clients MCP qui le demandent
- Erreurs : `sheet_not_found` (chemin `/sheet_ids/<i>`), `invalid_input` (aucune feuille), `io_error`
- Story : S11.3
- `anonymize: true` (S11.9) : le fichier est produit depuis une copie du projet où nom, adresse et coordonnées du client, adresse du chantier et références cadastrales sont remplacés par des libellés neutres dans la langue du projet ; les reprises exactes de ces valeurs dans les textes libres sont remplacées aussi ; métadonnées sans titre, sujet ni auteur ; la sortie ajoute `removed_fields` ; le projet n'est pas modifié

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `anonymize` | booléen ou `null` | non | Export anonymisé (S11.9) : nom, adresses, téléphone, courriel et références cadastrales du client remplacés par des libellés neutres ; métadonnées sans titre, sujet ni auteur. |
| `doc` | texte | oui | Document visé. |
| `image_dpi` | entier ou `null` (min 72, max 1200) | non | Résolution des images intégrées (logo), en points par pouce ; 300 par défaut. |
| `layers` | booléen ou `null` | non | Catégories d'objets en calques PDF masquables. |
| `path` | texte | oui | Fichier `.pdf` écrit. |
| `pdfa` | booléen ou `null` | non | PDF/A-2b (archivage). |
| `sheet_ids` | tableau de texte ou `null` | non | Feuilles exportées, une page chacune, dans cet ordre ; absent : toutes, dans l'ordre de leur numéro. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui |  |
| `pages` | entier (min 0) | oui | Nombre de pages : une par feuille, plus les pages d'attributions des objets sous une licence à attribution (S14.4/REQ-11). |
| `path` | texte | oui |  |
| `removed_fields` | tableau de texte ou `null` | non | Export anonymisé : champs personnels retirés (`export.anonymize_preview`). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `sheet_not_found`.

Schéma : [`commands/export.pdf.schema.json`](commands/export.pdf.schema.json)

### `export.print3d`

**read** : Exporte une maquette imprimable de la maison en STL binaire ou en 3MF, à l'échelle choisie : un objet fermé par niveau et par toiture, parois trop fines épaissies et signalées.

- En bref : entrée `{doc, path, format: "stl"|"3mf", scale, min_wall_mm?, levels?}` ; sortie `{path, objects: [{name, level_id, kind, triangles, size_mm}], warnings?}` ; lecture seule, tâche longue par MCP
- Un objet par niveau (murs percés de leurs baies et niches, planchers sans leurs trémies) et un par toiture (pans et pignons) : `kind` vaut `level` ou `roof` ; un mur qui suit la toiture (`wall.attach_to_roof`) monte jusqu'à sa sous-face et s'y arrête ; chaque objet est un maillage fermé et orienté, uni par booléens 3D (Manifold)
- `scale` : dénominateur de l'échelle (100 pour le 1:100) ; coordonnées en mm de maquette depuis le coin bas de l'ensemble, les niveaux restent superposables
- `min_wall_mm` (1 mm par défaut) : un mur ou un plancher plus fin à l'échelle est épaissi ; avertissement `{code: "thickened", object_id, from_mm, to_mm}`
- STL binaire : tous les objets dans un même fichier ; 3MF : un objet nommé par élément, unité millimètre
- Application de bureau seulement (absente du navigateur)
- Erreurs : `level_not_found`, `invalid_input` (échelle nulle ou négative, épaisseur minimale négative), `io_error`
- Story : S12.17

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `stl`, `3mf` | oui |  |
| `levels` | tableau de texte ou `null` | non | Niveaux exportés ; par défaut tous. |
| `min_wall_mm` | nombre ou `null` | non | Épaisseur imprimable minimale, en mm de maquette ; 1 mm par défaut. Une paroi plus fine est épaissie et signalée. |
| `path` | texte | oui | Fichier écrit (`.stl` ou `.3mf`). |
| `scale` | nombre | oui | Échelle de maquette : 100 pour le 1:100. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `objects` | tableau de Print3dObject | oui |  |
| `path` | texte | oui |  |
| `warnings` | tableau de Print3dWarning | non |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `level_not_found`.

Schéma : [`commands/export.print3d.schema.json`](commands/export.print3d.schema.json)

### `export.usdz`

**read** : Exporte la maison en 3D au format USDZ pour la réalité augmentée des téléphones : grandeur réelle ou échelle de maquette, matériaux PBR et textures réduites pour tenir sous la taille maximale (25 Mo par défaut).

- En bref : entrée `{doc, path, scale?, max_bytes?, levels?, phase?}` ; sortie `{path, bytes, texture_reductions?}` ; lecture seule, tâche longue par MCP
- Même scène, mêmes matériaux et même repère que `export.gltf` (mètres, axe +y) ; couche USDA `scene.usda` en tête du paquet, textures sous `textures/`, fichiers non compressés alignés sur 64 octets
- `scale` : 1 par défaut (grandeur réelle), 50 pour une maquette au 1:50 ; le GLB de la même scène reste disponible par `export.gltf`
- `max_bytes` : 25 Mo par défaut ; les textures sont réduites de moitié tant que le paquet dépasse ; `texture_reductions` compte les réductions
- Erreurs : `level_not_found`, `invalid_input` (échelle nulle ou négative), `export_too_large` (trop lourd même textures au plus petit), `io_error`
- Story : S12.14

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `levels` | tableau de texte ou `null` | non | Niveaux exportés ; par défaut tous. |
| `max_bytes` | entier ou `null` (min 0) | non | Taille maximale du fichier en octets (25 Mo par défaut) ; les textures sont réduites pour tenir dessous. |
| `path` | texte | oui | Fichier écrit (`.usdz`). |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Phase exportée ; par défaut tout le modèle. |
| `scale` | nombre ou `null` | non | Échelle de maquette : 1 (défaut) pour la grandeur réelle, 50 pour le 1:50. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui | Taille du fichier, en octets. |
| `path` | texte | oui |  |
| `texture_reductions` | entier (min 0) | non | Nombre de réductions de moitié des textures faites pour tenir sous `max_bytes`. |

Erreurs : `command_not_found`, `doc_not_found`, `export_too_large`, `invalid_input`, `io_error`, `level_not_found`.

Schéma : [`commands/export.usdz.schema.json`](commands/export.usdz.schema.json)

## Fichiers (`file.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `file.open_any` | session | Ouvre un projet ou importe un fichier selon son format, reconnu par son contenu. |

### `file.open_any`

**session** : Ouvre un projet ou importe un fichier selon son format, reconnu par son contenu.

- En bref : entrée `{path, doc?, name?, category?, license?}` (les trois derniers : objet 3D, comme `import.model`) ; sortie `{action: "opened" | "imported", format_id, doc, command, already_open?, created?, result}` ; format reconnu par les premiers octets, puis par l'extension pour un fichier texte (`plancraft_io::registry::detect`) ; `.plancraft` → `project.open` (document déjà ouvert depuis ce chemin : rendu tel quel, `already_open: true`) ; DXF, DWG → `import.dxf`, PDF et images → `underlay.import` (niveau actif de la vue plan), glTF, OBJ → `import.model` (nom du fichier, licence à donner : `license_required` sinon) ; sans `doc`, un import crée d'abord un projet vide nommé d'après le fichier (`created: true`) ; `format_unknown` (`name`) si rien ne reconnaît le fichier, `format_not_supported` (`name`, `format_id`) pour un format reconnu sans lecture livrée (IFC, E57, projet JSON) ; annulation : celle de la commande appelée, enregistrée dans l'historique
- Story : S25.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non | Objet 3D : catégorie de la bibliothèque ; par défaut la première. |
| `doc` | texte ou `null` | non | Projet ouvert où importer. Sans lui, un fichier d'import crée d'abord un projet vide nommé d'après le fichier. |
| `license` | LicenseInput ou `null` | non | Objet 3D : licence du modèle, obligatoire pour l'importer (`license_required` sinon). |
| `name` | texte ou `null` | non | Objet 3D (glTF, OBJ) : nom dans la bibliothèque ; par défaut le nom du fichier. |
| `path` | texte | oui | Chemin du fichier : projet `.plancraft` ou fichier à importer (DXF, DWG, PDF, image, glTF, OBJ). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `action` | `opened`, `imported` | oui |  |
| `already_open` | booléen | non | Vrai si le projet était déjà ouvert : rien n'a été relu (REQ-04). |
| `command` | texte | oui | Commande appelée (`project.open`, `import.dxf`, `underlay.import`, `import.model`). |
| `created` | booléen | non | Vrai si un projet vide a été créé pour recevoir l'import. |
| `doc` | texte | oui | Document ouvert ou qui a reçu l'import. |
| `format_id` | texte | oui | Format reconnu, identifiant du registre (`plancraft`, `dxf`, `pdf_underlay`…). |
| `result` | valeur JSON | oui | Sortie de la commande appelée. |

Erreurs : `command_not_found`, `doc_not_found`, `file_not_found`, `format_not_supported`, `format_unknown`, `invalid_input`, `io_error`, `level_not_found`.

Schéma : [`commands/file.open_any.schema.json`](commands/file.open_any.schema.json)

## Calepinage des sols (`floor.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `floor.layout.clear` | write | Retire le calepinage du sol d'une pièce. |
| `floor.layout.report` | read | Compte les éléments entiers et coupés, les chutes et la quantité à commander de chaque pièce calepinée, et signale les coupes trop étroites. |
| `floor.layout.restore` | write | Remet le calepinage d'une pièce (annulation). |
| `floor.layout.set` | write | Calepine le sol d'une pièce : format et joint, pose droite, décalée, diagonale ou à chevrons, origine et angle ; remplace le calepinage précédent. |

### `floor.layout.clear`

**write** : Retire le calepinage du sol d'une pièce.

- En bref : entrée `{doc, room_id}` ; sortie `{}` ; inverse : `floor.layout.restore`
- Story : S04.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `room_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layout_not_found`.

Schéma : [`commands/floor.layout.clear.schema.json`](commands/floor.layout.clear.schema.json)

### `floor.layout.report`

**read** : Compte les éléments entiers et coupés, les chutes et la quantité à commander de chaque pièce calepinée, et signale les coupes trop étroites.

- En bref : entrée `{doc, room_id?}` ; sortie `{rooms: [{room_id, layout_id, material_id, full, cut, reused, waste_mm2, order_count, order_mm2, laid_mm2, small_cuts: [{width, at}]}]}` ; `order_count` = entiers + coupes qui ne viennent pas d'une chute ; avec `reuse_offcuts`, chaque coupe est prise dans la plus petite chute où elle tient (même sens, coupe en guillotine) ; `waste_mm2` = commandé moins posé (joints non posés) ; `small_cuts` = coupes plus étroites que `min_cut` (50 mm par défaut) ; le métré verse `floor_layout` en m² et en éléments
- Story : S04.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `room_id` | texte ou `null` | non | Pièce seule ; par défaut toutes les pièces calepinées. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rooms` | tableau de RoomReport | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/floor.layout.report.schema.json`](commands/floor.layout.report.schema.json)

### `floor.layout.restore`

**write** : Remet le calepinage d'une pièce (annulation).

- En bref : entrée `{doc, level_id, layout}` ; remplace le calepinage de la pièce ou l'ajoute ; sert d'annulation ; sortie `{}`
- Story : S04.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `layout` | FloorLayout | oui | Calepinage complet : remplace celui de sa pièce, ou est ajouté. |
| `level_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/floor.layout.restore.schema.json`](commands/floor.layout.restore.schema.json)

### `floor.layout.set`

**write** : Calepine le sol d'une pièce : format et joint, pose droite, décalée, diagonale ou à chevrons, origine et angle ; remplace le calepinage précédent.

- En bref : entrée `{doc, room_id, material_id, tile: {w, h}, joint?, pattern?: "straight" | "offset" | "diagonal" | "herringbone", offset_ratio?, origin?, angle_deg?, reuse_offcuts?, min_cut?, layout_id?}` ; un calepinage par pièce, remplacé s'il existe ; `origin` = coin d'un élément (par défaut un élément centré sur la pièce) ; `diagonal` ajoute 45° à l'angle ; `herringbone` pose des lames `w × h` à angle droit ; `offset_ratio` décale les rangées (0,5 par défaut) ; seuls les paramètres sont enregistrés, les éléments sont recalculés depuis le contour de la pièce ; dimension nulle, joint négatif ou décalage hors de [0, 1[ : `invalid_format` ; sortie `{layout_id}` ; inverse : `floor.layout.restore` (calepinage précédent) ou `floor.layout.clear`
- Story : S04.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre ou `null` | non | Angle de pose en degrés. |
| `doc` | texte | oui | Document visé. |
| `joint` | nombre | non | Largeur du joint en mm. |
| `layout_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut celui du calepinage remplacé, ou un nouveau. |
| `material_id` | texte | oui |  |
| `min_cut` | nombre ou `null` | non | Largeur sous laquelle une coupe est signalée, en mm (50 par défaut). |
| `offset_ratio` | nombre ou `null` | non | Décalage des rangées en fraction de la longueur (pose décalée), 0,5 par défaut. |
| `origin` | tableau de nombre ou `null` | non | Coin d'un élément en mm dans le repère du niveau ; par défaut un élément centré sur la pièce. |
| `pattern` | `straight`, `offset`, `diagonal`, `herringbone` | non |  |
| `reuse_offcuts` | booléen ou `null` | non | Réemploi des chutes. |
| `room_id` | texte | oui |  |
| `tile` | TileSize | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `layout_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_format`, `invalid_input`, `material_not_found`, `room_not_found`.

Schéma : [`commands/floor.layout.set.schema.json`](commands/floor.layout.set.schema.json)

## Types de planchers (`floortype.*`)

Un type de plancher est une liste de couches du **dessus vers le dessous** (revêtement, chape,
isolant, structure, plafond), avec le même modèle de couche que les types de murs. Son épaisseur
est la somme des couches. Un projet neuf reçoit la bibliothèque de son pays
(`data/floortypes/fr.json` : dalle béton, poutrelles et hourdis, solivage bois, chapes et
revêtements courants).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `floortype.create` | write | Crée un type de plancher : couches du dessus vers le dessous. |
| `floortype.delete` | write | Supprime un type de plancher qui n'est utilisé par aucun plancher. |
| `floortype.list` | read | Liste les types de planchers du projet avec leurs couches et leur épaisseur. |

### `floortype.create`

**write** : Crée un type de plancher : couches du dessus vers le dessous.

- En bref : entrée `{doc, name, layers: [{material_id, thickness, function, load_bearing}…]}` ; sortie `{floortype_id, thickness}` ; inverse : `floortype.delete`
- Erreurs : `doc_not_found`, `invalid_input`, `material_not_found`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `floortype_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation) ; par défaut un nouveau. |
| `index` | entier ou `null` (min 0) | non | Rang dans la liste des types (annulation) ; par défaut à la fin. |
| `layers` | tableau de Layer | oui | Couches du dessus vers le dessous. |
| `name` | texte | oui |  |
| `name_key` | texte ou `null` | non | Clé de traduction du nom (annulation de la suppression d'un type de la bibliothèque). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `floortype_id` | texte | oui |  |
| `thickness` | nombre | oui | Épaisseur totale en mm. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`.

Schéma : [`commands/floortype.create.schema.json`](commands/floortype.create.schema.json)

### `floortype.delete`

**write** : Supprime un type de plancher qui n'est utilisé par aucun plancher.

- En bref : entrée `{doc, floortype_id}` ; sortie `{}` ; inverse : `floortype.create`
- Erreurs : `doc_not_found`, `floortype_not_found`, `floortype_in_use`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `floortype_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `floortype_in_use`, `floortype_not_found`, `invalid_input`.

Schéma : [`commands/floortype.delete.schema.json`](commands/floortype.delete.schema.json)

### `floortype.list`

**read** : Liste les types de planchers du projet avec leurs couches et leur épaisseur.

- En bref : entrée `{doc}` ; sortie `{types: [{floortype_id, name, name_key?, thickness, layers, slabs}]}` ; `slabs` = nombre de planchers du type
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `types` | tableau de ListedType | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/floortype.list.schema.json`](commands/floortype.list.schema.json)

## Charpente (`framing.*`)

Charpente d'une toiture (S15.2), une par toiture, rangée dans la toiture (`Roof.framing`) :
système, entraxe, portée des chevrons entre appuis, sections saisies. Les pièces sont recalculées
à chaque lecture (`roof.list` : `computed.framing`) et suivent pentes, murs, lucarnes et fenêtres
de toit. **Aucune section n'est dimensionnée** : chaque sortie porte l'avertissement
`framing_not_sized` ; les sections par défaut sont des valeurs courantes de départ, à faire valider
par un professionnel. Rendu en 3D (catégorie `framing`). Annulation commune : `roof.restore`.

Traditionnelle : sablière sur chaque mur d'égout, faîtière, arêtiers et noues sous les lignes de
même nom, pannes intermédiaires pour que la portée horizontale des chevrons ne dépasse pas
`purlin_span_mm` (3 000 par défaut), chevrons à l'entraxe (le premier et le dernier au nu des
rives, d'où 18 chevrons par pan de 10 m à 600), interrompus au droit des lucarnes et fenêtres de
toit, avec deux chevêtres par trémie (un seul, en haut, si elle atteint l'égout). Fermettes : en W, perpendiculaires au faîtage principal,
arbalétriers sous la sous-face (débords compris), entrait entre les faces extérieures des murs,
quatre diagonales ; une travée dont le profil n'est pas un toit à deux versants (aile en retour,
pignon) n'en reçoit pas et la charpente est signalée `framing_partial`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `framing.bom` | read | Nomenclature des bois de charpente : pièces par type, section et longueur, avec le volume de bois. |
| `framing.delete` | write | Supprime la charpente d'une toiture. |
| `framing.generate` | write | Génère la charpente d'une toiture, traditionnelle (sablières, faîtière, pannes, chevrons) ou en fermettes en W, à l'entraxe et aux sections saisis. |
| `framing.update` | write | Modifie une charpente : système, entraxe, portée des chevrons, sections. |

### `framing.bom`

**read** : Nomenclature des bois de charpente : pièces par type, section et longueur, avec le volume de bois.

- En bref : entrée `{doc, framing_id?}` (toutes les charpentes par défaut) ; sortie `{members: [{type, label, section, w_mm, h_mm, length_mm, qty, volume_mm3}], volume_mm3, warnings}` ; pièces regroupées par type, section et longueur d'axe arrondie au mm ; `label` dans la langue du projet ; volume total = somme des lignes
- Erreurs : `doc_not_found`, `framing_not_found`
- Story : S15.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `framing_id` | texte ou `null` | non | Charpente ; par défaut toutes celles du projet. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `members` | tableau de BomLine | oui |  |
| `volume_mm3` | nombre | oui | Volume de bois total, en mm³ (somme des lignes). |
| `warnings` | tableau de texte | oui | `framing_not_sized` (toujours) et `framing_partial`. |

Erreurs : `command_not_found`, `doc_not_found`, `framing_not_found`, `invalid_input`.

Schéma : [`commands/framing.bom.schema.json`](commands/framing.bom.schema.json)

### `framing.delete`

**write** : Supprime la charpente d'une toiture.

- En bref : entrée `{doc, framing_id}` ; sortie `{}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `framing_not_found`
- Story : S15.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `framing_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `framing_not_found`, `invalid_input`.

Schéma : [`commands/framing.delete.schema.json`](commands/framing.delete.schema.json)

### `framing.generate`

**write** : Génère la charpente d'une toiture, traditionnelle (sablières, faîtière, pannes, chevrons) ou en fermettes en W, à l'entraxe et aux sections saisis.

- En bref : entrée `{doc, roof_id, system: "traditional"|"trusses", spacing_mm, sections?: {wall_plate|ridge|purlin|rafter|hip|valley|trimmer|top_chord|bottom_chord|web: {w_mm, h_mm}}, purlin_span_mm?, framing_id?}` ; remplace la charpente existante de la toiture ; sortie `{framing_id, members, warnings}` (`members` = nombre de pièces) ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `roof_not_found`, `no_exterior_walls`, `invalid_input` (entraxe hors de 200 à 1 500 mm, portée sous 500 mm, section non positive)
- Story : S15.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `framing_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `purlin_span_mm` | nombre ou `null` | non | Portée horizontale maximale des chevrons entre appuis, en mm (3 000 par défaut). |
| `roof_id` | texte | oui |  |
| `sections` | SectionsInput | non | Sections par type de pièce ; absentes : sections par défaut (non dimensionnées). |
| `spacing_mm` | nombre | oui | Entraxe des chevrons ou des fermettes, en mm (200 à 1 500). |
| `system` | `traditional`, `trusses` | oui | `traditional` (pannes et chevrons) ou `trusses` (fermettes en W). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `framing_id` | texte | oui |  |
| `members` | entier (min 0) | oui | Nombre de pièces calculées. |
| `warnings` | tableau de texte | oui | `framing_not_sized` toujours (sections à faire valider par un professionnel) ; `framing_partial` si des travées n'ont pas reçu de fermette. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_exterior_walls`, `roof_not_found`.

Schéma : [`commands/framing.generate.schema.json`](commands/framing.generate.schema.json)

### `framing.update`

**write** : Modifie une charpente : système, entraxe, portée des chevrons, sections.

- En bref : entrée `{doc, framing_id, system?, spacing_mm?, sections?, purlin_span_mm?}` ; les sections non données sont gardées ; sortie `{framing_id, members, warnings}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `framing_not_found`, `no_exterior_walls`, `invalid_input`
- Story : S15.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `framing_id` | texte | oui |  |
| `purlin_span_mm` | nombre ou `null` | non |  |
| `sections` | SectionsInput ou `null` | non | Sections à changer ; les autres sont gardées. |
| `spacing_mm` | nombre ou `null` | non |  |
| `system` | `traditional`, `trusses` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `framing_id` | texte | oui |  |
| `members` | entier (min 0) | oui | Nombre de pièces calculées. |
| `warnings` | tableau de texte | oui | `framing_not_sized` toujours (sections à faire valider par un professionnel) ; `framing_partial` si des travées n'ont pas reçu de fermette. |

Erreurs : `command_not_found`, `doc_not_found`, `framing_not_found`, `invalid_input`, `no_exterior_walls`.

Schéma : [`commands/framing.update.schema.json`](commands/framing.update.schema.json)

## Repères de construction (`guide.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `guide.create` | write | Pose un repère de construction sur un niveau, par deux points ou un point et un angle ; jamais imprimé. |
| `guide.delete` | write | Supprime des repères de construction. |
| `guide.list` | read | Liste les repères de construction d'un niveau. |
| `guide.restore` | write | Remet la liste des repères d'un niveau (annulation des commandes guide.*). |

### `guide.create`

**write** : Pose un repère de construction sur un niveau, par deux points ou un point et un angle ; jamais imprimé.

- En bref : entrée `{doc, level_id, from, to?, angle_deg?}` (deux points, ou un point et un angle en degrés depuis l'axe x) ; sortie `{guide_id}` ; annulation : `guide.restore`
- Un repère est une droite infinie rangée dans `Level.guides` ; il s'accroche (mode `guide`) et se dessine en trait mixte sur la vue, jamais dans les exports ni les feuilles (surimpression, hors scène)
- Erreurs : `level_not_found`, `invalid_input` (ni `to` ni `angle_deg`, points confondus)
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre ou `null` | non | Angle de la droite en degrés, depuis l'axe x, sens trigonométrique ; sans `to`. |
| `doc` | texte | oui | Document visé. |
| `from` | tableau de nombre | oui | Point de passage `[x, y]`, en millimètres. |
| `guide_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `level_id` | texte | oui | Niveau du repère. |
| `to` | tableau de nombre ou `null` | non | Second point `[x, y]` ; sinon `angle_deg`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `guide_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command guide.create '{"angle_deg":0,"from":[0,1200],"level_id":"01a24f84-4c00-7000-8000-000000000002"}'
```

Sortie de la commande :

```json
{
  "guide_id": "01a24f84-4c00-7000-8000-000000000003"
}
```

Schéma : [`commands/guide.create.schema.json`](commands/guide.create.schema.json)

### `guide.delete`

**write** : Supprime des repères de construction.

- En bref : entrée `{doc, guide_ids}` (un ou plusieurs niveaux) ; sortie `{deleted}` ; annulation : `guide.restore` par niveau touché
- Erreur : `object_not_found`
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `guide_ids` | tableau de texte | oui | Repères à supprimer, sur un ou plusieurs niveaux. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `deleted` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/guide.delete.schema.json`](commands/guide.delete.schema.json)

### `guide.list`

**read** : Liste les repères de construction d'un niveau.

- En bref : entrée `{doc, level_id}` ; sortie `{guides: [{id, from, direction}]}` (direction unitaire) ; lecture
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui | Niveau visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `guides` | tableau de Guide | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command guide.list '{"level_id":"01a24f84-4c00-7000-8000-000000000002"}'
```

Sortie de la commande :

```json
{
  "guides": []
}
```

Schéma : [`commands/guide.list.schema.json`](commands/guide.list.schema.json)

### `guide.restore`

**write** : Remet la liste des repères d'un niveau (annulation des commandes guide.*).

- En bref : entrée `{doc, level_id, guides}` ; sortie `{restored}` ; remet la liste des repères d'un niveau (inverse des `guide.*`)
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `guides` | tableau de Guide | oui | Repères du niveau à remettre (liste complète). |
| `level_id` | texte | oui | Niveau visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `restored` | entier (min 0) | oui | Nombre de repères du niveau après la remise. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command guide.restore '{"guides":[],"level_id":"01a24f84-4c00-7000-8000-000000000002"}'
```

Sortie de la commande :

```json
{
  "restored": 0
}
```

Schéma : [`commands/guide.restore.schema.json`](commands/guide.restore.schema.json)

## Aide (`help.*`)

Le guide utilisateur (`docs/user/<langue>/`, S25.5) est embarqué dans l'application, converti en
HTML à la construction : l'aide s'affiche sans réseau et un agent peut la lire.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `help.context` | read | Renvoie la page d'aide du contexte (touche F1) : celle de l'outil actif, sinon du panneau qui a le focus, sinon le sommaire du guide. |
| `help.search` | read | Cherche dans le guide embarqué et renvoie au plus 20 pages classées, avec un extrait. |
| `help.topic` | read | Renvoie en HTML la page du guide d'un outil, d'un panneau, d'une commande ou d'un identifiant d'aide, dans la langue de l'interface (sinon en français). |

### `help.context`

**read** : Renvoie la page d'aide du contexte (touche F1) : celle de l'outil actif, sinon du panneau qui a le focus, sinon le sommaire du guide.

- En bref : entrée `{panel?, language?}` ; sortie `{topic, help_id, title, html, url, language}` : la page de `help.topic` et le sujet retenu
- Ordre (touche F1) : outil actif (`tool.get`, hors `select`), sinon le panneau qui a le focus (zone fixe ou panneau déclaré de `data/ui/panels.json`, champ `help_id`), sinon le sommaire `guide.index`
- Un panneau inconnu ne fait pas d'erreur : le sommaire est rendu
- Story : S25.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `language` | texte ou `null` | non | Langue de l'interface (`fr` par défaut). |
| `panel` | texte ou `null` | non | Panneau qui a le focus (identifiant déclaré ou zone fixe), s'il y en a un. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `help_id` | texte | oui |  |
| `html` | texte | oui | Page en HTML, sans script, captures intégrées. |
| `language` | texte | oui | Langue de la page renvoyée. |
| `title` | texte | oui |  |
| `topic` | texte | oui | Sujet retenu : `tool:<outil>`, `panel:<panneau>` ou `guide.index`. |
| `url` | texte | oui | Même page dans le guide en ligne. |

Erreurs : `command_not_found`, `help_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command help.context '{"panel":"help"}'
```

Sortie de la commande :

```json
{
  "help_id": "guide.index",
  "html": "<p>Vous débutez ? Commencez par <a href=\"help:guide.first_plan\">votre premier plan</a>, pas à pas.</p>\n<p>Le guide suit les tâches d'un projet, de la création à l'export. Chaque page cite les commandes utilisées : elles sont aussi accessibles en ligne de commande et à un assistant IA.</p>\n<ol>\n<li><a href=\"help:guide.start\">Démarrer</a></li>\n<li><a href=\"help:guide.first_plan\">Votre premier plan</a></li>\n<li><a href=\"help:guide.walls\">Tracer des murs</a></li>\n<li><a href=\"help:guide.openings\">Portes et fenêtres</a></li>\n<li><a href=\"help:guide.rooms\">Pièces et surfaces</a></li>\n<li><a href=\"help:guide.dimensions\">Coter le plan</a></li>\n<li><a href=\"help:guide.levels\">Niveaux</a></li>\n<li><a href=\"help:guide.structure\">Dalles, escaliers et doublages</a></li>\n<li><a href=\"help:guide.roof\">Toiture</a></li>\n<li><a href=\"help:guide.renovation\">Rénovation et état des lieux</a></li>\n<li><a href=\"help:guide.electrical\">Électricité</a></li>\n<li><a href=\"help:guide.plumbing\">Plomberie</a></li>\n<li><a href=\"help:guide.hvac\">Chauffage et ventilation</a></li>\n<li><a href=\"help:guide.kitchen\">Cuisine</a></li>\n<li><a href=\"help:guide.library\">Meubles et objets</a></li>\n<li><a href=\"help:guide.views\">Coupes, façades et 3D</a></li>\n<li><a href=\"help:guide.sheets\">Mettre en page</a></li>\n<li><a href=\"help:guide.export\">Exporter</a></li>\n<li><a href=\"help:guide.import\">Partir d'un plan existant</a></li>\n<li><a href=\"help:guide.takeoff\">Métrés et estimation</a></li>\n<li><a href=\"help:guide.checks\">Conformité</a></li>\n<li><a href=\"help:guide.dossier\">Dossier acquéreur et diagnostics</a></li>\n<li><a href=\"help:guide.assistant\">Assistant IA</a></li>\n<li><a href=\"help:guide.site\">Terrain et ensoleillement</a></li>\n<li><a href=\"help:guide.versions\">Navigateur ou application de bureau</a></li>\n<li><a href=\"help:guide.shortcuts\">Raccourcis clavier et souris</a></li>\n<li><a href=\"help:guide.troubleshooting\">Résoudre un problème</a></li>\n</ol>\n<p class=\"help-online\"><a href=\"https://plancraft.ptitetete.org/guide/\">Lire cette page en ligne</a></p>\n",
  "language": "fr",
  "title": "Guide utilisateur",
  "topic": "panel:help",
  "url": "https://plancraft.ptitetete.org/guide/"
}
```

Schéma : [`commands/help.context.schema.json`](commands/help.context.schema.json)

### `help.search`

**read** : Cherche dans le guide embarqué et renvoie au plus 20 pages classées, avec un extrait.

- En bref : entrée `{text, language?, limit?: 1..20}` (10 par défaut) ; sortie `{results: [{help_id, title, excerpt, score}]}` classées par score (occurrences des mots, titre × 3 ; accents et majuscules indifférents, début de mot) puis dans l'ordre du sommaire
- Erreurs : `invalid_input` (texte vide, limite hors 1..20)
- Story : S25.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `language` | texte ou `null` | non | Langue des pages ; absente du guide : français. |
| `limit` | entier (min 1, max 20) | non | Nombre de pages renvoyées au plus (1 à 20, 10 par défaut). |
| `text` | texte | oui | Mots cherchés (accents et majuscules indifférents, début de mot). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `results` | tableau de SearchResult | oui | Pages classées par score décroissant, puis dans l'ordre du sommaire. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command help.search '{"limit":1,"text":"niveau"}'
```

Sortie de la commande :

```json
{
  "results": [
    {
      "excerpt": "…sous-sol et les combles s'ajoutent dans le panneau Niveaux et calques. Ajouter un niveau Ouvrez le panneau Niveaux et calques : bouton + à droite, ou menu Panneaux.…",
      "help_id": "guide.levels",
      "score": 16,
      "title": "Niveaux"
    }
  ]
}
```

Schéma : [`commands/help.search.schema.json`](commands/help.search.schema.json)

### `help.topic`

**read** : Renvoie en HTML la page du guide d'un outil, d'un panneau, d'une commande ou d'un identifiant d'aide, dans la langue de l'interface (sinon en français).

- En bref : entrée `{id, language?}` ; `id` : `tool:<outil>`, `panel:<panneau>`, `command:<commande>` (première page du sommaire qui la cite), `help_id` du guide (`guide.walls`) ou nom de page (`murs`) ; sortie `{help_id, title, html, url, language}` ; page dans la langue demandée, sinon en français ; HTML sans script, libellés traduits, liens entre pages en `help:<help_id>`, captures intégrées, lien final vers `url` (guide en ligne)
- Erreurs : `help_not_found`
- Story : S25.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `id` | texte | oui | `tool:<outil>`, `panel:<panneau>`, `command:<commande>`, `help_id` du guide ou nom de page. |
| `language` | texte ou `null` | non | Langue de l'interface (`fr`, `en`) ; page absente dans cette langue : français. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `help_id` | texte | oui |  |
| `html` | texte | oui | Page en HTML, sans script, captures intégrées. |
| `language` | texte | oui | Langue de la page renvoyée. |
| `title` | texte | oui |  |
| `url` | texte | oui | Même page dans le guide en ligne. |

Erreurs : `command_not_found`, `help_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command help.topic '{"id":"guide.index"}'
```

Sortie de la commande :

```json
{
  "help_id": "guide.index",
  "html": "<p>Vous débutez ? Commencez par <a href=\"help:guide.first_plan\">votre premier plan</a>, pas à pas.</p>\n<p>Le guide suit les tâches d'un projet, de la création à l'export. Chaque page cite les commandes utilisées : elles sont aussi accessibles en ligne de commande et à un assistant IA.</p>\n<ol>\n<li><a href=\"help:guide.start\">Démarrer</a></li>\n<li><a href=\"help:guide.first_plan\">Votre premier plan</a></li>\n<li><a href=\"help:guide.walls\">Tracer des murs</a></li>\n<li><a href=\"help:guide.openings\">Portes et fenêtres</a></li>\n<li><a href=\"help:guide.rooms\">Pièces et surfaces</a></li>\n<li><a href=\"help:guide.dimensions\">Coter le plan</a></li>\n<li><a href=\"help:guide.levels\">Niveaux</a></li>\n<li><a href=\"help:guide.structure\">Dalles, escaliers et doublages</a></li>\n<li><a href=\"help:guide.roof\">Toiture</a></li>\n<li><a href=\"help:guide.renovation\">Rénovation et état des lieux</a></li>\n<li><a href=\"help:guide.electrical\">Électricité</a></li>\n<li><a href=\"help:guide.plumbing\">Plomberie</a></li>\n<li><a href=\"help:guide.hvac\">Chauffage et ventilation</a></li>\n<li><a href=\"help:guide.kitchen\">Cuisine</a></li>\n<li><a href=\"help:guide.library\">Meubles et objets</a></li>\n<li><a href=\"help:guide.views\">Coupes, façades et 3D</a></li>\n<li><a href=\"help:guide.sheets\">Mettre en page</a></li>\n<li><a href=\"help:guide.export\">Exporter</a></li>\n<li><a href=\"help:guide.import\">Partir d'un plan existant</a></li>\n<li><a href=\"help:guide.takeoff\">Métrés et estimation</a></li>\n<li><a href=\"help:guide.checks\">Conformité</a></li>\n<li><a href=\"help:guide.dossier\">Dossier acquéreur et diagnostics</a></li>\n<li><a href=\"help:guide.assistant\">Assistant IA</a></li>\n<li><a href=\"help:guide.site\">Terrain et ensoleillement</a></li>\n<li><a href=\"help:guide.versions\">Navigateur ou application de bureau</a></li>\n<li><a href=\"help:guide.shortcuts\">Raccourcis clavier et souris</a></li>\n<li><a href=\"help:guide.troubleshooting\">Résoudre un problème</a></li>\n</ol>\n<p class=\"help-online\"><a href=\"https://plancraft.ptitetete.org/guide/\">Lire cette page en ligne</a></p>\n",
  "language": "fr",
  "title": "Guide utilisateur",
  "url": "https://plancraft.ptitetete.org/guide/"
}
```

Schéma : [`commands/help.topic.schema.json`](commands/help.topic.schema.json)

## Historique (`history.*`)

Les opérations d'un groupe (`history.begin_group` … `history.end_group`) s'annulent et se
rétablissent en une fois ; un groupe ouvert dans un groupe ouvert n'en fait qu'un. Au-delà de
1 000 opérations par document (`Workspace::history_limit`), les plus anciennes sont gardées sur
disque par l'hôte et relues à l'annulation. L'historique est écrit dans l'archive
(`history.jsonl`, voir `docs/format/`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `history.begin_group` | session | Ouvre un groupe : ses opérations s'annuleront en une seule fois. |
| `history.end_group` | session | Ferme le groupe d'opérations ouvert. |
| `history.list` | read | Liste les opérations de l'historique : date, commande, origine, état. |
| `history.redo` | session | Rétablit la dernière opération annulée (ou tout son groupe). |
| `history.replay` | session | Rejoue l'historique depuis le projet de départ dans un nouveau document. |
| `history.undo` | session | Annule la dernière opération du document (ou tout son groupe) ; avec `to`, revient à l'opération désignée en annulant toutes les plus récentes. |

### `history.begin_group`

**session** : Ouvre un groupe : ses opérations s'annuleront en une seule fois.

- En bref : entrée `{doc, label}` ; sortie `{}`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `label` | texte | oui | Libellé du groupe, affiché dans « Annuler : … ». |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/history.begin_group.schema.json`](commands/history.begin_group.schema.json)

### `history.end_group`

**session** : Ferme le groupe d'opérations ouvert.

- En bref : entrée `{doc}` ; sortie `{}`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_open_group`.

Schéma : [`commands/history.end_group.schema.json`](commands/history.end_group.schema.json)

### `history.list`

**read** : Liste les opérations de l'historique : date, commande, origine, état.

- En bref : entrée `{doc, limit?, offset?}` ; sortie `{ops: [{op_id, at, command, origin, undone, group?}], total}` de la plus ancienne à la plus récente
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `limit` | entier ou `null` (min 0) | non | Nombre maximal d'opérations renvoyées. |
| `offset` | entier ou `null` (min 0) | non | Nombre d'opérations sautées, depuis la plus ancienne. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ops` | tableau de ListedOp | oui | Opérations, de la plus ancienne à la plus récente. |
| `total` | entier (min 0) | oui | Nombre total d'opérations. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/history.list.schema.json`](commands/history.list.schema.json)

### `history.redo`

**session** : Rétablit la dernière opération annulée (ou tout son groupe).

- En bref : entrée `{doc}` ; sortie `{redone: op_id}` ; rétablit la dernière opération annulée, ou tout son groupe ; une nouvelle commande `write` après une annulation efface ce qui restait à rétablir
- Erreurs : `nothing_to_redo`, `outside_project`, `step_not_allowed`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `redone` | texte | oui | Opération rétablie (la plus ancienne du groupe). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `nothing_to_redo`, `outside_project`, `step_not_allowed`.

Schéma : [`commands/history.redo.schema.json`](commands/history.redo.schema.json)

### `history.replay`

**session** : Rejoue l'historique depuis le projet de départ dans un nouveau document.

- En bref : entrée `{doc, until?: op_id}` ; sortie `{doc}` : nouveau document, rejoué depuis le projet de départ de l'historique jusqu'à `until` inclus (par défaut toutes les opérations appliquées)
- Erreurs : `doc_not_found`, `replay_failed` (`op_id`, `command`, `cause`), `io_error`
- Story : S01.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document dont l'historique est rejoué. |
| `until` | texte ou `null` | non | Dernière opération à rejouer (incluse) ; par défaut toutes les opérations appliquées. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Nouveau document obtenu par le rejeu. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `replay_failed`.

Schéma : [`commands/history.replay.schema.json`](commands/history.replay.schema.json)

### `history.undo`

**session** : Annule la dernière opération du document (ou tout son groupe) ; avec `to`, revient à l'opération désignée en annulant toutes les plus récentes.

- En bref : entrée `{doc, to?}` ; sortie `{undone: [op_id]}` (de la plus récente à la plus ancienne) ; sans `to`, annule la dernière opération appliquée, ou tout son groupe
- Retour ciblé (`to`) : annule toutes les opérations plus récentes que `to`, qui reste appliquée, une à une (un groupe peut être coupé) ; « Revenir ici » du panneau Journal de l'application
- Erreurs : `nothing_to_undo` (rien d'appliqué après `to`), `op_not_found` (`to` absent de l'historique : rien n'est annulé), `outside_project` et `step_not_allowed` (étape hors du projet)
- Stories : S01.3, S14.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `to` | texte ou `null` | non | Retour ciblé (S14.11) : annule toutes les opérations plus récentes que celle-ci, qui reste appliquée. Sans `to`, annule la dernière opération (ou tout son groupe). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `undone` | tableau de texte | oui | Opérations annulées, de la plus récente à la plus ancienne. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `nothing_to_undo`, `op_not_found`, `outside_project`, `step_not_allowed`.

Schéma : [`commands/history.undo.schema.json`](commands/history.undo.schema.json)

## Hvac (`hvac.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `hvac.delete` | write | Supprime un équipement de chauffage ou de ventilation. |
| `hvac.list` | read | Liste les équipements de chauffage et de ventilation par niveau et par pièce, et les types proposés. |
| `hvac.place` | write | Pose un équipement de chauffage ou de ventilation (radiateur, plancher chauffant, pompe à chaleur, chaudière, ballon, VMC, bouche, entrée d'air) sur un mur, au sol ou au plafond. |
| `hvac.restore` | write | Rétablit les équipements de chauffage et de ventilation de niveaux tels quels (annulation). |
| `hvac.update` | write | Modifie un équipement de chauffage ou de ventilation : type, hôte, position, taille, caractéristiques. |

### `hvac.delete`

**write** : Supprime un équipement de chauffage ou de ventilation.

- En bref : entrée `{doc, equipment_id}` ; sortie `{}` ; inverse : `hvac.restore`
- Erreurs : `doc_not_found`, `equipment_not_found`
- Story : S19.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `equipment_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `equipment_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command hvac.delete '{"equipment_id":"01a24f84-4c00-7000-8000-000000000010"}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/hvac.delete.schema.json`](commands/hvac.delete.schema.json)

### `hvac.list`

**read** : Liste les équipements de chauffage et de ventilation par niveau et par pièce, et les types proposés.

- En bref : entrée `{doc, level_id?, room_id?, type?}` ; sortie `{equipment: [{equipment_id, level_id, type, mount, room_id?, wall_id?, point, rotation_deg, elevation, size, zone?, area_m2?, power_w?, airflow_m3h?, volume_l?}], types: [{type, mounts, size, wall_elevation, props, label}]}` ; équipements par niveau puis par pièce (ordre des pièces, hors pièce à la fin) ; `room_id` = pièce qui contient l'équipement (devant sa face au mur, centre de la zone d'un plancher chauffant) ; `types` = catalogue des types proposés, avec leurs supports admis (le premier sert par défaut) et leurs caractéristiques
- Erreurs : `doc_not_found`
- Story : S19.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |
| `room_id` | texte ou `null` | non |  |
| `type` | `radiator`, `underfloor_heating`, `heat_pump_indoor`, `heat_pump_outdoor`, `boiler`, `water_tank`, `ventilation_unit`, `extract_vent`, `air_inlet` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `equipment` | tableau de ListedEquipment | oui | Équipements par niveau, puis par pièce (dans l'ordre des pièces, hors pièce à la fin). |
| `types` | tableau de TypeEntry | oui | Types proposés (REQ-02), avec leurs supports et caractéristiques. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command hvac.list '{"type":"air_inlet"}'
```

Sortie de la commande :

```json
{
  "equipment": [],
  "types": [
    {
      "label": "R",
      "mounts": [
        "wall",
        "floor"
      ],
      "props": [
        "power_w"
      ],
      "size": [
        800.0,
        100.0,
        600.0
      ],
      "type": "radiator",
      "wall_elevation": 150.0
    },
    {
      "label": "PC",
      "mounts": [
        "floor"
      ],
      "props": [
        "power_w"
      ],
      "size": [
        0.0,
        0.0,
        0.0
      ],
      "type": "underfloor_heating",
      "wall_elevation": 0.0
    },
    {
      "label": "PAC",
      "mounts": [
        "wall",
        "floor"
      ],
      "props": [
        "power_w",
        "airflow_m3h"
      ],
      "size": [
        900.0,
        250.0,
        300.0
      ],
      "type": "heat_pump_indoor",
      "wall_elevation": 2000.0
    },
    {
      "label": "PAC",
      "mounts": [
        "floor",
        "wall"
      ],
      "props": [
        "power_w"
      ],
      "size": [
        900.0,
        350.0,
        700.0
      ],
      "type": "heat_pump_outdoor",
      "wall_elevation": 300.0
    },
    {
      "label": "CH",
      "mounts": [
        "wall",
        "floor"
      ],
      "props": [
        "power_w"
      ],
      "size": [
        450.0,
        350.0,
        750.0
      ],
      "type": "boiler",
      "wall_elevation": 1200.0
    },
    {
      "label": "ECS",
      "mounts": [
        "floor",
        "wall"
      ],
      "props": [
        "volume_l",
        "power_w"
      ],
      "size": [
        560.0,
        560.0,
        1600.0
      ],
      "type": "water_tank",
      "wall_elevation": 800.0
    },
    {
      "label": "VMC",
      "mounts": [
        "ceiling",
        "wall",
        "floor"
      ],
      "props": [
        "airflow_m3h",
        "power_w"
      ],
      "size": [
        500.0,
        400.0,
        200.0
      ],
      "type": "ventilation_unit",
      "wall_elevation": 2000.0
    },
    {
      "label": "B",
      "mounts": [
        "ceiling",
        "wall"
      ],
      "props": [
        "airflow_m3h"
      ],
      "size": [
        125.0,
        125.0,
        50.0
      ],
      "type": "extract_vent",
      "wall_elevation": 2100.0
    },
    {
      "label": "EA",
      "mounts": [
        "wall"
      ],
      "props": [
        "airflow_m3h"
      ],
      "size": [
        350.0,
        40.0,
        60.0
      ],
      "type": "air_inlet",
      "wall_elevation": 2050.0
    }
  ]
}
```

Schéma : [`commands/hvac.list.schema.json`](commands/hvac.list.schema.json)

### `hvac.place`

**write** : Pose un équipement de chauffage ou de ventilation (radiateur, plancher chauffant, pompe à chaleur, chaudière, ballon, VMC, bouche, entrée d'air) sur un mur, au sol ou au plafond.

- En bref : entrée `{doc, type, host: {wall_id?, level_id?, surface?: wall|floor|ceiling}, position?: [x, y], elevation?, rotation_deg?, size?: [l, p, h], zone?: [[x, y]…], props?: {power_w?, airflow_m3h?, volume_l?}, equipment_id?}` ; 9 types : `radiator`, `underfloor_heating` (zone au sol : `zone`, sans `position`), `heat_pump_indoor`, `heat_pump_outdoor`, `boiler`, `water_tank`, `ventilation_unit`, `extract_vent`, `air_inlet` ; avec `wall_id`, l'équipement s'accroche à la face du mur la plus proche de `position`, regarde vers la pièce et suit le mur quand il bouge ; avec `level_id`, il se pose au sol ou au plafond (premier support du type qui n'est pas un mur, ou `surface`), ou au mur le plus proche avec `surface: wall` ; `elevation` = dessous au-dessus du sol fini, par défaut celle du type au mur, 0 au sol, calculée sous le plafond ; taille par défaut celle du catalogue `data/hvac/types.json` ; un plancher chauffant refuse `position` et `size` ; sa zone ne se croise pas et son dernier point ne répète pas le premier ; taille limitée à 20 m, coordonnées données à 20 000 km ; sortie `{equipment_id, room_id?, level_id, mount, wall_id?, point, elevation}` ; inverse : `hvac.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found`, `invalid_host` (support que le type n'admet pas : entrée d'air au sol ou au plafond, plancher chauffant au mur ; ou aucun mur sur le niveau), `invalid_input` (type inconnu, hôte vide, `position` absente, zone de moins de 3 points ou d'aire nulle, taille nulle, `elevation` au plafond, caractéristique que le type n'admet pas)
- Story : S19.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `elevation` | nombre ou `null` (min 0.0) | non | Hauteur du dessous au-dessus du sol fini, en mm ; par défaut celle du type au mur, 0 au sol ; refusée au plafond (l'équipement se colle sous le plafond). |
| `equipment_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `host` | Host | oui | Mur, sol ou plafond (REQ-01). |
| `position` | tableau de nombre ou `null` | non | Point visé `[x, y]` en mm : centre au sol ou au plafond ; au mur, l'équipement s'accroche à la face la plus proche. Inutile pour un plancher chauffant (`zone`). |
| `props` | Props ou `null` | non | Puissance, débit ou volume selon le type (REQ-03). |
| `rotation_deg` | nombre ou `null` | non | Orientation d'un équipement au sol ou au plafond, en degrés (au mur : celle de la face). |
| `size` | tableau de nombre ou `null` | non | Largeur, profondeur et hauteur en mm ; par défaut celles du type. |
| `type` | `radiator`, `underfloor_heating`, `heat_pump_indoor`, `heat_pump_outdoor`, `boiler`, `water_tank`, `ventilation_unit`, `extract_vent`, `air_inlet` | oui | Type d'équipement. |
| `zone` | tableau de tableau de nombre ou `null` | non | Contour de la zone d'un plancher chauffant, en mm (au moins 3 points, sans répéter le premier à la fin). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevation` | nombre | oui |  |
| `equipment_id` | texte | oui |  |
| `level_id` | texte | oui |  |
| `mount` | `wall`, `floor`, `ceiling` | oui |  |
| `point` | tableau de nombre | oui | Point posé (sur la face du mur pour un équipement accroché). |
| `room_id` | texte ou `null` | non | Pièce qui contient l'équipement (REQ-05). |
| `wall_id` | texte ou `null` | non | Mur d'accroche. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_host`, `invalid_input`, `level_not_found`, `wall_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command hvac.place '{"host":{"level_id":"01a24f84-4c00-7000-8000-000000000002"},"position":[2000,1000],"props":{"power_w":1500},"type":"radiator"}'
```

Sortie de la commande :

```json
{
  "elevation": 0.0,
  "equipment_id": "01a24f84-4c00-7000-8000-000000000003",
  "level_id": "01a24f84-4c00-7000-8000-000000000002",
  "mount": "floor",
  "point": [
    2000.0,
    1000.0
  ]
}
```

Schéma : [`commands/hvac.place.schema.json`](commands/hvac.place.schema.json)

### `hvac.restore`

**write** : Rétablit les équipements de chauffage et de ventilation de niveaux tels quels (annulation).

- En bref : entrée `{doc, levels: [{level_id, equipment}]}` ; remet les équipements de chauffage et de ventilation des niveaux tels quels ; annulation commune des commandes `hvac.*` et du suivi des murs
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S19.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `levels` | tableau de LevelHvac | oui | Niveaux à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command hvac.restore '{"levels":[{"equipment":[],"level_id":"01a24f84-4c00-7000-8000-000000000002"}]}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/hvac.restore.schema.json`](commands/hvac.restore.schema.json)

### `hvac.update`

**write** : Modifie un équipement de chauffage ou de ventilation : type, hôte, position, taille, caractéristiques.

- En bref : entrée `{doc, equipment_id, type?, host?, position?, elevation?, rotation_deg?, size?, zone?, props?}` ; repose l'équipement avec les mêmes règles que `hvac.place`, en gardant ce qui n'est pas donné (même mur ou même support, hauteur, taille si le type ne change pas) ; un nouveau type laisse tomber les caractéristiques qu'il n'admet pas ; `props` ne change que les caractéristiques données, `null` en efface une ; sans `host` ni `position`, un équipement mural garde sa place, et décroché de son mur il reste libre jusqu'à ce qu'un `host` soit donné ; un hôte sur un autre niveau y déplace l'équipement ; sortie comme `hvac.place` ; inverse : `hvac.restore`
- Erreurs : `doc_not_found`, `equipment_not_found`, `level_not_found`, `wall_not_found`, `invalid_host`, `invalid_input`
- Story : S19.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `elevation` | nombre ou `null` (min 0.0) | non |  |
| `equipment_id` | texte | oui |  |
| `host` | Host ou `null` | non | Nouvel hôte ; par défaut le même (même mur, ou même support du même niveau). |
| `position` | tableau de nombre ou `null` | non |  |
| `props` | PropsPatch ou `null` | non | Caractéristiques à changer ; les autres restent. |
| `rotation_deg` | nombre ou `null` | non |  |
| `size` | tableau de nombre ou `null` | non |  |
| `type` | `radiator`, `underfloor_heating`, `heat_pump_indoor`, `heat_pump_outdoor`, `boiler`, `water_tank`, `ventilation_unit`, `extract_vent`, `air_inlet` ou `null` | non | Nouveau type ; sa taille par défaut remplace l'ancienne sans `size`, et les caractéristiques qu'il n'admet pas tombent. |
| `zone` | tableau de tableau de nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevation` | nombre | oui |  |
| `equipment_id` | texte | oui |  |
| `level_id` | texte | oui |  |
| `mount` | `wall`, `floor`, `ceiling` | oui |  |
| `point` | tableau de nombre | oui | Point posé (sur la face du mur pour un équipement accroché). |
| `room_id` | texte ou `null` | non | Pièce qui contient l'équipement (REQ-05). |
| `wall_id` | texte ou `null` | non | Mur d'accroche. |

Erreurs : `command_not_found`, `doc_not_found`, `equipment_not_found`, `invalid_host`, `invalid_input`, `level_not_found`, `wall_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command hvac.update '{"equipment_id":"01a24f84-4c00-7000-8000-000000000010","props":{"power_w":2000}}'
```

Sortie de la commande :

```json
{
  "elevation": 0.0,
  "equipment_id": "01a24f84-4c00-7000-8000-000000000010",
  "level_id": "01a24f84-4c00-7000-8000-000000000002",
  "mount": "floor",
  "point": [
    2000.0,
    1000.0
  ]
}
```

Schéma : [`commands/hvac.update.schema.json`](commands/hvac.update.schema.json)

## Textes traduits (`i18n.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `i18n.catalog` | read | Renvoie les messages d'une langue et la part des messages de la langue source qui y sont traduits. |

### `i18n.catalog`

**read** : Renvoie les messages d'une langue et la part des messages de la langue source qui y sont traduits.

- En bref : entrée `{lang}` ; sortie `{lang, messages: {clé: texte}, completeness}` : messages de la langue, variables laissées `{$nom}`, `completeness` = part des clés du français (langue source) traduites, entre 0 et 1
- Catalogues Fluent `crates/plancraft-i18n/locales/<langue>/<domaine>.ftl`, embarqués ; clé absente : texte français, clé journalisée
- Erreur : `unknown_language` (langue sans catalogue)
- Story : S22.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lang` | texte | oui | Langue du catalogue (`fr`, `en`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `completeness` | nombre | oui | Part des clés de la langue source (français) traduites, entre 0 et 1. |
| `lang` | texte | oui |  |
| `messages` | objet | oui | Clé → texte, variables laissées sous la forme `{$nom}`. |

Erreurs : `command_not_found`, `invalid_input`, `unknown_language`.

Schéma : [`commands/i18n.catalog.schema.json`](commands/i18n.catalog.schema.json)

## Jeu d'icônes (`icon.*`)

Jeu d'icônes de l'application : `assets/icons` (règles de dessin dans `assets/icons/README.md`),
décrit par `assets/icons/manifest.json`, embarqué à la compilation. Les interfaces chargent une
icône par identifiant (composant `apps/shared/ui/Icon.svelte`) et lisent son nom dans la clé de
traduction `icon-<id>-name`. Le contrôle `scripts/checks/icons_lint.py` vérifie en CI le manifeste,
la grille `0 0 32 32`, l'absence de texte et les couleurs (valeurs de `design/tokens.json`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `icon.list` | read | Liste les icônes du jeu de l'application : identifiant, style (calque, pastille, volume), fichier, famille et couleur d'accent ; filtre possible par style ou famille. |

### `icon.list`

**read** : Liste les icônes du jeu de l'application : identifiant, style (calque, pastille, volume), fichier, famille et couleur d'accent ; filtre possible par style ou famille.

- En bref : entrée `{style?, family?}` (`style` = `calque`, `pastille` ou `volume` ; `family` telle qu'écrite dans le manifeste) ; sortie `{icons: [{id, style, file, family, accent}]}` dans l'ordre du manifeste ; lecture seule
- Le libellé français du manifeste n'est pas renvoyé : le nom affiché vient de la clé `icon-<id>-name` de la langue choisie
- Erreur : `invalid_input` (style ou famille inconnus)
- Story : S14.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `family` | texte ou `null` | non | Seulement cette famille (telle qu'écrite dans le manifeste). |
| `style` | `calque`, `pastille`, `volume` ou `null` | non | Seulement ce style. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `icons` | tableau de Icon | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command icon.list '{"family":"Eau"}'
```

Sortie de la commande :

```json
{
  "icons": [
    {
      "accent": "#0B6BCB",
      "family": "Eau",
      "file": "outils/drop.svg",
      "id": "drop",
      "style": "calque"
    },
    {
      "accent": "#0B6BCB",
      "family": "Eau",
      "file": "outils/drain.svg",
      "id": "drain",
      "style": "calque"
    }
  ]
}
```

Schéma : [`commands/icon.list.schema.json`](commands/icon.list.schema.json)

## Ifc (`ifc.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `ifc.validate` | read | Contrôle le projet exporté en IFC, ou un fichier IFC, avec un fichier IDS 1.0 : objets conformes et non conformes par spécification, avec la facette en défaut. |

### `ifc.validate`

**read** : Contrôle le projet exporté en IFC, ou un fichier IFC, avec un fichier IDS 1.0 : objets conformes et non conformes par spécification, avec la facette en défaut.

- En bref : entrée `{doc?, ifc_path?, ids_path}` (exactement un de `doc` et `ifc_path`) ; sortie `{ifc_schema, passed, specifications: [{name, passed, other_version, applicable, conforming: [guid], failed: [{guid, entity, facet, expected, found}]}]}` ; lecture seule
- Contrôle IDS 1.0 (buildingSMART) : `doc` est exporté en IFC4 en mémoire (comme `export.ifc`), `ifc_path` est lu tel quel (IFC2X3, IFC4, IFC4X3)
- Six facettes : entité (et type prédéfini, repris du type d'objet ; table de correspondance IFC2X3), attribut, classification (héritée du type, références parentes), propriété (jeux du type remplacés par ceux de l'objet, quantités, valeurs converties en unités SI), matériau (nom ou catégorie, couches, profils, constituants), partie de (agrégation, groupe, contenance, imbrication, réservation)
- Restrictions XML Schema : énumération, motif (ancré, classes `\i` `\c`), bornes, longueurs ; réels comparés à 1e-6 près
- Applicabilité : `minOccurs` ≥ 1 exige au moins un objet concerné, `maxOccurs` 0 interdit tout objet concerné
- Une spécification qui ne vise pas la version IFC du fichier est contrôlée quand même (`other_version: true`)
- Erreurs : `invalid_ids` (avec `detail`, hors schéma IDS 1.0), `invalid_ifc` (avec `line`), `unsupported_schema`, `invalid_input` (`doc_or_ifc_path`)
- Validation : la CI passe les 334 cas publics de buildingSMART (`scripts/ci/fetch_ids_suite.sh`, taux publié dans le résumé du job `ifc`)
- Story : S12.12

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte ou `null` | non | Document contrôlé (exporté en IFC4 en mémoire). Exclusif de `ifc_path`. |
| `ids_path` | texte | oui | Fichier IDS 1.0. |
| `ifc_path` | texte ou `null` | non | Fichier IFC contrôlé à la place du projet (REQ-04). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ifc_schema` | texte | oui |  |
| `passed` | booléen | oui |  |
| `specifications` | tableau de SpecReport | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_ids`, `invalid_ifc`, `invalid_input`, `io_error`, `unsupported_schema`.

Schéma : [`commands/ifc.validate.schema.json`](commands/ifc.validate.schema.json)

## Imports (`import.*`)

Fichiers d'autres logiciels posés dans le projet ouvert.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `import.dxf` | write | Pose un plan DXF (ou DWG converti par l'outil externe) comme calque de fond vectoriel d'un niveau, unités converties en millimètres et calques conservés. |
| `import.ifc` | write | Importe une maquette IFC4 ou IFC 4.3 (nouveau projet ou fusion) : niveaux, murs, dalles, portes, fenêtres et pièces éditables, autres objets en maillages, avec un rapport par classe IFC. |
| `import.ifc.restore` | write | Remet les niveaux, types de planchers et objets importés tels qu'avant une fusion IFC (annulation de l'import). |
| `import.model` | write | Ajoute un modèle 3D glTF ou OBJ à la bibliothèque du projet comme objet posable, avec sa licence et son contour vu de dessus. |
| `import.sh3d` | session | Importe un projet .sh3d dans un nouveau document : niveaux, murs, pièces, portes, fenêtres et meubles (objet le plus proche de la bibliothèque ou boîte). |

### `import.dxf`

**write** : Pose un plan DXF (ou DWG converti par l'outil externe) comme calque de fond vectoriel d'un niveau, unités converties en millimètres et calques conservés.

- En bref : entrée `{doc, level_id, format?: dxf|dwg, units?, hidden_layers?, name?, opacity?}` et une source : `path` ou `asset_id` ; sortie `{underlay_id, asset_id, layers: [{name, visible, paths}], entities, skipped, mm_per_unit}` ; inverse : `underlay.delete`
- Le dessin devient un calque de fond vectoriel du niveau (`vector` du calque, format v37) : ses calques gardés dans leur ordre, avec leur couleur ; un calque éteint ou gelé dans le fichier arrive masqué. Le DXF est gardé en ressource du projet (`image/vnd.dxf`)
- Unités (REQ-07) : `units` (`mm`, `cm`, `dm`, `m`, `in`, `ft`) si donné, sinon `$INSUNITS` du fichier, sinon le millimètre ; tout est converti en mm. Le dessin garde ses coordonnées (son origine sur celle du projet) : un pixel du calque vaut un mm (`mm_per_px` 1), `underlay.calibrate` et `underlay.update` le calent ensuite
- Entités converties en traits : `LINE`, `LWPOLYLINE` et `POLYLINE` (arcs des renflements compris), `CIRCLE`, `ARC`, `ELLIPSE`, `SPLINE` (par ses points), blocs insérés (`INSERT`, 8 niveaux) et dessin des cotes ; laissées de côté et comptées dans `skipped` : textes, hachures, entités 3D, espace papier. DXF ASCII seulement
- `format: "dwg"` (ou extension `.dwg`) : converti en DXF par l'outil externe, puis importé ; c'est le DXF qui est gardé
- Affichage : traits d'un pixel sous les objets du niveau, à l'opacité du calque ; sommets et segments des calques affichés accrochables. `underlay.update {layers: {nom: bool}}` masque ou affiche chaque calque
- `underlay_id`, `mm_per_unit`, `offset`, `mm_per_px`, `rotation_deg`, `locked`, `visible` : identifiant et placement imposés (annulation de `underlay.delete`, rejeu)
- Erreurs : `invalid_dxf` (`reason` : `binary_dxf`, `unreadable_group_codes`, `no_entities_section`, `too_large` : plus de 10 millions de points ou 5 millions d'entités une fois les blocs développés, S26.2), `dwg_converter_missing`, `dwg_conversion_failed`, `level_not_found`, `asset_too_large`
- Story : S12.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte ou `null` | non | Ressource DXF déjà chargée dans le document (empreinte SHA-256). |
| `doc` | texte | oui | Document visé. |
| `format` | `dxf`, `dwg` ou `null` | non | Format de la source ; par défaut d'après l'extension, sinon le contenu. Un DWG passe par le convertisseur externe (REQ-09). |
| `hidden_layers` | tableau de texte ou `null` | non | Calques à masquer dès l'import ; par défaut ceux éteints ou gelés dans le fichier. |
| `level_id` | texte | oui | Niveau sous lequel poser le fond. |
| `locked` | booléen ou `null` | non | Verrouillé dès l'import. |
| `mm_per_px` | nombre ou `null` | non | Échelle, mm du projet par mm du dessin (1 par défaut ; rétablir un calage). |
| `mm_per_unit` | nombre ou `null` | non | Millimètres par unité du dessin, prioritaire sur `units` (rejeu, annulation). |
| `name` | texte ou `null` | non | Nom affiché ; par défaut le nom du fichier. |
| `offset` | tableau de nombre ou `null` | non | Coin haut gauche du dessin dans le projet, en mm ; par défaut le dessin garde ses coordonnées (son origine sur celle du projet). |
| `opacity` | nombre ou `null` (min 0.0, max 1.0) | non | Opacité de 0 à 1 (1 par défaut). |
| `path` | texte ou `null` | non | Fichier de l'hôte, DXF ou DWG (exactement une source parmi `path` et `asset_id`). |
| `rotation_deg` | nombre ou `null` | non | Rotation en degrés (0 par défaut). |
| `underlay_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation d'une suppression) ; par défaut un nouveau. |
| `units` | `mm`, `cm`, `dm`, `m`, `in`, `ft` ou `null` | non | Unité du dessin, prioritaire sur `$INSUNITS` ; sans l'une ni l'autre : le millimètre. |
| `visible` | booléen ou `null` | non | Affiché (vrai par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Ressource du projet qui porte le DXF (empreinte SHA-256). |
| `entities` | entier (min 0) | oui | Entités converties en traits. |
| `layers` | tableau de ImportedLayer | oui | Calques du dessin (REQ-08). |
| `mm_per_unit` | nombre | oui | Millimètres par unité appliqués (REQ-07). |
| `skipped` | objet | non | Entités laissées de côté (textes, hachures, 3D…), par type DXF. |
| `underlay_id` | texte | oui |  |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `doc_not_found`, `dwg_conversion_failed`, `dwg_converter_missing`, `file_not_found`, `invalid_dxf`, `invalid_input`, `io_error`, `level_not_found`.

Schéma : [`commands/import.dxf.schema.json`](commands/import.dxf.schema.json)

### `import.ifc`

**write** : Importe une maquette IFC4 ou IFC 4.3 (nouveau projet ou fusion) : niveaux, murs, dalles, portes, fenêtres et pièces éditables, autres objets en maillages, avec un rapport par classe IFC.

- En bref : entrée `{path, mode: new|merge, doc?, level_map?, name?, import_id?}` ; sortie `{doc, import_id, report: {schema, mm_per_unit, by_class: {classe: {read, rebuilt, meshed, skipped}}, levels, walls, slabs, openings, rooms, meshed_objects}}` ; inverse : `project.close` (mode `new`), `import.ifc.restore` (mode `merge`)
- Lit un fichier IFC4 ou IFC 4.3 au format STEP (lecteur écrit dans le projet) ; coordonnées converties en mm (unité de longueur du projet IFC, préfixes SI et unités converties) et rapportées au repère du bâtiment (sans les décalages de géoréférencement)
- `mode: "new"` : nouveau projet (nom : `name`, sinon celui du projet IFC, sinon du fichier), sans `doc` ; `mode: "merge"` : dans le projet `doc`. Un étage rejoint le niveau désigné par `level_map` (clé : GlobalId ou nom de l'étage), sinon le niveau existant de même altitude, sinon un nouveau niveau
- Niveaux : un par `IfcBuildingStorey`, altitude de son placement ; hauteur d'étage jusqu'à l'étage suivant (le dernier : hauteur de ses murs)
- Murs (`IfcWall`) : contour en plan de la géométrie (extrusion, faces ou triangles) ; une bande droite donne axe, épaisseur et hauteur ; extrémités raccordées à l'axe du mur voisin (angles, T). Cloisons : `PredefinedType` `PARTITIONING`. Mur courbe, en L ou sans bande droite : objet maillé
- Portes et fenêtres : posées dans le mur percé (`IfcRelFillsElement` puis `IfcRelVoidsElement`), décalage, largeur, hauteur et allège mesurés sur l'ouverture
- Dalles (`IfcSlab`) : plancher du niveau si le contour est l'emprise des murs, plancher de pièce s'il est celui d'une pièce, libre sinon ; dessus et épaisseur gardés (type de plancher `Plancher importé … mm` créé pour une épaisseur autre que celle du niveau) ; trémies : ouvertures qui percent la dalle. Toiture ou dalle de plus de 600 mm : objet maillé
- Pièces : détectées depuis les murs, nommées d'après l'`IfcSpace` qui les recouvre (nom, ou nom long si le nom n'est qu'un numéro) ; un espace sans murs autour devient une pièce non fermée à son contour
- Autres objets (meubles, toitures, escaliers, proxys…) : maillage en ressource `.glb`, article de bibliothèque (catégorie `ifc`, licence `NOASSERTION`, auteur = fichier) posé à sa place. Objet sans géométrie lisible : compté dans `skipped`
- `import_id` : graine des identifiants créés, notée par l'historique : le rejeu recrée les mêmes objets (le fichier doit rester à son chemin)
- Erreurs : `invalid_ifc` (avec `line` et `detail`, fichier illisible ou tronqué), `unsupported_schema` (IFC2X3 et autres), `level_not_found` (`level_map`), `invalid_input` (`doc_required`, `doc_not_allowed`)
- Story : S12.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte ou `null` | non | Document où fusionner (mode `merge`) ; absent en mode `new`. |
| `import_id` | texte ou `null` | non | Graine des identifiants créés ; notée par l'historique pour le rejeu. |
| `level_map` | objet ou `null` | non | Étage IFC (GlobalId ou nom) → niveau existant où le fusionner. Sans correspondance, un étage rejoint le niveau existant de même altitude, sinon un nouveau niveau. |
| `mode` | `new`, `merge` | oui |  |
| `name` | texte ou `null` | non | Nom du nouveau projet (mode `new`) ; défaut : nom du projet IFC, sinon du fichier. |
| `path` | texte | oui | Fichier `.ifc` (STEP) lu. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document qui a reçu l'import (nouveau en mode `new`). |
| `import_id` | texte | oui |  |
| `report` | ImportReport | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_ifc`, `invalid_input`, `io_error`, `level_not_found`, `unsupported_schema`.

Schéma : [`commands/import.ifc.schema.json`](commands/import.ifc.schema.json)

### `import.ifc.restore`

**write** : Remet les niveaux, types de planchers et objets importés tels qu'avant une fusion IFC (annulation de l'import).

- En bref : entrée `{doc, levels, floor_types, imported_items}` ; sortie `{}` ; inverse : `import.ifc.restore` avec l'état remplacé
- Annulation d'une fusion `import.ifc` : niveaux, types de planchers et objets importés remis tels quels ; les ressources ajoutées restent dans le projet
- Story : S12.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `floor_types` | tableau de FloorType | oui |  |
| `imported_items` | tableau de ImportedItem | oui |  |
| `levels` | tableau de Level | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/import.ifc.restore.schema.json`](commands/import.ifc.restore.schema.json)

### `import.model`

**write** : Ajoute un modèle 3D glTF ou OBJ à la bibliothèque du projet comme objet posable, avec sa licence et son contour vu de dessus.

- En bref : entrée `{doc, name, category, license: {spdx, author, source_url?}}` et une source : `path` ou `asset_id` ; sortie `{library_item_id, size_mm: [x, y, z], triangles, asset_id}` ; inverse : `library.imported.delete`, puis `asset.remove` si l'import a ajouté la ressource ; tâche longue par MCP
- Formats : glTF 2.0 (`.glb`, ou `.gltf` avec tampons et images embarqués ou voisins) et OBJ (`.mtl` et textures voisins), reconnus par leur contenu. Les noms de fichiers voisins sont relatifs au fichier, sans remontée (`..`) ni chemin absolu
- Unités : mètres, axe vertical +y (convention glTF, supposée pour l'OBJ). Transformations des nœuds appliquées, primitives non triangulaires ignorées
- Normalisation : origine au centre de l'emprise en plan, au sol ; le maillage normalisé est gardé en ressource `.glb` du projet (`model/gltf-binary`), matériaux PBR et textures de couleur compris
- L'objet entre dans la bibliothèque du projet (`imported_items`, format v42) : identifiant `imported-<uuid>`, sous-catégorie `imported`, posé au sol, redimensionnable. Il se pose par `library.place` (`scale` uniforme ou par axe, REQ-07), se modifie par `object.*` et se dessine en plan par son contour vu de dessus (enveloppe convexe, REQ-08), en 3D par son maillage
- Licence (REQ-09) : identifiant SPDX libre (`CC0-1.0`, `CC-BY-*` sans NC ni ND) et auteur obligatoires, sinon `license_required` ; les objets sous CC-BY posés apparaissent dans les crédits des documents
- Taille (REQ-10) : au-delà de `max_model_triangles` triangles (réglage de la session, 200 000 par défaut), `model_too_complex` (`triangles`, `max`)
- `asset_id`, `library_item_id` : source et identifiant imposés (rejeu, annulation de `library.imported.delete`)
- Erreurs : `license_required`, `model_too_complex`, `unsupported_media_type`, `invalid_model` (`detail`), `file_not_found` (fichier ou voisin absent), `asset_not_found`, `asset_too_large`, `invalid_input` (`category` inconnue, nom vide)
- Story : S12.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte ou `null` | non | Ressource `.glb` déjà chargée dans le document (rejeu, annulation d'une suppression). |
| `category` | texte | oui | Catégorie de la bibliothèque (`living`, `kitchen`, `bathroom`…). |
| `doc` | texte | oui | Document visé. |
| `library_item_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation) ; par défaut un nouveau. |
| `license` | LicenseInput ou `null` | non | Licence du modèle : obligatoire (`license_required` sinon, REQ-09). |
| `name` | texte | oui | Nom affiché dans la bibliothèque. |
| `path` | texte ou `null` | non | Fichier de l'hôte : `.glb`, `.gltf` (tampons et textures voisins ou embarqués) ou `.obj` (fichier `.mtl` et textures voisins). Exactement une source parmi `path` et `asset_id`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Ressource `.glb` normalisée du projet. |
| `library_item_id` | texte | oui | Identifiant de l'objet de bibliothèque, à passer à `library.place`. |
| `size_mm` | tableau de nombre | oui | Taille naturelle : largeur, profondeur, hauteur, en mm. |
| `triangles` | entier (min 0) | oui | Nombre de triangles. |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `invalid_model`, `io_error`, `license_required`, `model_too_complex`, `unsupported_media_type`.

Schéma : [`commands/import.model.schema.json`](commands/import.model.schema.json)

### `import.sh3d`

**session** : Importe un projet .sh3d dans un nouveau document : niveaux, murs, pièces, portes, fenêtres et meubles (objet le plus proche de la bibliothèque ou boîte).

- En bref : entrée `{path, furniture?: match|box|skip, name?}` ; sortie `{doc, report: {levels, walls, rooms, openings, furniture: {matched, boxed, skipped}, ignored}}` ; nouveau document (sans annulation), tâche longue par MCP
- Lecture de l'entrée `Home.xml` de l'archive, d'après la description XML publique du format (centimètres convertis en mm, axe Y inversé) ; les modèles 3D et textures du fichier ne sont pas lus (licences inconnues)
- Niveaux (altitude, hauteur, épaisseur de plancher), murs (tracé, épaisseur, hauteur ; courbes ramenés à la corde, en pente à leur plus grande hauteur), pièces (nom repris par la pièce détectée qui les recouvre), portes et fenêtres dans le mur le plus proche du même niveau (largeur, hauteur, allège ; fenêtre d'après le nom, sinon allège > 300 mm)
- Meubles : `match` (défaut) prend l'objet de la bibliothèque désigné par un mot du nom (français ou anglais), de dimensions les plus proches, sinon une boîte aux mêmes dimensions (objet du projet) ; `box` : toujours une boîte ; `skip` : ignorés
- `ignored` compte ce qui n'est pas repris : murs nuls, portes et fenêtres sans mur, lignes, cotes, textes, caméras…
- Erreurs : archive ou XML illisible, `Home.xml` absent : `invalid_sh3d` ; `file_not_found`, `io_error`
- Story : S12.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `furniture` | `match`, `box`, `skip` | non |  |
| `name` | texte ou `null` | non | Nom du projet créé ; absent : celui du fichier, sinon le nom du fichier. |
| `path` | texte | oui | Fichier `.sh3d` lu. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document créé. |
| `report` | ImportReport | oui |  |

Erreurs : `command_not_found`, `file_not_found`, `invalid_input`, `invalid_sh3d`, `io_error`.

Schéma : [`commands/import.sh3d.schema.json`](commands/import.sh3d.schema.json)

## Échanges (`io.*`)

Formats lus et écrits par PlanCraft, déclarés dans le registre de `plancraft-io` : version, sens,
niveau de prise en charge (complet, partiel avec ses manques, prévu avec sa story), extension,
bibliothèque ou outil externe et sa licence. La même table est publiée dans `docs/formats.md`,
générée par `plancraft-cli docs formats` et contrôlée en CI (`--check`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `io.dwg.convert` | read | Convertit un fichier entre DWG et DXF par l'outil externe configuré, appelé en processus séparé. |
| `io.formats.list` | read | Donne les formats lus et écrits : version, sens, niveau de prise en charge, manques, extension, bibliothèque et licence. |

### `io.dwg.convert`

**read** : Convertit un fichier entre DWG et DXF par l'outil externe configuré, appelé en processus séparé.

- En bref : entrée `{input, output}` ; sortie `{output, bytes}` ; le sens se lit aux extensions (`.dwg` → `.dxf` ou l'inverse) ; lecture seule du projet
- Le DWG n'est jamais lu ni écrit par PlanCraft : l'outil choisi par l'utilisateur est appelé en processus séparé `<programme> <entrée> <sortie>` (fichiers temporaires), arrêté après 120 s. Chemin de l'outil : préférence « Convertisseur DWG » de l'application, sinon la variable d'environnement `PLANCRAFT_DWG_CONVERTER`. Aucune bibliothèque DWG n'est liée (INV-4)
- Erreurs : `dwg_converter_missing` (aucun outil : le message donne la variable et la forme de l'appel), `dwg_conversion_failed` (`reason` : `spawn`, `exit_status`, `no_output`, `timeout`, `io`)
- Story : S12.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `input` | texte | oui | Fichier lu (DWG ou DXF). |
| `output` | texte | oui | Fichier écrit (DXF ou DWG, l'autre format que l'entrée). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui |  |
| `output` | texte | oui |  |

Erreurs : `command_not_found`, `dwg_conversion_failed`, `dwg_converter_missing`, `file_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/io.dwg.convert.schema.json`](commands/io.dwg.convert.schema.json)

### `io.formats.list`

**read** : Donne les formats lus et écrits : version, sens, niveau de prise en charge, manques, extension, bibliothèque et licence.

- En bref : entrée `{direction?}` (`read` : formats lus, `write` : formats écrits, `both` : formats lus et écrits) ; sortie `{formats: [{id, name, version, direction, level, missing, extension, library, license, story, export_command?, export_input?, export_extension?}]}` ; lecture seule
- `export_command` : commande qui écrit le format (`export.pdf`, `export.dxf`, `export.ifc`, `view.export`, `export.gltf`, `export.obj`) ; `export_input` : entrée qu'elle doit recevoir pour ce format (`{"format": "svg"}`) ; `export_extension` : extension du fichier écrit (`.glb` pour glTF). Le dialogue Exporter de l'interface (S24.16) en tire sa liste de formats et ses options (schéma de la commande)
- Story : S12.8, S24.16

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `direction` | `read`, `write`, `both` ou `null` | non | `read`, `write` ou `both` (formats lus et écrits) ; absent : tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `formats` | tableau de ListedFormat | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/io.formats.list.schema.json`](commands/io.formats.list.schema.json)

## Issue (`issue.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `issue.create` | write | Crée une remarque liée à des objets, avec la caméra de la vue 3D, un commentaire et une capture. |
| `issue.list` | read | Liste les remarques avec leurs objets liés et les GlobalId IFC sans objet dans le projet. |
| `issue.open` | session | Ouvre une remarque : la vue 3D reprend la caméra du point de vue et les objets liés sont sélectionnés. |
| `issue.restore` | write | Remet les remarques du projet (annulation des commandes de remarques). |

### `issue.create`

**write** : Crée une remarque liée à des objets, avec la caméra de la vue 3D, un commentaire et une capture.

- En bref : entrée `{doc, title, description?, object_ids?, comment?, author?, snapshot_asset_id?}` ; sortie `{issue_id, ifc_guids}` ; inverse : `issue.restore`
- Remarque de type `Issue`, statut `Open`, un point de vue : caméra de la vue 3D du document, objets `object_ids` (la sélection du document par défaut) désignés par leur GlobalId IFC (celui de `export.ifc`), capture facultative (ressource PNG ou JPEG déjà chargée)
- `issue` : signalement complet tel qu'il a été créé, noté dans l'historique ; rétablir le rend à l'identique, date et identifiants compris
- Story : S12.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `author` | texte ou `null` | non | Auteur (`PlanCraft` par défaut). |
| `comment` | texte ou `null` | non | Premier commentaire. |
| `description` | texte ou `null` | non |  |
| `doc` | texte | oui |  |
| `issue` | Issue ou `null` | non | Signalement tel qu'il a été créé (rejeu) : identifiants, date et caméra compris. |
| `object_ids` | tableau de texte ou `null` | non | Objets concernés ; absent : la sélection du document. |
| `snapshot_asset_id` | texte ou `null` | non | Capture : ressource du projet déjà chargée (`asset.add`), PNG ou JPEG. |
| `title` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ifc_guids` | tableau de texte | oui | GlobalId IFC des objets liés. |
| `issue_id` | texte | oui |  |

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command issue.create '{"comment":"Portée à confirmer.","object_ids":[],"title":"Linteau à vérifier"}'
```

Sortie de la commande :

```json
{
  "ifc_guids": [],
  "issue_id": "01a24f84-4c00-7000-8000-000000000003"
}
```

Schéma : [`commands/issue.create.schema.json`](commands/issue.create.schema.json)

### `issue.list`

**read** : Liste les remarques avec leurs objets liés et les GlobalId IFC sans objet dans le projet.

- En bref : entrée `{doc}` ; sortie `{issues: [{issue_id, title, status, topic_type, author, created_at, comments, viewpoints, object_ids, missing_guids}]}` ; lecture seule
- `object_ids` : objets du projet retrouvés par leur GlobalId ; `missing_guids` : GlobalId sans objet dans le projet (gardés)
- Story : S12.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `issues` | tableau de IssueSummary | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command issue.list '{}'
```

Sortie de la commande :

```json
{
  "issues": []
}
```

Schéma : [`commands/issue.list.schema.json`](commands/issue.list.schema.json)

### `issue.open`

**session** : Ouvre une remarque : la vue 3D reprend la caméra du point de vue et les objets liés sont sélectionnés.

- En bref : entrée `{doc, issue_id, viewpoint_id?}` ; sortie `{view_id, camera, object_ids, missing_guids}` ; état d'affichage, sans annulation
- La vue 3D `3d` reprend la caméra du point de vue (premier par défaut ; point visé à 10 m dans la direction de visée, angle de champ) et la sélection devient les objets liés
- Story : S12.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `issue_id` | texte | oui |  |
| `viewpoint_id` | texte ou `null` | non | Point de vue ; absent : le premier. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `camera` | booléen | oui | Caméra appliquée. |
| `missing_guids` | tableau de texte | oui | GlobalId sans objet dans le projet. |
| `object_ids` | tableau de texte | oui | Objets sélectionnés. |
| `view_id` | texte | oui | Vue 3D réglée. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `issue_not_found`, `viewpoint_not_found`.

Schéma : [`commands/issue.open.schema.json`](commands/issue.open.schema.json)

### `issue.restore`

**write** : Remet les remarques du projet (annulation des commandes de remarques).

- En bref : inverse commun des commandes de remarques : remet la liste complète des remarques
- Story : S12.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `issues` | tableau de Issue | oui | Remarques complètes à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command issue.restore '{"issues":[]}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/issue.restore.schema.json`](commands/issue.restore.schema.json)

## Raccourcis clavier (`keymap.*`)

Raccourcis des outils et des menus (S25.3). Les actions viennent des outils déclarés au registre
(`tool:<outil>`, contexte `plan`) et de la table des menus de `keymap.rs` (`menu:<entrée>`, contexte
`global`, qui gêne tous les autres). La vue 3D et les feuilles n'ont pas de raccourci à changer : elles
n'ont pas de contexte. Un raccourci a une seule écriture : `M`, `F2`, `CmdOrCtrl+Shift+S` ; la touche
est le caractère produit, pas sa place sur le clavier. Seule la surcharge est enregistrée, sous
`keymap` dans `preferences/app.json`. À la lecture, les choix de l'utilisateur passent avant les
raccourcis par défaut, et deux actions qui se gênent n'ont jamais la même touche. `keymap.set` et
`keymap.reset` ne sont pas offertes aux agents MCP, comme `prefs.set`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `keymap.cheatsheet` | read | Écrit l'aide-mémoire des raccourcis clavier en PDF A4, une rubrique par métier. |
| `keymap.get` | read | Lit les raccourcis clavier des outils et des menus : raccourci par défaut et raccourci en vigueur de chaque action. |
| `keymap.reset` | session | Remet les raccourcis clavier demandés, ou tous, à leur valeur par défaut. |
| `keymap.set` | session | Donne un autre raccourci clavier à un outil ou à une entrée de menu, ou le retire ; un raccourci déjà pris ou réservé est refusé. |

### `keymap.cheatsheet`

**read** : Écrit l'aide-mémoire des raccourcis clavier en PDF A4, une rubrique par métier.

- En bref : entrée `{path, language?, platform?}` ; sortie `{path, pages}` ; PDF A4 à deux colonnes, une rubrique par métier, puis les menus et les touches fixes ; `platform` : `mac` (Cmd) ou `other` (Ctrl), absent : la machine
- Erreurs : `invalid_input` (langue non livrée), `write_failed`
- Story : S25.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `language` | texte ou `null` | non | Langue des textes ; absente : celle de l'interface. |
| `path` | texte | oui | Fichier `.pdf` écrit. |
| `platform` | `mac`, `other` ou `null` | non | Clavier montré ; absent : celui de la machine. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `pages` | entier (min 0) | oui |  |
| `path` | texte | oui |  |

Erreurs : `command_not_found`, `invalid_input`, `write_failed`.

Exemple :

```sh
plancraft-cli run --command keymap.cheatsheet '{"language":"fr","path":"raccourcis.pdf","platform":"other"}'
```

Sortie de la commande :

```json
{
  "pages": 1,
  "path": "raccourcis.pdf"
}
```

Schéma : [`commands/keymap.cheatsheet.schema.json`](commands/keymap.cheatsheet.schema.json)

### `keymap.get`

**read** : Lit les raccourcis clavier des outils et des menus : raccourci par défaut et raccourci en vigueur de chaque action.

- En bref : entrée `{actions?}` (absentes : toutes) ; sortie `{actions: [{id, context, label_key, group_key, default?, effective?}]}`, outils dans l'ordre du rail puis menus ; `effective` absent : aucun raccourci
- Erreur : `action_not_found`
- Story : S25.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `actions` | tableau de texte ou `null` | non | Actions voulues ; absentes : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `actions` | tableau de Action | oui | Outils dans l'ordre du rail, puis entrées de menu. |

Erreurs : `action_not_found`, `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command keymap.get '{"actions":["tool:wall","menu:undo"]}'
```

Sortie de la commande :

```json
{
  "actions": [
    {
      "context": "plan",
      "default": "M",
      "effective": "M",
      "group_key": "trade-structure",
      "id": "tool:wall",
      "label_key": "tool-wall"
    },
    {
      "context": "global",
      "default": "CmdOrCtrl+Z",
      "effective": "CmdOrCtrl+Z",
      "group_key": "menu-edit",
      "id": "menu:undo",
      "label_key": "menu-edit-undo"
    }
  ]
}
```

Schéma : [`commands/keymap.get.schema.json`](commands/keymap.get.schema.json)

### `keymap.reset`

**session** : Remet les raccourcis clavier demandés, ou tous, à leur valeur par défaut.

- En bref : entrée `{actions?}` (absentes ou vides : toutes) ; sortie `{reset}`, les actions dont la surcharge a été retirée ; rien n'est retiré si la touche par défaut a été donnée à une autre action
- Erreurs : `action_not_found`, `shortcut_conflict`, `storage_failed`
- Story : S25.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `actions` | tableau de texte ou `null` | non | Actions à remettre à leur raccourci par défaut ; absentes ou vides : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `reset` | tableau de texte | oui | Actions dont la surcharge a été retirée. |

Erreurs : `action_not_found`, `command_not_found`, `invalid_input`, `shortcut_conflict`, `storage_failed`.

Exemple :

```sh
plancraft-cli run --command keymap.reset '{}'
```

Sortie de la commande :

```json
{
  "reset": []
}
```

Schéma : [`commands/keymap.reset.schema.json`](commands/keymap.reset.schema.json)

### `keymap.set`

**session** : Donne un autre raccourci clavier à un outil ou à une entrée de menu, ou le retire ; un raccourci déjà pris ou réservé est refusé.

- En bref : entrée `{action, shortcut}` ; sortie `{action, effective}` ; `null` retire le raccourci ; reprendre la valeur par défaut retire la surcharge ; un outil prend une lettre seule, Ctrl (Cmd) avec une lettre, ou une touche de fonction ; un menu prend Ctrl avec une lettre, un chiffre ou un signe, ou une touche de fonction ; R, F1, F6, F9 et F10 ont un rôle fixe ; Alt est refusé, il compose des signes sur certains claviers
- Erreurs : `action_not_found`, `invalid_input` (pas un raccourci, ou pas pour cette action), `shortcut_conflict` (`action` et `name` : l'action en place), `shortcut_reserved` (système, touches fixes de l'application), `storage_failed`
- Story : S25.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `action` | texte | oui | Action : `tool:<outil>` ou `menu:<entrée>`, lue par `keymap.get`. |
| `shortcut` | texte ou `null` | non | Nouveau raccourci (`M`, `F2`, `CmdOrCtrl+Shift+S`) ; `null` : l'action n'en a plus. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `action` | texte | oui |  |
| `effective` | texte ou `null` | non | Raccourci en vigueur, dans sa forme unique ; `null` : aucun. |

Erreurs : `action_not_found`, `command_not_found`, `invalid_input`, `shortcut_conflict`, `shortcut_reserved`, `storage_failed`.

Exemple :

```sh
plancraft-cli run --command keymap.set '{"action":"tool:wall","shortcut":"K"}'
```

Sortie de la commande :

```json
{
  "action": "tool:wall",
  "effective": "K"
}
```

Schéma : [`commands/keymap.set.schema.json`](commands/keymap.set.schema.json)

## Cuisine (`kitchen.*`)

Meubles de cuisine modulaires (S10.1). Un meuble est un caisson paramétrique d'un niveau (format
v41, `levels[].cabinets`) : type (`base`, `wall`, `tall`, `corner`, `sink`, `drawers`,
`filler`), largeur, hauteur, profondeur, hauteur de pose, façades (porte à charnières `left` ou
`right`, porte relevable `up`, tiroir `pull`). Largeurs standard, fileurs et styles sont dans
`data/kitchen/styles.json` : largeurs 15, 20, 30, 40, 45, 50, 60, 80, 90 et 120 cm (toute autre
largeur est acceptée), fileur de 30 à 100 mm ; style `standard` : meubles bas 870 mm socle compris
et 600 mm de profondeur, meubles hauts de 720 mm posés à 1450 mm et 350 mm de profondeur,
colonnes de 2170 mm (haut des meubles hauts) ; style `haute` plus grand. Dimensions courantes en
France, décrites par le projet ; aucune règle réglementaire.

Un meuble posé près d'un mur s'y adosse (dos à moins de 200 mm de la face) et se colle au meuble
voisin de la même face et de la même rangée s'il en est à moins de 100 mm ; il suit son mur quand
le mur bouge. Un meuble qui chevauche une ouverture de son mur à la même hauteur, un autre meuble
ou un mur est posé quand même et signalé (`cabinet_conflict`). Plan : contour de l'emprise, en
tireté pour un meuble haut, diagonales pour une colonne ; 3D : socle en retrait, caisson et
façades générés.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `kitchen.appliance.delete` | write | Supprime un appareil électroménager et sa découpe. |
| `kitchen.appliance.place` | write | Pose un appareil électroménager dans un meuble, sur le plan de travail (avec sa découpe) ou librement. |
| `kitchen.appliance.restore` | write | Rétablit l'électroménager d'un niveau (annulation). |
| `kitchen.appliance.update` | write | Modifie un appareil électroménager posé : puissance électrique. |
| `kitchen.backsplash.create` | write | Pose une crédence le long des bords du plan de travail contre les murs, jusqu'aux meubles hauts ou à la hauteur donnée. |
| `kitchen.backsplash.delete` | write | Retire la crédence d'un plan de travail. |
| `kitchen.cabinet.delete` | write | Supprime un meuble de cuisine. |
| `kitchen.cabinet.place` | write | Pose un meuble de cuisine (bas, haut, colonne, angle, sous évier, à tiroirs, fileur) d'une largeur standard ou libre ; près d'un mur, il s'y adosse et se colle au meuble voisin. |
| `kitchen.cabinet.update` | write | Modifie un meuble de cuisine : type, dimensions, façades, position. |
| `kitchen.check` | read | Contrôle l'ergonomie de la cuisine : passages devant les meubles, triangle évier, plaque, réfrigérateur et portes qui se heurtent. Recommandations, pas des règles. |
| `kitchen.cutout.add` | write | Perce un plan de travail pour un évier, une plaque ou un autre encastré ; signale une découpe trop près du bord. |
| `kitchen.cutout.delete` | write | Retire une découpe d'un plan de travail. |
| `kitchen.elevations` | write | Crée une élévation intérieure cotée par mur portant des meubles de cuisine, et par pièce si le mur en borde plusieurs (les élévations déjà présentes sont gardées). |
| `kitchen.list` | read | Liste les meubles de cuisine avec leur type, leurs dimensions, leurs façades et leurs conflits, ainsi que les largeurs standard et les styles. |
| `kitchen.restore` | write | Rétablit les meubles de cuisine d'un niveau (annulation). |
| `kitchen.run.create` | write | Remplit une face de mur de modules standard entre deux bornes, avec un fileur pour le reste. |
| `kitchen.services.sync` | write | Liste les besoins électriques et en eau des appareils de cuisine sans point correspondant, crée en option les points manquants et les prises de plan de travail, et signale les points cachés par un meuble haut ou dans une découpe. |
| `kitchen.worktop.create` | write | Pose un plan de travail continu sur des meubles bas, avec débords avant et latéraux, joints d'angle et joints proposés si le matériau est trop court. |
| `kitchen.worktop.delete` | write | Supprime un plan de travail avec ses découpes et sa crédence. |
| `kitchen.worktop.restore` | write | Rétablit les plans de travail d'un niveau (annulation). |
| `kitchen.worktop.update` | write | Modifie un plan de travail : meubles couverts, épaisseur, débords, matériau, longueur maximale, distance minimale des découpes. |

### `kitchen.appliance.delete`

**write** : Supprime un appareil électroménager et sa découpe.

- En bref : entrée `{doc, appliance_id}` ; retire l'appareil et sa découpe liée ; sortie `{}` ; inverse : `kitchen.appliance.restore`
- Erreurs : `doc_not_found`, `appliance_not_found`
- Story : S10.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliance_id` | texte | oui |  |
| `doc` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `appliance_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/kitchen.appliance.delete.schema.json`](commands/kitchen.appliance.delete.schema.json)

### `kitchen.appliance.place`

**write** : Pose un appareil électroménager dans un meuble, sur le plan de travail (avec sa découpe) ou librement.

- En bref : entrée `{doc, kind, host_cabinet_id? | worktop_id? | level_id?, point?, attach?, rotation_deg?, width?, depth?, height?, elevation?, power_w?, appliance_id?, cutout_id?}` ; un seul hôte : meuble (encastrement), plan de travail (`point` = centre, sinon au-dessus du meuble sous évier ou du premier meuble où la découpe tient) ou niveau (pose libre, `point` obligatoire) ; `attach: true` avec `level_id` et `point` cherche l'hôte à cet endroit : plan de travail pour une plaque ou un évier (centré sur le meuble visé, réduit à la largeur du meuble et à la place libre), meuble qui convient et encore libre pour les autres (four : meuble bas ou colonne ; lave-vaisselle : meuble bas ; réfrigérateur : colonne ; micro-ondes : tout meuble), sinon mur proche ; sortie `{appliance_id, cutout_id?, point, rotation_deg, elevation, warnings}` ; `warnings` = avertissements de la découpe, dont `cutout_reduced` (une plaque de 600 au bout d'un plan peut passer à 536) ; inverse : `kitchen.appliance.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `cabinet_not_found`, `worktop_not_found`, `host_too_small` (meuble plus étroit que l'appareil, ou fileur), `worktop_required` (`attach` : pas de plan de travail sous le point), `host_unsuitable` (`attach` : le meuble visé ne reçoit pas cet appareil), `host_occupied` (`attach` : il en contient déjà un ; une colonne en empile de différents), `cutout_outside_worktop`, `cutout_overlap`, `invalid_input`
- Interface : outil « Électroménager », type choisi dans la barre de commande, un clic pose (`attach: true`)
- `power_w` : puissance électrique en W, reprise par la nomenclature `appliances` (S17.9) ; elle se change ensuite par `kitchen.appliance.update`
- Story : S10.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliance_id` | texte ou `null` | non | Identifiants imposés (rejeu de l'historique). |
| `attach` | booléen | non | Avec `level_id` et `point` : l'appareil prend sa place à cet endroit. Une plaque ou un évier se pose sur le plan de travail et le perce, un four ou un lave-vaisselle entre dans le meuble, un réfrigérateur s'adosse au mur proche. |
| `cutout_id` | texte ou `null` | non |  |
| `depth` | nombre ou `null` | non |  |
| `doc` | texte | oui |  |
| `elevation` | nombre ou `null` | non | Hauteur du dessous en pose libre ; par défaut celle du type (hotte : 1650). |
| `height` | nombre ou `null` | non |  |
| `host_cabinet_id` | texte ou `null` | non | Meuble hôte (encastrement). |
| `kind` | `oven`, `microwave` ou `hob` ou `hood` ou `fridge` ou `freezer` ou `dishwasher` ou `sink` | oui | `hob`, `oven`, `microwave`, `hood`, `fridge`, `freezer`, `dishwasher` ou `sink`. |
| `level_id` | texte ou `null` | non | Niveau d'un appareil posé librement. |
| `point` | tableau de nombre ou `null` | non | Centre de l'emprise en mm du niveau (pose libre, ou sur le plan de travail). |
| `power_w` | nombre ou `null` (min 0.0, max 100000.0) | non | Puissance électrique en W, reprise par la nomenclature de l'électroménager (S17.9). |
| `rotation_deg` | nombre ou `null` | non | Orientation en pose libre (0 : le devant regarde vers +y). |
| `width` | nombre ou `null` | non |  |
| `worktop_id` | texte ou `null` | non | Plan de travail qui porte l'appareil (plaque, évier) ; `point` en donne le centre, sinon au-dessus d'un meuble couvert libre (le meuble sous évier pour un évier). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliance_id` | texte | oui |  |
| `cutout_id` | texte ou `null` | non | Découpe créée dans le plan de travail (plaque, évier). |
| `elevation` | nombre | oui |  |
| `point` | tableau de nombre | oui |  |
| `rotation_deg` | nombre | oui |  |
| `warnings` | tableau de WorktopWarning | oui | Avertissements de la découpe (`cutout_too_close_to_edge`, `cutout_reduced`). |

Erreurs : `cabinet_not_found`, `command_not_found`, `cutout_outside_worktop`, `cutout_overlap`, `doc_not_found`, `host_occupied`, `host_too_small`, `host_unsuitable`, `invalid_input`, `level_not_found`, `worktop_not_found`, `worktop_required`.

Schéma : [`commands/kitchen.appliance.place.schema.json`](commands/kitchen.appliance.place.schema.json)

### `kitchen.appliance.restore`

**write** : Rétablit l'électroménager d'un niveau (annulation).

- En bref : entrée `{doc, level_id, appliances, worktops?}` ; remet l'électroménager du niveau (et ses plans de travail si donnés) tel quel ; annulation commune ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliances` | tableau de Appliance | oui | Appareils du niveau, tels quels. |
| `doc` | texte | oui |  |
| `level_id` | texte | oui |  |
| `worktops` | tableau de Worktop ou `null` | non | Plans de travail du niveau (découpes liées), s'il faut les remettre aussi. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.appliance.restore.schema.json`](commands/kitchen.appliance.restore.schema.json)

### `kitchen.appliance.update`

**write** : Modifie un appareil électroménager posé : puissance électrique.

- En bref : entrée `{doc, appliance_id, power_w?}` ; change la puissance électrique d'un appareil posé, en W, reprise par la nomenclature `appliances` ; `null` l'efface, absente elle reste ; sortie `{}` ; inverse : `kitchen.appliance.restore`
- Erreurs : `doc_not_found`, `appliance_not_found`, `invalid_input` (puissance négative)
- Interface : inspecteur d'un appareil sélectionné, champ « Puissance (W) »
- Story : S17.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliance_id` | texte | oui |  |
| `doc` | texte | oui |  |
| `power_w` | nombre ou `null` (min 0.0, max 100000.0) | non | Puissance électrique en W, reprise par la nomenclature de l'électroménager ; `null` l'efface. |

Sortie :

Aucun champ.

Erreurs : `appliance_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command kitchen.appliance.update '{"appliance_id":"01a24f84-4c00-7000-8000-000000000010","power_w":3000}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/kitchen.appliance.update.schema.json`](commands/kitchen.appliance.update.schema.json)

### `kitchen.backsplash.create`

**write** : Pose une crédence le long des bords du plan de travail contre les murs, jusqu'aux meubles hauts ou à la hauteur donnée.

- En bref : entrée `{doc, worktop_id, height_mm?, thickness_mm?, material_id?, backsplash_id?}` ; crédence le long des bords du plan contre les murs ; sans `height_mm`, du dessus du plan au dessous des meubles hauts qui le surplombent (600 mm s'il n'y en a pas) ; remplace la crédence existante ; sortie `{backsplash_id, height, segments}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`, `material_not_found`, `invalid_input`
- Bureau : outil « Crédence », sur le plan de travail sélectionné
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `backsplash_id` | texte ou `null` | non | Identifiant imposé (rejeu de l'historique). |
| `doc` | texte | oui |  |
| `height_mm` | nombre ou `null` | non | Hauteur au-dessus du plan en mm ; par défaut jusqu'au dessous des meubles hauts, ou 600. |
| `material_id` | texte ou `null` | non |  |
| `thickness_mm` | nombre ou `null` | non | Épaisseur en mm (10 par défaut). |
| `worktop_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `backsplash_id` | texte | oui |  |
| `height` | nombre | oui | Hauteur retenue en mm. |
| `segments` | tableau de tableau de tableau de nombre | oui | Bords du plan garnis (pied de la crédence contre les murs), en mm du niveau. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`, `worktop_not_found`.

Schéma : [`commands/kitchen.backsplash.create.schema.json`](commands/kitchen.backsplash.create.schema.json)

### `kitchen.backsplash.delete`

**write** : Retire la crédence d'un plan de travail.

- En bref : entrée `{doc, worktop_id}` ; retire la crédence du plan ; sortie `{}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`
- Story : S10.2

Électroménager (S10.3). Un appareil (format v45, `levels[].appliances`) est une boîte
paramétrique : `hob` (plaque), `oven`, `microwave`, `hood` (hotte), `fridge`, `freezer`,
`dishwasher`, `sink` (évier). Il est encastré dans un meuble (il en suit la position ; posé au
nu des façades, sur le socle d'un meuble bas, à 900 mm dans une colonne pour un four ; un
lave-vaisselle est posé au sol), posé sur un plan de travail (plaque et évier y percent leur
découpe liée) ou posé librement. Dimensions, pose, découpe, porte (battante ou abattante, avec
son débattement) et besoins électriques (`device`, `circuit`, `height`) et en eau (`fixture`)
dans `data/kitchen/appliances.json` : valeurs courantes décrites par le projet. Plan : contour et
repère du type (hotte en tireté) ; 3D : pavé, façade seule pour un appareil encastré.

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `worktop_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `worktop_not_found`.

Schéma : [`commands/kitchen.backsplash.delete.schema.json`](commands/kitchen.backsplash.delete.schema.json)

### `kitchen.cabinet.delete`

**write** : Supprime un meuble de cuisine.

- En bref : entrée `{doc, cabinet_id}` ; sortie `{}` ; inverse : `kitchen.restore`
- Erreurs : `doc_not_found`, `cabinet_not_found`
- Story : S10.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_id` | texte | oui |  |
| `doc` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `cabinet_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/kitchen.cabinet.delete.schema.json`](commands/kitchen.cabinet.delete.schema.json)

### `kitchen.cabinet.place`

**write** : Pose un meuble de cuisine (bas, haut, colonne, angle, sous évier, à tiroirs, fileur) d'une largeur standard ou libre ; près d'un mur, il s'y adosse et se colle au meuble voisin.

- En bref : entrée `{doc, level_id, kind, width_mm, wall_id?, side?, offset?, point?, rotation_deg?, fronts?, height?, depth?, elevation?, row?, style?, cabinet_id?}` ; `wall_id` + `side` + `offset` : posé sur cette face, bord à `offset` du départ du tracé ; `wall_id` + `point` : sur la face de ce mur la plus proche ; `point` seul : adossé à la face la plus proche s'il en est assez près, sinon libre ; dimensions par défaut de la rangée dans le style (`row` : rangée d'un fileur) ; façades par défaut : une porte jusqu'à 60 cm, deux au-delà, deux étages pour une colonne, trois tiroirs pour un meuble à tiroirs ; sortie `{cabinet_id, point, rotation_deg, wall_id?, warnings}` ; `warnings` = conflits `{code: "cabinet_conflict", cabinet_id, kind: "opening"|"cabinet"|"wall", object_id}` ; inverse : `kitchen.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found`, `invalid_input` (largeur ou dimension non positive, `offset` sans `side` ou hors du mur, ni `point` ni `wall_id`, porte `pull` ou tiroir qui n'est pas `pull`, façades d'un fileur, style inconnu)
- Story : S10.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_id` | texte ou `null` | non | Identifiant imposé (rejeu de l'historique). |
| `depth` | nombre ou `null` | non | Profondeur en mm ; par défaut celle du style. |
| `doc` | texte | oui |  |
| `elevation` | nombre ou `null` | non | Hauteur du dessous au-dessus du sol en mm ; par défaut celle du style (meubles hauts). |
| `fronts` | tableau de CabinetFront ou `null` | non | Façades ; par défaut celles du type (REQ-10). |
| `height` | nombre ou `null` | non | Hauteur en mm ; par défaut celle de la rangée dans le style (REQ-04). |
| `kind` | `base`, `wall`, `tall`, `corner`, `sink`, `drawers`, `filler` | oui |  |
| `level_id` | texte | oui |  |
| `offset` | nombre ou `null` | non | Distance en mm entre le départ du tracé du mur et le bord du meuble le plus proche du départ (avec `wall_id`). |
| `point` | tableau de nombre ou `null` | non | Centre voulu de l'emprise en mm ; près d'un mur, le meuble s'y adosse. |
| `rotation_deg` | nombre ou `null` | non | Orientation d'un meuble libre (0 : le devant regarde vers +y). |
| `row` | `base`, `wall`, `tall` ou `null` | non | Rangée d'un fileur (`base` par défaut). |
| `side` | `left`, `right` ou `null` | non | Face du mur (avec `wall_id` et `offset`). |
| `style` | texte ou `null` | non | Style de cuisine (`standard` par défaut). |
| `wall_id` | texte ou `null` | non | Mur auquel adosser le meuble. Avec `offset`, le meuble se pose sur la face `side` ; sinon sur la face de ce mur la plus proche de `point`. |
| `width_mm` | nombre | oui | Largeur en mm : standard (`kitchen.list` en donne la liste) ou libre (REQ-03). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_id` | texte | oui |  |
| `point` | tableau de nombre | oui | Centre posé. |
| `rotation_deg` | nombre | oui |  |
| `wall_id` | texte ou `null` | non |  |
| `warnings` | tableau de Conflict | oui | Conflits du meuble (REQ-09) ; le meuble est posé quand même. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `wall_not_found`.

Schéma : [`commands/kitchen.cabinet.place.schema.json`](commands/kitchen.cabinet.place.schema.json)

### `kitchen.cabinet.update`

**write** : Modifie un meuble de cuisine : type, dimensions, façades, position.

- En bref : entrée `{doc, cabinet_id, kind?, width_mm?, height?, depth?, elevation?, fronts?, wall_id?, side?, offset?, point?, rotation_deg?}` ; un nouveau type sans `fronts` prend les façades du type ; une nouvelle position se pose comme avec `kitchen.cabinet.place` ; découpes et appareils suivent leur meuble ; sortie comme `kitchen.cabinet.place` ; inverse : `kitchen.restore`
- Erreurs : `doc_not_found`, `cabinet_not_found`, `wall_not_found`, `invalid_input`
- Story : S10.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_id` | texte | oui |  |
| `depth` | nombre ou `null` | non |  |
| `doc` | texte | oui |  |
| `elevation` | nombre ou `null` | non |  |
| `fronts` | tableau de CabinetFront ou `null` | non | Nouvelles façades ; un nouveau type sans façades prend celles du type. |
| `height` | nombre ou `null` | non |  |
| `kind` | `base`, `wall`, `tall`, `corner`, `sink`, `drawers`, `filler` ou `null` | non |  |
| `offset` | nombre ou `null` | non |  |
| `point` | tableau de nombre ou `null` | non | Nouveau centre voulu. |
| `rotation_deg` | nombre ou `null` | non |  |
| `side` | `left`, `right` ou `null` | non |  |
| `wall_id` | texte ou `null` | non | Nouvelle accroche (comme `kitchen.cabinet.place`). |
| `width_mm` | nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_id` | texte | oui |  |
| `point` | tableau de nombre | oui | Centre posé. |
| `rotation_deg` | nombre | oui |  |
| `wall_id` | texte ou `null` | non |  |
| `warnings` | tableau de Conflict | oui | Conflits du meuble (REQ-09) ; le meuble est posé quand même. |

Erreurs : `cabinet_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `wall_not_found`.

Schéma : [`commands/kitchen.cabinet.update.schema.json`](commands/kitchen.cabinet.update.schema.json)

### `kitchen.check`

**read** : Contrôle l'ergonomie de la cuisine : passages devant les meubles, triangle évier, plaque, réfrigérateur et portes qui se heurtent. Recommandations, pas des règles.

- En bref : entrée `{doc, level_id?, clearance_mm?, triangle_range_mm?: [min, max]}` ; recommandations d'ergonomie, pas des règles : passage devant chaque meuble posé au sol ou appareil debout jusqu'à l'obstacle le plus proche (meuble, appareil, mur) inférieur à `clearance_mm` (900 par défaut, mesuré entre façades) ; périmètre évier–plaque–réfrigérateur hors de `triangle_range_mm` (3600 à 6600 par défaut) ; débattements de portes de meubles ou d'appareils qui se recouvrent en plan et en hauteur (la porte d'un meuble qui encastre un appareil ne compte pas) ; sortie `{issues: [{kind: "clearance"|"triangle"|"door_clash", value, expected, objects, level_id, severity: "recommendation"}], category: "ergonomics"}`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S10.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `clearance_mm` | nombre ou `null` | non | Passage minimal devant les meubles, en mm (900 par défaut). |
| `doc` | texte | oui |  |
| `level_id` | texte ou `null` | non |  |
| `triangle_range_mm` | tableau de nombre ou `null` | non | Plage du périmètre évier–plaque–réfrigérateur, en mm (3600 à 6600 par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte | oui | Toujours `ergonomics` : distinct des contrôles réglementaires (`rules.check`). |
| `issues` | tableau de Issue | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.check.schema.json`](commands/kitchen.check.schema.json)

### `kitchen.cutout.add`

**write** : Perce un plan de travail pour un évier, une plaque ou un autre encastré ; signale une découpe trop près du bord.

- En bref : entrée `{doc, worktop_id, kind: "sink"|"hob"|"other", center: [x, y], width?, depth?, rotation_deg?, cutout_id?}` ; `width` le long du plan, `depth` en travers ; une mesure absente prend la valeur du type (évier 780 × 480, plaque 560 × 490, autre 500 × 400), réduite de moitié au plus pour tenir dans le plan à la distance minimale du bord et à 20 mm des autres découpes ; orientation par défaut celle du meuble sous le centre ; sortie `{cutout_id, width, depth, polygon, warnings}` ; `warnings` = `cutout_too_close_to_edge` (`distance`, `min`), `cutout_reduced` (`width`, `depth`, `usual_width`, `usual_depth`) ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`, `cutout_outside_worktop`, `cutout_overlap` (une autre découpe est au même endroit), `invalid_input`
- Bureau : outil « Découpe », un clic sur le plan de travail pose la découpe, à la largeur disponible ou à la taille tapée dans la barre de commande
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `center` | tableau de nombre | oui | Centre de la découpe en mm du niveau. |
| `cutout_id` | texte ou `null` | non | Identifiant imposé (rejeu de l'historique). |
| `depth` | nombre ou `null` | non | Profondeur en travers du plan, en mm ; sans valeur, comme la largeur. |
| `doc` | texte | oui |  |
| `kind` | `sink`, `hob`, `other` | oui | `sink` (évier), `hob` (plaque) ou `other`. |
| `rotation_deg` | nombre ou `null` | non | Orientation ; par défaut celle du meuble sous le centre. |
| `width` | nombre ou `null` | non | Largeur le long du plan, en mm ; sans valeur, celle du type, réduite pour tenir dans le plan. |
| `worktop_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cutout_id` | texte | oui |  |
| `depth` | nombre | oui |  |
| `polygon` | tableau de tableau de nombre | oui | Coins de la découpe en mm du niveau. |
| `warnings` | tableau de WorktopWarning | oui | `cutout_too_close_to_edge` si la découpe est plus près du bord que le minimum réglé, `cutout_reduced` si elle a été réduite pour tenir. |
| `width` | nombre | oui | Taille percée, en mm. |

Erreurs : `command_not_found`, `cutout_outside_worktop`, `cutout_overlap`, `doc_not_found`, `invalid_input`, `worktop_not_found`.

Schéma : [`commands/kitchen.cutout.add.schema.json`](commands/kitchen.cutout.add.schema.json)

### `kitchen.cutout.delete`

**write** : Retire une découpe d'un plan de travail.

- En bref : entrée `{doc, cutout_id}` ; sortie `{}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `cutout_not_found`
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cutout_id` | texte | oui |  |
| `doc` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `cutout_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/kitchen.cutout.delete.schema.json`](commands/kitchen.cutout.delete.schema.json)

### `kitchen.elevations`

**write** : Crée une élévation intérieure cotée par mur portant des meubles de cuisine, et par pièce si le mur en borde plusieurs (les élévations déjà présentes sont gardées).

- En bref : entrée `{doc, level_id, ids?}` ; crée une élévation intérieure (S06.3) par mur et côté portant des meubles de cuisine accrochés, et par pièce si ce mur en borde plusieurs qui en ont (`room_id` de l'élévation), nommée « Élévation cuisine n », avec la cotation automatique (S07.1) ; une élévation qui montre déjà cette pièce sur ce mur est gardée, une élévation dont la pièce a disparu prend celle d'un mur resté sans élévation ; sortie `{view_ids, created}` ; annulation : élévations et cotations d'avant. Toute élévation intérieure dessine la cuisine posée contre le mur regardé (meubles, plans de travail, crédences, appareils) et y reporte les prises, sorties de câble et raccordements d'eau, par-dessus les meubles ; sa cotation ajoute les largeurs de modules (`module_widths`, sous le sol pour la rangée basse et les colonnes, au-dessus des meubles hauts), les hauteurs du plan de travail, de la crédence et des meubles hauts (`fitting_heights`) et la hauteur de chaque point de service depuis le sol (`service_height`). Calculés à la lecture : ils suivent chaque déplacement.
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S10.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `ids` | tableau de texte ou `null` | non | Identifiants imposés des élévations créées (rejeu) ; ceux qui manquent sont nouveaux. |
| `level_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | tableau de texte | oui | Élévations créées par la commande. |
| `view_ids` | tableau de texte | oui | Élévations des murs de cuisine, une par pièce qui y a des meubles, dans l'ordre des murs du niveau : créées, ou déjà présentes pour ce mur, ce côté et cette pièce. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.elevations.schema.json`](commands/kitchen.elevations.schema.json)

### `kitchen.list`

**read** : Liste les meubles de cuisine avec leur type, leurs dimensions, leurs façades et leurs conflits, ainsi que les largeurs standard et les styles.

- En bref : entrée `{doc, level_id?}` ; sortie `{cabinets: [{cabinet_id, level_id, kind, name, width, height, depth, elevation, point, rotation_deg, wall_id?, side?, offset?, fronts, run_id?, conflicts?}], worktops: [{worktop_id, level_id, cabinet_ids, thickness, front_overhang, side_overhangs, material_id?, max_length, min_cutout_edge, top, polygons, joints, cutouts: [{cutout_id, kind, center, width, depth, rotation_deg, polygon}], backsplash?: {backsplash_id, height, height_set?, thickness, material_id?, segments}, warnings?}], worktop_materials: [{id, name, thickness, max_length}], appliances: [{appliance_id, level_id, kind, name, point, rotation_deg, width, depth, height, elevation, host_cabinet_id?, worktop_id?, cutout_id?, needs: {electrical?: {device, circuit, height}, water?: {fixture}}}], standard_widths, styles}` ; `name` = nom du type dans la langue du projet ; `offset` = bord du meuble le plus proche du départ de son mur ; contour, joints, découpes et crédence des plans de travail calculés à la lecture
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.1, S10.2, S10.3

Plans de travail (S10.2). Un plan de travail (format v43, `levels[].worktops`) garde ses réglages
et la liste des meubles bas qu'il couvre ; son contour se calcule à la lecture : union des emprises
des meubles couverts, prolongées du débord avant (20 mm par défaut) et, aux extrémités libres
(aucun autre meuble couvert contre le côté), des débords latéraux gauche et droite vus de face (0
par défaut), moins les murs. Il suit donc les meubles déplacés ; un meuble supprimé sort de la
liste, un meuble bas posé contre un meuble couvert à la même hauteur y entre. Les meubles de même
orientation forment une branche ; la plus longue passe d'un seul tenant, les autres viennent buter
contre elle (joint `corner`). Un morceau plus long que la longueur maximale reçoit des joints
proposés à intervalles égaux (joint `length`, avertissement `worktop_too_long`). Matériaux,
épaisseurs, longueurs maximales et valeurs par défaut dans `data/kitchen/worktops.json` (stratifié
38 mm et 4100 mm par défaut, distance minimale d'une découpe au bord 50 mm, crédence 600 mm et
10 mm d'épaisseur) : valeurs de fabrication courantes décrites par le projet, réglables ; aucune
règle réglementaire. Plan : contour et découpes (catégorie `worktop`, cuve d'évier, foyers de
plaque), joints en tireté (`worktop_joint`), crédence ; 3D : dalle percée posée sur les meubles,
crédence du dessus du plan à sa hauteur.

Avertissements des plans : `{code, worktop_id, cutout_id?, distance?, min?, length?, max_length?,
width?, depth?, usual_width?, usual_depth?}` avec `code` = `worktop_too_long`, `cutout_too_close_to_edge` (découpe plus près du bord que le
minimum), `cutout_outside_worktop` (découpe sortie du plan après un changement de meubles) ou, à la
pose seulement, `cutout_reduced` (découpe plus petite que sa taille courante, faute de place).

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliances` | tableau de ListedAppliance | oui | Électroménager (S10.3), avec ses besoins électriques et en eau. |
| `cabinets` | tableau de ListedCabinet | oui |  |
| `standard_widths` | tableau de nombre | oui | Largeurs standard (REQ-03). |
| `styles` | tableau de Style | oui | Styles de cuisine. |
| `worktop_materials` | tableau de ListedMaterial | oui | Matériaux du catalogue des plans de travail (S10.2). |
| `worktops` | tableau de ListedWorktop | oui | Plans de travail (S10.2), avec contour, joints, découpes et crédence calculés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.list.schema.json`](commands/kitchen.list.schema.json)

### `kitchen.restore`

**write** : Rétablit les meubles de cuisine d'un niveau (annulation).

- En bref : entrée `{doc, level_id, cabinets}` ; remet les meubles du niveau tels quels ; annulation commune des commandes `kitchen.*` et du suivi des murs ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinets` | tableau de Cabinet | oui | Meubles du niveau, tels quels. |
| `doc` | texte | oui |  |
| `level_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.restore.schema.json`](commands/kitchen.restore.schema.json)

### `kitchen.run.create`

**write** : Remplit une face de mur de modules standard entre deux bornes, avec un fileur pour le reste.

- En bref : entrée `{doc, wall_id, side, from, to, kind: "base"|"wall"|"tall", preferred_widths?, style?, run_id?, cabinet_ids?}` ; remplit la face entre `from` et `to` (mm le long du tracé) avec le moins de modules possible parmi `preferred_widths` (par défaut 30 à 90 cm), puis le plus petit reste ; un reste devient un fileur de 30 à 100 mm, en dernier ; si aucune combinaison ne tombe juste, le module voisin du fileur prend une largeur standard inférieure ; sortie `{run_id, cabinet_ids, widths, fillers: [{cabinet_id, width}], warnings}` ; inverse : `kitchen.restore` (retire tout le linéaire)
- Erreurs : `doc_not_found`, `wall_not_found`, `run_too_short` (aucun module ni fileur ne tombe juste), `invalid_input` (bornes hors du mur ou inversées, largeurs non positives)
- Story : S10.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_ids` | tableau de texte ou `null` | non |  |
| `doc` | texte | oui |  |
| `from` | nombre | oui | Bornes du linéaire, en mm le long du tracé du mur depuis son départ. |
| `kind` | `base`, `wall`, `tall` | oui | Rangée : `base`, `wall` ou `tall`. |
| `preferred_widths` | tableau de nombre ou `null` | non | Largeurs de module à utiliser ; par défaut 30, 40, 45, 50, 60, 80 et 90 cm. |
| `run_id` | texte ou `null` | non | Identifiants imposés (rejeu) : linéaire, puis meubles dans l'ordre de pose. |
| `side` | `left`, `right` | oui | Face du mur garnie. |
| `style` | texte ou `null` | non |  |
| `to` | nombre | oui |  |
| `wall_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_ids` | tableau de texte | oui | Modules posés, du départ vers la fin, fileur compris (en dernier). |
| `fillers` | tableau de Filler | oui |  |
| `run_id` | texte | oui |  |
| `warnings` | tableau de Conflict | oui |  |
| `widths` | tableau de nombre | oui | Largeur de chaque module (hors fileur). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `run_too_short`, `wall_not_found`.

Schéma : [`commands/kitchen.run.create.schema.json`](commands/kitchen.run.create.schema.json)

### `kitchen.services.sync`

**write** : Liste les besoins électriques et en eau des appareils de cuisine sans point correspondant, crée en option les points manquants et les prises de plan de travail, et signale les points cachés par un meuble haut ou dans une découpe.

- En bref : entrée `{doc, level_id, create?, worktop_outlets?, ids?}` ; compare les besoins des appareils (`needs` de `data/kitchen/appliances.json`) aux appareils électriques (S08.1) et sanitaires (S09.1) du niveau à moins de `services.match_distance` (1000 mm) de l'appareil ; un point couvre un besoin (un bloc de n prises en couvre n) ; une prise commandée couvre un besoin de prise, une prise 32 A un besoin de plaque. Avec `create: true`, crée les points manquants : point électrique au dos de l'appareil, accroché au mur proche, à la hauteur du besoin (`elec.place`) ; appareil sanitaire du type demandé à la place, à l'orientation et à la taille de l'appareil, accroché au mur de son dos (`plumb.fixture.place`) ; aucun mur pour un appareil en îlot ; et, avec `worktop_outlets: n`, des prises à `services.worktop_outlet_height` (1100 mm) réparties le long des bords des plans de travail contre les murs, jusqu'à n prises (les prises déjà au-dessus du plan comptent). Sortie `{missing: [{appliance_id, appliance_kind, need: {kind: "electrical", device, height}|{kind: "water", fixture}}], created, conflicts: [{kind: "behind_wall_cabinet"|"in_cutout", object_id, obstacle_id, cutout_id?}]}` : besoins restés sans point après la commande ; point derrière un meuble haut (dans son emprise et sa hauteur) ou dans une découpe (dans son rectangle, à `services.cutout_band` près de la hauteur du plan). Une seule entrée d'historique ; les appareils existants ne sont jamais modifiés. Le nombre réglementaire de prises est contrôlé par S08.4.
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input` (`worktop_outlets` sans `create`)
- Story : S10.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `create` | booléen ou `null` | non | Crée les points manquants (REQ-05) ; par défaut, liste seulement. |
| `doc` | texte | oui | Document visé. |
| `ids` | tableau de texte ou `null` | non | Identifiants imposés des points créés, dans l'ordre de `created` (rejeu). |
| `level_id` | texte | oui |  |
| `worktop_outlets` | entier ou `null` (min 0, max 50) | non | Nombre de prises voulues au-dessus des plans de travail (REQ-06, avec `create`) : les prises déjà présentes comptent. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `conflicts` | tableau de ServiceConflict | oui |  |
| `created` | tableau de texte | oui | Points créés : appareils électriques et appareils sanitaires. |
| `missing` | tableau de MissingNeed | oui | Besoins sans point correspondant après la commande. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.services.sync.schema.json`](commands/kitchen.services.sync.schema.json)

### `kitchen.worktop.create`

**write** : Pose un plan de travail continu sur des meubles bas, avec débords avant et latéraux, joints d'angle et joints proposés si le matériau est trop court.

- En bref : entrée `{doc, cabinet_ids, thickness_mm?, front_overhang?, side_overhangs?: [gauche, droite], material_id?, max_length_mm?, min_cutout_edge_mm?, worktop_id?}` ; meubles bas posés au sol, d'un même niveau, sans autre plan ; épaisseur par défaut celle du matériau ; `material_id` du catalogue des plans (`laminate` par défaut) ou des matériaux du projet ; sortie `{worktop_id, polygon, polygons, joints: [{kind: "corner"|"length", from, to}], top, warnings}` ; `polygon` = plus grand anneau du contour, `top` = dessus du plan au-dessus du sol fini ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `cabinet_not_found`, `material_not_found`, `invalid_input` (liste vide ou en double, meuble haut ou colonne, meubles de niveaux différents, meuble déjà sous un plan, dimension négative)
- Bureau : outil « Plan de travail » de la palette Cuisine et bains, sur les meubles sélectionnés (bouton Appliquer de la barre de commande ou Entrée)
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_ids` | tableau de texte | oui | Meubles bas couverts (d'un même niveau). |
| `doc` | texte | oui |  |
| `front_overhang` | nombre ou `null` | non | Débord avant en mm (20 par défaut). |
| `material_id` | texte ou `null` | non | Matériau : du catalogue des plans (`laminate` par défaut) ou des matériaux du projet. |
| `max_length_mm` | nombre ou `null` | non | Longueur maximale d'un morceau en mm ; par défaut celle du matériau. |
| `min_cutout_edge_mm` | nombre ou `null` | non | Distance minimale d'une découpe au bord en mm (50 par défaut). |
| `side_overhangs` | tableau de nombre ou `null` | non | Débords latéraux gauche et droite aux extrémités libres, en mm (0 par défaut). |
| `thickness_mm` | nombre ou `null` | non | Épaisseur en mm ; par défaut celle du matériau. |
| `worktop_id` | texte ou `null` | non | Identifiant imposé (rejeu de l'historique). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `joints` | tableau de Joint | oui |  |
| `polygon` | tableau de tableau de nombre | oui | Contour du plan (son plus grand morceau d'un seul tenant), en mm du niveau. |
| `polygons` | tableau de tableau de tableau de nombre | oui | Tous les anneaux du contour (plusieurs si des meubles couverts ne se touchent pas). |
| `top` | nombre | oui | Dessus du plan au-dessus du sol fini, en mm. |
| `warnings` | tableau de WorktopWarning | oui |  |
| `worktop_id` | texte | oui |  |

Erreurs : `cabinet_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`.

Schéma : [`commands/kitchen.worktop.create.schema.json`](commands/kitchen.worktop.create.schema.json)

### `kitchen.worktop.delete`

**write** : Supprime un plan de travail avec ses découpes et sa crédence.

- En bref : entrée `{doc, worktop_id}` ; retire le plan avec ses découpes et sa crédence ; sortie `{}` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `worktop_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `worktop_not_found`.

Schéma : [`commands/kitchen.worktop.delete.schema.json`](commands/kitchen.worktop.delete.schema.json)

### `kitchen.worktop.restore`

**write** : Rétablit les plans de travail d'un niveau (annulation).

- En bref : entrée `{doc, level_id, worktops}` ; remet les plans de travail du niveau tels quels ; annulation commune des commandes de plans, découpes et crédences et du suivi des meubles ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `level_id` | texte | oui |  |
| `worktops` | tableau de Worktop | oui | Plans de travail du niveau, tels quels. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/kitchen.worktop.restore.schema.json`](commands/kitchen.worktop.restore.schema.json)

### `kitchen.worktop.update`

**write** : Modifie un plan de travail : meubles couverts, épaisseur, débords, matériau, longueur maximale, distance minimale des découpes.

- En bref : entrée `{doc, worktop_id, cabinet_ids?, thickness_mm?, front_overhang?, side_overhangs?, material_id?, max_length_mm?, min_cutout_edge_mm?}` ; un nouveau matériau du catalogue sans `thickness_mm` prend son épaisseur ; sortie comme `kitchen.worktop.create` ; inverse : `kitchen.worktop.restore`
- Erreurs : `doc_not_found`, `worktop_not_found`, `cabinet_not_found`, `material_not_found`, `invalid_input`
- Story : S10.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinet_ids` | tableau de texte ou `null` | non | Nouvelle liste des meubles couverts. |
| `doc` | texte | oui |  |
| `front_overhang` | nombre ou `null` | non |  |
| `material_id` | texte ou `null` | non |  |
| `max_length_mm` | nombre ou `null` | non |  |
| `min_cutout_edge_mm` | nombre ou `null` | non |  |
| `side_overhangs` | tableau de nombre ou `null` | non |  |
| `thickness_mm` | nombre ou `null` | non |  |
| `worktop_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `joints` | tableau de Joint | oui |  |
| `polygon` | tableau de tableau de nombre | oui | Contour du plan (son plus grand morceau d'un seul tenant), en mm du niveau. |
| `polygons` | tableau de tableau de tableau de nombre | oui | Tous les anneaux du contour (plusieurs si des meubles couverts ne se touchent pas). |
| `top` | nombre | oui | Dessus du plan au-dessus du sol fini, en mm. |
| `warnings` | tableau de WorktopWarning | oui |  |
| `worktop_id` | texte | oui |  |

Erreurs : `cabinet_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`, `worktop_not_found`.

Schéma : [`commands/kitchen.worktop.update.schema.json`](commands/kitchen.worktop.update.schema.json)

## Calques (`layer.*`)

Chaque objet a une catégorie fixe, dérivée de son type (`wall` : murs, cloisons, doublages ;
`opening` : portes, fenêtres ; `room` ; `slab` : planchers, trémies ; `stair` ; `electrical` :
appareils électriques (S08.1) ; puis `plumbing`, `furniture`, `dimension`, `text` pour les objets à venir) et exactement un calque :
celui où il a été rangé, sinon le calque par défaut de sa catégorie, créé avec le projet et
protégé. La visibilité d'un calque se règle par vue ; le verrou vaut pour tout le projet : toute
commande qui modifierait, supprimerait ou créerait un objet d'un calque verrouillé est refusée
avec `layer_locked` (contrôle commun du registre, après la commande et avant le recalcul des
pièces). Quand un mur est déplacé, coupé, raccordé, prolongé ou retourné, ce qui y est accroché le
suit même sous un calque verrouillé ; choisi seul, il reste protégé, et raccourcir le mur au-delà de
lui est refusé, car il glisserait avec le bout du mur. Une commande acceptée s'annule
toujours. Toutes les commandes de calques s'annulent par `layer.restore`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `layer.create` | write | Crée un calque nommé, visible et déverrouillé. |
| `layer.delete` | write | Supprime un calque ; ses objets reviennent dans le calque par défaut de leur catégorie. |
| `layer.list` | read | Liste les calques du projet avec leur nombre d'objets et les vues où ils sont masqués. |
| `layer.restore` | write | Remet l'état des calques (annulation). |
| `layer.update` | write | Renomme un calque, change sa couleur, le verrouille ou le déverrouille, le masque ou l'affiche dans des vues. |

### `layer.create`

**write** : Crée un calque nommé, visible et déverrouillé.

- En bref : entrée `{doc, name, color?: "#rrggbb", layer_id?}` ; calque visible et déverrouillé ; nom unique sans tenir compte de la casse ; sortie `{layer_id}`
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Erreurs : `doc_not_found`, `layer_name_taken`
- Story : S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `color` | texte ou `null` | non | Couleur `#rrggbb`. |
| `doc` | texte | oui | Document visé. |
| `layer_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `name` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `layer_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_name_taken`.

Schéma : [`commands/layer.create.schema.json`](commands/layer.create.schema.json)

### `layer.delete`

**write** : Supprime un calque ; ses objets reviennent dans le calque par défaut de leur catégorie.

- En bref : entrée `{doc, layer_id}` ; les objets du calque reviennent dans le calque par défaut de leur catégorie ; sortie `{moved}`
- Erreurs : `doc_not_found`, `layer_not_found`, `layer_protected` (calque par défaut)
- Story : S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `layer_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `moved` | entier (min 0) | oui | Objets revenus dans le calque par défaut de leur catégorie. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_not_found`, `layer_protected`.

Schéma : [`commands/layer.delete.schema.json`](commands/layer.delete.schema.json)

### `layer.list`

**read** : Liste les calques du projet avec leur nombre d'objets et les vues où ils sont masqués.

- En bref : entrée `{doc}` ; sortie `{layers: [{layer_id, name, color?, locked, default_for?, object_count, hidden_in}]}` ; `default_for` : catégorie dont c'est le calque par défaut ; `hidden_in` : vues où le calque est masqué
- Story : S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `layers` | tableau de ListedLayer | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/layer.list.schema.json`](commands/layer.list.schema.json)

### `layer.restore`

**write** : Remet l'état des calques (annulation).

- En bref : remet tout l'état des calques d'un document (calques, rangement des objets, calques masqués par vue) ; inverse de toutes les commandes de calques
- Story : S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `hidden` | objet | non | Calques masqués, par vue. |
| `layers` | tableau de DrawingLayer | oui |  |
| `object_layers` | objet | non | Calque des objets rangés hors de leur calque par défaut. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/layer.restore.schema.json`](commands/layer.restore.schema.json)

### `layer.update`

**write** : Renomme un calque, change sa couleur, le verrouille ou le déverrouille, le masque ou l'affiche dans des vues.

- En bref : entrée `{doc, layer_id, name?, color?, locked?, visibility?: {view_id: bool}}` ; `visibility` masque (`false`) ou affiche (`true`) le calque dans les vues nommées ; sortie `{layer_id}`
- Erreurs : `doc_not_found`, `layer_not_found`, `layer_name_taken`, `view_not_found`
- Story : S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `color` | texte ou `null` | non | Couleur `#rrggbb`. |
| `doc` | texte | oui | Document visé. |
| `layer_id` | texte | oui |  |
| `locked` | booléen ou `null` | non |  |
| `name` | texte ou `null` | non |  |
| `visibility` | objet ou `null` | non | Visibilité par vue : `{ "plan": false }` masque le calque dans la vue `plan`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `layer_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_name_taken`, `layer_not_found`, `view_not_found`.

Schéma : [`commands/layer.update.schema.json`](commands/layer.update.schema.json)

## Legend (`legend.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `legend.create` | write | Pose une légende vivante des symboles présents dans la vue, avec leur nombre si demandé. |

### `legend.create`

**write** : Pose une légende vivante des symboles présents dans la vue, avec leur nombre si demandé.

- En bref : entrée `{doc, view_id, point, count?, categories?, size_mm?, legend_id?}` ; sortie `{legend_id, entries}` ; inverse : `annotation.restore` (supprime)
- Légende vivante : une ligne par type de symbole présent dans la vue (symbole, libellé dans la langue du projet, nombre si `count`), recalculée à chaque rendu ; rien de dessiné sans symbole
- Catégories : `electrical` (appareils électriques du niveau), `plumbing` (réseaux d'eau et d'évacuation présents, trait de leur couleur), `materials` (parements des façades : un carré de couleur par matériau vu, avec `color`)
- `view_id` peut être une feuille : la légende réunit alors les plans et les façades posés sur elle
- `point` : coin haut gauche du cadre, en mm de la vue, ou en mm papier sur une feuille
- Erreurs : `view_not_found`, `invalid_input` (catégorie inconnue)
- Story : S07.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `categories` | tableau de texte ou `null` | non | Catégories retenues (`electrical`, `plumbing`, `materials`) ; absentes : toutes. |
| `count` | booléen | non | Nombre d'occurrences de chaque symbole. |
| `doc` | texte | oui | Document visé. |
| `legend_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `point` | tableau de nombre | oui | Coin haut gauche de la légende, en mm de la vue. |
| `size_mm` | nombre ou `null` | non | Hauteur des capitales en mm papier (2,5 par défaut). |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif), identifiant d'élévation, de coupe ou de feuille (points en mm papier, origine en bas à gauche). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `entries` | tableau de LegendEntry | oui | Entrées au moment de la création ; elles suivent ensuite les symboles de la vue. |
| `legend_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `view_not_found`.

Schéma : [`commands/legend.create.schema.json`](commands/legend.create.schema.json)

## Niveaux (`level.*`)

Longueurs en millimètres. Un niveau occupe la tranche `[elevation, elevation + storey_height)` ;
deux niveaux jointifs sont acceptés, deux niveaux qui se chevauchent non. Types : `cellar`,
`basement`, `ground_floor`, `storey`, `attic`. Les noms sont uniques sans tenir compte de la casse.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `level.create` | write | Ajoute un niveau (cave, sous-sol, rez-de-chaussée, étage, combles) avec ses hauteurs. |
| `level.delete` | write | Supprime un niveau et, avec force, les objets qu'il contient. |
| `level.list` | read | Liste les niveaux par altitude, avec hauteur sous plafond et état enterré. |
| `level.update` | write | Modifie un niveau ; les niveaux posés dessus suivent sa nouvelle hauteur. |

### `level.create`

**write** : Ajoute un niveau (cave, sous-sol, rez-de-chaussée, étage, combles) avec ses hauteurs.

- En bref : entrée `{doc, name, kind, elevation?, storey_height, floor_thickness, level_id?}` ; sans `elevation`, au-dessus du plus haut niveau ; sortie `{level_id, elevation}` ; le niveau reçoit son plancher de niveau (S04.1) ; inverse : `level.delete`
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `appliances` | tableau de Appliance ou `null` | non | Électroménager (S10.3), pour rétablir un niveau supprimé. |
| `boxings` | tableau de Boxing ou `null` | non | Coffrages (S04.6), pour rétablir un niveau supprimé. |
| `cabinets` | tableau de Cabinet ou `null` | non | Meubles de cuisine (S10.1), pour rétablir un niveau supprimé. |
| `doc` | texte | oui | Document visé. |
| `drop_ceilings` | tableau de DropCeiling ou `null` | non | Faux plafonds (S04.6), pour rétablir un niveau supprimé. |
| `electrical_devices` | tableau de ElecDevice ou `null` | non | Appareils électriques (S08.1), pour rétablir un niveau supprimé. |
| `elevation` | nombre ou `null` | non | Altitude du dessus du plancher en mm ; par défaut, au-dessus du plus haut niveau. |
| `floor_layouts` | tableau de FloorLayout ou `null` | non | Calepinages des sols (S04.5), pour rétablir un niveau supprimé. |
| `floor_thickness` | nombre (min 0.0) | oui | Épaisseur du plancher en mm. |
| `guides` | tableau de Guide ou `null` | non | Repères de construction (S24.18), pour rétablir un niveau supprimé. |
| `hvac` | tableau de HvacEquipment ou `null` | non | Équipements de chauffage et de ventilation (S19.1), pour rétablir un niveau supprimé. |
| `kind` | `cellar`, `basement`, `ground_floor`, `storey`, `attic` | oui | Type : `cellar` (cave), `basement` (sous-sol), `ground_floor` (rez-de-chaussée), `storey` (étage), `attic` (combles). |
| `level_id` | texte ou `null` | non | Identifiant imposé (annulation d'une suppression, rejeu) ; par défaut un nouveau. |
| `name` | texte | oui | Nom, unique dans le projet (`R+1`). |
| `objects` | tableau de PlacedObject ou `null` | non | Objets de bibliothèque (S14.4), pour rétablir un niveau supprimé. |
| `pipes` | tableau de Pipe ou `null` | non | Tronçons de plomberie (S09.2), pour rétablir un niveau supprimé. |
| `railings` | tableau de Railing ou `null` | non | Garde-corps (S03.8), pour rétablir un niveau supprimé. |
| `roof_attachments` | tableau de RoofAttachment ou `null` | non | Murs attachés à une toiture (S03.10), pour rétablir un niveau supprimé. |
| `roofs` | tableau de Roof ou `null` | non | Toitures (S15.4), pour rétablir un niveau supprimé. |
| `room_counter` | entier ou `null` (min 0) | non | Compteur de pièces à remettre (annulation de `level.delete`). |
| `rooms` | tableau de Room ou `null` | non | Pièces à remettre sur le niveau (annulation de `level.delete`). |
| `sketch_blocks` | tableau de SketchBlock ou `null` | non | Blocs d'esquisse (S13.6), pour rétablir un niveau supprimé. |
| `slab_openings` | tableau de SlabOpening ou `null` | non | Trémies à remettre (annulation de `level.delete`). |
| `slabs` | tableau de Slab ou `null` | non | Planchers à remettre (annulation de `level.delete`) ; par défaut le plancher du niveau (S04.1/REQ-01). |
| `stairs` | tableau de Stair ou `null` | non | Escaliers (S04.3), pour rétablir un niveau supprimé. |
| `storey_height` | nombre (min 1.0) | oui | Hauteur d'étage en mm. |
| `takeoff_shapes` | tableau de TakeoffShape ou `null` | non | Formes de métré (S17.2), pour rétablir un niveau supprimé. |
| `underlays` | tableau de Underlay ou `null` | non | Calques de fond (S12.1), pour rétablir un niveau supprimé. |
| `wall_finish_zones` | tableau de WallFinishZone ou `null` | non | Zones de revêtement mural (S03.9), pour rétablir un niveau supprimé. |
| `walls` | tableau de Wall ou `null` | non | Murs à remettre sur le niveau (annulation de `level.delete`). |
| `worktops` | tableau de Worktop ou `null` | non | Plans de travail (S10.2), pour rétablir un niveau supprimé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevation` | nombre | oui | Altitude retenue en mm (calculée si absente de l'entrée). |
| `level_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_name_taken`, `level_overlap`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command level.create '{"floor_thickness":200,"kind":"storey","name":"Étage","storey_height":2700}'
```

Sortie de la commande :

```json
{
  "elevation": 2700.0,
  "level_id": "01a24f84-4c00-7000-8000-000000000003"
}
```

Schéma : [`commands/level.create.schema.json`](commands/level.create.schema.json)

### `level.delete`

**write** : Supprime un niveau et, avec force, les objets qu'il contient.

- En bref : entrée `{doc, level_id, force?}` ; sortie `{}` ; inverse : `level.create` avec le même identifiant
- Erreurs : `doc_not_found`, `level_not_found`, `level_not_empty` (murs, planchers, trémies, escaliers ou appareils électriques posés sur le niveau, sauf `force`), `last_level` (seul niveau du projet, S24.6)
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `force` | booléen ou `null` | non | Supprimer aussi les objets du niveau (sinon `level_not_empty`). |
| `level_id` | texte | oui | Niveau à supprimer. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `last_level`, `level_not_empty`, `level_not_found`.

Schéma : [`commands/level.delete.schema.json`](commands/level.delete.schema.json)

### `level.list`

**read** : Liste les niveaux par altitude, avec hauteur sous plafond et état enterré.

- En bref : entrée `{doc}` ; sortie `{levels: [{level_id, name, kind, elevation, storey_height, floor_thickness, clear_height, underground}]}` par altitude croissante ; `clear_height` = hauteur d'étage moins le plancher du niveau au-dessus
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `levels` | tableau de ListedLevel | oui | Niveaux par altitude croissante (REQ-06). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command level.list '{}'
```

Sortie de la commande :

```json
{
  "levels": [
    {
      "clear_height": 2700.0,
      "elevation": 0.0,
      "floor_thickness": 200.0,
      "kind": "ground_floor",
      "level_id": "01a24f84-4c00-7000-8000-000000000002",
      "name": "RDC",
      "storey_height": 2700.0,
      "underground": false
    }
  ]
}
```

Schéma : [`commands/level.list.schema.json`](commands/level.list.schema.json)

### `level.update`

**write** : Modifie un niveau ; les niveaux posés dessus suivent sa nouvelle hauteur.

- En bref : entrée `{doc, level_id, name?, kind?, elevation?, storey_height?, floor_thickness?, propagate?}` ; avec `propagate` (défaut `true`), les niveaux posés sur celui-ci suivent son haut ; sortie `{level_id, moved: [level_id]}` ; inverse : `level.update` aux valeurs précédentes
- Story : S01.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `elevation` | nombre ou `null` | non | Altitude du dessus du plancher en mm. |
| `floor_thickness` | nombre ou `null` (min 0.0) | non | Épaisseur du plancher en mm. |
| `kind` | `cellar`, `basement`, `ground_floor`, `storey`, `attic` ou `null` | non |  |
| `level_id` | texte | oui | Niveau à modifier. |
| `name` | texte ou `null` | non |  |
| `propagate` | booléen ou `null` | non | Décaler les niveaux posés sur ce niveau quand son haut bouge (défaut `true`, REQ-07). |
| `storey_height` | nombre ou `null` (min 1.0) | non | Hauteur d'étage en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `level_id` | texte | oui |  |
| `moved` | tableau de texte | oui | Niveaux supérieurs décalés par la propagation. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_name_taken`, `level_not_found`, `level_overlap`.

Schéma : [`commands/level.update.schema.json`](commands/level.update.schema.json)

## Repères d'altitude (`level_mark.*`)

Repères d'altitude (S07.2), rangés avec la cotation de leur vue ; supprimés par `dimension.delete`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `level_mark.create` | write | Pose un repère d'altitude qui affiche l'altitude du point visé par rapport au zéro du projet (+2,70). |

### `level_mark.create`

**write** : Pose un repère d'altitude qui affiche l'altitude du point visé par rapport au zéro du projet (+2,70).

- En bref : entrée `{doc, view_id, point?: [x, y], object_ref?: {object_id, ref?}}` ; sortie `{mark_id, elevation_mm}` ; inverse : `dimension.restore`
- Altitude par rapport au zéro du projet, recalculée à chaque lecture : en plan, un point vise le dessus du plancher du niveau de la vue ; un mur, son pied (`ref: "top"` : son haut) ; une ouverture, son allège (`ref: "head"` : son linteau) ; un plancher, son dessus. En élévation, `point: [u, z]` vise l'altitude `z`. Affichage signé en mètres à deux décimales (`+2,70`, `-2,40`).
- Story : S07.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `mark_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `object_ref` | ObjectRef ou `null` | non | Objet visé en plan : mur, ouverture, plancher, pièce. |
| `point` | tableau de nombre ou `null` | non | Point visé `[x, y]` en plan (dessus du plancher du niveau) ou `[u, z]` en élévation. |
| `view_id` | texte | oui | Vue : vue plan (son niveau actif) ou identifiant d'élévation. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevation_mm` | nombre | oui | Altitude par rapport au zéro du projet, en mm. |
| `mark_id` | texte | oui |  |

Erreurs : `anchor_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `view_not_found`.

Schéma : [`commands/level_mark.create.schema.json`](commands/level_mark.create.schema.json)

## Bibliothèque d'objets (`library.*`)

Catalogue d'objets prêts à poser (S14.4) : mobilier, sanitaires, cuisine, extérieur, éclairage.
Chaque objet a une catégorie et une sous-catégorie, un calque (`furniture` : Mobilier, ou
`plumbing` : Plomberie), une pose (`floor` au sol, `wall` contre un mur, `ceiling` sous le
plafond), une taille par défaut (largeur × profondeur × hauteur en mm), une licence, un auteur et
une source. Le catalogue publié est dessiné par le projet (licence du projet, MIT OR Apache-2.0) :
volumes simples (pavés, cylindres, ellipsoïdes) et traits propres du symbole de plan, dans
`assets/library/`. Seules les licences CC0-1.0, CC-BY-4.0 et celle du projet sont admises ; un
objet sous CC-BY est cité dans la page d'attributions des exports PDF.

Repère d'un objet : origine au centre de son emprise, au sol ; +y local = devant, +x local = à
droite du devant. `rotation_deg` tourne le devant (0 = devant vers +y). Les modèles 3D sont lus à
la première demande (rendu), jamais pour lister, chercher ou poser.

Accrochage (décision du 2026-12-15) : un objet mural (`mounting: "wall"`) posé à moins de 200 mm
d'une face de mur (même distance que les appareils électriques), mesurée depuis son dos, ou sur le
mur imposé par `wall_id`, s'adosse à la face, devant vers la pièce, et suit le mur quand il bouge ;
plus loin, il reste libre. Un objet au plafond prend la hauteur du plafond moins sa hauteur. Les
objets au sol ne s'accrochent pas.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `library.imported.delete` | write | Retire un objet importé de la bibliothèque du projet (refusé tant qu'il est posé). |
| `library.list` | read | Liste les objets de la bibliothèque, par catégorie, avec leur vignette. |
| `library.place` | write | Pose un objet de la bibliothèque sur un niveau ; un objet mural s'adosse au mur proche. |
| `library.search` | read | Cherche des objets de la bibliothèque par leur nom ou leurs mots-clés. |
| `library.thumbnail` | read | Rend la vignette en volume d'un objet de la bibliothèque (PNG de 64, 128 ou 256 px) et sa provenance : icône dessinée, modèle 3D ou vignette générique de la catégorie. |

### `library.imported.delete`

**write** : Retire un objet importé de la bibliothèque du projet (refusé tant qu'il est posé).

- En bref : entrée `{doc, library_item_id}` ; sortie `{library_item_id}` ; inverse : `import.model` depuis la ressource gardée
- Retire un objet importé de la bibliothèque du projet ; la ressource reste dans le projet
- Erreurs : `item_not_found`, `item_in_use` (`count` objets posés)
- Story : S12.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `library_item_id` | texte | oui | Objet importé retiré de la bibliothèque du projet. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `library_item_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `item_in_use`, `item_not_found`.

Schéma : [`commands/library.imported.delete.schema.json`](commands/library.imported.delete.schema.json)

### `library.list`

**read** : Liste les objets de la bibliothèque, par catégorie, avec leur vignette.

- En bref : entrée `{category?, language?, doc?}` ; sortie `{categories: [{category, name, subcategories, count}], items: [{item_id, name_key, name, category, subcategory, layer, mounting, size, license, author, source, thumbnail}]}` ; `thumbnail` = vignette SVG (96 px) ; noms dans `language` (`fr` par défaut, région ignorée) ; sans `category`, tout le catalogue
- `doc` (S12.5) : les objets importés de ce document (`import.model`) sont ajoutés, sous-catégorie `imported`, nom saisi à l'import, vignette = contour vu de dessus
- Erreurs : `doc_not_found` (avec `doc`)
- Story : S14.4, S12.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non | Seulement les objets de cette catégorie. |
| `doc` | texte ou `null` | non | Document dont les objets importés (S12.5) sont ajoutés à la liste. |
| `language` | texte ou `null` | non | Langue des noms (`fr`, `en`) ; français par défaut. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `categories` | tableau de ListedCategory | oui | Catégories du catalogue, dans l'ordre du catalogue. |
| `items` | tableau de ListedItem | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/library.list.schema.json`](commands/library.list.schema.json)

### `library.place`

**write** : Pose un objet de la bibliothèque sur un niveau ; un objet mural s'adosse au mur proche.

- En bref : entrée `{doc, item_id, level_id, point: [x, y], rotation_deg?, scale?, elevation?, wall_id?, object_id?}` ; `scale` = facteur uniforme ou `[sx, sy, sz]` ; `elevation` = hauteur du dessous au-dessus du sol fini (par défaut celle du catalogue ; au plafond : plafond moins hauteur) ; sortie `{object_id, point, rotation_deg, size, elevation, wall_id?}` ; l'objet va dans le calque de son type ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `item_not_found`, `wall_not_found`, `object_not_resizable` (`scale` sur un objet à taille fixe), `invalid_input` (`wall_id` pour un objet qui n'est pas mural), `layer_locked`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `elevation` | nombre ou `null` (min 0.0) | non | Hauteur du dessous de l'objet au-dessus du sol, en mm ; par défaut celle du catalogue (au plafond : plafond de la pièce moins la hauteur de l'objet). |
| `item_id` | texte | oui | Article du catalogue (`library.list`). |
| `level_id` | texte | oui |  |
| `object_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation). |
| `point` | tableau de nombre | oui | Centre de l'emprise en mm. Un objet mural près d'un mur s'y adosse (REQ-08). |
| `rotation_deg` | nombre ou `null` | non | Orientation en degrés, sens trigonométrique (0 : le devant regarde vers +y) ; ignorée pour un objet accroché, qui regarde vers la pièce. |
| `scale` | nombre ou tableau de nombre ou `null` | non | Facteur de taille par rapport au catalogue : un nombre, ou `[largeur, profondeur, hauteur]`. Refusé pour un objet de taille fixe. |
| `wall_id` | texte ou `null` | non | Mur auquel adosser un objet mural, quelle que soit la distance. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `elevation` | nombre | oui |  |
| `object_id` | texte | oui |  |
| `point` | tableau de nombre | oui | Centre posé (sur le mur pour un objet accroché). |
| `rotation_deg` | nombre | oui |  |
| `size` | tableau de nombre | oui |  |
| `wall_id` | texte ou `null` | non | Mur auquel l'objet est adossé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `item_not_found`, `level_not_found`, `object_not_resizable`, `wall_not_found`.

Schéma : [`commands/library.place.schema.json`](commands/library.place.schema.json)

### `library.search`

**read** : Cherche des objets de la bibliothèque par leur nom ou leurs mots-clés.

- En bref : entrée `{query, lang?, category?}` ; objets dont le nom ou les mots-clés, dans **n'importe quelle langue livrée**, contiennent tous les mots de la recherche (sans accents ni majuscules) : « bathtub » trouve la baignoire en interface française ; `lang` = langue des noms rendus (celle de l'interface, français par défaut), elle ne restreint pas la recherche (`language`, ancien nom, reste accepté) ; sortie `{items}` comme `library.list`, chaque objet avec `matched_lang` (langue qui correspond, celle de l'interface d'abord)
- Chaque objet du catalogue a nom, mots-clés et description en français et en anglais (`library-item-<id>`, `-keywords`, `-description` dans `locales/<langue>/library.ftl`) ; un manque fait échouer la CI
- Erreurs : aucune propre
- Story : S14.4, S22.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non | Catégorie à laquelle limiter la recherche. |
| `lang` | texte ou `null` | non | Langue des noms rendus (celle de l'interface) ; absente : le français. Ne restreint pas la recherche (S22.9). |
| `language` | texte ou `null` | non | Ancien nom de `lang` (S14.4), gardé pour les appelants existants. |
| `query` | texte | oui | Texte cherché dans les noms et mots-clés de toutes les langues livrées (sans tenir compte des majuscules ni des accents) ; tous les mots doivent y être (S22.9/REQ-03, REQ-04). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `items` | tableau de FoundItem | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/library.search.schema.json`](commands/library.search.schema.json)

### `library.thumbnail`

**read** : Rend la vignette en volume d'un objet de la bibliothèque (PNG de 64, 128 ou 256 px) et sa provenance : icône dessinée, modèle 3D ou vignette générique de la catégorie.

- En bref : entrée `{item_id, size_px?}` (64, 128 par défaut, 256) ; sortie `{item_id, png_base64, source}` ; `source` : `drawn` (icône dessinée de `assets/icons/objets`, préférée), `model` (rendue depuis le modèle 3D, trois tons à la teinte du métier de la catégorie), `generic` (bloc de la catégorie à la taille de l'objet) ; lecture seule
- Rendu logiciel, même image sur toute machine ; vignette gardée en mémoire tant que sa source ne change pas
- Story : S14.21

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `item_id` | texte | oui | Objet de la bibliothèque. |
| `size_px` | entier ou `null` (min 0) | non | Côté de l'image en pixels : 64, 128 (défaut) ou 256. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `item_id` | texte | oui |  |
| `png_base64` | texte | oui | Image PNG carrée, fond transparent, en base64. |
| `source` | `drawn`, `model`, `generic` | oui | `drawn` : icône dessinée ; `model` : rendue depuis le modèle ; `generic` : vignette de la catégorie. |

Erreurs : `command_not_found`, `invalid_input`, `item_not_found`.

Schéma : [`commands/library.thumbnail.schema.json`](commands/library.thumbnail.schema.json)

## Doublages (`lining.*`)

Un doublage est plaqué contre une face de mur : `side` `left` ou `right` dans le sens du tracé (un
mur typé a son extérieur à droite), portion `from`..`to` en mm le long de la ligne tracée. Il est
rangé dans son mur hôte : il le suit quand le mur bouge et disparaît avec lui. Couches depuis la
face du mur : lame d'air (`framed` seulement), isolant (`mineral_wool`), plaque (`plasterboard`).
Son contour s'arrête sur les murs voisins et les doublages plus anciens (angle intérieur raccordé).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `lining.check` | read | Liste les éléments adossés à un mur qui ne sont pas sur sa face finie : prises, objets, radiateurs ou meubles restés dans un doublage, ou devant un mur dont le doublage a été retiré. |
| `lining.create` | write | Pose un doublage (collé ou sur ossature) contre une face de mur, sur tout ou partie de sa longueur. |
| `lining.delete` | write | Supprime un doublage. |
| `lining.list` | read | Liste les doublages avec leur mur hôte, leur épaisseur et leur contour calculé. |
| `lining.refit` | write | Repose sur la face finie de leur mur les éléments signalés par lining.check, découpes et appareils de cuisine compris. |

### `lining.check`

**read** : Liste les éléments adossés à un mur qui ne sont pas sur sa face finie : prises, objets, radiateurs ou meubles restés dans un doublage, ou devant un mur dont le doublage a été retiré.

- En bref : entrée `{doc, level_id?}` ; appareils électriques, objets, équipements de chauffage et meubles de cuisine accrochés à un mur mais à plus de 1 mm de sa face finie, doublage compris ; sortie `{issues: [{kind: "off_face", value, object_ids, level_id}]}`, un résultat par niveau ; repris par `checks.run`
- Deux causes : un projet enregistré quand la pose ignorait les doublages (`project.open` rend alors `poses_off_face`), ou un élément propre à une variante alors que le doublage a changé dans une autre. Seule la variante courante est lue
- Erreurs : `doc_not_found`, `level_not_found`

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `issues` | tableau de Issue | oui | Un résultat par niveau concerné. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command lining.check '{}'
```

Sortie de la commande :

```json
{
  "issues": []
}
```

Schéma : [`commands/lining.check.schema.json`](commands/lining.check.schema.json)

### `lining.create`

**write** : Pose un doublage (collé ou sur ossature) contre une face de mur, sur tout ou partie de sa longueur.

- En bref : entrée `{doc, wall_id, side: "left" | "right", from?, to?, mode: "glued" | "framed", insulation, air_gap?, board, lining_id?, index?}` ; sortie `{lining_id, thickness}` (somme lame d'air + isolant + plaque) ; ce qui est adossé au mur se pose devant la plaque, même s'il ne couvre qu'une partie du doublage ; inverse : `lining.delete`
- Erreurs : `doc_not_found`, `wall_face_not_found` (aucun mur `wall_id`, par exemple supprimé), `invalid_input` (`air_gap` en mode collé, portion hors du mur ou vide, épaisseurs négatives)
- Story : S03.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `air_gap` | nombre ou `null` (min 0.0) | non | Lame d'air entre le mur et l'ossature en mm (mode `framed` seulement). |
| `board` | nombre | oui | Épaisseur de plaque en mm (12,5 courant). |
| `doc` | texte | oui | Document visé. |
| `from` | nombre ou `null` | non | Début en mm le long de la ligne tracée depuis le début du mur (défaut 0). |
| `index` | entier ou `null` (min 0) | non | Rang parmi les doublages du mur (annulation) ; par défaut à la fin. |
| `insulation` | nombre (min 0.0) | oui | Épaisseur d'isolant en mm (0 : sans isolant). |
| `lining_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation) ; par défaut un nouveau. |
| `mode` | `glued`, `framed` | oui | `glued` (complexe collé) ou `framed` (sur ossature, avec lame d'air). |
| `side` | `left`, `right` | oui | Face du mur dans le sens du tracé ; un mur typé a son extérieur à droite. |
| `to` | nombre ou `null` | non | Fin en mm le long de la ligne tracée (défaut : longueur du mur). |
| `wall_id` | texte | oui | Mur hôte. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lining_id` | texte | oui |  |
| `thickness` | nombre | oui | Épaisseur totale en mm (lame d'air, isolant et plaque). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `wall_face_not_found`.

Schéma : [`commands/lining.create.schema.json`](commands/lining.create.schema.json)

### `lining.delete`

**write** : Supprime un doublage.

- En bref : entrée `{doc, lining_id}` ; sortie `{}` ; inverse : `lining.create` au même rang, même identifiant
- Erreurs : `doc_not_found`, `lining_not_found`
- Story : S03.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lining_id` | texte | oui | Doublage à supprimer. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lining_not_found`.

Schéma : [`commands/lining.delete.schema.json`](commands/lining.delete.schema.json)

### `lining.list`

**read** : Liste les doublages avec leur mur hôte, leur épaisseur et leur contour calculé.

- En bref : entrée `{doc, level_id?, wall_id?}` ; sortie `{linings: [{lining_id, host_wall_id, level_id, side, from, to, mode, insulation, air_gap?, board, thickness, outline, layers}]}` ; `outline` = morceaux calculés
- Story : S03.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement les doublages de ce niveau. |
| `wall_id` | texte ou `null` | non | Seulement les doublages de ce mur. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `linings` | tableau de ListedLining | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/lining.list.schema.json`](commands/lining.list.schema.json)

### `lining.refit`

**write** : Repose sur la face finie de leur mur les éléments signalés par lining.check, découpes et appareils de cuisine compris.

- En bref : entrée `{doc, level_id?}` ; repose sur la face finie les éléments que `lining.check` signale, le long du mur au même endroit ; les découpes de plan de travail et les appareils portés par un meuble le suivent ; sortie `{moved}` ; une seule annulation remet tout
- Seule la variante courante change
- Erreurs : `doc_not_found`, `level_not_found`, `layer_locked` si un des éléments est sur un calque verrouillé

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `moved` | tableau de texte | oui | Éléments reposés sur la face finie de leur mur ; les découpes et appareils qu'ils portent ont suivi. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command lining.refit '{}'
```

Sortie de la commande :

```json
{
  "moved": []
}
```

Schéma : [`commands/lining.refit.schema.json`](commands/lining.refit.schema.json)

## Formats régionaux (`locale.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `locale.format` | read | Écrit un nombre, une date ou un montant selon une locale (séparateurs, ordre des dates, symbole de la devise), d'après les données CLDR. |
| `locale.parse` | read | Lit un nombre saisi avec le séparateur décimal et les séparateurs de milliers d'une locale, et le renvoie sous forme neutre. |

### `locale.format`

**read** : Écrit un nombre, une date ou un montant selon une locale (séparateurs, ordre des dates, symbole de la devise), d'après les données CLDR.

- En bref : entrée `{locale, kind: number|date|currency, value, currency?, style?}` ; sortie `{text}` ; lecture seule
- Données CLDR compilées (ICU4X, version CLDR notée dans `plancraft_i18n::format::CLDR_VERSION`) ; locale BCP 47 d'une langue livrée (`fr`, `en`), toute région : `fr-FR`, `fr-BE`, `fr-CH`, `fr-CA`, `fr-LU`, `en-US`, `en-GB`
- `number` : `value` nombre JSON ou texte décimal, chiffres gardés sans arrondi (`1234.5` → `1 234,5` en fr-FR, `1'234,5` en fr-CH, `1,234.5` en en-US). Séparateurs CLDR exacts : espace fine insécable U+202F en fr-FR et fr-BE, espace insécable U+00A0 en fr-CA
- `date` : `value` date ISO 8601 `AAAA-MM-JJ` ; `style` `short` (par défaut, année entière : `05/12/2026`, `12/5/2026`) ou `long` (`5 décembre 2026`)
- `currency` : `currency` ISO 4217 obligatoire ; arrondi à l'unité mineure de la devise (demi loin de zéro), symbole placé selon la locale (`1 234,50 €`, `€1,234.50`)
- Les valeurs du projet restent neutres (INV-9) : seul le texte dépend de la locale
- Erreurs : `unknown_locale` (étiquette invalide ou langue sans catalogue), `invalid_value` (`path` : `/value` ou `/currency`)
- Story : S22.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `currency` | texte ou `null` | non | Devise ISO 4217 (`EUR`), obligatoire pour `currency`. |
| `kind` | `number`, `date`, `currency` | oui | `number`, `date` ou `currency`. |
| `locale` | texte | oui | Locale BCP 47 (`fr-CH`) d'une langue livrée (`fr`, `en`). |
| `style` | `short`, `long` ou `null` | non | Style d'une date : `short` (par défaut) ou `long`. |
| `value` | valeur JSON | oui | Valeur neutre : nombre JSON ou texte décimal (`"1234.50"`) ; date ISO 8601 (`2026-12-05`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `text` | texte | oui |  |

Erreurs : `command_not_found`, `invalid_input`, `invalid_value`, `unknown_locale`.

Exemple :

```sh
plancraft-cli run --command locale.format '{"currency":"EUR","kind":"currency","locale":"fr-FR","value":"1234.5"}'
```

Sortie de la commande :

```json
{
  "text": "1 234,50 €"
}
```

Schéma : [`commands/locale.format.schema.json`](commands/locale.format.schema.json)

### `locale.parse`

**read** : Lit un nombre saisi avec le séparateur décimal et les séparateurs de milliers d'une locale, et le renvoie sous forme neutre.

- En bref : entrée `{locale, text}` ; sortie `{value}` : nombre saisi, rendu sous forme neutre exacte (`2,5` → `"2.5"`) ; lecture seule
- Accepte le séparateur décimal de la locale, et le point quand il ne sert pas aux milliers ; séparateur de milliers et espaces seulement entre groupes de trois chiffres (`2,5` refusé en en-US)
- Erreurs : `unknown_locale`, `invalid_value`
- Story : S22.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `locale` | texte | oui | Locale BCP 47 (`fr-FR`) d'une langue livrée. |
| `text` | texte | oui | Nombre saisi (`2,5`, `1 234,5`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `value` | texte | oui | Nombre lu, forme neutre exacte (`2.5`). |

Erreurs : `command_not_found`, `invalid_input`, `invalid_value`, `unknown_locale`.

Exemple :

```sh
plancraft-cli run --command locale.parse '{"locale":"fr-FR","text":"1 234,5"}'
```

Sortie de la commande :

```json
{
  "value": "1234.5"
}
```

Schéma : [`commands/locale.parse.schema.json`](commands/locale.parse.schema.json)

## Lots (`lot.*`)

Un lot regroupe des pièces d'un ou de plusieurs niveaux (appartement en duplex, cave, parking,
parties communes) pour obtenir ses surfaces. Le rattachement est porté par la pièce (`lot_id`) :
une pièce n'est que dans un seul lot, et la rattacher à un autre lot la retire du premier. Quand
deux pièces fusionnent, la pièce disparue emporte son rattachement, la pièce conservée garde le
sien ; annuler la fusion rend à chacune son lot. Natures : `dwelling` (logement), `professional`
(local professionnel), `cellar` (cave), `garage`, `parking` (stationnement), `annex` (annexe),
`common_part` (partie commune), libellés `lot-kind-*`. Vue fournie « Lots » (style `lots`) : chaque
pièce teintée de la couleur de son lot, la sienne ou celle de la palette selon son rang ; les
pièces sans lot gardent le fond standard. Le numéro de lot est un vocabulaire de copropriété,
aucun calcul réglementaire ici (surface Carrez : S05.6).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `lot.assign_rooms` | write | Rattache des pièces, de n'importe quels niveaux, à un lot ; une pièce d'un autre lot en est retirée. |
| `lot.create` | write | Crée un lot (numéro unique, nom, nature : logement, local professionnel, cave, garage, stationnement, annexe, partie commune). |
| `lot.delete` | write | Supprime un lot ; ses pièces restent, sans lot. |
| `lot.report` | read | Renvoie, par lot et par niveau, les pièces et leurs surfaces au sol et habitable, et les pièces sans lot. |
| `lot.restore` | write | Remet les lots et le lot des pièces tels qu'ils étaient (annulation des commandes de lots). |
| `lot.update` | write | Modifie le numéro, le nom, la nature ou la couleur d'un lot. |

### `lot.assign_rooms`

**write** : Rattache des pièces, de n'importe quels niveaux, à un lot ; une pièce d'un autre lot en est retirée.

- En bref : entrée `{doc, lot_id, room_ids}` ; sortie `{assigned, moved_from}` : pièces rattachées et lots dont des pièces ont été retirées ; inverse : `lot.restore`
- Les pièces peuvent être de niveaux différents ; une pièce inconnue refuse tout l'appel (`room_not_found`, chemin `/room_ids/<i>`).
- Story : S05.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_id` | texte | oui |  |
| `room_ids` | tableau de texte | oui | Pièces à rattacher, de n'importe quels niveaux ; une pièce d'un autre lot en est retirée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `assigned` | tableau de texte | oui | Pièces rattachées au lot. |
| `moved_from` | tableau de texte | oui | Lots dont des pièces ont été retirées (REQ-04). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`, `room_not_found`.

Schéma : [`commands/lot.assign_rooms.schema.json`](commands/lot.assign_rooms.schema.json)

### `lot.create`

**write** : Crée un lot (numéro unique, nom, nature : logement, local professionnel, cave, garage, stationnement, annexe, partie commune).

- En bref : entrée `{doc, number, name?, kind, color?: "#rrggbb", lot_id?}` ; sortie `{lot_id}` ; inverse : `lot.restore`
- `number` est nettoyé des espaces et doit être unique dans le projet ; `lot_id` impose l'identifiant (rejeu).
- Erreurs : `doc_not_found`, `lot_number_taken`, `invalid_input` (numéro vide, nature inconnue, couleur mal formée)
- Story : S05.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `color` | texte ou `null` | non | Couleur de la vue Lots `#rrggbb` ; absente : couleur de la palette. |
| `doc` | texte | oui | Document visé. |
| `kind` | `dwelling`, `professional`, `cellar`, `garage`, `parking`, `annex`, `common_part` | oui | Nature : `dwelling` (logement), `professional` (local professionnel), `cellar`, `garage`, `parking` (stationnement), `annex`, `common_part` (partie commune). |
| `lot_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `name` | texte ou `null` | non |  |
| `number` | texte | oui | Numéro, unique dans le projet (« 3 », « A12 »). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lot_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_number_taken`.

Schéma : [`commands/lot.create.schema.json`](commands/lot.create.schema.json)

### `lot.delete`

**write** : Supprime un lot ; ses pièces restent, sans lot.

- En bref : entrée `{doc, lot_id}` ; ses pièces restent, sans lot ; sortie `{}` ; inverse : `lot.restore` (le lot et ses rattachements reviennent)
- Story : S05.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`.

Schéma : [`commands/lot.delete.schema.json`](commands/lot.delete.schema.json)

### `lot.report`

**read** : Renvoie, par lot et par niveau, les pièces et leurs surfaces au sol et habitable, et les pièces sans lot.

- En bref : entrée `{doc, lot_ids?}` ; sortie `{lots: [{lot_id, number, name?, kind, color, levels: [{level_id, level_name, rooms: [{room_id, name, floor_mm2, habitable_mm2?, not_closed?}], floor_mm2, habitable_mm2?}], floor_mm2, habitable_mm2?}], unassigned_rooms: [{room_id, level_id, name}]}`
- Surfaces de `surface.report` en état projeté, sans autre calcul : `habitable_mm2` absente sans règle de surface habitable pour le pays ; une pièce non fermée reste listée, hors des totaux.
- Erreurs : `doc_not_found`, `lot_not_found` (identifiant de `lot_ids` inconnu)
- Story : S05.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_ids` | tableau de texte ou `null` | non | Seulement ces lots ; par défaut tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lots` | tableau de LotReport | oui |  |
| `unassigned_rooms` | tableau de UnassignedRoom | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`.

Schéma : [`commands/lot.report.schema.json`](commands/lot.report.schema.json)

### `lot.restore`

**write** : Remet les lots et le lot des pièces tels qu'ils étaient (annulation des commandes de lots).

- En bref : entrée `{doc, lots, rooms: {room_id: lot_id|null}}` ; remet la liste des lots et le lot des pièces désignées ; sert d'annulation ; sortie `{}` ; inverse : `lot.restore`
- Story : S05.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lots` | tableau de Lot | oui | Lots du projet, tels quels. |
| `rooms` | objet | non | Lot à redonner à chaque pièce désignée ; les autres pièces ne changent pas. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/lot.restore.schema.json`](commands/lot.restore.schema.json)

### `lot.update`

**write** : Modifie le numéro, le nom, la nature ou la couleur d'un lot.

- En bref : entrée `{doc, lot_id, number?, name?, kind?, color?}` ; sortie `{lot_id}` ; inverse : `lot.restore`
- `name: ""` retire le nom.
- Erreurs : `doc_not_found`, `lot_not_found`, `lot_number_taken`, `invalid_input`
- Story : S05.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `color` | texte ou `null` | non | Couleur de la vue Lots `#rrggbb`. |
| `doc` | texte | oui | Document visé. |
| `kind` | `dwelling`, `professional`, `cellar`, `garage`, `parking`, `annex`, `common_part` ou `null` | non |  |
| `lot_id` | texte | oui |  |
| `name` | texte ou `null` | non | Nom ; chaîne vide : retire le nom. |
| `number` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lot_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`, `lot_number_taken`.

Schéma : [`commands/lot.update.schema.json`](commands/lot.update.schema.json)

## Material (`material.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `material.apply` | write | Affecte un matériau à une face d'objet, un objet, une pièce, un niveau ou tout le projet ; la cible la plus précise l'emporte. |
| `material.areas` | read | Renvoie la surface couverte par chaque matériau de finition (murs, sols, plafonds, planchers), pour les métrés. |
| `material.create` | write | Ajoute un matériau au projet : nom, famille, couleur, texture (ressource ou image PNG/JPEG importée) avec sa licence déclarée, rugosité, hachure. |
| `material.list` | read | Renvoie la bibliothèque de matériaux (fournis et propres au projet) par famille, avec couleur, texture et licence. |
| `material.pick` | read | Pipette : renvoie le matériau effectif d'une face ou d'un objet et la cible dont il vient. |
| `material.restore` | write | Remet les matériaux et finitions du projet (annulation des commandes de matériaux). |
| `material.set_thermal` | write | Enregistre la conductivité thermique λ d'un matériau de couche, ou sa résistance R fournie. |
| `material.texture.set` | write | Règle le motif de la texture sur une face : taille du motif, rotation, décalage ; annulable. |

### `material.apply`

**write** : Affecte un matériau à une face d'objet, un objet, une pièce, un niveau ou tout le projet ; la cible la plus précise l'emporte.

- En bref : entrée `{doc, material_id, target: {kind, id?, face?}}` ; sortie `{faces_changed}` ; inverse : `material.restore` (matériaux précédents de toutes les faces)
- `kind` : `face` (avec `face`), `object`, `room`, `level` ou `project` ; `material_id: null` retire l'affectation de la cible
- Faces nommées : `left`/`right` d'un mur ou d'une cloison (côtés de son tracé, doublages compris), `floor`/`ceiling` d'une pièce, `top`/`bottom` d'un plancher
- Pour chaque face, la cible la plus précise l'emporte : face, objet, pièce, niveau, projet. Une pièce couvre son sol, son plafond et les faces des murs tournées vers elle ; niveau et projet couvrent les faces des murs, sols et plafonds ; les faces d'un plancher ne prennent une finition que par la face ou l'objet
- `faces_changed` : faces dont le matériau effectif a changé
- Vue 3D : sol fini, plafond teinté et pellicule devant chaque face de mur finie ; le pinceau (`plancraft_render::material::BrushTool`) produit cette entrée pour la face cliquée
- Erreurs : `material_not_found`, `target_not_found`, `invalid_input`
- Story : S06.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `material_id` | texte ou `null` | non | Matériau (bibliothèque ou projet) ; `null` retire l'affectation de la cible. |
| `target` | Target | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `faces_changed` | entier (min 0) | oui | Nombre de faces dont le matériau effectif a changé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`, `target_not_found`.

Schéma : [`commands/material.apply.schema.json`](commands/material.apply.schema.json)

### `material.areas`

**read** : Renvoie la surface couverte par chaque matériau de finition (murs, sols, plafonds, planchers), pour les métrés.

- En bref : entrée `{doc, level_id?}` ; sortie `{materials: [{material_id, area_m2, faces}]}` ; requête
- Surface couverte par chaque matériau de finition, pour les métrés : face de mur = longueur du tracé × hauteur moins les baies, plus, dehors, le pignon et la suite du mur au-dessus d'un toit plus bas ; sol et plafond = aire de la pièce ; plancher = aire nette
- Erreurs : `level_not_found`
- Story : S06.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau retenu ; absent : tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `materials` | tableau de MaterialArea | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/material.areas.schema.json`](commands/material.areas.schema.json)

### `material.create`

**write** : Ajoute un matériau au projet : nom, famille, couleur, texture (ressource ou image PNG/JPEG importée) avec sa licence déclarée, rugosité, hachure.

- En bref : entrée `{doc, name, family, color, texture_asset?, texture_path?, texture_scale_mm?, roughness?, hatch?, license?, material_id?}` ; sortie `{material_id, texture_asset?}` ; inverse : `material.restore` (supprime), plus le retrait de la ressource créée
- Texture : ressource du projet déjà ajoutée par `asset.add` (`texture_asset`), ou image PNG ou JPEG lue sur l'hôte (`texture_path`, S06.9) enregistrée comme ressource du projet (`texture_asset` en sortie) ; une seule des deux ; la ressource ne peut plus être retirée tant qu'un matériau l'utilise (`asset_in_use`)
- Image : au plus 4096 px de côté et 16 Mio, sinon `texture_too_large` (`width`, `height`, `size`) ; autre format : `unsupported_image`
- `texture_scale_mm` : côté du motif (1000 mm par défaut)
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Licence obligatoire avec une texture : identifiant SPDX CC0-1.0 ou CC-BY-* (sans NC ni ND) et auteur ; sinon `license_required`
- Identifiant `prj-…` par défaut ; le rejeu reprend l'image depuis l'historique (`blob`)
- Erreurs : `license_required`, `asset_not_found`, `texture_too_large`, `unsupported_image`, `file_not_found`, `io_error`, `invalid_input` (couleur `#rrggbb`, rugosité de 0 à 1, hachure inconnue, deux sources de texture)
- Story : S06.7, S06.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `blob` | texte ou `null` | non | Texture déjà chargée dans le document, par son empreinte (rejeu de `texture_path`). |
| `color` | texte | oui | Couleur de base, `#rrggbb`. |
| `doc` | texte | oui | Document visé. |
| `family` | texte | oui | Famille (`paint`, `tile`, `flooring`, `wood`…). |
| `hatch` | texte ou `null` | non | Hachure en coupe : `masonry`, `concrete`, `insulation` ou `wood`. |
| `license` | MaterialLicense ou `null` | non | Licence de la texture : obligatoire avec une texture (REQ-08). |
| `material_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `name` | texte | oui |  |
| `roughness` | nombre ou `null` | non | Rugosité, de 0 (brillant) à 1 (mat) ; 0,9 par défaut. |
| `texture_asset` | texte ou `null` | non | Texture : identifiant d'une ressource du projet (`asset.add`). |
| `texture_path` | texte ou `null` | non | Texture : image PNG ou JPEG de l'hôte, ajoutée aux ressources du projet (S06.9/REQ-09) ; 4 096 × 4 096 px et 16 Mio au plus. |
| `texture_scale_mm` | nombre ou `null` | non | Côté d'un motif de la texture, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `material_id` | texte | oui |  |
| `texture_asset` | texte ou `null` | non | Ressource ajoutée pour la texture (`texture_path`). |

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `io_error`, `license_required`, `texture_too_large`, `unsupported_image`.

Schéma : [`commands/material.create.schema.json`](commands/material.create.schema.json)

### `material.list`

**read** : Renvoie la bibliothèque de matériaux (fournis et propres au projet) par famille, avec couleur, texture et licence.

- En bref : entrée `{doc, family?}` ; sortie `{materials, families}` ; requête
- Bibliothèque fournie (`data/materials.json`, créée par le projet, CC0-1.0) puis matériaux du projet ; chacun avec nom traduit (`name_key` pour la bibliothèque), famille, couleur, texture, rugosité, hachure, licence et origine (`builtin` ou `project`)
- `texture` (S06.9) : `{texture_id, source, side_mm, family?, license}` ; `source` = `builtin` (image de `assets/textures`, 27 textures CC0 dessinées par le projet : carrelage, parquet, brique, pierre, enduit, béton, bois, moquette, tuiles et ardoise de couverture) ou `asset` (ressource du projet) ; `side_mm` = côté du motif ; absente : couleur unie
- `families` : familles présentes, nommées dans la langue du projet
- Story : S06.7, S06.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `family` | texte ou `null` | non | Famille retenue ; absente : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `families` | tableau de Family | oui | Familles présentes, avec leur nom dans la langue du projet. |
| `materials` | tableau de MaterialInfo | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/material.list.schema.json`](commands/material.list.schema.json)

### `material.pick`

**read** : Pipette : renvoie le matériau effectif d'une face ou d'un objet et la cible dont il vient.

- En bref : entrée `{doc, object_id, face?}` ; sortie `{material_id, source, textures?: [{face, material_id, side_mm, scale_mm?, rotation_deg, offset_mm}]}` ; requête
- Pipette : matériau effectif de la face (ou de l'objet sans face) et cible dont il vient (`face`, `object`, `room`, `level`, `project`) ; sans finition, `construction` et le matériau de la couche extérieure (plaque de plâtre d'un doublage, couche du plancher) s'il est connu
- `textures` (S06.9) : faces de l'objet dont la finition a un motif, avec son placement ; la face `covering` désigne la couverture d'une toiture
- Erreurs : `object_not_found`, `invalid_input` (face inconnue pour l'objet)
- Story : S06.7, S06.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `face` | texte ou `null` | non | Face nommée ; absente : l'objet entier. |
| `object_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `material_id` | texte ou `null` | non | Matériau effectif ; `null` si aucun n'est connu. |
| `source` | `face`, `object`, `room`, `level`, `project` ou `construction` | oui |  |
| `textures` | tableau de FaceTexture | non | Motifs des faces texturées de l'objet, avec leur placement (`material.texture.set`). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/material.pick.schema.json`](commands/material.pick.schema.json)

### `material.restore`

**write** : Remet les matériaux et finitions du projet (annulation des commandes de matériaux).

- En bref : entrée `{doc, materials, finishes}` ; sortie `{}` ; inverse d'elle-même
- Inverse des commandes `material.create`, `material.apply` et `material.texture.set`
- Story : S06.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `finishes` | Finishes | oui |  |
| `materials` | tableau de ProjectMaterial | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/material.restore.schema.json`](commands/material.restore.schema.json)

### `material.set_thermal`

**write** : Enregistre la conductivité thermique λ d'un matériau de couche, ou sa résistance R fournie.

- En bref : entrée `{doc, material_id, lambda_w_mk?, r_m2k_w?, r_thickness_mm?}` ; enregistre la conductivité λ (W/(m·K)) ou la résistance fournie R (m²·K/W, qui prime) d'un matériau de la bibliothèque ou du projet, dans `thermal.materials` ; avec `r_thickness_mm`, R ne vaut que pour une couche de cette épaisseur, une autre prend λ ; une valeur absente reste, `null` l'efface ; sortie `{material_id}` ; inverse : `thermal.restore`
- Erreurs : `doc_not_found`, `invalid_input` (matériau inconnu, λ hors de 0,001 à 500 ou de plus de 1 pour un isolant, R hors de 0,001 à 100, épaisseur nulle ou négative)
- Story : S19.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lambda_w_mk` | nombre ou `null` (min 0.001, max 500.0) | non | Conductivité λ en W/(m·K), de 0,001 à 500 (1 au plus pour un isolant) ; absente : gardée ; `null` : effacée. |
| `material_id` | texte | oui | Matériau de la bibliothèque ou du projet. |
| `r_m2k_w` | nombre ou `null` (min 0.001, max 100.0) | non | Résistance fournie en m²·K/W ; prime sur λ. Absente : gardée ; `null` : effacée. |
| `r_thickness_mm` | nombre ou `null` | non | Épaisseur, en mm, pour laquelle la résistance est donnée : une couche d'une autre épaisseur prend λ, sinon la donnée manque. Absente : gardée ; `null` : la résistance vaut pour toute épaisseur (bloc, lame d'air). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `material_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command material.set_thermal '{"lambda_w_mk":0.035,"material_id":"mineral_wool"}'
```

Sortie de la commande :

```json
{
  "material_id": "mineral_wool"
}
```

Schéma : [`commands/material.set_thermal.schema.json`](commands/material.set_thermal.schema.json)

### `material.texture.set`

**write** : Règle le motif de la texture sur une face : taille du motif, rotation, décalage ; annulable.

- En bref : entrée `{doc, object_id, face, scale_mm?, rotation_deg?, offset_mm?: [u, v], reset?}` ; sortie `{object_id, face, texture: {scale_mm?, rotation_deg, offset_mm}}` ; inverse : `material.restore` (réglage précédent)
- Placement du motif de la texture sur une face nommée (comme `material.apply` : `left`/`right` d'un mur, `floor`/`ceiling` d'une pièce, `top`/`bottom` d'un plancher ; `covering` : toute la couverture d'une toiture, lucarnes comprises, ou une zone de revêtement mural) ; enregistré dans `project.json` (`finishes.textures`), même sans finition posée
- `scale_mm` : le motif se répète tous les `scale_mm` mm (`null` : côté du motif du matériau) ; `rotation_deg` ramené entre 0 et 360 ; `offset_mm` : origine du motif sur la face ; champs absents gardés ; `reset` repart du placement par défaut
- Coordonnées sur la face, en mm : le long du mur depuis son départ (d'une zone de revêtement : depuis son bord, sans rupture d'un mur au suivant) et en hauteur depuis le niveau (couper ou joindre un mur garde le motif en place ; la façade d'une lucarne continue celui du mur) ; en plan (x, y) pour un sol, un plafond ou un plancher ; pour une toiture, dans le plan de chaque pan, le long de l'égout puis en montant la pente
- Vue 3D : texture filtrée avec mipmaps ; image non carrée : la largeur du motif est celle réglée, la hauteur suit ses proportions ; sans texture utilisable (image illisible, GPU sans tableau de textures assez grand), couleur de base du matériau
- Erreurs : `object_not_found`, `invalid_face`, `invalid_input` (échelle ≤ 0, nombres non finis)
- Story : S06.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `face` | texte | oui | Face : `left`/`right` (mur), `floor`/`ceiling` (pièce), `top`/`bottom` (plancher), `covering` (toiture, zone de revêtement). |
| `object_id` | texte | oui | Objet porteur de la face : mur, pièce, plancher, toiture ou zone de revêtement. |
| `offset_mm` | tableau de nombre ou `null` | non | Décalage du motif `[u, v]`, en mm. |
| `reset` | booléen | non | Remet le placement par défaut avant d'appliquer les autres champs. |
| `rotation_deg` | nombre ou `null` | non | Rotation du motif, en degrés. |
| `scale_mm` | nombre ou `null` | non | Côté du motif, en mm ; `null` : celui du matériau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `face` | texte | oui |  |
| `object_id` | texte | oui |  |
| `texture` | TextureOut | oui | Placement effectif : côté du motif (celui du matériau s'il n'est pas réglé), rotation, décalage. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_face`, `invalid_input`, `object_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command material.texture.set '{"face":"left","object_id":"01a24f84-4c00-7000-8000-000000000003","rotation_deg":90,"scale_mm":600}'
```

Sortie de la commande :

```json
{
  "face": "left",
  "object_id": "01a24f84-4c00-7000-8000-000000000003",
  "texture": {
    "offset_mm": [
      0.0,
      0.0
    ],
    "rotation_deg": 90.0,
    "scale_mm": 600.0
  }
}
```

Schéma : [`commands/material.texture.set.schema.json`](commands/material.texture.set.schema.json)

## Modes simple et avancé (`mode.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `mode.get` | read | Donne le mode de l'interface et son profil : outils visibles, paramètres masqués, valeurs par défaut. |
| `mode.set` | session | Choisit le mode de l'interface, simple ou avancé ; préférence de l'utilisateur, hors du projet. |

### `mode.get`

**read** : Donne le mode de l'interface et son profil : outils visibles, paramètres masqués, valeurs par défaut.

- En bref : entrée `{}` ; sortie `{mode, profile: {mode, marks, tools, hidden_tools, hidden_commands, hidden_properties, defaults}}`
- Le profil vient des données `data/modes/profiles.json` ; les marques de `data/modes/marks.json` sont posées sur chaque schéma d'entrée (`x-plancraft-mode` sur la commande et sur chaque propriété)
- `defaults` : valeurs que l'interface envoie pour les propriétés masquées (alignement des murs au centre en mode simple)
- Story : S14.3

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `mode` | `simple`, `advanced` | oui |  |
| `profile` | Profile | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/mode.get.schema.json`](commands/mode.get.schema.json)

### `mode.set`

**session** : Choisit le mode de l'interface, simple ou avancé ; préférence de l'utilisateur, hors du projet.

- En bref : entrée `{mode}` (`simple` ou `advanced`) ; sortie `{mode}` ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- La préférence est gardée dans les données de l'utilisateur (`preferences/mode.json`) et reprise à la session suivante ; sans préférence, le mode est `advanced`
- Le mode ne change que l'interface : les commandes, la CLI et le serveur MCP restent complets dans les deux modes
- Erreur : `invalid_input` (mode inconnu)
- Story : S14.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `mode` | `simple`, `advanced` | oui | `simple` ou `advanced`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `mode` | `simple`, `advanced` | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command mode.set '{"mode":"simple"}'
```

Sortie de la commande :

```json
{
  "mode": "simple"
}
```

Schéma : [`commands/mode.set.schema.json`](commands/mode.set.schema.json)

## Modèle (`model.*`)

Contrôles qui portent sur le modèle entier.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `model.compare` | read | Compare le projet à un projet de référence : murs et ouvertures appariés, écart de position de chacun et éléments sans correspondant. |

### `model.compare`

**read** : Compare le projet à un projet de référence : murs et ouvertures appariés, écart de position de chacun et éléments sans correspondant.

- En bref : entrée `{doc, reference_path, level_id?}` ; sortie `{pairs: [{object_id, reference_id, kind, max_deviation_mm, height_deviation_mm?}], unmatched: {ours, reference}, max_deviation_mm}` ; lecture seule
- Compare les murs et les ouvertures d'un niveau (le premier par défaut) à ceux d'un projet de référence (`.plancraft` ou `project.json`) : niveau homologue par altitude, sinon par rang
- Murs appariés s'ils sont parallèles (5°), proches (écart latéral au plus l'épaisseur) et se recouvrent d'au moins la moitié du plus court ; écart = plus grand écart des extrémités d'axe ou d'épaisseur. Ouvertures : même famille (porte ou fenêtre), centres à moins d'une largeur ; écart = distance des centres ou différence de largeur ; écart de hauteur à part
- Sert à mesurer un décalque (banc `tests/eval/trace/`) ou deux variantes d'un projet
- Erreurs : `file_not_found`, `file_corrupted`, `schema_too_new`, `invalid_project`, `level_not_found`, `io_error`
- Story : S13.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau du document à comparer ; par défaut tous (le niveau de référence est celui de même altitude, sinon de même rang). |
| `reference_path` | texte | oui | Projet de référence : archive `.plancraft` ou `project.json` de l'hôte. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `max_deviation_mm` | nombre | oui | Plus grand écart des paires, en mm (0 sans paire). |
| `pairs` | tableau de ComparedPair | oui |  |
| `unmatched` | Unmatched | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `file_corrupted`, `file_not_found`, `invalid_input`, `invalid_project`, `io_error`, `level_not_found`, `schema_too_new`.

Schéma : [`commands/model.compare.schema.json`](commands/model.compare.schema.json)

## Niches (`niche.*`)

Une niche (S03.6) est creusée dans une face de mur (`side` : `left` ou `right` dans le sens du
tracé) sur une profondeur `depth` inférieure à l'épaisseur du mur (toutes couches). Elle est
rangée dans le mur et repérée comme une ouverture (`offset` depuis le départ du tracé), de
`sill` à `sill + height` au-dessus du plancher fini ; elle suit le mur et disparaît avec lui. Le
plan, la 3D, les élévations (vue de sa face) et les coupes montrent le creux ; les métrés la
comptent à l'unité (catégorie `niche`) ; l'export IFC l'écrit en vide `RECESS`. Une niche ne
recoupe ni une ouverture du mur, ni une autre niche de la même face (`opening_overlap`). Elle se
modifie par `niche.update` (et non `opening.update` : ce n'est pas une ouverture traversante).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `niche.delete` | write | Rebouche une niche. |
| `niche.list` | read | Liste les niches avec leurs cotes, leur profondeur et l'épaisseur de mur restante. |
| `niche.place` | write | Creuse une niche dans une face de mur, sur une profondeur inférieure à son épaisseur. |
| `niche.restore` | write | Remet une niche telle qu'elle était (annulation). |
| `niche.update` | write | Modifie une niche (face, position, cotes, profondeur). |

### `niche.delete`

**write** : Rebouche une niche.

- En bref : entrée `{doc, niche_id}` ; le mur est rebouché ; sortie `{}` ; inverse : `niche.restore` au même rang
- Story : S03.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `niche_id` | texte | oui | Niche à reboucher. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `niche_not_found`.

Schéma : [`commands/niche.delete.schema.json`](commands/niche.delete.schema.json)

### `niche.list`

**read** : Liste les niches avec leurs cotes, leur profondeur et l'épaisseur de mur restante.

- En bref : entrée `{doc, level_id?, wall_id?}` ; sortie `{niches: [{niche_id, host_wall_id, level_id, side, offset, width, height, sill, depth, remaining, outline}]}` ; `remaining` = épaisseur de mur restant au fond, `outline` = contour en plan du creux
- Story : S03.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement les niches de ce niveau. |
| `wall_id` | texte ou `null` | non | Seulement les niches de ce mur. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `niches` | tableau de ListedNiche | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/niche.list.schema.json`](commands/niche.list.schema.json)

### `niche.place`

**write** : Creuse une niche dans une face de mur, sur une profondeur inférieure à son épaisseur.

- En bref : entrée `{doc, wall_id, side, offset, width, height, sill, depth, niche_id?}` ; sortie `{niche_id}` ; inverse : `niche.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `opening_out_of_wall` (hors des extrémités ou au-dessus du mur), `opening_overlap`, `niche_too_deep` (profondeur ≥ épaisseur du mur), `invalid_input` (cotes ≤ 0)
- Story : S03.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre | oui | Profondeur en mm depuis la face, inférieure à l'épaisseur du mur. |
| `doc` | texte | oui | Document visé. |
| `height` | nombre | oui | Hauteur en mm. |
| `niche_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `offset` | nombre | oui | Distance en mm entre le départ du mur et le bord de la niche. |
| `side` | `left`, `right` | oui | Face creusée, dans le sens du tracé : `left` ou `right`. |
| `sill` | nombre (min 0.0) | oui | Hauteur du fond de niche en mm depuis le plancher fini. |
| `wall_id` | texte | oui | Mur hôte. |
| `width` | nombre | oui | Largeur en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `niche_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `niche_too_deep`, `opening_out_of_wall`, `opening_overlap`, `wall_not_found`.

Schéma : [`commands/niche.place.schema.json`](commands/niche.place.schema.json)

### `niche.restore`

**write** : Remet une niche telle qu'elle était (annulation).

- En bref : entrée `{doc, wall_id, index?, niche}` (niche complète) ; remplace la niche de même identifiant, ou la remet au rang `index` ; sert d'annulation ; sortie `{}`
- Story : S03.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non | Rang parmi les niches du mur ; par défaut à la fin. |
| `niche` | Niche | oui | Niche complète : remplace celle de même identifiant, ou est remise au rang donné. |
| `wall_id` | texte | oui | Mur hôte. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `niche_too_deep`, `opening_out_of_wall`, `opening_overlap`, `wall_not_found`.

Schéma : [`commands/niche.restore.schema.json`](commands/niche.restore.schema.json)

### `niche.update`

**write** : Modifie une niche (face, position, cotes, profondeur).

- En bref : entrée `{doc, niche_id, side?, offset?, width?, height?, sill?, depth?}` ; mêmes contrôles que `niche.place` ; sortie `{niche_id}` ; inverse : `niche.restore` (niche précédente)
- Story : S03.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non |  |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` | non |  |
| `niche_id` | texte | oui | Niche à modifier. |
| `offset` | nombre ou `null` | non |  |
| `side` | `left`, `right` ou `null` | non |  |
| `sill` | nombre ou `null` (min 0.0) | non |  |
| `width` | nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `niche_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `niche_not_found`, `niche_too_deep`, `opening_out_of_wall`, `opening_overlap`.

Schéma : [`commands/niche.update.schema.json`](commands/niche.update.schema.json)

## Objets (`object.*`)

Accès à un objet quelconque du projet par son identifiant, quelle que soit sa catégorie ;
manipulation des objets de bibliothèque posés (S14.4).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `object.delete` | write | Supprime des objets de la bibliothèque posés. |
| `object.get` | read | Donne toutes les propriétés d'un objet du projet, et ses valeurs calculées. |
| `object.move` | write | Déplace des objets de la bibliothèque ; un objet mural se ré-adosse au mur le plus proche. |
| `object.replace_all` | write | Remplace partout un modèle (article de la bibliothèque ou modèle d'ouverture) par un autre de la même catégorie, en gardant position, orientation, hôte et niveau ; portée possible : niveau, pièce ou sélection. |
| `object.resize` | write | Change la taille d'un objet de la bibliothèque (largeur, profondeur, hauteur). |
| `object.restore` | write | Remet des objets de la bibliothèque dans un état antérieur (annulation). |
| `object.rotate` | write | Tourne des objets de la bibliothèque sur eux-mêmes ou autour d'un point. |
| `object.set_layer` | write | Range des objets dans un calque. |
| `object.update` | write | Modifie la position, l'orientation, la hauteur ou la taille d'un objet de la bibliothèque. |

### `object.delete`

**write** : Supprime des objets de la bibliothèque posés.

- En bref : entrée `{doc, object_ids}` ; supprime des objets de bibliothèque ; sortie `{count}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `layer_locked`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `object_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'objets changés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/object.delete.schema.json`](commands/object.delete.schema.json)

### `object.get`

**read** : Donne toutes les propriétés d'un objet du projet, et ses valeurs calculées.

- En bref : entrée `{doc, object_id}` ; sortie `{units: "mm", object: {id, short_id, category, level_id, bbox, properties, computed}}` ; `properties` = toutes les propriétés enregistrées (une baie ou un doublage porte en plus `wall_id`) ; `computed` = valeurs calculées (longueur d'un mur, surface d'une pièce, marches d'un escalier…)
- Erreurs : `doc_not_found`, `object_not_found`
- Story : S02.4 ; `layer_category` et `layer_id` ajoutés par S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `object_id` | texte | oui | Élément du bâtiment, repère de désordre, cote ou repère d'altitude posés en plan. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `object` | FullObject | oui |  |
| `units` | texte | oui | Unité des longueurs : `mm`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/object.get.schema.json`](commands/object.get.schema.json)

### `object.move`

**write** : Déplace des objets de la bibliothèque ; un objet mural se ré-adosse au mur le plus proche.

- En bref : entrée `{doc, object_ids, dx, dy, dz?}` ; déplace des objets de bibliothèque (S14.4) de `[dx, dy]` en plan et de `dz` en hauteur (mm) ; un objet mural se réaccroche à la face la plus proche de sa nouvelle position (règle de `library.place`) ; sortie `{count}` ; refusé si le calque d'un objet est verrouillé ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `layer_locked`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `dx` | nombre | oui | Déplacement en plan, en mm. |
| `dy` | nombre | oui |  |
| `dz` | nombre ou `null` | non | Déplacement vertical en mm (hauteur au-dessus du sol, jamais négative). |
| `object_ids` | tableau de texte | oui | Objets de bibliothèque à déplacer (sur un ou plusieurs niveaux). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'objets changés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/object.move.schema.json`](commands/object.move.schema.json)

### `object.replace_all`

**write** : Remplace partout un modèle (article de la bibliothèque ou modèle d'ouverture) par un autre de la même catégorie, en gardant position, orientation, hôte et niveau ; portée possible : niveau, pièce ou sélection.

- En bref : entrée `{doc, source_model_id, target_model_id, scope?}` ; modèle = id d'article de la bibliothèque ou `opening:<kind>:<largeur>x<hauteur>` pour une porte ou une fenêtre ; portée par niveau, pièce ou liste d'objets ; position, sens, hôte et niveau gardés ; une occurrence qui ne tient pas dans son mur est laissée et listée `does_not_fit` ; annulation en une étape
- Erreurs : `doc_not_found`, `category_mismatch`, `item_not_found`, `level_not_found`, `room_not_found`
- Story : S14.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `scope` | Scope ou `null` | non | Portée ; absente : tout le projet. |
| `source_model_id` | texte | oui | Modèle remplacé : article de la bibliothèque, ou `opening:<sorte>:<largeur>x<hauteur>`. |
| `target_model_id` | texte | oui | Modèle mis à la place, de la même catégorie. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `replaced` | entier (min 0) | oui | Occurrences remplacées. |
| `skipped` | tableau de Skipped | oui |  |

Erreurs : `category_mismatch`, `command_not_found`, `doc_not_found`, `invalid_input`, `item_not_found`, `level_not_found`, `room_not_found`.

Schéma : [`commands/object.replace_all.schema.json`](commands/object.replace_all.schema.json)

### `object.resize`

**write** : Change la taille d'un objet de la bibliothèque (largeur, profondeur, hauteur).

- En bref : entrée `{doc, object_id, size_mm: [largeur, profondeur, hauteur]}` ; un objet accroché garde son dos contre le mur ; sortie `{object_id}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `object_not_resizable` (objet du catalogue à taille fixe : véhicules), `layer_locked`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `object_id` | texte | oui |  |
| `size_mm` | tableau de nombre | oui | Nouvelle taille en mm : largeur, profondeur, hauteur. Un objet adossé garde son dos contre le mur. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `object_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `object_not_resizable`.

Schéma : [`commands/object.resize.schema.json`](commands/object.resize.schema.json)

### `object.restore`

**write** : Remet des objets de la bibliothèque dans un état antérieur (annulation).

- En bref : entrée `{doc, objects, remove}` ; retire les objets `remove` puis remet `objects` (niveau, rang, objet) tels quels ; annulation commune des commandes d'objets et du suivi des murs
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `objects` | tableau de Located | non | Objets remis (remplacés s'ils existent, recréés sinon) à leur rang. |
| `remove` | tableau de texte | non | Objets retirés. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'objets changés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/object.restore.schema.json`](commands/object.restore.schema.json)

### `object.rotate`

**write** : Tourne des objets de la bibliothèque sur eux-mêmes ou autour d'un point.

- En bref : entrée `{doc, object_ids, angle_deg, center?}` ; tourne des objets de bibliothèque de `angle_deg` (sens trigonométrique) autour de `center`, ou chacun autour de son centre ; un objet accroché à un mur s'en détache ; sortie `{count}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `layer_locked`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre | oui | Angle en degrés, sens trigonométrique. |
| `center` | tableau de nombre ou `null` | non | Centre de rotation en mm ; par défaut chaque objet tourne sur lui-même. Un objet accroché qui tourne se décroche du mur. |
| `doc` | texte | oui |  |
| `object_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'objets changés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/object.rotate.schema.json`](commands/object.rotate.schema.json)

### `object.set_layer`

**write** : Range des objets dans un calque.

- En bref : entrée `{doc, object_ids, layer_id}` ; range les objets dans le calque (le calque par défaut de leur catégorie les y remet) ; sortie `{count}` ; refusé si le calque de départ ou d'arrivée est verrouillé
- Erreurs : `doc_not_found`, `layer_not_found`, `object_not_found`, `layer_locked`
- Story : S01.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `layer_id` | texte | oui |  |
| `object_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `layer_locked`, `layer_not_found`, `object_not_found`.

Schéma : [`commands/object.set_layer.schema.json`](commands/object.set_layer.schema.json)

### `object.update`

**write** : Modifie la position, l'orientation, la hauteur ou la taille d'un objet de la bibliothèque.

- En bref : entrée `{doc, object_id, point?, rotation_deg?, elevation?, width?, depth?, height?}` ; commande de l'inspecteur pour les objets de bibliothèque ; sortie `{object_id}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `object_not_found`, `object_not_resizable`, `layer_locked`
- Story : S14.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non | Profondeur en mm. |
| `doc` | texte | oui |  |
| `elevation` | nombre ou `null` (min 0.0) | non | Hauteur du dessous de l'objet au-dessus du sol, en mm. |
| `height` | nombre ou `null` | non | Hauteur en mm. |
| `object_id` | texte | oui |  |
| `point` | tableau de nombre ou `null` | non | Centre de l'emprise en mm (un objet mural se ré-adosse au mur le plus proche). |
| `rotation_deg` | nombre ou `null` | non | Orientation en degrés ; un objet accroché qui tourne se décroche du mur. |
| `width` | nombre ou `null` | non | Largeur en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `object_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `object_not_resizable`.

Schéma : [`commands/object.update.schema.json`](commands/object.update.schema.json)

## Ouvertures (`opening.*`)

Ouvertures percées dans les murs : portes (`door.place`, S03.4), fenêtres (`window.place`,
S03.5) et ouvertures libres (`opening.free.place`, S03.6), qui partagent le même objet. Un type
reste dans sa famille : une porte ne devient pas une fenêtre, ni une ouverture libre une porte
(`invalid_input` sur `/kind`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `opening.delete` | write | Retire une ouverture ; le mur se referme. |
| `opening.free.place` | write | Perce une ouverture libre sans menuiserie (rectangulaire ou cintrée), avec son linteau éventuel. |
| `opening.handles` | read | Donne les poignées d'une ouverture sélectionnée : glissement, largeur, sens et main. |
| `opening.list` | read | Liste les ouvertures avec leurs cotes, leur passage libre et le logement d'un galandage. |
| `opening.restore` | write | Remet une ouverture telle qu'elle était (annulation). |
| `opening.set_air_transfer` | write | Enregistre le passage de transit d'air de portes intérieures : détalonnage en mm ou grille de transfert. |
| `opening.set_thermal` | write | Enregistre le coefficient Uw et le facteur solaire Sw de fenêtres ou de portes-fenêtres. |
| `opening.update` | write | Modifie une ouverture (position, cotes, type) ou inverse ses paumelles ou son côté d'ouverture. |

### `opening.delete`

**write** : Retire une ouverture ; le mur se referme.

- En bref : entrée `{doc, opening_id}` ; le mur se referme ; sortie `{}` ; inverse : `opening.restore` au même rang
- Story : S03.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `opening_id` | texte | oui | Ouverture à retirer. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`.

Schéma : [`commands/opening.delete.schema.json`](commands/opening.delete.schema.json)

### `opening.free.place`

**write** : Perce une ouverture libre sans menuiserie (rectangulaire ou cintrée), avec son linteau éventuel.

- En bref : ouverture sans menuiserie (passage, baie de mur porteur, trémie murale), percée sur toute l'épaisseur ; entrée `{doc, wall_id, offset, width, height, sill?, shape?: "rect" | "arch", arch_rise?, lintel?: {height, bearing}, opening_id?}` (défauts : allège 0, rectangulaire ; `arch` sans `arch_rise` = plein cintre, flèche = demi-largeur) ; `height` va jusqu'au sommet (clé de l'arc) ; le linteau, de largeur `width + 2 × bearing`, est dessiné en coupe (partie coupée en béton) et en élévation (traits cachés) ; sortie `{opening_id, area_m2}` (surface de baie, segment d'arc compris, déduite des métrés de mur selon la règle) ; inverse : `opening.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `opening_out_of_wall` (hors des extrémités du mur, ou sommet plus linteau au-dessus du mur), `opening_overlap` (sur une autre ouverture ou une niche du mur), `invalid_input` (cotes ≤ 0, flèche nulle ou plus grande que la demi-largeur ou la hauteur, `arch_rise` sans `shape: "arch"`)
- Story : S03.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `arch_rise` | nombre ou `null` | non | Flèche du haut cintré en mm (défaut : demi-largeur, plein cintre). |
| `doc` | texte | oui | Document visé. |
| `height` | nombre | oui | Hauteur en mm jusqu'au sommet (clé d'un haut cintré). |
| `lintel` | Lintel ou `null` | non | Linteau dessiné en coupe et en élévation : `{height, bearing}` en mm. |
| `offset` | nombre | oui | Distance en mm entre le départ du mur et le bord du tableau. |
| `opening_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `shape` | `rect`, `arch` ou `null` | non | `rect` (défaut) ou `arch`. |
| `sill` | nombre ou `null` (min 0.0) | non | Allège en mm depuis le plancher fini (défaut 0). |
| `wall_id` | texte | oui | Mur hôte. |
| `width` | nombre | oui | Largeur en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_m2` | nombre | oui | Surface de la baie en m² (déduite des surfaces de mur). |
| `opening_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_out_of_wall`, `opening_overlap`, `wall_not_found`.

Schéma : [`commands/opening.free.place.schema.json`](commands/opening.free.place.schema.json)

### `opening.handles`

**read** : Donne les poignées d'une ouverture sélectionnée : glissement, largeur, sens et main.

- En bref : entrée `{doc, opening_id}` ; sortie `{handles: [{kind: "slide" | "toggle", role: "slide" | "width_start" | "width_end" | "swing" | "hinge", point, axis?, command: "opening.update", field, base?, value?, also?, step?, input}]}` ; contrat du moteur de poignées de S24.1 : un glissement envoie `base` + déplacement le long de `axis` dans `field` (et `also.base + also.factor × déplacement` dans `also.field`, pour la largeur côté départ dont le bord opposé ne bouge pas), une bascule envoie `value` ; sens (`swing`) pour toute menuiserie sauf châssis fixe, main (`hinge`) pour une menuiserie à un vantail ; lecture seule
- Erreurs : `doc_not_found`, `opening_not_found`
- Story : S24.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `opening_id` | texte | oui | Ouverture sélectionnée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `handles` | tableau de Handle | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`.

Schéma : [`commands/opening.handles.schema.json`](commands/opening.handles.schema.json)

### `opening.list`

**read** : Liste les ouvertures avec leurs cotes, leur passage libre et le logement d'un galandage.

- En bref : entrée `{doc, level_id?, wall_id?}` ; sortie `{openings: [{opening_id, host_wall_id, level_id, kind, offset, width, height, hinge_side, opens_to, frame, clear_width, leaf_width, pocket?, sill, head_height, visible_height, shutter?, setting?, window_outline?, arch?, lintel?, lintel_length?, area_m2}]}` ; `lintel_length` = largeur de baie plus les deux appuis, `area_m2` = surface de baie ; `width` et `height` = cotes de tableau, `clear_width` = passage libre, `leaf_width` = largeur d'un vantail (rayon du débattement), `pocket` = contour du logement d'un galandage, `head_height` = allège + hauteur (linteau), `visible_height` = hauteur moins un coffre intérieur, `window_outline` = menuiserie en plan à sa position dans le mur
- Story : S03.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement les ouvertures de ce niveau. |
| `wall_id` | texte ou `null` | non | Seulement les ouvertures de ce mur. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `openings` | tableau de ListedOpening | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/opening.list.schema.json`](commands/opening.list.schema.json)

### `opening.restore`

**write** : Remet une ouverture telle qu'elle était (annulation).

- En bref : entrée `{doc, wall_id, index?, opening}` (ouverture complète) ; remplace l'ouverture de même identifiant, ou la remet au rang `index` ; sert d'annulation à `opening.update` et `opening.delete` ; sortie `{}` ; inverse : `opening.restore` ou `opening.delete`
- Story : S03.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non | Rang parmi les ouvertures du mur ; par défaut à la fin. |
| `opening` | Opening | oui | Ouverture complète : remplace celle de même identifiant, ou est remise au rang donné. |
| `wall_id` | texte | oui | Mur hôte. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_out_of_wall`, `opening_overlap`, `opening_too_high`, `wall_not_found`, `wall_too_thin`.

Schéma : [`commands/opening.restore.schema.json`](commands/opening.restore.schema.json)

### `opening.set_air_transfer`

**write** : Enregistre le passage de transit d'air de portes intérieures : détalonnage en mm ou grille de transfert.

- En bref : entrée `{doc, opening_ids, undercut_mm?, grille?}` ; enregistre le passage de transit d'air de portes dans `ventilation.doors` : détalonnage en mm (200 au plus ; 0 ou `null` le retire) et grille de transfert ; une valeur absente reste ; sortie `{}` ; inverse : `ventilation.restore`
- Erreurs : `doc_not_found`, `opening_not_found`, `invalid_input` (liste vide, détalonnage négatif ou de plus de 200 mm, fenêtre ou ouverture libre)
- Story : S19.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `grille` | booléen ou `null` | non | Grille de transfert. |
| `opening_ids` | tableau de texte | oui | Portes visées. |
| `undercut_mm` | nombre ou `null` (min 0.0, max 200.0) | non | Détalonnage sous le vantail, en mm, 200 au plus ; 0 ou `null` le retire. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command opening.set_air_transfer '{"opening_ids":["01a24f84-4c00-7000-8000-000000000005"],"undercut_mm":15}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/opening.set_air_transfer.schema.json`](commands/opening.set_air_transfer.schema.json)

### `opening.set_thermal`

**write** : Enregistre le coefficient Uw et le facteur solaire Sw de fenêtres ou de portes-fenêtres.

- En bref : entrée `{doc, opening_ids, uw?, sw?}` ; enregistre Uw (W/(m²·K)) et Sw (0 à 1) des ouvertures et fenêtres de toit données, dans `thermal.openings` ; une valeur absente reste, `null` l'efface ; Sw d'une fenêtre avec volet ou store : valeur protection déployée ; sortie `{}` ; inverse : `thermal.restore`
- Erreurs : `doc_not_found`, `opening_not_found`, `invalid_input` (liste vide, Uw hors de 0,05 à 20, Sw hors de 0..1)
- Story : S19.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `opening_ids` | tableau de texte | oui | Fenêtres, portes-fenêtres, portes et fenêtres de toit ; une ouverture libre n'a pas de menuiserie. |
| `sw` | nombre ou `null` (min 0.0, max 1.0) | non | Sw, de 0 à 1 ; absent : gardé ; `null` : effacé. |
| `uw` | nombre ou `null` (min 0.05, max 20.0) | non | Uw en W/(m²·K), de 0,05 à 20 ; absent : gardé ; `null` : effacé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command opening.set_thermal '{"opening_ids":["01a24f84-4c00-7000-8000-000000000008"],"sw":0.4,"uw":1.3}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/opening.set_thermal.schema.json`](commands/opening.set_thermal.schema.json)

### `opening.update`

**write** : Modifie une ouverture (position, cotes, type) ou inverse ses paumelles ou son côté d'ouverture.

- En bref : entrée `{doc, opening_id, offset?, width?, height?, kind?, flip?: "hinge" | "side", hinge_side?, opens_to?, frame?, sill?, shutter?, remove_shutter?, setting?, shape?, arch_rise?, lintel?, remove_lintel?}` ; `flip` inverse les paumelles (`hinge`) ou le côté d'ouverture (`side`) après les autres changements ; `shutter`, `remove_shutter` et `setting` pour les fenêtres seulement ; `sill` pour les fenêtres et les ouvertures libres ; `shape`, `arch_rise`, `lintel` et `remove_lintel` pour les ouvertures libres seulement ; mêmes contrôles que `door.place` et `window.place` ; sortie `{opening_id}` ; inverse : `opening.restore` (ouverture précédente)
- Story : S03.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `arch_rise` | nombre ou `null` | non | Flèche du haut cintré en mm (ouvertures libres). |
| `doc` | texte | oui | Document visé. |
| `flip` | `hinge`, `side` ou `null` | non | Inverse le côté des paumelles (`hinge`) ou le côté d'ouverture (`side`). |
| `frame` | nombre ou `null` (min 0.0) | non |  |
| `height` | nombre ou `null` | non |  |
| `hinge_side` | `start`, `end` ou `null` | non |  |
| `kind` | `swing`, `double_swing`, `sliding_surface`, `pocket`, `single`, `double`, `tilt_turn`, `sliding`, `fixed`, `french_door`, `free` ou `null` | non |  |
| `lintel` | Lintel ou `null` | non | Linteau à poser ou à changer (ouvertures libres). |
| `offset` | nombre ou `null` | non |  |
| `opening_id` | texte | oui | Ouverture à modifier. |
| `opens_to` | `left`, `right` ou `null` | non |  |
| `remove_lintel` | booléen ou `null` | non | `true` : retire le linteau. |
| `remove_shutter` | booléen ou `null` | non | `true` : retire le volet roulant. |
| `setting` | `inner`, `outer`, `middle` ou `null` | non | Position de la menuiserie (fenêtres). |
| `shape` | `rect`, `arch` ou `null` | non | Forme d'une ouverture libre : `rect` ou `arch`. |
| `shutter` | Shutter ou `null` | non | Volet roulant à poser ou à changer (fenêtres). |
| `sill` | nombre ou `null` (min 0.0) | non | Allège en mm (fenêtres). |
| `width` | nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `opening_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`, `opening_out_of_wall`, `opening_overlap`, `opening_too_high`, `wall_too_thin`.

Schéma : [`commands/opening.update.schema.json`](commands/opening.update.schema.json)

## Cloisons (`partition.*`)

Une cloison est un mur de catégorie `partition` portant un type de cloison (plaques de plâtre sur
ossature métallique) : `wall.update`, `wall.delete`, `wall.set_type` et `wall.list` s'appliquent
aux cloisons. Elle s'arrête sur la face d'un mur qu'elle touche sans le couper (raccord en T).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `partition.create` | write | Trace des cloisons (type 72/48 par défaut) dont les extrémités s'accrochent aux faces des murs. |

### `partition.create`

**write** : Trace des cloisons (type 72/48 par défaut) dont les extrémités s'accrochent aux faces des murs.

- En bref : entrée de `wall.create` sans `thickness`, plus `partitiontype_id?` (défaut : « Cloison 72/48 », `0193d2a0-0000-7000-8000-000000000011`, 73 mm) et `snap?` (mm, défaut 50 ; 0 : pas d'accrochage) ; la première et la dernière extrémité d'une ligne ouverte se posent sur la face de mur la plus proche à moins de `snap`, en glissant le long de la cloison : l'accrochage ne change jamais sa direction ; dans l'alignement d'un mur, elle rejoint son extrémité, sur l'axe ; un mur parallèle n'accroche pas ; sortie `{wall_ids}` ; inverse : `wall.delete` des cloisons créées
- Erreurs : celles de `wall.create`, plus `walltype_not_found` (type absent du projet)
- Story : S03.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `alignment` | `center`, `left`, `right` ou `null` | non | `center` (défaut), `left` ou `right`, comme pour `wall.create`. |
| `closed` | booléen ou `null` | non | Relier aussi le dernier point au premier (au moins 3 points). |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` | non | Hauteur en mm ; par défaut la hauteur d'étage du niveau. |
| `level_id` | texte | oui | Niveau qui reçoit les cloisons. |
| `partitiontype_id` | texte ou `null` | non | Type de cloison (un type de mur du projet) ; par défaut la cloison 72/48. |
| `points` | tableau de tableau de nombre | oui | Points de la ligne tracée `[x, y]` en mm : N points donnent N−1 cloisons raccordées. |
| `snap` | nombre ou `null` (min 0.0) | non | Distance en mm sous laquelle une extrémité se pose sur la face d'un mur (défaut 50 ; 0 : pas d'accrochage). |
| `wall_ids` | tableau de texte ou `null` | non | Identifiants imposés, un par cloison créée (rejeu) ; par défaut de nouveaux. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `wall_ids` | tableau de texte | oui | Murs créés, dans l'ordre du tracé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `wall_too_short`, `walltype_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command partition.create '{"level_id":"01a24f84-4c00-7000-8000-000000000002","points":[[0,0],[3000,0]]}'
```

Sortie de la commande :

```json
{
  "wall_ids": [
    "01a24f84-4c00-7000-8000-000000000003"
  ]
}
```

Schéma : [`commands/partition.create.schema.json`](commands/partition.create.schema.json)

## Phases des objets (`phase.*`)

Phase de chaque objet dessiné (murs, cloisons, doublages, portes, fenêtres, planchers, trémies,
escaliers), rangée à part dans le projet : création `existing` ou `new`, démoli, provisoire. Un
objet sans phase rangée est neuf. Un objet créé reçoit la phase active du projet
(`project.set_info {active_phase}`) ; sa phase est gardée s'il est supprimé, pour qu'une annulation
le remette tel quel. Les pièces suivent leurs murs et n'ont pas de phase (`phase_not_applicable`).
Une vue enregistrée ou ouverte qui porte une phase (`phase.view`) ne dessine que ses objets : sans
le neuf en état des lieux et en démolition, sans les démolis ni les provisoires en projet. Ses
pièces sont recalculées selon les murs montrés (deux pièces séparées par un mur démoli n'en font
qu'une en projet). Démolition, projet et superposé habillent chaque objet selon son état (conservé,
démoli, neuf) avec le code graphique du projet : styles réglés par `phase.style`, sinon code du pack
pays (`data/graphics/<pays>.json`), sinon usage français (démoli en jaune tireté hachuré, neuf en
rouge sur aplat clair, conservé en noir). L'état des lieux se dessine sans code.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `phase.demolish` | write | Démolit les objets existants désignés ; un objet neuf désigné est supprimé. |
| `phase.list` | read | Donne la phase de chaque objet, la phase active, les démolitions partielles et les rebouchages. |
| `phase.replace` | write | Remet les phases des objets (annulation des commandes de phase). |
| `phase.restore` | write | Retire la démolition des objets désignés. |
| `phase.rollback` | write | Remet des niveaux et les phases des objets (annulation d'une démolition qui a supprimé des objets neufs). |
| `phase.set` | write | Fixe la phase de création (existant ou neuf) des objets désignés, et leur caractère provisoire. |
| `phase.style` | write | Règle la couleur, le trait et la hachure d'un état de phase (conservé, démoli, neuf). |
| `phase.view` | write | Choisit la phase montrée par une vue : état des lieux, démolition, projet ou superposé. |

### `phase.demolish`

**write** : Démolit les objets existants désignés ; un objet neuf désigné est supprimé.

- En bref : entrée `{doc, object_ids}` ; sortie `{demolished, deleted}` ; un objet existant est marqué démoli, un objet neuf est supprimé (un plancher lié au niveau ou à une pièce ne se supprime pas : `phase_not_applicable`) ; inverse : `phase.replace`, ou `phase.rollback` quand des objets ont été supprimés
- Story : S16.2
- Outil Démolir de l'application (`renovation-demolish`, S24.19) : n'envoie que les éléments existants de la sélection ; un élément neuf visé seul est refusé sans appel, pour ne pas le supprimer par mégarde ; touche X, curseur hachuré à côté du pointeur

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `object_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `deleted` | entier (min 0) | oui | Objets neufs supprimés (REQ-04). |
| `demolished` | entier (min 0) | oui | Objets existants marqués démolis. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `phase_not_applicable`.

Schéma : [`commands/phase.demolish.schema.json`](commands/phase.demolish.schema.json)

### `phase.list`

**read** : Donne la phase de chaque objet, la phase active, les démolitions partielles et les rebouchages.

- En bref : entrée `{doc}` ; sortie `{active_phase, objects: [{object_id, kind, level_id, created, demolished?, temporary?}], works: [{kind: "partial_demolition"|"infill", opening_id, wall_id, volume_mm3}], styles: {kept, demolished, new: {color, line, hatch, source: "pack"|"project"}}}`
- `styles` : code graphique des vues de phase, complet (S16.1).
- `works` : ouverture neuve dans un mur existant conservé, volume de mur démoli (largeur × hauteur de tableau × épaisseur) ; ouverture existante démolie dans un mur conservé, rebouchage neuf du même volume. Données des métrés (S16.3).
- Story : S16.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `active_phase` | `existing`, `new` | oui | Phase donnée aux objets créés. |
| `objects` | tableau de ListedPhase | oui | Phase de chaque objet. |
| `styles` | objet | oui | Code graphique des vues de phase (S16.1/REQ-06, REQ-07, REQ-10), par état. |
| `works` | tableau de Work | oui | Démolitions partielles et rebouchages. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/phase.list.schema.json`](commands/phase.list.schema.json)

### `phase.replace`

**write** : Remet les phases des objets (annulation des commandes de phase).

- En bref : entrée `{doc, phases}` ; remet les phases des objets (annulation)
- Story : S16.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `phases` | objet | oui | Phases des objets à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/phase.replace.schema.json`](commands/phase.replace.schema.json)

### `phase.restore`

**write** : Retire la démolition des objets désignés.

- En bref : entrée `{doc, object_ids}` ; sortie `{count}` (objets qui n'étaient plus démolis) ; inverse : `phase.replace`
- Story : S16.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `object_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'objets changés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `phase_not_applicable`.

Schéma : [`commands/phase.restore.schema.json`](commands/phase.restore.schema.json)

### `phase.rollback`

**write** : Remet des niveaux et les phases des objets (annulation d'une démolition qui a supprimé des objets neufs).

- En bref : entrée `{doc, levels, phases}` ; remet des niveaux entiers et les phases (annulation d'une démolition qui a supprimé des objets neufs)
- Story : S16.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `levels` | tableau de Level | oui | Niveaux à remettre tels quels (par identifiant). |
| `phases` | objet | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/phase.rollback.schema.json`](commands/phase.rollback.schema.json)

### `phase.set`

**write** : Fixe la phase de création (existant ou neuf) des objets désignés, et leur caractère provisoire.

- En bref : entrée `{doc, object_ids, created: "existing"|"new", temporary?}` ; sortie `{count}` (objets changés) ; un objet passé en neuf n'est plus démoli ; inverse : `phase.replace`
- Erreurs : `doc_not_found`, `object_not_found`, `phase_not_applicable`
- Story : S16.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | `existing`, `new` | oui | Phase de création : `existing` ou `new`. |
| `doc` | texte | oui | Document visé. |
| `object_ids` | tableau de texte | oui |  |
| `temporary` | booléen ou `null` | non | Provisoire (étaiement, protection) ; absent : inchangé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'objets changés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `phase_not_applicable`.

Schéma : [`commands/phase.set.schema.json`](commands/phase.set.schema.json)

### `phase.style`

**write** : Règle la couleur, le trait et la hachure d'un état de phase (conservé, démoli, neuf).

- En bref : entrée `{doc, state: "kept"|"demolished"|"new", color?, line?, hatch?}` ; `color` = `#RRGGBB`, `line` = `solid`, `dashed`, `dotted`, `hatch` = `none` (hachures des matériaux), `solid` (aplat clair), `diagonal`, `cross` ; un champ absent est inchangé, `null` rend la valeur du pays ; sortie `{}` ; inverse : `phase.style` avec les trois valeurs d'avant
- Erreurs : `doc_not_found`, `invalid_input` (couleur hors format, `/color`)
- Story : S16.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `color` | texte ou `null` | non | Couleur `#RRGGBB` ; `null` : celle du code graphique du pays ; absente : inchangée. |
| `doc` | texte | oui | Document visé. |
| `hatch` | `none`, `solid`, `diagonal`, `cross` ou `null` | non | Hachure : `none`, `solid`, `diagonal` ou `cross` ; `null` : celle du pays ; absente : inchangée. |
| `line` | `solid`, `dashed`, `dotted` ou `null` | non | Trait : `solid`, `dashed` ou `dotted` ; `null` : celui du pays ; absent : inchangé. |
| `state` | `kept`, `demolished`, `new` | oui | État : `kept` (existant conservé), `demolished` ou `new`. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/phase.style.schema.json`](commands/phase.style.schema.json)

### `phase.view`

**write** : Choisit la phase montrée par une vue : état des lieux, démolition, projet ou superposé.

- En bref : entrée `{doc, view_id, phase: "existing"|"demolition"|"project"|"overlay"|null}` ; `view_id` = vue plan du document (`plan`) ou identifiant d'une vue enregistrée (phase rangée dans le projet) ; `null` : tous les objets, sans code ; sortie `{view_id}` ; inverse : `phase.view` avec la phase d'avant
- Erreurs : `doc_not_found`, `view_not_found`
- Story : S16.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | `existing`, `demolition`, `project` ou `overlay` ; `null` : tous les objets, sans code de phase. |
| `view_id` | texte | oui | Vue plan du document (`plan`) ou identifiant d'une vue enregistrée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/phase.view.schema.json`](commands/phase.view.schema.json)

## Surfaces d'urbanisme (`planning_area.*`)

Surface de plancher et emprise au sol des formulaires de déclaration préalable et de permis,
calculées à la lecture. Existant = état des lieux (démolis compris, sans le neuf) ; total = état
projeté ; créé et supprimé = parties gagnées et perdues entre les deux, niveau par niveau.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `planning_area.report` | read | Donne la surface de plancher et l'emprise au sol existantes, créées, supprimées et totales, avec le motif de chaque déduction, pour les formulaires de déclaration préalable et de permis. |

### `planning_area.report`

**read** : Donne la surface de plancher et l'emprise au sol existantes, créées, supprimées et totales, avec le motif de chaque déduction, pour les formulaires de déclaration préalable et de permis.

- En bref : entrée `{doc}` ; sortie `{rule_ids, floor_area?: {existing, created, removed, total}, footprint?: {existing, created, removed, total}, deductions: [{reason_key, category?, area_mm2, level_id, state: "existing"|"projected"}], by_use?: [{usage?, floor_area_mm2}], warnings: [{code, rule_id?}]}` (mm²)
- Surface de plancher (règle `<pays>.surface.floor_area`) : au nu intérieur des façades, cloisons et murs intérieurs compris ; une façade est un mur qui touche le bord de l'emprise du niveau, baies bouchées. Déductions si la règle les liste : trémies d'escalier (`stair_and_lift_voids`, `reason.stair_voids`), hauteur sous le seuil, seuil compris selon `threshold_inclusive` (`low_height`, `reason.height_below_min`), garages (`parking`, `reason.parking`) ; une trémie de vide n'a pas de plancher (`reason.slab_opening`).
- Emprise au sol (règle `<pays>.surface.footprint`) : union, sur les niveaux, des murs et des pièces fermées (projection verticale) ; débords et saillies pas encore modélisés.
- `by_use` : surface de plancher après travaux par usage des pièces, quand au moins un usage est renseigné ; murs intérieurs et pièces sans usage : sans `usage`.
- `warnings` : `rule_unverified` et `rule_missing_for_country` (avec l'identifiant de la règle) ; sans règle, la surface correspondante est absente.
- Story : S05.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `by_use` | tableau de ByUse | oui | Ventilation de la surface de plancher après travaux, quand des usages sont renseignés. |
| `deductions` | tableau de Deduction | oui |  |
| `floor_area` | Breakdown ou `null` | non | Absente sans règle de surface de plancher pour le pays. |
| `footprint` | Breakdown ou `null` | non | Absente sans règle d'emprise au sol pour le pays. |
| `rule_ids` | tableau de texte | oui | Règles appliquées (surface de plancher, emprise au sol). |
| `warnings` | tableau de ReportWarning | oui | `rule_unverified` (avec `rule_id`), `rule_missing_for_country`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/planning_area.report.schema.json`](commands/planning_area.report.schema.json)

## Plomberie (`plumb.*`)

Appareils sanitaires et points d'eau (S09.1). Un appareil sanitaire est un objet de la
bibliothèque (S14.4) dont l'article appartient à un type du catalogue `data/plumbing/fixtures.json` :
`washbasin` (lavabo), `basin` (vasque à poser), `shower` (douche), `shower_tray` (receveur),
`bathtub` (baignoire), `wc` (WC posé), `wall_hung_wc` (WC suspendu), `bidet`, `sink` (évier),
`washing_machine` (lave-linge), `dishwasher` (lave-vaisselle), `water_heater` (ballon d'eau
chaude), `outdoor_tap` (robinet extérieur) ; libellés `plumb-fixture-kind-<type>`. Le type donne
l'article posé par défaut (ses dimensions sont les dimensions par défaut), d'autres articles du
même type (douche 80, 120…), l'adossement au mur et les points de raccordement. Un article d'un
type sanitaire posé par `library.place` est aussi un appareil : `plumb.fixture.list` le liste.
Les appareils se manipulent aussi avec les commandes `object.*`.

Adossement : comme un objet mural de la bibliothèque, un appareil posé à moins de 200 mm d'une
face de mur (mesurés depuis son dos), ou sur le mur imposé par `wall_id`, s'adosse à la face,
devant vers la pièce, et suit le mur quand il bouge.

Raccordements (`cold` eau froide, `hot` eau chaude, `waste` évacuation) : calculés à la lecture
d'après la position, l'orientation et la taille de l'appareil ; position en plan (mm du niveau)
et hauteur au-dessus du sol fini. Valeurs courantes de pose, sans portée réglementaire. Le plan
les marque d'un cercle (eau froide), d'un cercle barré (eau chaude) ou d'un carré (évacuation).

Pièce : celle qui contient le centre de l'appareil. Chevauchement : un appareil dont l'emprise
entre de plus de 1 mm dans un mur est posé quand même, avec l'avertissement
`fixture_overlaps_wall` (un par mur).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `plumb.bom` | read | Nomenclature plomberie : longueurs de tube par réseau, matériau et diamètre, raccords et appareils sanitaires, pour le chiffrage. |
| `plumb.check` | read | Contrôle les évacuations : pentes hors de la plage du référentiel, contre-pentes, diamètres trop petits. |
| `plumb.fixture.delete` | write | Supprime un appareil sanitaire. |
| `plumb.fixture.list` | read | Liste les appareils sanitaires avec leur type, leur pièce et leurs raccordements. |
| `plumb.fixture.place` | write | Pose un appareil sanitaire avec ses points de raccordement ; près d'un mur, il s'y adosse. |
| `plumb.fixture.update` | write | Modifie un appareil sanitaire : type, position, orientation, dimensions, mur d'adossement. |
| `plumb.pipe.create` | write | Trace un tronçon de réseau (eau froide, eau chaude, évacuation) ; ses extrémités se raccordent aux appareils et aux tronçons proches, et une évacuation reçoit le diamètre minimal de ses appareils. |
| `plumb.pipe.delete` | write | Supprime un tronçon de réseau. |
| `plumb.pipe.list` | read | Liste les tronçons de réseau avec leurs raccordements, leurs pentes et leurs traversées de murs et de planchers. |
| `plumb.pipe.restore` | write | Rétablit les tronçons de réseau d'un niveau (annulation). |
| `plumb.pipe.update` | write | Modifie un tronçon de réseau : tracé, diamètre, matériau. |

### `plumb.bom`

**read** : Nomenclature plomberie : longueurs de tube par réseau, matériau et diamètre, raccords et appareils sanitaires, pour le chiffrage.

- En bref : entrée `{doc, group_by?: "room"|"project", waste_pct?}` (défaut `project`, 10 %) ; lecture seule ; sortie `{pipes: [{network, material?, dn?, length_mm, group?}], fittings: [{network, kind: "elbow"|"tee"|"reducer", dn?, dn_small?, qty, group?}], fixtures: [{type, qty, group?, fixture_ids}], waste_pct}` ; longueurs développées en 3D majorées de `waste_pct`, arrondies au mm ; par pièce, chaque segment compte dans la pièce de son milieu ; coude = changement de direction de plus de 10° (sommet d'un tronçon ou deux tronçons bout à bout), té = bout sur le milieu d'un autre tronçon ou trois bouts au même point, réduction = deux tronçons bout à bout de diamètres différents ; le raccord à un appareil ne compte pas
- Erreurs : `doc_not_found`, `invalid_input` (`waste_pct` hors de 0 à 100)
- Story : S09.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `group_by` | `room`, `project` | non | `room` ou `project` (défaut). |
| `waste_pct` | nombre ou `null` (min 0.0, max 100.0) | non | Coefficient de chute des tubes, en % (défaut 10). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `fittings` | tableau de BomFitting | oui |  |
| `fixtures` | tableau de BomFixture | oui |  |
| `pipes` | tableau de BomPipe | oui |  |
| `waste_pct` | nombre | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command plumb.bom '{}'
```

Sortie de la commande :

```json
{
  "fittings": [],
  "fixtures": [],
  "pipes": [],
  "waste_pct": 10.0
}
```

Schéma : [`commands/plumb.bom.schema.json`](commands/plumb.bom.schema.json)

### `plumb.check`

**read** : Contrôle les évacuations : pentes hors de la plage du référentiel, contre-pentes, diamètres trop petits.

- En bref : entrée `{doc, level_id?}` ; sortie `{issues: [{pipe_id, level_id, segment?, kind: "slope_low"|"slope_high"|"counter_slope"|"diameter_small", severity: "warning"|"error", value, expected?, rule_id?}], warnings?}` ; contre-pente toujours en erreur ; une chute (plus raide que 45°) qui part du milieu d'un tronçon en reçoit l'eau ; si l'eau d'un appareil relié à son pied n'atteint aucune sortie sans remonter, et que son haut en a une, c'est une montée, donc une contre-pente ; tant qu'aucune sortie n'est dessinée, elle descend ; une sortie est un bout libre : une branche en pente vers le haut de la chute n'en est pas une, un tuyau bas à plat en est une, et la montée n'est alors plus signalée ; une montée suivie d'une sortie qui remonte en pente douce n'est pas signalée non plus, car rien ne la distingue d'une branche en attente (#516) ; diamètre comparé au minimum de l'appareil le plus exigeant en amont ; sans règle pour le pays, le contrôle correspondant est sauté (avertissement `rule_missing_for_country`) ; une règle de pente sans maximum ne produit pas de `slope_high` ; une règle de diamètre sans minimum par appareil (`sizing: to_verify`) ne produit pas de `diameter_small` et ajoute l'avertissement `diameter_to_verify` (aussi en sortie de `plumb.pipe.create` et `plumb.pipe.update`, qui ne proposent alors pas de diamètre)
- Story : S09.2, S18.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `issues` | tableau de Issue | oui |  |
| `warnings` | tableau de RuleWarning | oui | Règles non vérifiées utilisées, ou absentes pour le pays du projet (`rule_missing_for_country` : le contrôle correspondant n'est pas fait). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/plumb.check.schema.json`](commands/plumb.check.schema.json)

### `plumb.fixture.delete`

**write** : Supprime un appareil sanitaire.

- En bref : entrée `{doc, fixture_id}` ; sortie `{}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `fixture_not_found`
- Story : S09.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `fixture_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `fixture_not_found`, `invalid_input`.

Schéma : [`commands/plumb.fixture.delete.schema.json`](commands/plumb.fixture.delete.schema.json)

### `plumb.fixture.list`

**read** : Liste les appareils sanitaires avec leur type, leur pièce et leurs raccordements.

- En bref : entrée `{doc, level_id?, room_id?}` ; sortie `{fixtures: [{fixture_id, level_id, kind, item_id, room_id?, point, rotation_deg, size, elevation, wall_id?, connections, warnings?}]}` ; par niveau, dans l'ordre de pose
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S09.1

Réseaux d'eau et d'évacuation (S09.2). Un tronçon est une polyligne en 3D d'un réseau (`cold`
eau froide, `hot` eau chaude, `waste` évacuation) posée sur un niveau : points `[x, y, z]` en mm,
`z` altitude de l'axe au-dessus du dessus du plancher du niveau (négative en dessous), diamètre
extérieur et matériau facultatifs. Format v39 (`Level.pipes`).

Raccordement : à la création ou à la mise à jour, une extrémité à moins de 50 mm (en plan) d'un
point de raccordement d'appareil du même réseau y est portée, son altitude gardée ; sinon, une
extrémité à moins de 50 mm (en 3D) d'un autre tronçon du même réseau est portée sur lui. Les
raccordements, le sens d'écoulement, les pentes et les traversées sont recalculés à la lecture : un
tronçon ne suit pas un appareil déplacé.

Sens d'écoulement d'une évacuation : déduit du graphe, jamais de l'ordre de saisie. Un tronçon
raccordé à un appareil s'en éloigne ; un tronçon qui part du bout aval d'un tronçon orienté le
prolonge ; un tronçon qui aboutit ailleurs sur un tronçon orienté s'y déverse. Sans appareil en
amont, l'eau va de l'extrémité la plus haute vers la plus basse. Pente d'un segment : dénivelé sur
longueur en plan, en %, positive quand il descend ; `null` pour une descente plus raide que 45°
(chute).

Référentiel (INV-7) : `<pays>.plumbing.waste_diameter` (diamètre extérieur minimal par type
d'appareil) et `<pays>.plumbing.waste_slope` (`min_slope`, `max_slope` en %). Pack FR : valeurs
usuelles publiques de la NF DTU 60.11, non vérifiées (avertissement `rule_unverified`).

Traversées (pour les métrés) : un mur est traversé quand un segment entre dans son emprise entre
le sol et le haut du mur ; un plancher quand un segment passe le milieu de son épaisseur (plancher
du niveau, ou du niveau au-dessus).

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `level_id` | texte ou `null` | non |  |
| `room_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `fixtures` | tableau de ListedFixture | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/plumb.fixture.list.schema.json`](commands/plumb.fixture.list.schema.json)

### `plumb.fixture.place`

**write** : Pose un appareil sanitaire avec ses points de raccordement ; près d'un mur, il s'y adosse.

- En bref : entrée `{doc, level_id, kind, point: [x, y], rotation_deg?, width?, depth?, height?, wall_id?, fixture_id?}` ; dimensions en mm, par défaut celles du type ; sortie `{fixture_id, item_id, point, rotation_deg, size, room_id?, wall_id?, connections: [{kind, point, height}], warnings}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `wall_not_found`, `invalid_input` (type inconnu, dimension nulle)
- Story : S09.1
- Interface (S24.9) : un outil `point` par type de `data/plumbing/fixtures.json` (`sink`, `wc`, `shower`, puis `plumb-<type>`) ; l'aperçu montre l'emprise de l'appareil, R la tourne de 90° (`rotation_deg`) ; un clic près d'un mur passe ce `wall_id`, dos au mur

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non | Profondeur en mm. |
| `doc` | texte | oui |  |
| `fixture_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation). |
| `height` | nombre ou `null` | non | Hauteur en mm. |
| `kind` | `bidet`, `washbasin`, `basin`, `shower`, `shower_tray`, `bathtub`, `wc`, `wall_hung_wc`, `sink`, `washing_machine`, `dishwasher`, `water_heater`, `outdoor_tap` | oui |  |
| `level_id` | texte | oui |  |
| `point` | tableau de nombre | oui | Centre de l'emprise en mm ; un appareil près d'un mur s'y adosse (REQ-04). |
| `rotation_deg` | nombre ou `null` | non | Orientation en degrés (0 : le devant regarde vers +y) ; un appareil adossé regarde vers la pièce. |
| `wall_id` | texte ou `null` | non | Mur auquel adosser l'appareil, quelle que soit la distance. |
| `width` | nombre ou `null` | non | Largeur en mm ; par défaut celle du type. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `connections` | tableau de Connection | oui |  |
| `fixture_id` | texte | oui |  |
| `item_id` | texte | oui | Article de la bibliothèque posé. |
| `point` | tableau de nombre | oui |  |
| `room_id` | texte ou `null` | non |  |
| `rotation_deg` | nombre | oui |  |
| `size` | tableau de nombre | oui |  |
| `wall_id` | texte ou `null` | non |  |
| `warnings` | tableau de Warning | oui | `fixture_overlaps_wall` pour chaque mur chevauché : l'appareil est posé quand même. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `wall_not_found`.

Schéma : [`commands/plumb.fixture.place.schema.json`](commands/plumb.fixture.place.schema.json)

### `plumb.fixture.update`

**write** : Modifie un appareil sanitaire : type, position, orientation, dimensions, mur d'adossement.

- En bref : entrée `{doc, fixture_id, kind?, point?, rotation_deg?, width?, depth?, height?, wall_id?}` ; un nouveau type prend l'article et les dimensions par défaut de ce type, sauf dimensions données ; un nouveau point ou mur réadosse l'appareil ; une rotation le détache du mur ; sortie `{fixture_id, connections, warnings}` ; inverse : `object.restore`
- Erreurs : `doc_not_found`, `fixture_not_found` (objet absent ou qui n'est pas un appareil sanitaire), `wall_not_found`, `invalid_input`
- Story : S09.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non |  |
| `doc` | texte | oui |  |
| `fixture_id` | texte | oui |  |
| `height` | nombre ou `null` | non |  |
| `kind` | `bidet`, `washbasin`, `basin`, `shower`, `shower_tray`, `bathtub`, `wc`, `wall_hung_wc`, `sink`, `washing_machine`, `dishwasher`, `water_heater`, `outdoor_tap` ou `null` | non | Nouveau type : l'appareil prend l'article et la taille par défaut du type, sauf tailles données. |
| `point` | tableau de nombre ou `null` | non | Centre de l'emprise en mm ; l'appareil se ré-adosse au mur le plus proche. |
| `rotation_deg` | nombre ou `null` | non | Orientation en degrés ; un appareil adossé qui tourne se détache du mur. |
| `wall_id` | texte ou `null` | non | Mur auquel adosser l'appareil. |
| `width` | nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `connections` | tableau de Connection | oui |  |
| `fixture_id` | texte | oui |  |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `fixture_not_found`, `invalid_input`, `wall_not_found`.

Schéma : [`commands/plumb.fixture.update.schema.json`](commands/plumb.fixture.update.schema.json)

### `plumb.pipe.create`

**write** : Trace un tronçon de réseau (eau froide, eau chaude, évacuation) ; ses extrémités se raccordent aux appareils et aux tronçons proches, et une évacuation reçoit le diamètre minimal de ses appareils.

- En bref : entrée `{doc, level_id, network, points: [[x, y, z]…], diameter_mm?, material?, pipe_id?}` ; au moins deux points distincts ; une évacuation sans diamètre reçoit le minimum du référentiel pour les appareils en amont ; sortie `{pipe_id, points, connected_to: [fixture_id], diameter_mm?, slope_pct?: [pente|null], crossings?: [{segment, kind: "wall"|"floor", element_id?, point}], warnings?}` ; inverse : `plumb.pipe.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input`
- Story : S09.2
- Interface (S24.9) : outil Réseau `plumb-network` (raccourci E, polyligne) : réseau, diamètre (en mm), pente et hauteur de départ dans la barre ; la pente et la hauteur, réglages de l'outil seul, donnent le `z` de chaque point ; le curseur s'accroche aux raccords des sanitaires à moins de 100 mm et en prend la hauteur ; Entrée appelle la commande une fois ; les défauts de `plumb.check` sont tracés sur le plan

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `diameter_mm` | nombre ou `null` | non | Diamètre extérieur en mm ; absent sur une évacuation raccordée : minimum du référentiel (REQ-05). |
| `doc` | texte | oui |  |
| `level_id` | texte | oui |  |
| `material` | texte ou `null` | non |  |
| `network` | `cold`, `hot`, `waste` | oui |  |
| `pipe_id` | texte ou `null` | non | Identifiant imposé (rejeu de l'historique) ; absent : nouvel identifiant. |
| `points` | tableau de tableau de nombre | oui | Points `[x, y, z]` en mm : `z` altitude de l'axe au-dessus du dessus du plancher du niveau (REQ-03). Au moins deux points. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `connected_to` | tableau de texte | oui | Appareils raccordés au tronçon (REQ-02). |
| `crossings` | tableau de Crossing | oui | Traversées de murs et de planchers (REQ-10). |
| `diameter_mm` | nombre ou `null` | non | Diamètre du tronçon ; pour une évacuation sans diamètre saisi, le minimum du référentiel pour les appareils en amont (REQ-05). |
| `pipe_id` | texte | oui |  |
| `points` | tableau de tableau de nombre | oui | Points enregistrés, raccordements faits (REQ-02, REQ-03). |
| `slope_pct` | tableau de nombre ou `null` ou `null` | non | Pente de chaque segment d'une évacuation en %, dans le sens d'écoulement (REQ-04) ; `null` pour une descente verticale. |
| `warnings` | tableau de RuleWarning | oui | Règles non vérifiées utilisées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/plumb.pipe.create.schema.json`](commands/plumb.pipe.create.schema.json)

### `plumb.pipe.delete`

**write** : Supprime un tronçon de réseau.

- En bref : entrée `{doc, pipe_id}` ; sortie `{}` ; inverse : `plumb.pipe.restore`
- Erreurs : `doc_not_found`, `pipe_not_found`
- Story : S09.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `pipe_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `pipe_not_found`.

Schéma : [`commands/plumb.pipe.delete.schema.json`](commands/plumb.pipe.delete.schema.json)

### `plumb.pipe.list`

**read** : Liste les tronçons de réseau avec leurs raccordements, leurs pentes et leurs traversées de murs et de planchers.

- En bref : entrée `{doc, level_id?, network?}` ; sortie `{pipes: [{pipe_id, level_id, network, points, diameter_mm?, material?, length_mm, connected_to, upstream?, slope_pct?, crossings?}]}` ; `upstream` : appareils en amont d'une évacuation
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S09.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `level_id` | texte ou `null` | non |  |
| `network` | `cold`, `hot`, `waste` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `pipes` | tableau de ListedPipe | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/plumb.pipe.list.schema.json`](commands/plumb.pipe.list.schema.json)

### `plumb.pipe.restore`

**write** : Rétablit les tronçons de réseau d'un niveau (annulation).

- En bref : entrée `{doc, level_id, pipes}` ; remplace les tronçons du niveau (annulation de `plumb.pipe.*`) ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S09.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `level_id` | texte | oui |  |
| `pipes` | tableau de Pipe | oui | Tronçons du niveau, tels quels. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/plumb.pipe.restore.schema.json`](commands/plumb.pipe.restore.schema.json)

### `plumb.pipe.update`

**write** : Modifie un tronçon de réseau : tracé, diamètre, matériau.

- En bref : entrée `{doc, pipe_id, points?, diameter_mm?, material?}` ; un nouveau tracé est raccordé comme à la création ; sortie comme `plumb.pipe.create` ; inverse : `plumb.pipe.restore`
- Erreurs : `doc_not_found`, `pipe_not_found`, `invalid_input`
- Story : S09.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `diameter_mm` | nombre ou `null` | non |  |
| `doc` | texte | oui |  |
| `material` | texte ou `null` | non |  |
| `pipe_id` | texte | oui |  |
| `points` | tableau de tableau de nombre ou `null` | non | Nouveau tracé (raccordé comme à la création). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `connected_to` | tableau de texte | oui | Appareils raccordés au tronçon (REQ-02). |
| `crossings` | tableau de Crossing | oui | Traversées de murs et de planchers (REQ-10). |
| `diameter_mm` | nombre ou `null` | non | Diamètre du tronçon ; pour une évacuation sans diamètre saisi, le minimum du référentiel pour les appareils en amont (REQ-05). |
| `pipe_id` | texte | oui |  |
| `points` | tableau de tableau de nombre | oui | Points enregistrés, raccordements faits (REQ-02, REQ-03). |
| `slope_pct` | tableau de nombre ou `null` ou `null` | non | Pente de chaque segment d'une évacuation en %, dans le sens d'écoulement (REQ-04) ; `null` pour une descente verticale. |
| `warnings` | tableau de RuleWarning | oui | Règles non vérifiées utilisées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `pipe_not_found`.

Schéma : [`commands/plumb.pipe.update.schema.json`](commands/plumb.pipe.update.schema.json)

## Préférences de l'application (`prefs.*`)

Préférences du poste de travail (S25.2), décrites par un schéma unique et rangées dans
`preferences/app.json` (`{version: 1, values}`) du stockage de l'application, jamais dans le
projet. `mode.*`, `theme.*` et `app.language.*` lisent et écrivent les mêmes valeurs ; les anciens
fichiers `preferences/mode.json`, `theme.json`, `language.json` sont repris une fois. Les hôtes
appliquent au démarrage la sauvegarde automatique (`autosave.configure`). `prefs.set` et
`prefs.reset` ne sont pas offertes aux agents MCP (outils absents, `command_not_found`) : un agent
lit les préférences sans régler le poste.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `prefs.get` | read | Lit les préférences de l'application (toutes, ou les clés demandées), valeurs par défaut comprises. |
| `prefs.reset` | session | Remet des préférences de l'application (ou toutes) à leur valeur par défaut. |
| `prefs.schema` | read | Donne le schéma de toutes les préférences de l'application, avec leur valeur par défaut, leur libellé et leurs groupes. |
| `prefs.set` | session | Enregistre des préférences de l'application, hors du projet ; une valeur hors schéma est refusée sans rien enregistrer. |

### `prefs.get`

**read** : Lit les préférences de l'application (toutes, ou les clés demandées), valeurs par défaut comprises.

- En bref : entrée `{keys?}` ; sortie `{values, defaults}` ; `defaults` liste les clés qui ont leur valeur par défaut ; la langue par défaut est la langue livrée la plus proche du système
- Erreur : `invalid_input` (clé inconnue)
- Story : S25.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `keys` | tableau de `autosave.enabled`, `autosave.interval_s`, `autosave.keep_archives`, `country`, `files.default_dir`, `files.recent_max`, `grid.step_mm`, `grid.visible`, `language`, `mode`, `snap.angle_step_deg`, `snap.enabled`, `snap.tolerance_px`, `theme`, `units.area`, `units.length` ou `null` | non | Clés voulues ; absentes : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defaults` | tableau de texte | oui | Préférences qui ont leur valeur par défaut. |
| `values` | objet | oui | Valeur de chaque préférence demandée. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command prefs.get '{"keys":["units.length"]}'
```

Sortie de la commande :

```json
{
  "defaults": [
    "units.length"
  ],
  "values": {
    "units.length": "mm"
  }
}
```

Schéma : [`commands/prefs.get.schema.json`](commands/prefs.get.schema.json)

### `prefs.reset`

**session** : Remet des préférences de l'application (ou toutes) à leur valeur par défaut.

- En bref : entrée `{keys?}` (absentes ou vides : toutes) ; remet les clés à leur valeur par défaut ; sortie `{values, defaults}`
- Erreurs : `invalid_input`, `storage_failed`
- Story : S25.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `keys` | tableau de `autosave.enabled`, `autosave.interval_s`, `autosave.keep_archives`, `country`, `files.default_dir`, `files.recent_max`, `grid.step_mm`, `grid.visible`, `language`, `mode`, `snap.angle_step_deg`, `snap.enabled`, `snap.tolerance_px`, `theme`, `units.area`, `units.length` ou `null` | non | Clés à remettre à leur valeur par défaut ; absentes ou vides : toutes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defaults` | tableau de texte | oui | Préférences qui ont leur valeur par défaut. |
| `values` | objet | oui | Valeur de chaque préférence demandée. |

Erreurs : `command_not_found`, `invalid_input`, `storage_failed`.

Schéma : [`commands/prefs.reset.schema.json`](commands/prefs.reset.schema.json)

### `prefs.schema`

**read** : Donne le schéma de toutes les préférences de l'application, avec leur valeur par défaut, leur libellé et leurs groupes.

- En bref : entrée `{}` ; sortie `{schema, groups: [{id, label_key, keys}]}` ; 16 préférences (dont `country`, pays des nouveaux projets, S25.1), chacune avec `default` et `x-plancraft-label` (clé `prefs-<clé>`) ; groupes Général, Unités, Apparence, Sauvegarde, Dessin, Fichiers
- Story : S25.2

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `groups` | tableau de GroupOut | oui | Groupes de la fenêtre Préférences, dans l'ordre. |
| `schema` | valeur JSON | oui | Schéma JSON de toutes les préférences : `default` et `x-plancraft-label` sur chacune. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command prefs.schema '{}'
```

Sortie de la commande :

```json
{
  "groups": [
    {
      "id": "general",
      "keys": [
        "language",
        "mode",
        "country"
      ],
      "label_key": "prefs-group-general"
    },
    {
      "id": "units",
      "keys": [
        "units.length",
        "units.area"
      ],
      "label_key": "prefs-group-units"
    },
    {
      "id": "appearance",
      "keys": [
        "theme"
      ],
      "label_key": "prefs-group-appearance"
    },
    {
      "id": "autosave",
      "keys": [
        "autosave.enabled",
        "autosave.interval_s",
        "autosave.keep_archives"
      ],
      "label_key": "prefs-group-autosave"
    },
    {
      "id": "drawing",
      "keys": [
        "snap.enabled",
        "snap.tolerance_px",
        "snap.angle_step_deg",
        "grid.visible",
        "grid.step_mm"
      ],
      "label_key": "prefs-group-drawing"
    },
    {
      "id": "files",
      "keys": [
        "files.default_dir",
        "files.recent_max"
      ],
      "label_key": "prefs-group-files"
    }
  ],
  "schema": {
    "additionalProperties": false,
    "properties": {
      "autosave.enabled": {
        "default": true,
        "type": "boolean",
        "x-plancraft-label": "prefs-autosave-enabled"
      },
      "autosave.interval_s": {
        "default": 120,
        "maximum": 3600,
        "minimum": 30,
        "type": "integer",
        "x-plancraft-label": "prefs-autosave-interval-s"
      },
      "autosave.keep_archives": {
        "default": 10,
        "maximum": 1000,
        "minimum": 0,
        "type": "integer",
        "x-plancraft-label": "prefs-autosave-keep-archives"
      },
      "country": {
        "default": "FR",
        "pattern": "^[A-Z]{2}$",
        "type": "string",
        "x-plancraft-label": "prefs-country"
      },
      "files.default_dir": {
        "default": "",
        "type": "string",
        "x-plancraft-label": "prefs-files-default-dir"
      },
      "files.recent_max": {
        "default": 10,
        "maximum": 50,
        "minimum": 0,
        "type": "integer",
        "x-plancraft-label": "prefs-files-recent-max"
      },
      "grid.step_mm": {
        "default": 100,
        "maximum": 10000,
        "minimum": 10,
        "type": "integer",
        "x-plancraft-label": "prefs-grid-step-mm"
      },
      "grid.visible": {
        "default": true,
        "type": "boolean",
        "x-plancraft-label": "prefs-grid-visible"
      },
      "language": {
        "default": "fr",
        "enum": [
          "en",
          "fr"
        ],
        "type": "string",
        "x-plancraft-label": "prefs-language"
      },
      "mode": {
        "default": "advanced",
        "enum": [
          "simple",
          "advanced"
        ],
        "type": "string",
        "x-plancraft-label": "prefs-mode"
      },
      "snap.angle_step_deg": {
        "default": 15,
        "maximum": 90,
        "minimum": 1,
        "type": "integer",
        "x-plancraft-label": "prefs-snap-angle-step-deg"
      },
      "snap.enabled": {
        "default": true,
        "type": "boolean",
        "x-plancraft-label": "prefs-snap-enabled"
      },
      "snap.tolerance_px": {
        "default": 8,
        "maximum": 30,
        "minimum": 2,
        "type": "integer",
        "x-plancraft-label": "prefs-snap-tolerance-px"
      },
      "theme": {
        "default": "system",
        "enum": [
          "light",
          "dark",
          "system"
        ],
        "type": "string",
        "x-plancraft-label": "prefs-theme"
      },
      "units.area": {
        "default": "m2",
        "enum": [
          "m2",
          "ft2"
        ],
        "type": "string",
        "x-plancraft-label": "prefs-units-area"
      },
      "units.length": {
        "default": "mm",
        "enum": [
          "mm",
          "cm",
          "m",
          "in",
          "ft-in"
        ],
        "type": "string",
        "x-plancraft-label": "prefs-units-length"
      }
    },
    "type": "object"
  }
}
```

Schéma : [`commands/prefs.schema.schema.json`](commands/prefs.schema.schema.json)

### `prefs.set`

**session** : Enregistre des préférences de l'application, hors du projet ; une valeur hors schéma est refusée sans rien enregistrer.

- En bref : entrée `{values: {clé: valeur}}` ; sortie `{values, defaults}` des clés écrites ; hors historique et hors projet ; une valeur hors schéma refuse tout l'appel sans rien enregistrer ; mode, thème et langue s'appliquent tout de suite
- Erreurs : `invalid_input`, `storage_failed` (stockage de l'application indisponible)
- Story : S25.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `values` | PrefValues | oui | Valeurs à enregistrer, par clé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `defaults` | tableau de texte | oui | Préférences qui ont leur valeur par défaut. |
| `values` | objet | oui | Valeur de chaque préférence demandée. |

Erreurs : `command_not_found`, `invalid_input`, `storage_failed`.

Schéma : [`commands/prefs.set.schema.json`](commands/prefs.set.schema.json)

## Pricebook (`pricebook.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `pricebook.freeze` | write | Fige les prix : copie dans le projet, datés du jour, les prix de la bibliothèque des codes utilisés par l'estimation, en une seule opération annulable. |
| `pricebook.import` | write | Importe un bordereau CSV : crée ou met à jour les prix par code et donne les lignes refusées. |
| `pricebook.list` | read | Liste les prix du bordereau de l'utilisateur ou du projet. |
| `pricebook.restore` | write | Remet un bordereau tel quel (annulation des commandes de prix). |
| `pricebook.set` | write | Crée ou modifie un prix du bordereau de l'utilisateur ou du projet ; en portée projet, un code seul copie le prix de la bibliothèque avec sa date. |

### `pricebook.freeze`

**write** : Fige les prix : copie dans le projet, datés du jour, les prix de la bibliothèque des codes utilisés par l'estimation, en une seule opération annulable.

- En bref : entrée `{doc, codes?}` ; sortie `{frozen: [{code, unit_price_cents, copied_on}], skipped: [code]}` ; annulation : bordereau du projet précédent (`pricebook.restore`), une seule opération
- Copie dans le projet, datés du jour, les prix de la bibliothèque de l'utilisateur ; sans `codes`, ceux des codes cités par les lignes de `estimate.build` ; un prix déjà figé est remplacé par celui de la bibliothèque
- `skipped` : codes sans prix dans la bibliothèque, laissés tels quels
- Les prix ne se figent que sur demande : bouton « Figer les prix » du panneau Métrés (S24.12)
- Erreurs : `nothing_to_freeze` (aucun code à copier, projet inchangé), `doc_not_found`
- Story : S24.12

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `codes` | tableau de texte ou `null` | non | Codes à figer ; absents : tous les codes des lignes de `estimate.build`. |
| `doc` | texte | oui | Document visé. |
| `resolved` | tableau de Price ou `null` | non | Réservé à l'historique : prix déjà copiés, rejoués sans relire la bibliothèque. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `frozen` | tableau de Frozen | oui |  |
| `skipped` | tableau de texte | oui | Codes sans prix dans la bibliothèque de l'utilisateur, laissés tels quels. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `nothing_to_freeze`.

Schéma : [`commands/pricebook.freeze.schema.json`](commands/pricebook.freeze.schema.json)

### `pricebook.import`

**write** : Importe un bordereau CSV : crée ou met à jour les prix par code et donne les lignes refusées.

- En bref : entrée `{doc?, scope, path?, content?}` (fichier de l'hôte ou texte, l'un des deux) ; sortie `{created, updated, rejected: [{line, code}]}` ; annulation : bordereau précédent
- CSV avec en-tête, séparateur `;`, `,` ou tabulation (celui de l'en-tête), guillemets doubles ; colonnes `code`, `label`, `unit`, `unit_price`, `vat_rate`, et facultatives `category`, `material_id`, `kind` (noms français admis : libellé, unité, prix_ht, tva, catégorie…)
- En portée `user`, l'opération n'est pas enregistrée dans le fichier du projet, qui n'emporte donc pas les prix personnels : elle s'annule tant que le projet reste ouvert, plus après réouverture. De même pour `pricebook.set`
- Prix en euros, virgule ou point décimal, deux décimales au plus, `€` et espaces ignorés ; unités `m²`/`m³` admises
- Crée ou met à jour les prix par code ; en portée `project`, chaque prix importé est daté du jour, ou de `copied_on` (rejeu)
- Le rejeu ne relit pas le fichier : l'historique note son texte (`content`) à la place de `path`
- Lignes refusées, numérotées dans le fichier (en-tête = 1) : `invalid_row`, `invalid_code`, `duplicate_code`, `invalid_label`, `invalid_unit`, `invalid_price`, `invalid_vat_rate`, `unit_mismatch`
- Erreurs : `invalid_csv` (fichier vide, colonne requise absente, non UTF-8), `io_error`, `invalid_input`
- Story : S17.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `content` | texte ou `null` | non | Texte CSV, à la place de `path`. |
| `copied_on` | texte ou `null` | non | Date de copie imposée, `AAAA-MM-JJ` (rejeu) ; par défaut aujourd'hui. |
| `doc` | texte ou `null` | non | Document visé, requis en portée `project`. |
| `path` | texte ou `null` | non | Fichier CSV de l'hôte ; ou bien `content`. |
| `scope` | `user`, `project` | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | entier (min 0) | oui |  |
| `rejected` | tableau de Rejected | oui |  |
| `updated` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_csv`, `invalid_input`, `io_error`.

Schéma : [`commands/pricebook.import.schema.json`](commands/pricebook.import.schema.json)

### `pricebook.list`

**read** : Liste les prix du bordereau de l'utilisateur ou du projet.

- En bref : entrée `{doc?, scope, category?}` ; sortie `{items}` triés par code ; requête
- Story : S17.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non | Seuls les prix de cette catégorie de métré. |
| `doc` | texte ou `null` | non | Document visé, requis en portée `project`. |
| `scope` | `user`, `project` | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `items` | tableau de Price | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/pricebook.list.schema.json`](commands/pricebook.list.schema.json)

### `pricebook.restore`

**write** : Remet un bordereau tel quel (annulation des commandes de prix).

- En bref : entrée `{doc?, scope, prices}` ; sortie `{count}` ; annulation des commandes de prix : remet le bordereau tel quel
- Story : S17.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte ou `null` | non | Document visé, requis en portée `project`. |
| `prices` | tableau de Price | oui | Bordereau complet, tel quel. |
| `scope` | `user`, `project` | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/pricebook.restore.schema.json`](commands/pricebook.restore.schema.json)

### `pricebook.set`

**write** : Crée ou modifie un prix du bordereau de l'utilisateur ou du projet ; en portée projet, un code seul copie le prix de la bibliothèque avec sa date.

- En bref : entrée `{doc?, scope: "user"|"project", code, label?, unit?, unit_price_cents?, vat_rate?, category?, material_id?, kind?}` ; sortie `{code, price}` ; annulation : bordereau précédent (`pricebook.restore`)
- `copied_on` : date de copie imposée (`AAAA-MM-JJ`), notée dans l'historique pour que rétablir garde celle d'origine
- Deux bordereaux : la bibliothèque de l'utilisateur (`scope: "user"`, stockage de l'application `pricebook/prices.json`, hors du fichier projet, commune à tous les projets) et les prix copiés dans le projet (`scope: "project"`, `doc` requis, champ `prices` du format, avec la date de copie `copied_on`)
- Un nouveau prix demande `label`, `unit` (`m2`, `ml`, `m3`, `u`), `unit_price_cents` (centimes HT) et `vat_rate` (pour cent, au centième) ; en portée `project`, un code seul copie le prix de la bibliothèque, daté du jour, et les champs donnés le modifient
- `category` lie le prix aux lignes de métré de cette catégorie, `material_id` et `kind` le restreignent ; l'unité doit être celle de la règle de métré de la catégorie (`unit_mismatch`)
- Aucune règle fiscale codée : le taux de TVA est celui saisi
- En portée `user`, l'opération n'est pas enregistrée dans le fichier du projet : elle s'annule tant qu'il reste ouvert
- Erreurs : `invalid_input` (champ manquant, taux hors de 0 à 100, `doc` absent en portée projet), `unit_mismatch`, `io_error`
- Story : S17.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non | Catégorie de métré ; `null` l'efface ; absente : inchangée. |
| `code` | texte | oui |  |
| `copied_on` | texte ou `null` | non | Date de copie imposée, `AAAA-MM-JJ` (rejeu) ; par défaut aujourd'hui. |
| `doc` | texte ou `null` | non | Document visé, requis en portée `project`. |
| `kind` | texte ou `null` | non | Sorte des lignes visées ; `null` l'efface. |
| `label` | texte ou `null` | non |  |
| `material_id` | texte ou `null` | non | Matériau des lignes visées ; `null` l'efface. |
| `scope` | `user`, `project` | oui |  |
| `unit` | `m2`, `ml`, `m3`, `u` ou `null` | non |  |
| `unit_price_cents` | entier ou `null` (min 0) | non | Prix unitaire hors taxes, en centimes. |
| `vat_rate` | nombre ou `null` | non | Taux de TVA en pour cent (`20`, `10`, `5.5`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `code` | texte | oui |  |
| `price` | Price | oui | Prix enregistré. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `unit_mismatch`.

Schéma : [`commands/pricebook.set.schema.json`](commands/pricebook.set.schema.json)

## Projet (`project.*`)

Les commandes sur un projet ouvert reçoivent son identifiant de document `doc`, renvoyé par
`project.new` (et `project.open`, S01.2).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `project.close` | session | Ferme le document et libère son identifiant. |
| `project.describe` | read | Décrit le projet pour une IA : niveaux, comptes et objets (identifiants, catégories, propriétés principales), avec filtres et pages. |
| `project.describe_schema` | read | Renvoie le schéma de project.json et sa version. |
| `project.get_locale` | read | Renvoie le profil pays du projet, avec les champs fixés et, pour la France, le profil réglementaire. |
| `project.new` | session | Crée un projet d'un niveau « RDC » et l'ouvre dans l'espace de travail. |
| `project.open` | session | Ouvre un fichier .plancraft et renvoie l'identifiant du document. |
| `project.regulatory.get` | read | Renvoie le profil réglementaire du projet et sa date de référence. |
| `project.regulatory.set` | write | Fixe le profil réglementaire du projet (neuf vendu, neuf pour soi, rénovation, location) et sa date de référence. |
| `project.restore_locale` | write | Remet le profil pays, le pays et la langue du projet tels qu'ils étaient (annulation de project.set_locale). |
| `project.save` | session | Enregistre le document dans un fichier .plancraft (écriture sûre). |
| `project.set_info` | write | Renseigne la fiche du projet : client, concepteur (avec logo) et adresse du chantier. |
| `project.set_locale` | write | Règle le profil pays du projet : juridiction (valeurs par défaut de son pack), langue des documents, locale, unités, papier, monnaie, profil de TVA et conventions graphiques ; un champ fixé est gardé quand la juridiction change. |
| `project.tree` | read | Range les objets du projet en arbre, par catégorie ou par pièce, avec des noms traduits et une recherche. |

### `project.close`

**session** : Ferme le document et libère son identifiant.

- En bref : entrée `{doc}` ; sortie `{}` ; l'identifiant est ensuite refusé ; la récupération écrite ou reprise par ce document est retirée, pas celle d'une session précédente ni d'un autre document
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/project.close.schema.json`](commands/project.close.schema.json)

### `project.describe`

**read** : Décrit le projet pour une IA : niveaux, comptes et objets (identifiants, catégories, propriétés principales), avec filtres et pages.

- En bref : lecture pour une IA ; entrée `{doc, detail?: "summary"|"full", level_ids?, categories?, bbox?, limit?, cursor?}` ; sortie `{units: "mm", project, levels: [{id, name, kind, elevation, storey_height, floor_thickness, counts, room_area_mm2}], totals: {objects, room_area_mm2}, objects?: [{id, short_id, category, layer_category, layer_id, level_id, bbox, props}], next_cursor?}` ; catégories `wall`, `partition`, `lining`, `door`, `window`, `opening` (ouvertures libres, S03.6), `niche`, `room`, `slab`, `slab_opening`, `stair`, `electrical` (appareils électriques, S08.1), ou catégories de calque (`opening` retient portes et fenêtres, S01.5) ; `bbox` retient les objets dont l'emprise touche la zone ; `summary` ne donne que les comptes et surfaces ; 500 objets par page par défaut, `next_cursor` à repasser dans `cursor` ; `short_id` = 6 derniers chiffres hexadécimaux de l'identifiant (repères de `view.render`) ; les contours détaillés sont dans `object.get`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input` (catégorie inconnue, curseur invalide)
- Story : S02.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre ou `null` | non | Zone `[xmin, ymin, xmax, ymax]` en mm : objets dont l'emprise la touche. |
| `categories` | tableau de texte ou `null` | non | Catégories retenues : types (`wall`, `partition`, `lining`, `door`, `window`, `room`, `slab`, `slab_opening`, `stair`) ou catégories de calque (`wall`, `opening`, `room`, `slab`, `stair`…). |
| `cursor` | texte ou `null` | non | Curseur rendu par la page précédente. |
| `detail` | `summary`, `full` | non |  |
| `doc` | texte | oui | Document visé. |
| `level_ids` | tableau de texte ou `null` | non | Niveaux retenus (identifiants) ; par défaut tous. |
| `limit` | entier ou `null` (min 1) | non | Objets par page (500 par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `levels` | tableau de DescribedLevel | oui |  |
| `next_cursor` | texte ou `null` | non | Curseur de la page suivante. |
| `objects` | tableau de DescribedObject ou `null` | non | Objets (absent en `detail: "summary"`). |
| `project` | DescribedProject | oui |  |
| `totals` | Totals | oui |  |
| `units` | texte | oui | Unité des longueurs : toujours `mm` (surfaces en mm²). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/project.describe.schema.json`](commands/project.describe.schema.json)

### `project.describe_schema`

**read** : Renvoie le schéma de project.json et sa version.

- En bref : entrée `{}` ; sortie `{schema_version, schema}` (schéma de `project.json`, voir `docs/format/`)
- Story : S01.1

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `schema` | valeur JSON | oui | Schéma JSON Schema 2020-12 de `project.json`. |
| `schema_version` | entier (min 0) | oui | Version courante du schéma de `project.json`. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/project.describe_schema.schema.json`](commands/project.describe_schema.schema.json)

### `project.get_locale`

**read** : Renvoie le profil pays du projet, avec les champs fixés et, pour la France, le profil réglementaire.

- En bref : entrée `{doc}` ; sortie `{locale}` comme `project.set_locale`
- Story : S23.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `locale` | LocaleView | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/project.get_locale.schema.json`](commands/project.get_locale.schema.json)

### `project.new`

**session** : Crée un projet d'un niveau « RDC » et l'ouvre dans l'espace de travail.

- En bref : entrée `{name, country?, language?, template_id?, levels?, units?}` (pays ISO 3166-1, défaut `FR` ; langue BCP 47, défaut celle du pays) ; sortie `{doc, project_id}` ; projet d'un niveau `RDC` aux unités par défaut du pays ; avec `template_id` (S01.6), niveaux, calques, préférences, bibliothèques et fiche concepteur viennent du gabarit (`maison-individuelle` : RDC et R+1), pays et langue aussi sauf s'ils sont donnés
- `levels: {count, basement}` (S25.1) : `count` niveaux hors sol, rez-de-chaussée compris (1 à 5), étages ajoutés au-dessus (`R+1`, `R+2`… en français, `Floor 1`… en anglais) ; `basement: true` ajoute une `Cave` sous le rez-de-chaussée ; hauteurs reprises du rez-de-chaussée. `{count: 2, basement: true}` donne Cave, RDC, R+1.
- `units: {length?, area?}` (S25.1) : unités d'affichage (`millimeter`, `centimeter`, `meter`, `foot_inch` ; `square_meter`, `square_foot`) ; le fichier garde des millimètres (INV-8).
- Erreurs : `template_not_found`, `invalid_input` (niveaux hors de 1 à 5)
- Story : S01.1, S01.6, S25.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `country` | texte ou `null` | non | Pays, code ISO 3166-1 alpha-2 (défaut `FR`). |
| `language` | texte ou `null` | non | Langue des documents, BCP 47 (défaut : celle du pays). |
| `levels` | NewLevels ou `null` | non | Niveaux à créer (S25.1/REQ-11) : niveaux hors sol, rez-de-chaussée compris, et cave. |
| `name` | texte | oui | Nom du projet. |
| `template_id` | texte ou `null` | non | Gabarit de départ (S01.6) : `maison-individuelle` ou identifiant d'un gabarit de l'utilisateur (`template.list`). |
| `units` | NewUnits ou `null` | non | Unités d'affichage (S25.1/REQ-08) ; par défaut celles du pays. Le fichier garde des millimètres (INV-8). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Identifiant du document ouvert, à redonner à chaque commande sur ce projet. |
| `project_id` | texte | oui | Identifiant stable du projet. |

Erreurs : `command_not_found`, `invalid_input`, `template_not_found`.

Exemple :

```sh
plancraft-cli run --command project.new '{"name":"Maison"}'
```

Sortie de la commande :

```json
{
  "doc": "doc-1",
  "project_id": "01a24f84-4c00-7000-8000-000000000001"
}
```

Schéma : [`commands/project.new.schema.json`](commands/project.new.schema.json)

### `project.open`

**session** : Ouvre un fichier .plancraft et renvoie l'identifiant du document.

- En bref : entrée `{path}` (fichier `.plancraft`) ; sortie `{doc, warnings: [{code, message_key, params}]}` ; un avertissement `asset_missing` par ressource absente ; `recovery_available` (`archive_id: "recovery"`, `at`) si une sauvegarde de récupération est plus récente que le fichier
- Story : S01.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui | Chemin du fichier `.plancraft`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Identifiant du document ouvert, à redonner à chaque commande sur ce projet. |
| `warnings` | tableau de Warning | oui | Avertissements : une entrée `asset_missing` par ressource absente (S01.2/REQ-08), `poses_off_face` si des éléments adossés à un mur ne sont pas sur sa face finie (`lining.check`). |

Erreurs : `command_not_found`, `file_corrupted`, `file_not_found`, `invalid_input`, `invalid_project`, `io_error`, `schema_too_new`.

Schéma : [`commands/project.open.schema.json`](commands/project.open.schema.json)

### `project.regulatory.get`

**read** : Renvoie le profil réglementaire du projet et sa date de référence.

- En bref : entrée `{doc}` ; sortie `{profile?, reference_date}` ; sans date fixée, `reference_date` est le jour de création du projet
- Story : S18.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `profile` | `new_sale`, `new_own`, `renovation`, `rental` ou `null` | non | Profil réglementaire ; absent : aucun (toutes les règles, `profile_missing`). |
| `reference_date` | texte | oui | Date de référence `AAAA-MM-JJ` : celle fixée, sinon le jour de création du projet. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/project.regulatory.get.schema.json`](commands/project.regulatory.get.schema.json)

### `project.regulatory.set`

**write** : Fixe le profil réglementaire du projet (neuf vendu, neuf pour soi, rénovation, location) et sa date de référence.

- En bref : profil réglementaire et date de référence du projet ; entrée `{doc, profile?, reference_date?: "AAAA-MM-JJ"}`, `profile` parmi `new_sale` (neuf vendu), `new_own` (neuf pour soi), `renovation`, `rental` (location) ; `null` retire le profil ou ramène la date au jour de création du projet ; absent : inchangé ; sortie `{profile?, reference_date}` ; annulation : valeurs précédentes
- La date de référence (date de dépôt du dossier) remplace la date du jour pour toute règle lue pour le projet : `rules.check`, seuil de hauteur des surfaces (`ceiling.*`, `surface.*`, `planning_area.*`), garde-corps des trémies, escaliers. Le profil limite `rules.check` aux règles dont le champ `profiles` le contient (règle sans `profiles` : tous les profils).
- Erreurs : `doc_not_found`, `invalid_profile` (hors de la liste), `invalid_date` (pas une date `AAAA-MM-JJ` du calendrier)
- Story : S18.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `profile` | texte ou `null` | non | Profil : `new_sale` (neuf vendu), `new_own` (neuf pour soi), `renovation`, `rental` (location) ; `null` : retire le profil ; absent : inchangé. |
| `reference_date` | texte ou `null` | non | Date de référence `AAAA-MM-JJ` (ISO 8601), date de dépôt du dossier ; `null` : revient au jour de création du projet ; absente : inchangée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `profile` | `new_sale`, `new_own`, `renovation`, `rental` ou `null` | non | Profil réglementaire ; absent : aucun (toutes les règles, `profile_missing`). |
| `reference_date` | texte | oui | Date de référence `AAAA-MM-JJ` : celle fixée, sinon le jour de création du projet. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_date`, `invalid_input`, `invalid_profile`.

Schéma : [`commands/project.regulatory.set.schema.json`](commands/project.regulatory.set.schema.json)

### `project.restore_locale`

**write** : Remet le profil pays, le pays et la langue du projet tels qu'ils étaient (annulation de project.set_locale).

- En bref : annulation de `project.set_locale` ; entrée `{doc, locale, country, language}` ; remet ces valeurs telles quelles
- Story : S23.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `country` | texte | oui | Pays du projet. |
| `doc` | texte | oui | Document visé. |
| `language` | texte | oui | Langue des documents du projet. |
| `locale` | LocaleProfile | oui | Profil complet. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `locale` | LocaleView | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/project.restore_locale.schema.json`](commands/project.restore_locale.schema.json)

### `project.save`

**session** : Enregistre le document dans un fichier .plancraft (écriture sûre).

- En bref : entrée `{doc, path?}` (défaut : fichier du document) ; sortie `{path, bytes, warnings}` ; écriture dans un fichier temporaire puis renommage ; la version précédente du fichier devient une archive datée (`archive_failed` en avertissement si impossible) ; la récupération du projet est retirée, après passage en archive si elle vient d'une session précédente non reprise
- S25.1 : l'archive reçoit `thumbnail.png`, vignette du plan (rez-de-chaussée) de 256 × 192 pixels, et le projet passe en tête des projets récents (`recent.list`) ; `project.open` fait de même avec la vignette de l'archive
- Story : S01.2, S25.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document à enregistrer. |
| `path` | texte ou `null` | non | Fichier cible ; par défaut celui du document (ouvert ou déjà enregistré). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bytes` | entier (min 0) | oui | Taille de l'archive en octets. |
| `path` | texte | oui | Fichier écrit. |
| `warnings` | tableau de Warning | oui | Avertissements non bloquants : `archive_failed` si la version précédente n'a pas pu être gardée comme archive datée (S01.7). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `path_required`, `path_reserved`.

Schéma : [`commands/project.save.schema.json`](commands/project.save.schema.json)

### `project.set_info`

**write** : Renseigne la fiche du projet : client, concepteur (avec logo) et adresse du chantier.

- En bref : fiche du projet ; entrée `{doc, client?, designer?, site_address?, active_phase?}`, chaque partie remplacée en entier, `null` l'efface, absente reste inchangée ; client `{name?, address?, phone?, email?}`, concepteur `{company_name?, address?, company_id?, phone?, email?, logo_asset_id?}`, adresse `{lines?, postal_code?, city?, country?}` ; logo = ressource ajoutée par `asset.add` ; en France, `company_id` est un SIRET (14 chiffres, clé de Luhn) ; sortie `{}` ; annulation : fiche précédente
- `active_phase` (S16.2) : phase de création donnée aux objets créés ensuite, `existing` ou `new` (`null` : neuf).
- `cadastral_refs` (S11.9) : références cadastrales du bien (« AB 123 »…), liste entière remplacée, vide = effacées ; données personnelles, retirées des gabarits et des exports anonymisés.
- Erreurs : `doc_not_found`, `invalid_input` (courriel, SIRET), `asset_not_found`
- Story : S01.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `active_phase` | `existing`, `new` ou `null` | non | Phase donnée aux objets créés (S16.2/REQ-02) : `existing` ou `new` ; `null` : neuf. |
| `cadastral_refs` | tableau de texte ou `null` | non | Références cadastrales (S11.9) ; liste vide : effacées ; absentes : inchangées. |
| `client` | Client ou `null` | non | Fiche client (REQ-05) ; `null` l'efface ; absente : inchangée. |
| `designer` | Designer ou `null` | non | Fiche concepteur (REQ-06) ; `null` l'efface ; absente : inchangée. |
| `doc` | texte | oui | Document visé. |
| `site_address` | Address ou `null` | non | Adresse du chantier (REQ-07) ; `null` l'efface ; absente : inchangée. |

Sortie :

Aucun champ.

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/project.set_info.schema.json`](commands/project.set_info.schema.json)

### `project.set_locale`

**write** : Règle le profil pays du projet : juridiction (valeurs par défaut de son pack), langue des documents, locale, unités, papier, monnaie, profil de TVA et conventions graphiques ; un champ fixé est gardé quand la juridiction change.

- En bref : profil pays du projet ; entrée `{doc, jurisdiction?, doc_language?, locale?, units?, paper?, currency?, vat_profile?, graphic_conventions?}` ; sortie `{locale: {jurisdiction, doc_language, locale, units, paper, currency, vat_profile, graphic_conventions, overridden?, regulatory?}}`
- La juridiction (`FR`, `CA-QC`) applique les valeurs `defaults` des manifestes de ses packs, du pays à la région, sur la table intégrée du pays ; une région sans pack prend celui de son pays. Un champ donné est « fixé » (`overridden`) et gardé quand la juridiction change ; `null` le rend au pack. `units` : `metric`, `imperial` ; `paper` : `a4`, `a3`, `letter`, `legal`, `tabloid` ; `currency` : ISO 4217
- Le pays (`country`) et la langue des documents (`language`) du projet suivent le profil ; les règles du projet (surfaces, garde-corps, escaliers) sont lues pour la juridiction. Aucune longueur n'est convertie (INV-8) : l'affichage, le papier et les documents relèvent de S22.4, S22.5 et S22.6
- Pour une juridiction française, `regulatory` reprend `project.regulatory.get` (S18.9), dont les commandes ne changent pas
- Sans pays (S23.3) : `jurisdiction: "none"` choisit le pack sans pays, juridiction `ZZ` (région inconnue de CLDR) : conseils d'ergonomie seulement, `rules.check` porte l'avertissement `no_regulatory_check` et le cartouche des feuilles la mention traduite « Aucune conformité réglementaire vérifiée »
- Erreurs : `doc_not_found`, `unknown_jurisdiction` (aucun pack chargé, profil inchangé), `unknown_language` (langue sans catalogue), `invalid_input` (code mal formé)
- Annulation : `project.restore_locale` remet le profil, le pays et la langue précédents
- Story : S23.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `currency` | texte ou `null` | non | Monnaie ISO 4217 (`EUR`) ; `null` : celle du pack. |
| `doc` | texte | oui | Document visé. |
| `doc_language` | texte ou `null` | non | Langue des documents (`fr`, `en`) ; `null` : celle du pack ; absente : inchangée. |
| `graphic_conventions` | texte ou `null` | non | Conventions graphiques ; `null` : celles du pack. |
| `jurisdiction` | texte ou `null` | non | Juridiction : ISO 3166-1 alpha-2 (`FR`) ou ISO 3166-2 (`CA-QC`), ou `none` (pack sans pays, juridiction `ZZ`) ; ses valeurs par défaut remplacent les champs non fixés. Absente : inchangée. |
| `locale` | texte ou `null` | non | Locale des nombres et des dates, BCP 47 (`fr-CA`) ; `null` : celle du pack. |
| `paper` | `a4`, `a3`, `letter`, `legal`, `tabloid` ou `null` | non | Papier : `a4`, `a3`, `letter`, `legal`, `tabloid` ; `null` : celui du pack. |
| `units` | `metric`, `imperial` ou `null` | non | Unités : `metric`, `imperial` ; `null` : celles du pack. |
| `vat_profile` | texte ou `null` | non | Profil de TVA ; `null` : celui du pack. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `locale` | LocaleView | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `unknown_jurisdiction`, `unknown_language`.

Schéma : [`commands/project.set_locale.schema.json`](commands/project.set_locale.schema.json)

### `project.tree`

**read** : Range les objets du projet en arbre, par catégorie ou par pièce, avec des noms traduits et une recherche.

- En bref : lecture ; entrée `{doc, group_by: "category"|"room", level_ids?, query?, view_id?, lang?}` ; sortie `{nodes: [{id, label, trade?, count, object_id?, detail?, visible?, children?}]}` ; les objets sont ceux de `project.describe`, plus les lucarnes et fenêtres de toit sous leur toit (`object_id` est alors le toit)
- `category` : métier puis sorte ; `room` : branche Toiture, puis niveaux, pièces et objets, le reste sous « Hors pièce » ; une porte ou une fenêtre va dans la pièce où elle s'ouvre, un appareil accroché dans la pièce de sa face
- `label` : nom traduit (`lang`, sinon la langue du projet) suivi de la pièce ; `detail` : circuit (`C8`), taille ; `count` : objets sous la ligne ; `trade` absent d'une branche qui mêle des métiers
- `query` : chaque mot doit se trouver dans le nom ou la pièce, sans tenir compte des accents ; `view_id` ajoute `visible`, d'après `view.visibility.get`
- Erreurs : `doc_not_found`, `level_not_found`, `view_not_found`
- Story : S24.22

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `group_by` | `category`, `room` | oui |  |
| `lang` | texte ou `null` | non | Langue des noms ; par défaut celle du projet. |
| `level_ids` | tableau de texte ou `null` | non | Niveaux retenus ; par défaut tous. |
| `query` | texte ou `null` | non | Texte cherché dans le nom et la pièce, sans tenir compte des accents ni des majuscules ; chaque mot doit s'y trouver. |
| `view_id` | texte ou `null` | non | Vue plan dont on veut savoir ce qu'elle dessine (`visible`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `nodes` | tableau de Node | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command project.tree '{"group_by":"category"}'
```

Sortie de la commande :

```json
{
  "nodes": [
    {
      "children": [
        {
          "children": [
            {
              "count": 0,
              "id": "d4b407ee-412d-8d43-be62-822fa5c88596",
              "label": "Plancher",
              "object_id": "d4b407ee-412d-8d43-be62-822fa5c88596",
              "trade": "structure"
            }
          ],
          "count": 1,
          "id": "structure/slabs",
          "label": "Planchers",
          "trade": "structure"
        }
      ],
      "count": 1,
      "id": "structure",
      "label": "Murs et structure",
      "trade": "structure"
    }
  ]
}
```

Schéma : [`commands/project.tree.schema.json`](commands/project.tree.schema.json)

## Propositions (`proposal.*`)

Boucle de dialogue avec l'assistant (S13.2) : il prépare une modification sous forme de
proposition, la montre en image, et ne l'applique qu'après l'accord de l'utilisateur. Une
proposition est un état de session du document : elle n'est jamais enregistrée dans le fichier
et disparaît à sa fermeture. Ses étapes sont gardées telles que l'historique les enregistre
(identifiants générés compris) : l'application recrée les mêmes objets, avec les mêmes
identifiants que dans l'aperçu.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `proposal.apply` | session | Applique une proposition au projet après accord de l'utilisateur, en une seule opération d'historique ; la rejoue si le projet a changé. |
| `proposal.create` | session | Prépare une proposition : exécute une suite de commandes sur une copie du projet, sans toucher l'original. |
| `proposal.discard` | session | Supprime une proposition sans l'appliquer. |
| `proposal.preview` | read | Montre une proposition : image de la copie (ou avant/après côte à côte) et objets ajoutés, supprimés ou modifiés. |

### `proposal.apply`

**session** : Applique une proposition au projet après accord de l'utilisateur, en une seule opération d'historique ; la rejoue si le projet a changé.

- En bref : entrée `{doc, proposal_id}` (et `confirm?: "ask"|"auto"` en MCP) ; sortie `{applied, conflicts: [{id, category, level_id}]}` ; `applied` : nombre d'opérations d'historique, toutes dans un seul groupe au titre de la proposition (un seul Annuler la retire) ; la proposition appliquée est supprimée
- Validation : point `apply` (choix `apply` par défaut, ou `decline`) avec l'aperçu de la vue plan du projet proposé ; en MCP, résultat `input_required` (MRTR) ; un refus rend `confirmation_declined` et laisse le projet et la proposition tels quels
- Projet modifié depuis la création : les étapes sont rejouées sur l'état courant ; `conflicts` liste les objets modifiés à la fois par l'utilisateur et par la proposition ; une étape qui ne passe plus rend `proposal_conflict` (`step`, `command`, `cause`) sans rien modifier
- Historique : l'origine des opérations est celle de la proposition (`mcp` pour un agent ou l'assistant intégré, S14.13), même quand l'utilisateur valide d'un clic
- Erreurs : `doc_not_found`, `proposal_not_found`, `proposal_conflict`, `input_required`, `confirmation_declined`
- Story : S13.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `proposal_id` | texte | oui | Proposition à appliquer. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `applied` | entier (min 0) | oui | Nombre d'opérations d'historique appliquées (étapes de la proposition), toutes dans un même groupe. Un refus rend l'erreur `confirmation_declined` : le projet et la proposition restent tels quels. |
| `conflicts` | tableau de Conflict | oui | Objets modifiés à la fois dans le projet depuis la création et par la proposition ; la proposition a été rejouée sur l'état courant. |

Erreurs : `command_not_found`, `confirmation_declined`, `doc_not_found`, `input_required`, `invalid_input`, `proposal_conflict`, `proposal_not_found`.

Schéma : [`commands/proposal.apply.schema.json`](commands/proposal.apply.schema.json)

### `proposal.create`

**session** : Prépare une proposition : exécute une suite de commandes sur une copie du projet, sans toucher l'original.

- En bref : entrée `{doc, title, steps: [{command, input}]}` ; sortie `{proposal_id, results}` (sortie de chaque étape) ; exécute les étapes sur une copie du projet, l'original et son historique ne changent pas ; hors historique
- Étapes : commandes de nature `write` seulement ; leur champ `doc` est remplacé par la copie (il peut être omis) ; les validations des étapes prennent leur choix par défaut (l'accord porte sur la proposition entière)
- Origine : une proposition créée par un agent connecté en MCP ou par l'assistant intégré le garde en mémoire ; l'application la montre dans le bandeau de proposition (S14.13)
- Erreurs : `doc_not_found`, `step_failed` (`step`, `command`, `cause`, `cause_params` ; `cause` vaut `step_not_allowed` pour une commande qui n'est pas `write` ou réservée à l'interface, `outside_project` pour une étape qui agit hors du projet) ; rien n'est créé
- Story : S13.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `steps` | tableau de ProposalStep | oui | Commandes modifiantes à exécuter dans l'ordre sur la copie. |
| `title` | texte | oui | Titre montré à l'utilisateur (« Ouvrir la cuisine sur le séjour »). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `proposal_id` | texte | oui | Identifiant de la proposition, à redonner à `proposal.preview`, `apply` et `discard`. |
| `results` | tableau de valeur JSON | oui | Sortie de chaque étape, dans l'ordre (identifiants créés dans la copie, gardés à l'application). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `step_failed`.

Schéma : [`commands/proposal.create.schema.json`](commands/proposal.create.schema.json)

### `proposal.discard`

**session** : Supprime une proposition sans l'appliquer.

- En bref : entrée `{doc, proposal_id}` ; sortie `{}` ; supprime la proposition sans l'appliquer ; hors historique
- Erreurs : `doc_not_found`, `proposal_not_found`
- Story : S13.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `proposal_id` | texte | oui | Proposition à supprimer. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `proposal_not_found`.

Schéma : [`commands/proposal.discard.schema.json`](commands/proposal.discard.schema.json)

### `proposal.preview`

**read** : Montre une proposition : image de la copie (ou avant/après côte à côte) et objets ajoutés, supprimés ou modifiés.

- En bref : entrée `{doc, proposal_id, view?, level_id?, compare?: bool, width?, height?}` ; sortie `{png_base64, width, height, compare, diff: {added, removed, modified}}` ; lecture seule ; en MCP l'image est aussi rendue en contenu image
- Différences : objets (`{id, category, level_id}`) ajoutés, supprimés ou modifiés par rapport au projet courant
- `compare: true` : état actuel à gauche, état proposé à droite, au même niveau et au même cadrage (emprise commune), séparés par un trait ; `width` est la largeur de chaque moitié (image de `2 × width + 4` pixels, 4096 au plus)
- Erreurs : `doc_not_found`, `proposal_not_found`, `view_not_found`, `level_not_found`, `image_too_large`, `render_unavailable`
- Story : S13.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `compare` | booléen | non | Avant/après : l'état actuel à gauche, l'état proposé à droite, au même cadrage. |
| `doc` | texte | oui | Document visé. |
| `height` | entier ou `null` (min 1) | non | Hauteur en pixels (768 par défaut). |
| `level_id` | texte ou `null` | non | Niveau ; par défaut celui de la vue. |
| `proposal_id` | texte | oui | Proposition à montrer. |
| `view` | texte | non | Vue, comme pour `view.render` (`plan` par défaut). |
| `width` | entier ou `null` (min 1) | non | Largeur d'une image en pixels (1024 par défaut) ; avant/après : largeur de chaque moitié. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `compare` | booléen | oui | Image avant/après. |
| `diff` | Diff | oui | Objets ajoutés, supprimés et modifiés par la proposition. |
| `height` | entier (min 0) | oui |  |
| `png_base64` | texte | oui | Image PNG encodée en base64 (contenu image en MCP). |
| `width` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `image_too_large`, `invalid_input`, `level_not_found`, `proposal_not_found`, `render_unavailable`, `view_not_found`.

Schéma : [`commands/proposal.preview.schema.json`](commands/proposal.preview.schema.json)

## Garde-corps (`railing.*`)

Garde-corps (`guard`), rampe d'escalier (`handrail`) ou clôture (`fence`) le long d'un tracé
d'au moins deux points, enregistré sur son niveau. Seuls les paramètres sont gardés : poteaux
(aux sommets, et à entraxe égal quand `post_spacing_mm` est donné), barreaux et lisses sont
répartis à chaque lecture. Remplissage `balusters`, `rails` ou `panel` : un entraxe maximal
(`spacing`, nombre d'intervalles arrondi au-dessus, par travée entre poteaux) ou un nombre
imposé (`count`, à espacement égal sur tout le tracé), jamais les deux (`conflicting_infill`).
Le vide contrôlé est l'entraxe moins la section (`bar`, 20 mm par défaut). Attaché à un
escalier du même niveau (`host_id`), le pied suit la ligne de foulée de la volée et la main
courante reste parallèle à la pente. `railing.check` lit le référentiel : hauteur minimale
(`<pays>.safety.guardrail_height`, garde-corps seulement) et vides
(`<pays>.construction.guardrail_gaps` : petit gabarit pour les barreaux, écart de lisses en zone
basse quand l'édition en vigueur le prévoit) ; aucune valeur dans le code, et les clôtures ne
sont pas contrôlées. Métré : catégorie `railing` en ml, poteaux en unités.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `railing.check` | read | Compare la hauteur et les vides des garde-corps aux règles du référentiel. |
| `railing.create` | write | Pose un garde-corps, une rampe ou une clôture le long d'un tracé, avec poteaux, main courante et remplissage. |
| `railing.delete` | write | Supprime un garde-corps. |
| `railing.list` | read | Liste les garde-corps avec leurs poteaux, leur remplissage et leur main courante. |
| `railing.restore` | write | Rétablit un garde-corps (annulation). |
| `railing.update` | write | Modifie le tracé, le type, la hauteur ou le remplissage d'un garde-corps. |

### `railing.check`

**read** : Compare la hauteur et les vides des garde-corps aux règles du référentiel.

- En bref : entrée `{doc, railing_id?}` ; sortie `{findings, warnings}` comme `rules.check` (`finding-below-min` pour la hauteur, `finding-above-max` pour un vide, avec l'id de la règle) ; `rule_unverified` pour chaque règle non vérifiée utilisée
- Story : S03.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `railing_id` | texte ou `null` | non | Garde-corps à contrôler ; absent : tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `findings` | tableau de Finding | oui |  |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified` pour chaque règle non vérifiée utilisée (REQ-05). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `railing_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command railing.check '{}'
```

Sortie de la commande :

```json
{
  "findings": [],
  "warnings": []
}
```

Schéma : [`commands/railing.check.schema.json`](commands/railing.check.schema.json)

### `railing.create`

**write** : Pose un garde-corps, une rampe ou une clôture le long d'un tracé, avec poteaux, main courante et remplissage.

- En bref : entrée `{doc, level_id, points, kind, height_mm, infill: {type, spacing?, count?, bar?}, post_spacing_mm?, host_id?, railing_id?}` ; sortie `{railing_id, layout}` (longueur, poteaux, remplissage, entraxe, vide, pied et main courante en 3D) ; inverse : `railing.delete`
- Erreurs : `doc_not_found`, `level_not_found`, `stair_not_found`, `invalid_path`, `conflicting_infill`, `invalid_input`
- Story : S03.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `height_mm` | nombre | oui | Hauteur en mm. |
| `host_id` | texte ou `null` | non | Escalier porteur (même niveau). |
| `infill` | RailingInfill | oui |  |
| `kind` | `guard`, `handrail`, `fence` | oui |  |
| `level_id` | texte | oui |  |
| `points` | tableau de tableau de nombre | oui | Tracé `[[x, y]…]` en mm, au moins deux points. |
| `post_spacing_mm` | nombre ou `null` | non | Entraxe maximal des poteaux en mm. |
| `railing_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `layout` | Layout | oui |  |
| `railing_id` | texte | oui |  |

Erreurs : `command_not_found`, `conflicting_infill`, `doc_not_found`, `invalid_input`, `invalid_path`, `level_not_found`, `stair_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command railing.create '{"height_mm":1000,"infill":{"count":2,"type":"balusters"},"kind":"guard","level_id":"01a24f84-4c00-7000-8000-000000000002","points":[[0,0],[3000,0]]}'
```

Sortie de la commande :

```json
{
  "layout": {
    "base": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        3000.0,
        0.0,
        0.0
      ]
    ],
    "gap": 980.0,
    "handrail": [
      [
        0.0,
        0.0,
        1000.0
      ],
      [
        3000.0,
        0.0,
        1000.0
      ]
    ],
    "infill": [
      [
        1000.0,
        0.0
      ],
      [
        2000.0,
        0.0
      ]
    ],
    "length": 3000.0,
    "posts": [
      [
        0.0,
        0.0
      ],
      [
        3000.0,
        0.0
      ]
    ],
    "spacing": 1000.0
  },
  "railing_id": "01a24f84-4c00-7000-8000-000000000003"
}
```

Schéma : [`commands/railing.create.schema.json`](commands/railing.create.schema.json)

### `railing.delete`

**write** : Supprime un garde-corps.

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `railing_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `railing_not_found`.

Schéma : [`commands/railing.delete.schema.json`](commands/railing.delete.schema.json)

### `railing.list`

**read** : Liste les garde-corps avec leurs poteaux, leur remplissage et leur main courante.

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `railings` | tableau de ListedRailing | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command railing.list '{}'
```

Sortie de la commande :

```json
{
  "railings": []
}
```

Schéma : [`commands/railing.list.schema.json`](commands/railing.list.schema.json)

### `railing.restore`

**write** : Rétablit un garde-corps (annulation).

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non |  |
| `level_id` | texte | oui |  |
| `railing` | Railing | oui | Garde-corps complet : remplace celui de même identifiant, ou est remis au rang donné. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command railing.restore '{"level_id":"01a24f84-4c00-7000-8000-000000000002","railing":{"height":1000,"id":"01a24f84-4c00-7000-8000-0000000000aa","infill":{"spacing":110,"type":"balusters"},"kind":"guard","points":[[0,0],[3000,0]]}}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/railing.restore.schema.json`](commands/railing.restore.schema.json)

### `railing.update`

**write** : Modifie le tracé, le type, la hauteur ou le remplissage d'un garde-corps.

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `height_mm` | nombre ou `null` | non |  |
| `host_id` | texte ou `null` | non | Escalier porteur ; `null` : détaché. |
| `infill` | RailingInfill ou `null` | non |  |
| `kind` | `guard`, `handrail`, `fence` ou `null` | non |  |
| `points` | tableau de tableau de nombre ou `null` | non |  |
| `post_spacing_mm` | nombre ou `null` | non | Entraxe maximal des poteaux ; `null` : poteaux aux sommets seulement. |
| `railing_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `layout` | Layout | oui |  |
| `railing_id` | texte | oui |  |

Erreurs : `command_not_found`, `conflicting_infill`, `doc_not_found`, `invalid_input`, `invalid_path`, `railing_not_found`, `stair_not_found`.

Schéma : [`commands/railing.update.schema.json`](commands/railing.update.schema.json)

## Projets récents (`recent.*`)

Projets récents du poste (S25.1), rangés dans `preferences/recent.json` du stockage de
l'application (`{version: 1, items: [{path, name, opened_at}]}`), jamais dans le projet : un chemin
récent est une donnée personnelle locale. `project.open` et `project.save` mettent le projet en
tête, sans doublon ; au-delà de 20, le plus ancien sort. La vignette de chaque récent
(`thumbnail.png` de l'archive, 256 × 192 pixels) est copiée sous `preferences/recent/`. Dans le
navigateur, la page garde ces entrées dans le stockage local de l'origine et un récent existe s'il
est parmi les projets gardés. La préférence `files.recent_max` (S25.2) règle seulement la longueur
du menu Fichier > Récents ; l'écran d'accueil montre les 20.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `recent.forget` | session | Retire un chemin des projets récents du poste. |
| `recent.list` | read | Liste les projets récents (au plus 20), du plus récent au plus ancien, avec leur vignette. |

### `recent.forget`

**session** : Retire un chemin des projets récents du poste.

- En bref : entrée `{path}` ; sortie `{removed}` ; retire le chemin, sa vignette et les réglages d'affichage gardés pour lui (onglets, filtres du plan) ; préférence du poste, offerte à l'interface et à la CLI mais pas aux agents MCP (`command_not_found`)
- Erreurs : `invalid_input` (chemin vide), `storage_failed`
- Story : S25.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui | Chemin à retirer des récents. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `removed` | booléen | oui | Le chemin était dans les récents. |

Erreurs : `command_not_found`, `invalid_input`, `storage_failed`.

Exemple :

```sh
plancraft-cli run --command recent.forget '{"path":"/projets/ancienne-maison.plancraft"}'
```

Sortie de la commande :

```json
{
  "removed": false
}
```

Schéma : [`commands/recent.forget.schema.json`](commands/recent.forget.schema.json)

### `recent.list`

**read** : Liste les projets récents (au plus 20), du plus récent au plus ancien, avec leur vignette.

- En bref : entrée `{}` ; sortie `{items: [{path, name, opened_at, exists, thumbnail?}]}`, au plus 20, du plus récent au plus ancien ; `exists: false` quand le fichier n'est plus à son chemin ; `thumbnail` = PNG en base64
- Story : S25.1

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `items` | tableau de RecentItem | oui | Au plus 20 projets, du plus récent au plus ancien. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command recent.list '{}'
```

Sortie de la commande :

```json
{
  "items": []
}
```

Schéma : [`commands/recent.list.schema.json`](commands/recent.list.schema.json)

## Reprise après plantage (`recovery.*`)

Récupérations écrites par la sauvegarde automatique, proposées au démarrage après un arrêt non propre (marque `session.lock` du stockage de l'application). Seule `recovery.list` est un outil MCP.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `recovery.discard` | session | Abandonne une récupération : elle est rangée dans les archives datées du projet. |
| `recovery.list` | read | Liste les récupérations de projets et dit si la session précédente s'est mal terminée. |
| `recovery.open` | session | Ouvre une récupération comme projet modifié, lié à son fichier d'origine, sans écrire ce fichier. |

### `recovery.discard`

**session** : Abandonne une récupération : elle est rangée dans les archives datées du projet.

- En bref : entrée `{project_id}` ; sortie `{archived_as}` ; la récupération devient une archive datée du projet, hors de la limite du nombre d'archives, jamais effacée ; `archive.restore` la rouvre ; `recovery_not_found` ; une récupération que le stockage refuse de lire y est déplacée telle quelle ; `io_error` si le déplacement échoue aussi, elle reste en place
- Story : S25.10

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `project_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `archived_as` | texte | oui | Archive datée où la récupération a été rangée (`archive.restore` la rouvre). |

Erreurs : `command_not_found`, `invalid_input`, `io_error`, `recovery_not_found`.

Schéma : [`commands/recovery.discard.schema.json`](commands/recovery.discard.schema.json)

### `recovery.list`

**read** : Liste les récupérations de projets et dit si la session précédente s'est mal terminée.

- En bref : entrée `{}` ; sortie `{items: [{project_id, name, path?, saved_at?, newer_than_file, unreadable?}], unclean_exit}` ; une fiche `recoveries/<project_id>.json` (chemin d'origine) accompagne chaque récupération, écrite avant elle ; sans récupération, elle est ignorée ; une récupération que le stockage refuse de lire est rendue `unreadable`, `io_error` si le dossier des fiches est refusé ; `unclean_exit` : marque de session trouvée au démarrage ; lecture seule
- Story : S25.10

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `items` | tableau de RecoveryItem | oui |  |
| `unclean_exit` | booléen | oui | La session précédente ne s'est pas terminée normalement (marque de session trouvée). |

Erreurs : `command_not_found`, `invalid_input`, `io_error`.

Schéma : [`commands/recovery.list.schema.json`](commands/recovery.list.schema.json)

### `recovery.open`

**session** : Ouvre une récupération comme projet modifié, lié à son fichier d'origine, sans écrire ce fichier.

- En bref : entrée `{project_id}` ; sortie `{doc, warnings}` ; ouvre la récupération comme projet modifié, lié à son fichier d'origine, sans écrire ce fichier ; fiche refusée par le stockage : ouvert sans fichier, avertissement `save_path_unknown` ; `recovery_unreadable` (`folder` : dossier du stockage qui la contient, gardée) ; `recovery_not_found` ; annulation : `project.close`
- Story : S25.10

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `project_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document ouvert depuis la récupération, modifié et lié au fichier d'origine. |
| `warnings` | tableau de Warning | oui |  |

Erreurs : `command_not_found`, `invalid_input`, `recovery_not_found`, `recovery_unreadable`.

Schéma : [`commands/recovery.open.schema.json`](commands/recovery.open.schema.json)

## Rendus haute définition (`render.*`)

Images du moteur 3D seul (S06.5) : ombres portées, lumière ambiante et lissage des bords par
multiéchantillonnage, rendu hors écran par tuiles, sans fenêtre (CLI, MCP). Aucun modèle
génératif n'intervient : les fichiers ne portent aucune métadonnée d'IA. Une image produite ou
retouchée plus tard par un modèle génératif devra porter le type de source IPTC
(`Iptc4xmpExt:DigitalSourceType` = `trainedAlgorithmicMedia` ou
`compositeWithTrainedAlgorithmicMedia`) dans son paquet XMP : `plancraft_render::hd::png_with_metadata`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `render.image` | read | Écrit une image PNG haute définition de la vue 3D (jusqu'à 7680 × 4320) depuis une caméra, avec ombres et lissage, sans modèle génératif. |
| `render.panorama` | read | Écrit un panorama 360° équirectangulaire (2:1) vu depuis un point du plan. |

### `render.image`

**read** : Écrit une image PNG haute définition de la vue 3D (jusqu'à 7680 × 4320) depuis une caméra, avec ombres et lissage, sans modèle génératif.

- En bref : entrée `{doc, view_id?, camera?: {position, target, fov_deg?}, width_px, height_px, path, watermark?}` ; sortie `{path, width_px, height_px, ai_generated: false}` ; tâche longue par MCP
- Sans `camera`, celle de la vue 3D (`3d` par défaut) ; les niveaux montrés sont ceux de la vue
- Taille jusqu'à 7680 × 4320, paysage ou portrait ; `watermark: true` écrit « image non contractuelle » (langue du projet) dans le coin bas droit
- Erreurs : `render_too_large`, `render_unavailable`, `write_failed`, `view_not_found`
- Story : S06.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `camera` | CameraInput ou `null` | non |  |
| `doc` | texte | oui | Document visé. |
| `height_px` | entier (min 1) | oui |  |
| `path` | texte | oui | Fichier `.png` écrit. |
| `view_id` | texte ou `null` | non | Vue 3D d'où viennent la caméra (si `camera` est absent) et les niveaux montrés ; `3d` par défaut. |
| `watermark` | booléen ou `null` | non | Mention « image non contractuelle » dans le coin bas droit. |
| `width_px` | entier (min 1) | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ai_generated` | booléen | oui | Toujours faux : l'image vient du moteur 3D seul, sans modèle génératif. |
| `height_px` | entier (min 0) | oui |  |
| `path` | texte | oui |  |
| `width_px` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `render_too_large`, `render_unavailable`, `view_not_found`, `write_failed`.

Schéma : [`commands/render.image.schema.json`](commands/render.image.schema.json)

### `render.panorama`

**read** : Écrit un panorama 360° équirectangulaire (2:1) vu depuis un point du plan.

- En bref : entrée `{doc, position: [x, y], level_id?, height_mm?, width_px, path, view_id?}` ; sortie `{path, width_px, height_px, ai_generated: false}` ; tâche longue par MCP
- Image équirectangulaire `width_px × width_px/2` (8192 au plus) : milieu de l'image vers `+Y` du plan, longitude croissante vers la droite ; œil à `height_mm` (1 600 par défaut) au-dessus du plancher du niveau (premier niveau par défaut)
- Six faces de cube rendues avec un pixel de marge, rééchantillonnées en bilinéaire : pas de couture
- Erreurs : `render_too_large`, `level_not_found`, `invalid_input` (largeur < 64), `render_unavailable`, `write_failed`
- Story : S06.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `height_mm` | nombre ou `null` | non | Hauteur de l'œil au-dessus du plancher, en mm ; celle de la vue 3D (1 600) par défaut. |
| `level_id` | texte ou `null` | non | Niveau du point ; le premier niveau par défaut. |
| `path` | texte | oui | Fichier `.png` écrit. |
| `position` | tableau de nombre | oui | Point de vue en plan `[x, y]`, en mm. |
| `view_id` | texte ou `null` | non | Vue 3D d'où viennent les niveaux montrés ; `3d` par défaut. |
| `width_px` | entier (min 64) | oui | Largeur de l'image ; hauteur moitié (2:1). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ai_generated` | booléen | oui | Toujours faux : l'image vient du moteur 3D seul. |
| `height_px` | entier (min 0) | oui |  |
| `path` | texte | oui |  |
| `width_px` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `render_too_large`, `render_unavailable`, `view_not_found`, `write_failed`.

Schéma : [`commands/render.panorama.schema.json`](commands/render.panorama.schema.json)

## Revision_table (`revision_table.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `revision_table.place` | write | Pose sur une feuille la table des révisions (indice, date, auteur, objet), du plus récent au plus ancien. |

### `revision_table.place`

**write** : Pose sur une feuille la table des révisions (indice, date, auteur, objet), du plus récent au plus ancien.

- En bref : entrée `{doc, sheet_id, position: [x, y], table_id?}` ; sortie `{table_id}` ; inverse : `sheet.restore` (retire la table)
- `position` = coin haut gauche de la table, en mm papier ; la table fait 130 mm de large, une ligne de 6 mm par indice plus l'en-tête
- En-tête puis indices du plus récent au plus ancien ; colonne auteur dès qu'un indice a un auteur ; redessinée depuis les indices à chaque lecture
- Une feuille qui porte une table posée ne dessine plus le tableau au-dessus du cartouche
- Erreurs : `sheet_not_found`, `invalid_input`
- Story : S11.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `position` | tableau de nombre | oui | Coin haut gauche de la table sur la feuille, en mm. |
| `sheet_id` | texte | oui | Feuille visée. |
| `table_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `table_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `sheet_not_found`.

Schéma : [`commands/revision_table.place.schema.json`](commands/revision_table.place.schema.json)

## Toitures (`roof.*`)

Toitures simples à une, deux ou quatre pentes posées sur les murs extérieurs (hors cloisons) d'un niveau.
Seuls les paramètres sont enregistrés (`Level.roofs`) ; pans, faîtage et pignons sont recalculés
depuis les murs à chaque lecture : la toiture suit les murs qui bougent et la hauteur des pignons
n'est jamais écrite dans les murs. Rendu en 3D (catégorie `roof`), en façade, en coupe et en plan
(traits tiretés au-dessus de la coupe ; plan de toiture : style `toiture`).

Toitures par pans (S15.1) : le premier `roof.edge.set` ou `roof.plane.update` fait suivre à la
toiture le vrai contour des murs (plan en L ou en T), un réglage par côté (`Roof.edges`). Les côtés
se numérotent depuis le sommet le plus bas puis le plus à gauche, sens trigonométrique, de la même
façon en toiture simple ; le pan `plane_id` est celui que porte le côté de même numéro. Le dessus
est le squelette droit pondéré du contour élargi des débords (une vitesse par pente, les pignons
immobiles) : faîtages, arêtiers et noues en découlent.

Toit d'annexe (S15.15) : `Roof.rooms` nomme les pièces couvertes (garage accolé, véranda, appentis).
Le contour est celui de leurs murs, arrêté à la face extérieure des murs communs avec le reste du
niveau. Ces côtés (`against_house`) n'ont ni débord, ni rive, ni gouttière, et ne portent jamais de
croupe.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `roof.check` | read | Liste les ouvertures plus hautes que leur mur, et les lucarnes pendantes qui n'ont plus de mur de façade. |
| `roof.delete` | write | Supprime une toiture ; les murs pignons reprennent leur hauteur. |
| `roof.edge.set` | write | Fait d'un côté de la toiture un égout, un pignon ou une croupe ; la toiture suit alors le vrai contour des murs. |
| `roof.generate` | write | Génère une toiture à une, deux ou quatre pentes sur les murs extérieurs d'un niveau, ou sur les pièces d'une annexe contre la maison : pente en degrés ou en pourcentage, débords d'égout et de rive, épaisseur du complexe ; les murs pignons montent jusqu'au rampant. |
| `roof.handles` | read | Renvoie les poignées de la toiture en vue plan : pente de chaque pan, débord de chaque côté et direction du faîtage, avec la commande et le champ que chacune règle. |
| `roof.list` | read | Liste les toitures avec leurs pans, leur faîtage, leurs pignons et les plans de plafond rampant dérivés de leur sous-face. |
| `roof.pick` | read | Renvoie la toiture et le pan sous un point du plan d'un niveau, ou de tout le projet. |
| `roof.plane.update` | write | Règle un pan de toiture : pente (plus de 0 à 75°), débord d'égout et débord de rive ; faîtages, arêtiers et noues sont recalculés. |
| `roof.restore` | write | Rétablit les toitures d'un niveau (annulation). |
| `roof.update` | write | Modifie une toiture : forme, pente, sens de la pente d'une annexe, pièces couvertes, direction du faîtage, débords, épaisseur, hauteur de base. |

### `roof.check`

**read** : Liste les ouvertures plus hautes que leur mur, et les lucarnes pendantes qui n'ont plus de mur de façade.

- En bref : entrée `{doc, level_id?}` ; sortie `{issues: [{kind, value?, object_ids, dormer_id?, level_id}]}` ; `opening_above_wall` : ouverture qui dépasse de `value` mm le haut de son mur (`object_ids` : l'ouverture), coffre extérieur et linteau comptés comme à la pose ; le haut du mur compte son pignon, la toiture qu'il suit et la lucarne pendante qui le prolonge ; `dormer_wall_missing` : lucarne pendante `dormer_id` sans mur de façade sous elle (`object_ids` : la toiture) ; repris par `checks.run`
- L'ouverture n'est jamais supprimée : la lucarne ne l'a pas créée
- Erreurs : `doc_not_found`, `level_not_found`

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `issues` | tableau de Issue | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command roof.check '{}'
```

Sortie de la commande :

```json
{
  "issues": []
}
```

Schéma : [`commands/roof.check.schema.json`](commands/roof.check.schema.json)

### `roof.delete`

**write** : Supprime une toiture ; les murs pignons reprennent leur hauteur.

- En bref : entrée `{doc, roof_id}` ; sortie `{}` ; les murs pignons reprennent leur hauteur ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `roof_not_found`
- Story : S15.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `roof_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `roof_not_found`.

Schéma : [`commands/roof.delete.schema.json`](commands/roof.delete.schema.json)

### `roof.edge.set`

**write** : Fait d'un côté de la toiture un égout, un pignon ou une croupe ; la toiture suit alors le vrai contour des murs.

- En bref : entrée `{doc, roof_id, edge_index, kind: "eave"|"gable"|"hip"}` ; fait du côté un égout, un pignon (vertical, mur prolongé) ou une croupe ; sortie `{roof_id, warnings}` ; inverse : `roof.restore`
- Un pignon plus haut qu'une aile voisine continue au-dessus du toit de l'aile, qui passe sous son débord jusqu'au mur ; une autre marche entre deux pans (pentes différentes sur une façade brisée) est fermée par un panneau de la couleur du toit. En 3D, façade, coupe et impression 3D ; la bande de toit sous le débord compte dans la surface de couverture (`takeoff.compute`) et figure dans `roof.list` (`tucked`), son bout d'égout n'est pas compté ; les surfaces de mur ne comptent ni le mur prolongé ni les pignons
- Erreurs : `doc_not_found`, `roof_not_found`, `edge_not_found`, `no_exterior_walls`
- Story : S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `edge_index` | entier (min 0) | oui | Numéro du côté (`roof.list` : `edges`). |
| `kind` | `eave`, `gable`, `hip` | oui | `eave` (égout), `gable` (pignon) ou `hip` (croupe). |
| `roof_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `hidden_openings` | tableau de HiddenOpening | non | Ouvertures de la maison que cache un toit d'annexe. |
| `roof_id` | texte | oui |  |
| `wall_ids` | tableau de texte | non | À la pose ou au changement de bâtiment : murs du bâtiment couvert. |
| `warnings` | tableau de texte | oui | `roof_simplified` : contour non rectangulaire, toiture posée sur le rectangle englobant orienté ; `roof_sides_ignored` : ses réglages par côté ne s'appliquent pas ; `roof_overlap` : ce bâtiment a déjà une toiture ; `roof_building_open` : ses murs ne se referment pas ; `roof_small_part` : elle ne couvre qu'une petite pièce fermée d'un bâtiment resté ouvert ; `roof_walls_uncovered` : un bâtiment fermé du niveau n'a pas de toiture ; `dormer_out_of_plane`, `opening_out_of_plane` : lucarne ou fenêtre sortie de son pan, pas dessinée ; `dormer_wall_missing` : lucarne pendante sans mur de façade sous elle ; `terrace_below_level` : terrasse rentrante au plancher d'un étage plein ; `roof_hides_opening` : ce toit d'annexe passe devant une fenêtre de la maison ; `roof_drains_to_house` : son eau arrive contre la maison, il lui faut un chéneau. |

Erreurs : `command_not_found`, `doc_not_found`, `edge_not_found`, `invalid_input`, `no_exterior_walls`, `roof_not_found`.

Schéma : [`commands/roof.edge.set.schema.json`](commands/roof.edge.set.schema.json)

### `roof.generate`

**write** : Génère une toiture à une, deux ou quatre pentes sur les murs extérieurs d'un niveau, ou sur les pièces d'une annexe contre la maison : pente en degrés ou en pourcentage, débords d'égout et de rive, épaisseur du complexe ; les murs pignons montent jusqu'au rampant.

- En bref : entrée `{doc, level_id, shape: "gable"|"hip"|"shed", pitch_deg? | pitch_pct?, ridge_direction_deg?, eave_overhang?, verge_overhang?, thickness?, base_height?, wall_ids? | room_ids?, fall? | high_side?, roof_id?}` (défauts : 35°, ou 15° pour `shed`, égout 400, rive 200, complexe 250 mm, base = haut du plus haut mur extérieur du bâtiment couvert) ; contour non rectangulaire : toiture sur le rectangle englobant orienté et avertissement `roof_simplified`, avec `roof_sides_ignored` si des réglages par côté ne s'appliquent pas ; deux pans : faîtage parallèle au plus grand côté sauf direction donnée, murs pignons prolongés jusqu'à la sous-face ; sortie `{roof_id, warnings}` ; inverse : `roof.restore`
- `shed` : un seul pan (S15.15). `high_side` choisit son côté haut ; sans lui, c'est le côté contre la maison, à défaut le plus long. La hauteur de base est celle du côté bas
- `room_ids` : pièces fermées d'une annexe, qui se touchent toutes. Le toit s'arrête contre la maison. À une pente, `fall` donne le sens de l'eau : `outward` (vers l'extérieur, d'office) ou `inward` (vers la maison, la façade de l'annexe est alors plus haute que le raccord). À deux pentes, le faîtage part de la maison à angle droit
- `roof_hides_opening` : le toit d'annexe passe devant une ouverture de la maison, nommée dans `hidden_openings` ; rien n'est bloqué. `roof_drains_to_house` : l'eau arrive contre la maison, conseil de prévoir un chéneau. `roof_rooms_apart` : les pièces ne se touchent plus ou ne sont plus fermées, le toit n'est plus dessiné
- Hors périmètre : un toit d'annexe qui entre dans le toit de la maison, avec des noues entre les deux
- Bâtiment couvert : celui des murs `wall_ids` s'ils sont donnés (un seul suffit ; ni un muret, ni des murs de deux bâtiments), sinon le plus grand bâtiment fermé du niveau encore sans toiture ; à surface égale, le plus à gauche, puis le plus bas. S'ils sont tous couverts, le plus grand, avec l'avertissement `roof_overlap`. Sans bâtiment fermé (deux pignons seuls, un auvent), tous les murs extérieurs portent le toit. Un muret, un mur ou une annexe détachés ne l'agrandissent pas, un mur de jardin accolé non plus : un mur qui ne borde aucune pièce fermée n'est pas du bâtiment
- La toiture retient les murs de son bâtiment (`walls`, rendus à la pose dans `wall_ids`) : elle le garde quand un autre devient plus grand. Un jeu entre murs d'au plus 50 mm, l'accrochage par défaut du dessin, n'ouvre pas le bâtiment ; au-delà, ou après la suppression d'un mur, la toiture reste en place avec `roof_building_open`
- Murs du bâtiment tous supprimés : la toiture n'est plus calculée (`no_exterior_walls` dans `roof.list`, avis `roof_walls_missing` dans l'interface). Elle ne va jamais d'elle-même sur un autre bâtiment ; elle revient, avec ses lucarnes, quand une maison se referme à l'endroit retenu dans `Roof.place`
- `roof_walls_uncovered`, sur la toiture la plus récente du niveau : un bâtiment fermé n'est sous aucune toiture, ou une maison ouverte plus grande que ce qui est couvert ; un muret ou un mur isolé ne donne pas d'avis
- Un mur mitoyen qui continue derrière la maison s'arrête à la dernière pièce : la toiture ne couvre pas la cour. Une petite pièce dans une maison ouverte bien plus grande n'est qu'un placard (moins de 6 m²) ou un bureau dans l'angle d'un hangar (moins de 12 m², si ses murs vont bien plus loin) ; ces seuils sont un choix du projet
- Murs accolés qui ne ferment aucune pièce (porche, auvent) : ils sont couverts s'ils sont nommés dans `wall_ids` avec un mur de la maison, à la pose ou par `roof.update`
- `roof_small_part` : la toiture ne couvre qu'une petite pièce fermée, quand les murs accolés, aussi hauts qu'elle, entourent une fois refermés un bâtiment dont elle fait moins de 40 %, et moins de 40 m² ; le bâtiment refermé, elle le couvre en entier
- L'inspecteur propose de couvrir un porche ou un auvent (« Les couvrir aussi ») si ses murs ont au moins 1,80 m et entourent avec la maison une surface qui ne dépasse pas la sienne, ou 40 m² ; un mur de jardin seul n'est pas proposé, mais reste accepté dans `wall_ids`
- Projets d'avant ce choix : une toiture qui ne retient aucun mur (`walls` vide) couvre tous les murs extérieurs du niveau, comme avant, à l'ouverture et quand un mur change. `roof.update` avec `wall_ids` lui donne un bâtiment ; l'inspecteur le propose (« Suivre ce bâtiment »), sauf si une maison ouverte plus grande attend un toit
- La pente se donne en degrés ou en pourcentage, jamais les deux ; l'épaisseur se mesure perpendiculairement au pan ; la sous-face passe par la face extérieure des murs à la hauteur de base
- Erreurs : `doc_not_found`, `level_not_found`, `no_exterior_walls`, `invalid_input` (pente hors de 1 à 80°, deux pentes, débord négatif, épaisseur sous 1 mm, hauteur de base non positive, pièces inconnues, ouvertes ou séparées, `fall` sans une pente ni maison à côté, `high_side` inconnu)
- Bureau : outil « Toit d'annexe », un clic dans la pièce à couvrir ; outil « Toiture » de la palette Structure, sur le niveau actif (forme, pente et débords dans la barre de commande)
- Story : S15.4, S15.15

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base_height` | nombre ou `null` | non | Hauteur de la sous-face au droit de la face extérieure des murs, en mm depuis le dessus du plancher ; par défaut le haut du plus haut mur extérieur du bâtiment couvert. |
| `doc` | texte | oui | Document visé. |
| `eave_overhang` | nombre ou `null` | non | Débord d'égout en mm (400 par défaut). |
| `fall` | `outward`, `inward` ou `null` | non | Toit d'annexe à une pente : `outward` (l'eau s'éloigne de la maison, par défaut) ou `inward` (elle coule vers la maison, dont la façade est alors plus basse que l'annexe). |
| `high_side` | entier ou `null` (min 0) | non | Toit à une pente : numéro du côté haut (`roof.list` : `edges`), à la place de `fall` ; par défaut contre la maison, sinon le plus long côté. |
| `level_id` | texte | oui | Niveau dont les murs extérieurs portent la toiture. |
| `pitch_deg` | nombre ou `null` | non | Pente en degrés (35 par défaut, 15 pour `shed`). |
| `pitch_pct` | nombre ou `null` | non | Pente en pourcentage, à la place de `pitch_deg`. |
| `ridge_direction_deg` | nombre ou `null` | non | Direction du faîtage en degrés (trigonométrique depuis +x) ; par défaut parallèle au plus grand côté. |
| `roof_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `room_ids` | tableau de texte ou `null` | non | Pièces d'une annexe à couvrir (garage accolé, véranda, appentis), voisines entre elles : le toit s'arrête contre le reste du niveau. À la place de `wall_ids`. |
| `shape` | `gable`, `hip`, `shed` | oui | `gable` (deux pans), `hip` (quatre pans) ou `shed` (une pente). |
| `thickness` | nombre ou `null` | non | Épaisseur du complexe en mm, perpendiculaire au pan (250 par défaut). |
| `verge_overhang` | nombre ou `null` | non | Débord de rive en mm (200 par défaut ; deux pans seulement). |
| `wall_ids` | tableau de texte ou `null` | non | Murs du bâtiment à couvrir (un seul suffit) ; par défaut ceux du plus grand bâtiment fermé encore découvert. Des murs accolés qui ne ferment aucune pièce (porche, auvent) s'y ajoutent s'ils sont nommés avec un mur de la maison. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `hidden_openings` | tableau de HiddenOpening | non | Ouvertures de la maison que cache un toit d'annexe. |
| `roof_id` | texte | oui |  |
| `wall_ids` | tableau de texte | non | À la pose ou au changement de bâtiment : murs du bâtiment couvert. |
| `warnings` | tableau de texte | oui | `roof_simplified` : contour non rectangulaire, toiture posée sur le rectangle englobant orienté ; `roof_sides_ignored` : ses réglages par côté ne s'appliquent pas ; `roof_overlap` : ce bâtiment a déjà une toiture ; `roof_building_open` : ses murs ne se referment pas ; `roof_small_part` : elle ne couvre qu'une petite pièce fermée d'un bâtiment resté ouvert ; `roof_walls_uncovered` : un bâtiment fermé du niveau n'a pas de toiture ; `dormer_out_of_plane`, `opening_out_of_plane` : lucarne ou fenêtre sortie de son pan, pas dessinée ; `dormer_wall_missing` : lucarne pendante sans mur de façade sous elle ; `terrace_below_level` : terrasse rentrante au plancher d'un étage plein ; `roof_hides_opening` : ce toit d'annexe passe devant une fenêtre de la maison ; `roof_drains_to_house` : son eau arrive contre la maison, il lui faut un chéneau. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `no_exterior_walls`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command roof.generate '{"high_side":1,"level_id":"01a24f84-4c00-7000-8000-000000000002","pitch_deg":12,"shape":"shed"}'
```

Sortie de la commande :

```json
{
  "roof_id": "01a24f84-4c00-7000-8000-000000000008",
  "wall_ids": [
    "01a24f84-4c00-7000-8000-000000000003",
    "01a24f84-4c00-7000-8000-000000000004",
    "01a24f84-4c00-7000-8000-000000000005",
    "01a24f84-4c00-7000-8000-000000000006"
  ],
  "warnings": []
}
```

Schéma : [`commands/roof.generate.schema.json`](commands/roof.generate.schema.json)

### `roof.handles`

**read** : Renvoie les poignées de la toiture en vue plan : pente de chaque pan, débord de chaque côté et direction du faîtage, avec la commande et le champ que chacune règle.

- En bref : entrée `{doc, roof_id}` ; sortie `{handles: [{kind, point, axis?, center?, command, field, step, base, scale?, range?, range_error?, unit, input, role, plane_index?, side?, value}]}`
- Contrat du moteur de poignées de l'application (`kind` `slide` ou `rotate`, `command`, `field`, `input`), avec la valeur de départ `base` : la valeur envoyée au relâchement est absolue ; `role` : `slope` (une par pan, losange), `eave` ou `verge` (une par côté du contour, carré), `ridge` (toit simple à deux pans seulement, cercle de rotation)
- Toiture simple : `roof.update` (`pitch_deg`, `eave_overhang`, `verge_overhang`, `ridge_direction_deg`) ; toiture par pans : `roof.plane.update` du côté (`slope_deg`, `eave_overhang_mm`, `verge_overhang_mm`)
- Pas : pente 1°, débord 10 mm, faîtage 15° ; pente bornée à 75° (au-delà la borne est gardée et `invalid_slope` signalé)
- Erreurs : `doc_not_found`, `roof_not_found`, `no_exterior_walls`
- Story : S15.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `roof_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `handles` | tableau de RoofHandleOut | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_exterior_walls`, `roof_not_found`.

Schéma : [`commands/roof.handles.schema.json`](commands/roof.handles.schema.json)

### `roof.list`

**read** : Liste les toitures avec leurs pans, leur faîtage, leurs pignons et les plans de plafond rampant dérivés de leur sous-face.

- En bref : entrée `{doc, level_id?}` ; sortie `{roofs: [{roof_id, level_id, roof, computed?, error?}]}` ; `computed` = `{rectangle, edges: [{segment, kind, slope_deg, eave_overhang, verge_overhang}], pans: [{plane_id, slope_deg, pieces: [{outline, heights}], tucked?: [{outline, heights}]}], lines: [{kind, a, b}], dormers: [{id, footprint}], windows: [{id, footprint}], ridge, eave_z, vertical_thickness, gables: [{wall_id, base, top}], ceiling_planes, warnings}` ; `error` = `no_exterior_walls` quand les murs extérieurs ont disparu
- `lines.kind` : `ridge` (faîtage), `hip` (arêtier), `valley` (noue), `rake` (rive), `eave` (égout) ; avertissements `dormer_out_of_plane` et `opening_out_of_plane` quand une lucarne ou une fenêtre sort de son pan après un changement (elle n'est plus dessinée) ; `dormer_wall_missing` quand une lucarne pendante n'a plus de mur de façade sous elle (elle reste dessinée), `terrace_below_level` quand le sol d'une terrasse rentrante est à 1,80 m ou plus sous le haut du mur de façade : elle descend au plancher d'un étage plein
- `ceiling_planes` se passe tel quel à `ceiling.set` (`planes`) pour dériver le plafond rampant des combles de la sous-face (S04.4)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S15.4, S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau ; par défaut tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `roofs` | tableau de ListedRoof | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/roof.list.schema.json`](commands/roof.list.schema.json)

### `roof.pick`

**read** : Renvoie la toiture et le pan sous un point du plan d'un niveau, ou de tout le projet.

- En bref : entrée `{doc, level_id?, point: [x, y]}` ; sortie `{roof_id?, plane_index?, opening_id?}` : toiture, pan, et lucarne ou fenêtre de toit s'il y en a une, sous le point vu de dessus, débords compris (la dernière toiture posée l'emporte) ; sans `level_id`, la toiture la plus haute de tout le projet (S24.23) ; rien hors des toitures
- L'application de bureau s'en sert pour sélectionner une toiture d'un clic en vue plan, quand le clic ne touche qu'une pièce ou rien (murs et objets gardent la priorité)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S15.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau dont on cherche la toiture ; absent : la plus haute de tout le projet. |
| `point` | tableau de nombre | oui | Point du plan `[x, y]`, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `opening_id` | texte ou `null` | non | Lucarne ou fenêtre de toit sous le point. |
| `plane_index` | entier ou `null` (min 0) | non | Numéro du côté qui porte le pan sous le point. |
| `roof_id` | texte ou `null` | non | Toiture sous le point, absente s'il n'y en a pas. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command roof.pick '{"level_id":"01a24f84-4c00-7000-8000-000000000002","point":[5000,4000]}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/roof.pick.schema.json`](commands/roof.pick.schema.json)

### `roof.plane.update`

**write** : Règle un pan de toiture : pente (plus de 0 à 75°), débord d'égout et débord de rive ; faîtages, arêtiers et noues sont recalculés.

- En bref : entrée `{doc, roof_id, plane_id, slope_deg?, eave_overhang_mm?, verge_overhang_mm?}` ; pente du pan (plus de 0, au plus 75°), débord d'égout, débord de rive aux pignons voisins (le plus grand réglé l'emporte) ; sortie `{roof_id, warnings}` ; inverse : `roof.restore`
- Les égouts restent à la même altitude au droit des murs quelles que soient les pentes ; le pan plat (0°) est hors périmètre
- Erreurs : `doc_not_found`, `roof_not_found`, `edge_not_found`, `invalid_slope`, `no_exterior_walls`, `invalid_input`
- Story : S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `eave_overhang_mm` | nombre ou `null` | non | Débord d'égout du pan, en mm. |
| `plane_id` | entier (min 0) | oui | Numéro du côté qui porte le pan. |
| `roof_id` | texte | oui |  |
| `slope_deg` | nombre ou `null` | non | Pente du pan, en degrés (plus de 0, au plus 75). |
| `verge_overhang_mm` | nombre ou `null` | non | Débord de rive aux pignons voisins du pan, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `hidden_openings` | tableau de HiddenOpening | non | Ouvertures de la maison que cache un toit d'annexe. |
| `roof_id` | texte | oui |  |
| `wall_ids` | tableau de texte | non | À la pose ou au changement de bâtiment : murs du bâtiment couvert. |
| `warnings` | tableau de texte | oui | `roof_simplified` : contour non rectangulaire, toiture posée sur le rectangle englobant orienté ; `roof_sides_ignored` : ses réglages par côté ne s'appliquent pas ; `roof_overlap` : ce bâtiment a déjà une toiture ; `roof_building_open` : ses murs ne se referment pas ; `roof_small_part` : elle ne couvre qu'une petite pièce fermée d'un bâtiment resté ouvert ; `roof_walls_uncovered` : un bâtiment fermé du niveau n'a pas de toiture ; `dormer_out_of_plane`, `opening_out_of_plane` : lucarne ou fenêtre sortie de son pan, pas dessinée ; `dormer_wall_missing` : lucarne pendante sans mur de façade sous elle ; `terrace_below_level` : terrasse rentrante au plancher d'un étage plein ; `roof_hides_opening` : ce toit d'annexe passe devant une fenêtre de la maison ; `roof_drains_to_house` : son eau arrive contre la maison, il lui faut un chéneau. |

Erreurs : `command_not_found`, `doc_not_found`, `edge_not_found`, `invalid_input`, `invalid_slope`, `no_exterior_walls`, `roof_not_found`.

Schéma : [`commands/roof.plane.update.schema.json`](commands/roof.plane.update.schema.json)

### `roof.restore`

**write** : Rétablit les toitures d'un niveau (annulation).

- En bref : entrée `{doc, level_id, roofs, walls?: [{wall_id, openings}]}` ; remet les toitures du niveau telles quelles, et les ouvertures des murs données dans `walls` (annulation commune des commandes `roof.*`) ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S15.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `roofs` | tableau de Roof | oui | Toitures du niveau, telles quelles. |
| `walls` | tableau de WallOpenings | non | Ouvertures des murs changées avec la toiture (baies des lucarnes pendantes, S15.6). |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/roof.restore.schema.json`](commands/roof.restore.schema.json)

### `roof.update`

**write** : Modifie une toiture : forme, pente, sens de la pente d'une annexe, pièces couvertes, direction du faîtage, débords, épaisseur, hauteur de base.

- En bref : entrée `{doc, roof_id, shape?, pitch_deg? | pitch_pct?, ridge_direction_deg?, eave_overhang?, verge_overhang?, thickness?, base_height?, wall_ids? | room_ids?, fall? | high_side?, reset?: ["ridge_direction"|"base_height"]}` ; sortie `{roof_id, warnings, wall_ids?}` ; inverse : `roof.restore`
- Avec `wall_ids`, le contour change : chaque côté reprend les réglages de l'ancien côté le plus proche qui regarde du même côté, et les lucarnes et fenêtres de toit restent sur leur pan. Il en va de même quand les murs du bâtiment changent, par exemple un auvent supprimé
- Une maison tournée se comporte comme une maison d'aplomb. Limites connues : deux bâtiments d'orientations différentes dont les rectangles englobants se touchent, et une façade arrière en biais ou des mitoyens inclinés (ticket #751)
- `wall_ids` change le bâtiment couvert, avec les mêmes règles que `roof.generate`
- `room_ids` change les pièces couvertes ; une liste vide rend à la toiture tout son bâtiment. `fall` et `high_side` tournent un toit à une pente (S15.15). Passer d'une pente à plusieurs, ou l'inverse, oublie les réglages par côté
- Erreurs : `doc_not_found`, `roof_not_found`, `no_exterior_walls`, `invalid_input`
- Story : S15.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base_height` | nombre ou `null` | non |  |
| `doc` | texte | oui | Document visé. |
| `eave_overhang` | nombre ou `null` | non |  |
| `fall` | `outward`, `inward` ou `null` | non | Toit d'annexe à une pente : `outward` (l'eau s'éloigne de la maison) ou `inward` (elle coule vers la maison, dont la façade est alors plus basse que l'annexe). |
| `high_side` | entier ou `null` (min 0) | non | Toit à une pente : numéro du côté haut (`roof.list` : `edges`), à la place de `fall`. |
| `pitch_deg` | nombre ou `null` | non |  |
| `pitch_pct` | nombre ou `null` | non |  |
| `reset` | tableau de `ridge_direction`, `base_height` | non | Paramètres à rendre automatiques : `ridge_direction`, `base_height`. |
| `ridge_direction_deg` | nombre ou `null` | non |  |
| `roof_id` | texte | oui |  |
| `room_ids` | tableau de texte ou `null` | non | Pièces d'une annexe à couvrir (garage accolé, véranda, appentis), voisines entre elles : le toit s'arrête contre le reste du niveau. Une liste vide rend à la toiture tout son bâtiment. |
| `shape` | `gable`, `hip`, `shed` ou `null` | non |  |
| `thickness` | nombre ou `null` | non |  |
| `verge_overhang` | nombre ou `null` | non |  |
| `wall_ids` | tableau de texte ou `null` | non | Murs du bâtiment à couvrir désormais, comme pour `roof.generate`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `hidden_openings` | tableau de HiddenOpening | non | Ouvertures de la maison que cache un toit d'annexe. |
| `roof_id` | texte | oui |  |
| `wall_ids` | tableau de texte | non | À la pose ou au changement de bâtiment : murs du bâtiment couvert. |
| `warnings` | tableau de texte | oui | `roof_simplified` : contour non rectangulaire, toiture posée sur le rectangle englobant orienté ; `roof_sides_ignored` : ses réglages par côté ne s'appliquent pas ; `roof_overlap` : ce bâtiment a déjà une toiture ; `roof_building_open` : ses murs ne se referment pas ; `roof_small_part` : elle ne couvre qu'une petite pièce fermée d'un bâtiment resté ouvert ; `roof_walls_uncovered` : un bâtiment fermé du niveau n'a pas de toiture ; `dormer_out_of_plane`, `opening_out_of_plane` : lucarne ou fenêtre sortie de son pan, pas dessinée ; `dormer_wall_missing` : lucarne pendante sans mur de façade sous elle ; `terrace_below_level` : terrasse rentrante au plancher d'un étage plein ; `roof_hides_opening` : ce toit d'annexe passe devant une fenêtre de la maison ; `roof_drains_to_house` : son eau arrive contre la maison, il lui faut un chéneau. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_exterior_walls`, `roof_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command roof.update '{"pitch_deg":12,"roof_id":"01a24f84-4c00-7000-8000-000000000008","shape":"shed"}'
```

Sortie de la commande :

```json
{
  "roof_id": "01a24f84-4c00-7000-8000-000000000008",
  "warnings": []
}
```

Schéma : [`commands/roof.update.schema.json`](commands/roof.update.schema.json)

## Lucarnes et fenêtres de toit (`roof_opening.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `roof_opening.types` | read | Liste les types de lucarnes et de fenêtres de toit posables, avec leurs dimensions de départ. |

### `roof_opening.types`

**read** : Liste les types de lucarnes et de fenêtres de toit posables, avec leurs dimensions de départ.

- En bref : entrée `{}` ; sortie `{dormers: [{kind, name_key, icon, width_mm, height_mm}], placements: [{placement, name_key, icon, action_key?}], windows: [{operation, name_key, icon, width_mm, height_mm}]}` ; `name_key` = clé de traduction, `icon` = dessin du manifeste des icônes, dimensions de départ en mm ; `placement` : `roof` (sur le toit), `wall` (à l'aplomb du mur) ou `hanging` (pendante) ; `action_key` : nom de l'action qui amène une lucarne posée à cette position, qui ne se garde pas (`wall`)
- Les outils Lucarne et Fenêtre de toit lisent cette liste : un type ajouté ici apparaît dans l'interface
- Erreurs : aucune
- Story : S15.10

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dormers` | tableau de DormerType | oui | Formes de lucarne, les plus courantes d'abord. |
| `placements` | tableau de DormerPlacementType | oui |  |
| `windows` | tableau de WindowType | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command roof_opening.types '{}'
```

Sortie de la commande :

```json
{
  "dormers": [
    {
      "height_mm": 1000.0,
      "icon": "dormer-gable",
      "kind": "gable",
      "name_key": "dormer-kind-gable",
      "width_mm": 1200.0
    },
    {
      "height_mm": 1000.0,
      "icon": "dormer-hip",
      "kind": "hip",
      "name_key": "dormer-kind-hip",
      "width_mm": 1200.0
    },
    {
      "height_mm": 900.0,
      "icon": "dormer-shed",
      "kind": "shed",
      "name_key": "dormer-kind-shed",
      "width_mm": 1800.0
    },
    {
      "height_mm": 700.0,
      "icon": "dormer-reverse",
      "kind": "reverse",
      "name_key": "dormer-kind-reverse",
      "width_mm": 1000.0
    },
    {
      "height_mm": 1000.0,
      "icon": "dormer-half-hip",
      "kind": "half_hip",
      "name_key": "dormer-kind-half-hip",
      "width_mm": 1200.0
    },
    {
      "height_mm": 900.0,
      "icon": "dormer-trapezoid",
      "kind": "trapezoid",
      "name_key": "dormer-kind-trapezoid",
      "width_mm": 1200.0
    },
    {
      "height_mm": 1200.0,
      "icon": "dormer-pediment",
      "kind": "pediment",
      "name_key": "dormer-kind-pediment",
      "width_mm": 1200.0
    },
    {
      "height_mm": 900.0,
      "icon": "dormer-arched",
      "kind": "arched",
      "name_key": "dormer-kind-arched",
      "width_mm": 1200.0
    },
    {
      "height_mm": 600.0,
      "icon": "dormer-oculus",
      "kind": "oculus",
      "name_key": "dormer-kind-oculus",
      "width_mm": 600.0
    },
    {
      "height_mm": 400.0,
      "icon": "dormer-vent",
      "kind": "vent",
      "name_key": "dormer-kind-vent",
      "width_mm": 600.0
    }
  ],
  "placements": [
    {
      "icon": "dormer-on-roof",
      "name_key": "dormer-placement-roof",
      "placement": "roof"
    },
    {
      "action_key": "dormer-placement-wall-action",
      "icon": "dormer-on-wall",
      "name_key": "dormer-placement-wall",
      "placement": "wall"
    },
    {
      "icon": "dormer-on-hanging",
      "name_key": "dormer-placement-hanging",
      "placement": "hanging"
    },
    {
      "icon": "dormer-on-recessed",
      "name_key": "dormer-placement-recessed",
      "placement": "recessed"
    }
  ],
  "windows": [
    {
      "height_mm": 980.0,
      "icon": "roof-window-pivot",
      "name_key": "roof-window-operation-pivot",
      "operation": "pivot",
      "width_mm": 780.0
    },
    {
      "height_mm": 980.0,
      "icon": "roof-window-top-hung",
      "name_key": "roof-window-operation-top-hung",
      "operation": "top_hung",
      "width_mm": 780.0
    },
    {
      "height_mm": 980.0,
      "icon": "roof-window-fixed",
      "name_key": "roof-window-operation-fixed",
      "operation": "fixed",
      "width_mm": 780.0
    },
    {
      "height_mm": 1800.0,
      "icon": "roof-window-glazed-roof",
      "name_key": "roof-window-operation-glazed-roof",
      "operation": "glazed_roof",
      "width_mm": 3000.0
    },
    {
      "height_mm": 2500.0,
      "icon": "roof-window-balcony",
      "name_key": "roof-window-operation-balcony",
      "operation": "balcony",
      "width_mm": 940.0
    }
  ]
}
```

Schéma : [`commands/roof_opening.types.schema.json`](commands/roof_opening.types.schema.json)

## Fenêtres de toit (`roof_window.*`)

Fenêtres posées dans la pente d'un pan, qu'elles percent (S15.1).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `roof_window.delete` | write | Retire une fenêtre de toit ; le pan n'est plus percé. |
| `roof_window.place` | write | Perce un pan de toiture d'une fenêtre de toit aux dimensions données. |
| `roof_window.update` | write | Modifie une fenêtre de toit : pan, position, dimensions, type et angle d'ouverture. |

### `roof_window.delete`

**write** : Retire une fenêtre de toit ; le pan n'est plus percé.

- En bref : entrée `{doc, window_id}` ; sortie `{}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `opening_not_found`
- Story : S15.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `window_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`.

Schéma : [`commands/roof_window.delete.schema.json`](commands/roof_window.delete.schema.json)

### `roof_window.place`

**write** : Perce un pan de toiture d'une fenêtre de toit aux dimensions données.

- En bref : entrée `{doc, roof_id, plane_id, position: [x, y], width_mm, height_mm, operation?, open_deg?, columns?, rows?, gap_mm?, mullion_mm?, window_id?}` ; `operation` = `fixed` (défaut), `pivot` (à rotation, axe à mi-hauteur), `top_hung` (à projection, axe en haut), `glazed_roof` (verrière fixe d'un seul tenant : `columns` = ses travées, d'environ 750 mm par défaut, séparées par des montants de `mullion_mm`, 50 par défaut, qui prennent moins de la moitié de la largeur) ou `balcony` (fenêtre balcon : partie haute à projection, partie basse, 40 % de la hauteur, verticale quand la fenêtre est ouverte ; garde-corps non contrôlé) ; ces deux dernières refusent `rows` > 1, et `mullion_mm` ne vaut que pour une verrière ; `open_deg` = ouvrant dessiné ouvert, de 0 à 45°, refusé sur une fenêtre fixe ; `columns` et `rows` (1 à 10) = fenêtres identiques côte à côte et superposées, séparées de `gap_mm` (100 par défaut, 10 000 au plus, refusé sur une fenêtre seule) et traitées comme un seul objet ; `position` = centre en plan, du groupe entier s'il y en a un, largeur le long de l'égout, hauteur dans la pente (emprise en plan : hauteur × cos de la pente) ; sortie `{window_id}` ; inverse : `roof.restore`
- Erreurs : `doc_not_found`, `roof_not_found`, `opening_out_of_plane`, `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `no_exterior_walls`, `invalid_input`
- Story : S15.1, S15.8, S15.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `columns` | entier ou `null` (min 1, max 10) | non | Fenêtres identiques côte à côte le long de l'égout, de 1 (défaut) à 10. Pour une verrière, ses travées : par défaut, d'environ 750 mm. |
| `doc` | texte | oui | Document visé. |
| `gap_mm` | nombre ou `null` (min 0.0, max 10000.0) | non | Écart entre deux cadres du groupe, dans le plan du pan, de 0 à 10 000 mm ; 100 par défaut. Refusé sur une fenêtre seule. |
| `height_mm` | nombre | oui | Hauteur dans la pente, en mm. |
| `mullion_mm` | nombre ou `null` | non | Largeur des montants d'une verrière, en mm ; 50 par défaut. |
| `open_deg` | nombre ou `null` (min 0.0, max 45.0) | non | Angle de l'ouvrant dessiné ouvert, de 0 à 45° ; refusé sur une fenêtre fixe ou une verrière. La partie basse d'une fenêtre balcon ouverte est verticale. |
| `operation` | `fixed`, `pivot`, `top_hung`, `glazed_roof`, `balcony` ou `null` | non | `fixed` (défaut), `pivot` (à rotation), `top_hung` (à projection), `glazed_roof` (verrière fixe d'un seul tenant) ou `balcony` (fenêtre balcon : partie haute à projection, partie basse relevable). |
| `plane_id` | entier (min 0) | oui | Numéro du côté qui porte le pan percé. |
| `position` | tableau de nombre | oui | Centre de la fenêtre, en plan `[x, y]`. |
| `roof_id` | texte | oui |  |
| `rows` | entier ou `null` (min 1, max 10) | non | Fenêtres identiques superposées dans la pente, de 1 (défaut) à 10 ; 1 seul rang pour une verrière ou une fenêtre balcon. |
| `width_mm` | nombre | oui | Largeur le long de l'égout, en mm. |
| `window_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `window_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_exterior_walls`, `opening_out_of_plane`, `roof_not_found`, `roof_opening_overlap`.

Schéma : [`commands/roof_window.place.schema.json`](commands/roof_window.place.schema.json)

### `roof_window.update`

**write** : Modifie une fenêtre de toit : pan, position, dimensions, type et angle d'ouverture.

- En bref : entrée `{doc, window_id, plane_id?, position?, width_mm?, height_mm?, operation?, open_deg?, columns?, rows?, gap_mm?, mullion_mm?}` (champs de `roof_window.place`, absents : inchangés) ; `open_deg: 0` ou `operation: "fixed"` referme la fenêtre ; sortie `{window_id}` ; inverse : `roof.restore`
- L'angle d'ouverture sert au dessin : ni les surfaces ni les métrés n'en dépendent
- Erreurs : `doc_not_found`, `window_not_found`, `opening_out_of_plane`, `roof_opening_overlap` (place déjà prise par une autre lucarne ou fenêtre de toit), `no_exterior_walls`, `invalid_input`
- Story : S15.8, S15.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `columns` | entier ou `null` (min 1, max 10) | non | Fenêtres identiques côte à côte le long de l'égout, de 1 (défaut) à 10. Pour une verrière, ses travées : par défaut, d'environ 750 mm. |
| `doc` | texte | oui | Document visé. |
| `gap_mm` | nombre ou `null` (min 0.0, max 10000.0) | non | Écart entre deux cadres du groupe, dans le plan du pan, de 0 à 10 000 mm ; 100 par défaut. Refusé sur une fenêtre seule. |
| `height_mm` | nombre ou `null` | non | Hauteur dans la pente, en mm. |
| `mullion_mm` | nombre ou `null` | non | Largeur des montants d'une verrière, en mm ; 50 par défaut. |
| `open_deg` | nombre ou `null` (min 0.0, max 45.0) | non | Angle de l'ouvrant dessiné ouvert, de 0 à 45° ; refusé sur une fenêtre fixe ou une verrière. La partie basse d'une fenêtre balcon ouverte est verticale. |
| `operation` | `fixed`, `pivot`, `top_hung`, `glazed_roof`, `balcony` ou `null` | non | `fixed` (défaut), `pivot` (à rotation), `top_hung` (à projection), `glazed_roof` (verrière fixe d'un seul tenant) ou `balcony` (fenêtre balcon : partie haute à projection, partie basse relevable). |
| `plane_id` | entier ou `null` (min 0) | non | Numéro du côté qui porte le pan percé. |
| `position` | tableau de nombre ou `null` | non | Centre de la fenêtre, en plan `[x, y]`. |
| `rows` | entier ou `null` (min 1, max 10) | non | Fenêtres identiques superposées dans la pente, de 1 (défaut) à 10 ; 1 seul rang pour une verrière ou une fenêtre balcon. |
| `width_mm` | nombre ou `null` | non | Largeur le long de l'égout, en mm. |
| `window_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `window_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_exterior_walls`, `opening_out_of_plane`, `roof_opening_overlap`, `window_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command roof_window.update '{"open_deg":30,"operation":"pivot","window_id":"01a24f84-4c00-7000-8000-0000000000f1"}'
```

Sortie de la commande :

```json
{
  "window_id": "01a24f84-4c00-7000-8000-0000000000f1"
}
```

Schéma : [`commands/roof_window.update.schema.json`](commands/roof_window.update.schema.json)

## Pièces (`room.*`)

Une pièce est un espace d'un niveau fermé par des murs, cloisons ou doublages ; son contour suit
leurs faces intérieures (anneau extérieur puis trous : un poteau ou un mur isolé dans la pièce en
est un trou). Une porte ou une fenêtre ne relie pas deux pièces. Les pièces sont recalculées
automatiquement après toute commande qui change les limites d'un niveau, dans la même opération
d'historique : annuler remet les pièces d'avant, noms compris. Une pièce garde son identifiant
tant qu'elle recouvre le plus sa version précédente : coupée en deux, la plus grande partie le
garde ; deux pièces fusionnées, la plus grande le garde. Une pièce dont l'espace n'est plus fermé
reste, état `not_closed`, avec son dernier contour. Nom par défaut « Pièce N » dans la langue du
projet. Usages : `living`, `dining`, `kitchen`, `bedroom`, `office`, `bathroom`, `shower_room`,
`wc`, `hallway`, `entrance`, `laundry`, `storage`, `dressing`, `garage`, `cellar`, `attic`,
`technical_room`, `veranda`, `other` (libellés `room-usage-*`).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `room.detect` | write | Recalcule les pièces d'un niveau depuis les murs, cloisons et doublages en gardant les identifiants. |
| `room.list` | read | Liste les pièces avec leur nom, leur usage, leur contour et leur état. |
| `room.restore` | write | Remet les pièces d'un niveau telles qu'elles étaient (annulation). |
| `room.set_heated` | write | Indique si des pièces sont chauffées ou non. |
| `room.update` | write | Modifie le nom, l'usage ou la couleur d'une pièce. |

### `room.detect`

**write** : Recalcule les pièces d'un niveau depuis les murs, cloisons et doublages en gardant les identifiants.

- En bref : entrée `{doc, level_id}` ; recalcule les pièces du niveau en gardant identifiants, noms et usages ; un petit local fermé dessiné dans une pièce ouverte est une nouvelle pièce, retirée du contour de la grande ; sortie `{created, updated, unclosed}` ; inverse : `room.restore`
- Story : S05.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui | Niveau dont les pièces sont recalculées. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `created` | tableau de texte | oui | Pièces nouvelles. |
| `unclosed` | tableau de texte | oui | Pièces dont l'espace n'est plus fermé (REQ-05). |
| `updated` | tableau de texte | oui | Pièces gardées, contour recalculé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/room.detect.schema.json`](commands/room.detect.schema.json)

### `room.list`

**read** : Liste les pièces avec leur nom, leur usage, leur contour et leur état.

- En bref : entrée `{doc, level_id?, phase?}` ; sortie `{rooms: [{room_id, level_id, name, usage?, color?, polygon, state}]}` ; `polygon` = anneau extérieur puis trous, `state` = `closed` ou `not_closed`
- `phase` (S16.1) : pièces selon l'état de cette phase, recalculées avec les seuls murs qu'elle montre ; le modèle n'est pas changé.
- Story : S05.1, S16.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement les pièces de ce niveau. |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Pièces selon l'état d'une phase (S16.1/REQ-09) : `existing`, `demolition`, `project` ou `overlay` ; absente : pièces du modèle. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rooms` | tableau de ListedRoom | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/room.list.schema.json`](commands/room.list.schema.json)

### `room.restore`

**write** : Remet les pièces d'un niveau telles qu'elles étaient (annulation).

- En bref : entrée `{doc, level_id, rooms, room_counter}` ; remet les pièces d'un niveau telles quelles ; sert d'annulation ; sortie `{}` ; inverse : `room.restore`
- Story : S05.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `room_counter` | entier (min 0) | oui | Compteur de pièces du niveau. |
| `rooms` | tableau de Room | oui | Pièces du niveau, telles quelles. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/room.restore.schema.json`](commands/room.restore.schema.json)

### `room.set_heated`

**write** : Indique si des pièces sont chauffées ou non.

- En bref : entrée `{doc, room_ids, heated}` ; enregistre l'état chauffé des pièces dans `thermal.heated_rooms` ; une pièce sans état donné est chauffée, sauf usage garage, cave, combles ou véranda ou, sans usage, dans un niveau de cave, de sous-sol ou de combles ; une pièce coupée en deux garde son état (donné, ou par son usage) ; sortie `{}` ; inverse : `thermal.restore`
- Erreurs : `doc_not_found`, `room_not_found`, `invalid_input`
- Story : S19.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `heated` | booléen | oui |  |
| `room_ids` | tableau de texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `room_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command room.set_heated '{"heated":false,"room_ids":["eb8855fc-0dac-88ed-b9a8-6c27f9cbecb8"]}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/room.set_heated.schema.json`](commands/room.set_heated.schema.json)

### `room.update`

**write** : Modifie le nom, l'usage ou la couleur d'une pièce.

- En bref : entrée `{doc, room_id, name?, usage?, color?: "#rrggbb"}` ; sortie `{room_id}` ; inverse : `room.restore`
- Erreurs : `doc_not_found`, `room_not_found`, `invalid_input` (nom vide, usage inconnu, couleur mal formée)
- Story : S05.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `color` | texte ou `null` | non | Couleur `#rrggbb`. |
| `doc` | texte | oui | Document visé. |
| `name` | texte ou `null` | non |  |
| `room_id` | texte | oui |  |
| `usage` | `living`, `dining`, `kitchen`, `bedroom`, `office`, `bathroom`, `shower_room`, `wc`, `hallway`, `entrance`, `laundry`, `storage`, `dressing`, `garage`, `cellar`, `attic`, `technical_room`, `veranda`, `other` ou `null` | non | Usage de la pièce (liste fermée, libellés traduits). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `room_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `room_not_found`.

Schéma : [`commands/room.update.schema.json`](commands/room.update.schema.json)

## Étiquettes de pièces (`room_label.*`)

Chaque pièce porte en plan une étiquette dont le texte est recalculé à chaque lecture : il suit
toujours le nom, le contour et le plafond de la pièce. Champs possibles, une ligne chacun dans
l'ordre du style : `name`, `floor_area` (surface au sol), `habitable_area` (surface habitable selon
la règle du pays, ligne omise sans règle), `height` (hauteur sous plafond ; minimale et maximale
sous un plafond rampant, `h 1,00–2,60 m`). Surfaces en m² à deux décimales, séparateur décimal de
la langue du projet (`20,00 m²` en français, `20.00 m²` en anglais). L'étiquette se place au point
intérieur le plus éloigné des bords de la pièce, sauf si elle a été déplacée ; une étiquette
déplacée qui se retrouve hors de sa pièce après un changement des murs redevient automatique, dans
la même opération d'historique. Le style est rangé par niveau (vue plan) ; par défaut : nom et
surface au sol, police normale, 2,5 mm, sans cadre. La taille est en mm papier : le texte imprimé
garde la même hauteur à toutes les échelles. Libellés : clés `label-room-*`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `room_label.list` | read | Liste les étiquettes de pièces avec leur position et leurs lignes de texte. |
| `room_label.move` | write | Place l'étiquette d'une pièce en un point de la pièce, ou la remet en position automatique. |
| `room_label.restore` | write | Remet les styles d'étiquettes de pièces tels qu'ils étaient (annulation). |
| `room_label.style` | write | Règle les étiquettes de pièces d'une vue : champs affichés, police, taille en mm papier et cadre. |

### `room_label.list`

**read** : Liste les étiquettes de pièces avec leur position et leurs lignes de texte.

- En bref : lecture ; entrée `{doc, level_id?}` ; sortie `{levels: [{level_id, style, labels: [{room_id, level_id, point, moved, lines}]}]}` ; `lines` : textes affichés, dans l'ordre des champs du style
- Story : S05.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement les étiquettes de ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `levels` | tableau de LevelLabels | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/room_label.list.schema.json`](commands/room_label.list.schema.json)

### `room_label.move`

**write** : Place l'étiquette d'une pièce en un point de la pièce, ou la remet en position automatique.

- En bref : entrée `{doc, room_id, point: [x, y] | null}` ; `null` remet la position automatique ; sortie `{room_id}` ; inverse : `room_label.move` avec la position précédente (`null` = automatique)
- Position automatique : au milieu de la pièce ; au rendu, l'étiquette s'écarte au plus près là où elle ne croise ni cote, ni repère, ni symbole, à défaut là où elle en croise le moins
- Erreurs : `doc_not_found`, `room_not_found`, `point_outside_room`
- Story : S05.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `point` | tableau de nombre ou `null` | non | Nouveau centre de l'étiquette `[x, y]` en mm, dans la pièce ; `null` : position automatique. |
| `room_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `room_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `point_outside_room`, `room_not_found`.

Schéma : [`commands/room_label.move.schema.json`](commands/room_label.move.schema.json)

### `room_label.restore`

**write** : Remet les styles d'étiquettes de pièces tels qu'ils étaient (annulation).

- En bref : entrée `{doc, room_labels}` ; remet les styles d'étiquettes par niveau ; sert d'annulation ; sortie `{}` ; inverse : `room_label.restore`
- Story : S05.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `room_labels` | objet | oui | Styles d'étiquettes des vues plan, par niveau, à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/room_label.restore.schema.json`](commands/room_label.restore.schema.json)

### `room_label.style`

**write** : Règle les étiquettes de pièces d'une vue : champs affichés, police, taille en mm papier et cadre.

- En bref : entrée `{doc, view_id?, fields: ["name"|"floor_area"|"habitable_area"|"height"], font?: "regular"|"bold", size_mm?, frame?: bool}` ; `view_id` : vue plan (`plan` par défaut) ou vue enregistrée, le style vaut pour son niveau ; `font`, `size_mm`, `frame` absents : inchangés ; sortie `{count}` (étiquettes du niveau) ; inverse : `room_label.restore`
- Erreurs : `doc_not_found`, `view_not_found`, `invalid_input` (aucun champ, champ en double, taille nulle ou négative)
- Story : S05.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `fields` | tableau de `name`, `floor_area`, `habitable_area`, `height` | oui | Champs affichés, une ligne chacun dans cet ordre : `name`, `floor_area`, `habitable_area`, `height`. |
| `font` | `regular`, `bold` ou `null` | non | Police : `regular` ou `bold` ; absente : inchangée. |
| `frame` | booléen ou `null` | non | Cadre autour des étiquettes ; absent : inchangé. |
| `size_mm` | nombre ou `null` | non | Hauteur des textes en mm sur le papier ; absente : inchangée. |
| `view_id` | texte | non | Vue plan (`plan` par défaut) ou vue enregistrée : le style vaut pour son niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre d'étiquettes de la vue concernées. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/room_label.style.schema.json`](commands/room_label.style.schema.json)

## Règles (`rules.*`)

Référentiel de règles sourcées : aucune valeur réglementaire n'est écrite dans le code (INV-7).
Une règle a un identifiant `pays.domaine.nom` (`fr.surface.habitable`), un résumé reformulé par
langue et des versions datées (`valid_from` inclus, `valid_until` exclu), chacune avec ses
paramètres, sa source (texte, article, version, lien) et son statut : `verified` (date et nom de la
personne qui l'a vérifiée sur le texte officiel) ou `unverified`. Tout résultat calculé avec une
règle non vérifiée porte l'avertissement `rule_unverified`. Une règle absente pour un pays ou une
date n'a jamais de valeur par défaut (`rule_missing_for_country`). Les règles sont rangées en packs
par juridiction (S23.1) : un dossier `data/rules/<juridiction>/` avec un manifeste `pack.json`
(validé par `data/rules/pack.schema.json` : juridiction ISO 3166-1 alpha-2 ou ISO 3166-2, parent
éventuel, version, date de publication, langues, domaines) et un fichier `<domaine>.json` par
domaine (validé par `data/rules/schema.json`, voir `data/rules/README.md`). Chaque règle porte au
moins un cas de test, exécuté à chaque chargement. Une région hérite des règles de son parent (par
défaut son pays) et les surcharge à identifiant égal ; la juridiction se résout d'abord, la date
ensuite. Les sorties portent `jurisdiction`, le pack qui a servi la règle. Une règle de l'art (usage de la profession, non obligatoire) porte
`nature: "practice"` ; par défaut `regulation`. Date de référence : le jour même.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `rules.check` | read | Contrôle le projet avec les règles de son pays et renvoie les écarts et les objets concernés. |
| `rules.explain` | read | Explique une règle : résumé reformulé, paramètres, source officielle et lien. |
| `rules.get` | read | Renvoie une règle dans sa version en vigueur à une date : paramètres, source, statut. |
| `rules.list` | read | Liste les règles du référentiel (pays, domaine, statut de vérification). |
| `rules.packs.list` | read | Liste les packs de règles chargés : juridiction, parent, version, date de publication, nombre de règles et de règles vérifiées. |
| `rules.packs.load` | session | Charge à chaud un pack de règles depuis son dossier (manifeste pack.json et un fichier par domaine), sans redémarrer. |

### `rules.check`

**read** : Contrôle le projet avec les règles de son pays et renvoie les écarts et les objets concernés.

- En bref : entrée `{doc, domains?}` ; évalue les contrôles des règles du pays du projet ; sortie `{findings: [{rule_id, jurisdiction, severity, message_key, object_ids, values: {property, value, limit, unit?}}], warnings, evaluated: [{rule_id, status, objects}], not_evaluated: [{rule_id, status, checked_by?}], out_of_profile: [{rule_id, status, profiles, note_key?}]}`
- Ce qui a été vérifié : `evaluated` liste les règles comparées au projet et le nombre d'objets comparés (`objects: 0` : rien à comparer) ; `not_evaluated` liste les règles en vigueur du profil qui n'ont pas de contrôle ici, avec la commande qui les contrôle à part s'il y en a une (`checked_by`). Avertissement `{code: "nothing_evaluated"}` quand aucun objet n'a été comparé à aucune règle : un `findings` vide ne veut alors rien dire
- Hors profil : `out_of_profile` liste les règles en vigueur que le profil du projet écarte, avec les profils qu'elles visent ; `note_key` nomme le texte qui dit ce que ce profil laisse sans contrôle (`rental` : l'escalier d'une maison neuve construite pour être louée)
- Règles françaises évaluées : `fr.stairs.new_dwelling` (largeur entre limons, hauteur de marche, giron ; profil `new_sale`, hors parties communes d'un projet divisé), `fr.safety.window_guard` (fenêtre d'étage à allège basse qui donne sur le vide sans protection), `fr.safety.guardrail_height` (garde-corps d'étage, rampes et clôtures exclues), `fr.decence.main_room` (profil `rental`, mesures de `decency.check`, un écart par logement). Un garde-corps trop bas est une erreur, comme dans `railing.check` ; une fenêtre basse donne un avertissement, car sa protection peut exister sans être dessinée
- Fenêtre protégée : sur toute sa largeur, un garde-corps d'au moins la hauteur de la règle, à la fenêtre même (200 mm au plus de la face du mur, tolérance de dessin) ou au bord d'un plancher continu devant elle (balcon, terrasse). Un garde-corps au-delà du vide, trop bas ou trop court ne compte pas
- État projeté : un objet démoli n'est pas contrôlé. Juridiction : celle du profil pays, région comprise
- Profil réglementaire (S18.9) : règles lues à la date de référence du projet (`project.regulatory.set`), seulement celles du profil du projet ; sans profil, toutes les règles et l'avertissement `{code: "profile_missing"}` (sans `rule_id`) en tête de `warnings`
- Sévérités : `error`, `warning`, `info`, `advice` (conseil sans valeur réglementaire, seule sévérité du pack sans pays). Projet sans pays (juridiction `ZZ`, `none`) : avertissement `{code: "no_regulatory_check"}` dans `warnings` (S23.3)
- Story : S18.1, S18.9, S23.1, S23.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `domains` | tableau de texte ou `null` | non | Seulement ces domaines (`surface`, `accessibility`…). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `evaluated` | tableau de EvaluatedRule | oui | Règles comparées au projet, triées par identifiant. |
| `findings` | tableau de Finding | oui |  |
| `not_evaluated` | tableau de NotEvaluatedRule | oui | Règles en vigueur sans contrôle ici, triées par identifiant. |
| `out_of_profile` | tableau de OutOfProfileRule | oui | Règles en vigueur écartées par le profil du projet, triées par identifiant. |
| `warnings` | tableau de RuleWarning | oui | `profile_missing`, `rule_unverified` pour chaque règle non vérifiée utilisée (REQ-05), `nothing_evaluated` si aucun objet n'a été comparé à une règle, `no_regulatory_check`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/rules.check.schema.json`](commands/rules.check.schema.json)

### `rules.explain`

**read** : Explique une règle : résumé reformulé, paramètres, source officielle et lien.

- En bref : entrée `{id, jurisdiction?, language?}` ; sortie `{id, jurisdiction, summary, language, parameters, source: {text, article, version, url?}, verified_on?, status, warnings}` ; sans traduction, résumé dans la langue du pays et avertissement `translation_missing`
- Story : S18.1, S23.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `id` | texte | oui |  |
| `jurisdiction` | texte ou `null` | non | Juridiction ; par défaut le pays du préfixe de l'identifiant (S23.1). |
| `language` | texte ou `null` | non | Langue du résumé (BCP 47) ; par défaut celle du pays de la règle. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `id` | texte | oui |  |
| `jurisdiction` | texte | oui | Juridiction du pack qui a servi la règle (S23.1). |
| `language` | texte | oui | Langue du résumé rendu. |
| `parameters` | objet | oui |  |
| `source` | Source | oui |  |
| `status` | `verified`, `unverified` | oui |  |
| `summary` | texte | oui | Résumé reformulé (jamais un extrait de norme payante). |
| `verified_on` | texte ou `null` | non |  |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified`, et `translation_missing` si le résumé est dans la langue du pays faute de traduction. |

Erreurs : `command_not_found`, `invalid_input`, `rule_missing_for_country`, `rule_not_found`.

Schéma : [`commands/rules.explain.schema.json`](commands/rules.explain.schema.json)

### `rules.get`

**read** : Renvoie une règle dans sa version en vigueur à une date : paramètres, source, statut.

- En bref : entrée `{id, jurisdiction?, date?: "AAAA-MM-JJ"}` ; `jurisdiction` par défaut : le pays du préfixe de l'identifiant ; sortie `{rule: {id, country, jurisdiction, domain, valid_from, valid_until?, parameters, source, status, verified_on?, verified_by?}, warnings}`
- Erreurs : `rule_not_found`, `rule_missing_for_country` (aucune version à cette date), `invalid_input` (date ou juridiction mal formée)
- Story : S18.1, S23.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `date` | texte ou `null` | non | Date `AAAA-MM-JJ` ; par défaut aujourd'hui. |
| `id` | texte | oui | Identifiant `pays.domaine.nom`. |
| `jurisdiction` | texte ou `null` | non | Juridiction (ISO 3166-1 alpha-2 ou ISO 3166-2) ; par défaut le pays du préfixe de l'identifiant. Une région hérite des règles de son parent (S23.1). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rule` | RuleAtDate | oui |  |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified` si la version n'est pas vérifiée. |

Erreurs : `command_not_found`, `invalid_input`, `rule_missing_for_country`, `rule_not_found`.

Schéma : [`commands/rules.get.schema.json`](commands/rules.get.schema.json)

### `rules.list`

**read** : Liste les règles du référentiel (pays, domaine, statut de vérification).

- En bref : entrée `{country?, jurisdiction?, domain?, status?}` ; sortie `{rules: [{id, country, jurisdiction, domain, status, verified_on?}]}` ; statut de la version en vigueur aujourd'hui ; une règle surchargée par une région est listée une fois par pack
- Story : S18.1, S23.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `country` | texte ou `null` | non | Pays (ISO 3166-1 alpha-2). |
| `domain` | texte ou `null` | non |  |
| `jurisdiction` | texte ou `null` | non | Seulement les règles du pack de cette juridiction (S23.1). |
| `status` | `verified`, `unverified` ou `null` | non | Statut de la version en vigueur aujourd'hui. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rules` | tableau de ListedRule | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/rules.list.schema.json`](commands/rules.list.schema.json)

### `rules.packs.list`

**read** : Liste les packs de règles chargés : juridiction, parent, version, date de publication, nombre de règles et de règles vérifiées.

- En bref : entrée `{}` ; sortie `{packs: [{jurisdiction, alias?, parent?, version, published_on, languages, domains, rules, verified}]}` ; packs embarqués et chargés à chaud, triés par juridiction ; `verified` : règles dont la version en vigueur aujourd'hui est vérifiée
- Pack sans pays (S23.3) : juridiction `ZZ`, `alias: "none"` ; `none` est accepté partout où une juridiction est demandée (`rules.list`, `rules.get`, `rules.explain`, `project.set_locale`)
- Story : S23.1, S23.3

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `packs` | tableau de ListedPack | oui | Packs embarqués et chargés à chaud, triés par juridiction. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/rules.packs.list.schema.json`](commands/rules.packs.list.schema.json)

### `rules.packs.load`

**session** : Charge à chaud un pack de règles depuis son dossier (manifeste pack.json et un fichier par domaine), sans redémarrer.

- En bref : entrée `{path}` (dossier du pack, nommé d'après sa juridiction en minuscules) ; lit `pack.json` puis un `<domaine>.json` par domaine déclaré, valide, exécute les cas de test et sert les règles sans redémarrer ; sortie `{jurisdiction, rules}`
- Erreurs : `invalid_pack` (paramètres `file`, `pointer` : chemin JSON de l'erreur dans ce fichier, `detail`), `pack_conflict` (juridiction déjà chargée, jamais de choix implicite), `file_not_found`, `io_error`
- Annulation : aucune ; le pack vit dans la session, hors historique du projet, et disparaît à sa fermeture
- Story : S23.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui | Dossier du pack (`…/<juridiction>/`, avec `pack.json` et un `<domaine>.json` par domaine). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `jurisdiction` | texte | oui |  |
| `rules` | entier (min 0) | oui | Nombre de règles chargées. |

Erreurs : `command_not_found`, `file_not_found`, `invalid_input`, `invalid_pack`, `io_error`, `pack_conflict`.

Schéma : [`commands/rules.packs.load.schema.json`](commands/rules.packs.load.schema.json)

## Projet d'exemple (`sample.*`)

Le projet d'exemple (`assets/samples/maison-plain-pied.plancraft`) est une maison de plain-pied
d'environ 93 m² dessinée par le projet, sous la licence du dépôt et sans objet tiers : murs,
cloisons, portes et fenêtres, 5 pièces, cotes automatiques, cuisine, électricité et une feuille A3.
Il est produit par le script `scripts/samples/make_sample.json` (`plancraft-cli run`) ; le test
`cargo test -p plancraft-cli --test sample` le rejoue et le compare au fichier fourni
(`PLANCRAFT_UPDATE_SAMPLE=1` pour le régénérer après un changement de format).

Un second exemple, `assets/samples/maison-de-ville.plancraft`, est une maison de ville à rénover :
cave, rez-de-chaussée et étage, murs existants doublés, trois escaliers, toiture avec lucarnes,
mobilier, cuisine, eau et évacuations, tableau et circuits, chauffage réversible, trois planches A0.
C'est le projet à ouvrir par défaut pour développer et essayer une fonction sur un cas complet. Il
est produit par `scripts/samples/make_maison_de_ville.json` et gardé à jour par le même test. Les
projets du banc de performance (`plancraft-bench`) restent distincts.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `sample.open` | session | Ouvre une copie d'un projet d'exemple fourni (maison de plain-pied d'environ 90 m², ou maison de ville à rénover sur trois niveaux), sans chemin de fichier : l'enregistrer demande un nouveau chemin. |

### `sample.open`

**session** : Ouvre une copie d'un projet d'exemple fourni (maison de plain-pied d'environ 90 m², ou maison de ville à rénover sur trois niveaux), sans chemin de fichier : l'enregistrer demande un nouveau chemin.

- En bref : entrée `{language?, sample?}` ; sortie `{doc, project_id}` ; ouvre une copie sans chemin de fichier
- La copie reçoit un identifiant de projet et des dates propres ; son historique est vide
- Enregistrer la copie demande un chemin (`project.save` sans `path` : `path_required`) : le fichier fourni reste intact
- `sample` : `single_storey` (par défaut, maison de plain-pied) ou `townhouse` (maison de ville)
- Sans exemple dans la langue demandée, l'exemple français est ouvert
- Annulation : `project.close`
- Erreur : `sample_unavailable` (exemple illisible)
- Story : S25.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `language` | texte ou `null` | non | Langue de l'exemple (BCP 47) ; sans exemple dans cette langue, l'exemple français. |
| `sample` | `single_storey`, `townhouse` | non | Exemple à ouvrir ; par défaut la maison de plain-pied. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Identifiant du document ouvert. |
| `project_id` | texte | oui | Identifiant de la copie, propre à chaque ouverture. |

Erreurs : `command_not_found`, `invalid_input`, `sample_unavailable`.

Exemple :

```sh
plancraft-cli run --command sample.open '{}'
```

Sortie de la commande :

```json
{
  "doc": "doc-1",
  "project_id": "01a24f84-4c00-7000-8000-000000000001"
}
```

Schéma : [`commands/sample.open.schema.json`](commands/sample.open.schema.json)

## Schedule (`schedule.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `schedule.categories` | read | Liste les catégories de nomenclature (pièces, portes, fenêtres, appareils électriques, sanitaires, meubles, électroménager, chauffage et ventilation) et leurs propriétés. |
| `schedule.compute` | read | Calcule le tableau d'une nomenclature depuis le modèle : colonnes, lignes avec repère, valeurs, quantité et objets. |
| `schedule.create` | write | Crée une nomenclature d'une catégorie d'objets : colonnes choisies, tri, filtre par niveau, regroupement et numérotation. |
| `schedule.delete` | write | Supprime une nomenclature et ses tableaux posés sur les feuilles ; les repères des objets restent. |
| `schedule.place` | write | Pose une nomenclature comme tableau sur une feuille, redessiné depuis le modèle à chaque lecture. |
| `schedule.renumber` | write | Renumérote tous les objets d'une nomenclature numérotée à partir de 1. |
| `schedule.restore` | write | Remet les nomenclatures, les repères et les feuilles tels qu'ils étaient (annulation). |
| `schedule.unplace` | write | Retire un tableau de nomenclature d'une feuille. |
| `schedule.update` | write | Modifie une nomenclature : titre, colonnes, tri, regroupement, niveaux ou numérotation. |

### `schedule.categories`

**read** : Liste les catégories de nomenclature (pièces, portes, fenêtres, appareils électriques, sanitaires, meubles, électroménager, chauffage et ventilation) et leurs propriétés.

- En bref : entrée `{doc}` ; sortie `{categories: [{category, label, properties: [{prop, label, kind}], default_columns}]}` ; requête
- Catégories : `rooms`, `doors`, `windows`, `electrical`, `plumbing`, `furniture`, `appliances`, `hvac`
- `furniture` : objets de la bibliothèque (hors sanitaires) et meubles de cuisine ; `plumbing` : sanitaires posés et évier de cuisine, avec type et raccordements ; `appliances` : électroménager avec sa puissance ; `hvac` : radiateurs, générateurs, ballons, ventilation et bouches avec puissance, débit et volume (S17.9)
- Les quatre catégories d'objets ont au moins `mark`, `level`, `room`, `name`, `width`, `depth`, `height`, `reference`, `quantity` ; la pièce est celle qui contient le point d'insertion (celle que regarde un équipement mural), sinon « Hors pièce » ; dimensions posées (après `object.resize`)
- `kind` : `text`, `length` (mm, affichée dans l'unité du projet), `area` (m²), `count`, `power` (W), `airflow` (m³/h)
- Story : S17.3, S17.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `categories` | tableau de ListedCategory | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/schedule.categories.schema.json`](commands/schedule.categories.schema.json)

### `schedule.compute`

**read** : Calcule le tableau d'une nomenclature depuis le modèle : colonnes, lignes avec repère, valeurs, quantité et objets.

- En bref : entrée `{doc, schedule_id}` ; sortie `{title, columns: [{prop, label}], rows: [{mark?, values, quantity, object_ids}]}` ; requête
- Lignes lues dans le modèle à chaque appel ; tri par les clés données, sinon par repère puis niveau ; avec `group`, les objets aux mêmes valeurs affichées (hors repère) font une ligne avec leur quantité et leurs repères ; meubles, sanitaires, électroménager et équipements de chauffage doivent aussi avoir le même modèle et les mêmes dimensions, même si ces colonnes ne sont pas affichées, et leur colonne `quantity` donne ce total (S17.9)
- Un objet ajouté après la numérotation reçoit le numéro suivant le plus grand déjà posé : les trous laissés par une suppression restent
- `object_ids` : objets à sélectionner dans le plan quand on clique la ligne
- Erreurs : `schedule_not_found`
- Story : S17.3, S17.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `schedule_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `columns` | tableau de TableColumn | oui |  |
| `rows` | tableau de TableRow | oui |  |
| `title` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `schedule_not_found`.

Schéma : [`commands/schedule.compute.schema.json`](commands/schedule.compute.schema.json)

### `schedule.create`

**write** : Crée une nomenclature d'une catégorie d'objets : colonnes choisies, tri, filtre par niveau, regroupement et numérotation.

- En bref : entrée `{doc, category, name?, columns?: [{prop, label?}], sort?: [{prop, descending?}], group?, level_ids?, numbering?: {pattern}}` ; sortie `{schedule_id}` ; annulation : supprime la nomenclature et les repères posés
- Colonnes absentes : colonnes par défaut de la catégorie ; libellé absent : nom de la propriété dans la langue du projet, avec l'unité des longueurs (`Largeur (cm)`) et des surfaces
- Numérotation : `{level}` (0 pour le premier niveau hors sol, négatif en dessous), `{n}` ou `{n:02}` (compteur sur 2 chiffres, par niveau si `{level}` est présent) ; `P{level}{n:02}` donne `P001` ; les repères sont posés sur les objets qui n'en ont pas ; en plan, un repère s'écarte de 70 cm au plus pour ne pas croiser un trait
- Erreurs : `unknown_category` (catégorie absente, projet inchangé), `unknown_column` (colonne ou clé de tri), `level_not_found`, `invalid_input` (modèle sans compteur, nom vide)
- Story : S17.3, S17.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte | oui | `rooms`, `doors`, `windows`, `electrical`, `plumbing`, `furniture`, `appliances` ou `hvac`. |
| `columns` | tableau de ScheduleColumn ou `null` | non | Colonnes, dans l'ordre ; par défaut celles de la catégorie. |
| `doc` | texte | oui | Document visé. |
| `group` | booléen ou `null` | non | Fusionner les objets identiques. |
| `level_ids` | tableau de texte ou `null` | non | Niveaux retenus ; par défaut tous. |
| `name` | texte ou `null` | non | Titre ; par défaut le nom de la catégorie. |
| `numbering` | ScheduleNumbering ou `null` | non | Numérotation des objets (`{level}`, `{n}`, `{n:02}`). |
| `schedule_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `sort` | tableau de ScheduleSort ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `schedule_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `unknown_category`, `unknown_column`.

Schéma : [`commands/schedule.create.schema.json`](commands/schedule.create.schema.json)

### `schedule.delete`

**write** : Supprime une nomenclature et ses tableaux posés sur les feuilles ; les repères des objets restent.

- En bref : entrée `{doc, schedule_id}` ; sortie `{}` ; annulation : recrée la nomenclature et ses tableaux
- Ses tableaux posés sur les feuilles partent avec elle ; les repères des objets restent
- Erreurs : `schedule_not_found`
- Story : S17.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `schedule_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `schedule_not_found`.

Schéma : [`commands/schedule.delete.schema.json`](commands/schedule.delete.schema.json)

### `schedule.place`

**write** : Pose une nomenclature comme tableau sur une feuille, redessiné depuis le modèle à chaque lecture.

- En bref : entrée `{doc, schedule_id, sheet_id, position: [x, y], text_mm?}` ; sortie `{table_id}` ; annulation : retire le tableau
- `position` : coin haut gauche du tableau sur la feuille, en mm ; `text_mm` : hauteur des textes (2,5 mm par défaut)
- Le tableau est redessiné depuis le modèle à chaque lecture de la feuille ; calque PDF « Nomenclatures »
- Erreurs : `schedule_not_found`, `sheet_not_found`, `invalid_input`
- Story : S17.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `position` | tableau de nombre | oui | Coin haut gauche du tableau sur la feuille, en mm. |
| `schedule_id` | texte | oui |  |
| `sheet_id` | texte | oui |  |
| `table_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `text_mm` | nombre ou `null` (min 0.5, max 20.0) | non | Hauteur des textes en mm papier ; 2,5 par défaut. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `table_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `schedule_not_found`, `sheet_not_found`.

Schéma : [`commands/schedule.place.schema.json`](commands/schedule.place.schema.json)

### `schedule.renumber`

**write** : Renumérote tous les objets d'une nomenclature numérotée à partir de 1.

- En bref : entrée `{doc, schedule_id}` ; sortie `{count}` ; annulation : repères précédents
- Renumérote tous les objets de la catégorie à partir de 1, sans trou (seule façon de combler les trous)
- Erreurs : `schedule_not_found`, `schedule_not_numbered`
- Story : S17.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `schedule_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Objets numérotés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `schedule_not_found`, `schedule_not_numbered`.

Schéma : [`commands/schedule.renumber.schema.json`](commands/schedule.renumber.schema.json)

### `schedule.restore`

**write** : Remet les nomenclatures, les repères et les feuilles tels qu'ils étaient (annulation).

- En bref : entrée `{doc, schedules, marks, sheets?}` ; sortie `{}` ; remet nomenclatures, repères et feuilles (inverse des commandes `schedule.*`)
- Story : S17.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `marks` | objet | non | Repères des objets, tels quels. |
| `schedules` | tableau de Schedule | oui | Nomenclatures du projet, telles quelles. |
| `sheets` | tableau de Sheet ou `null` | non | Feuilles du projet (tableaux posés) ; absentes : inchangées. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/schedule.restore.schema.json`](commands/schedule.restore.schema.json)

### `schedule.unplace`

**write** : Retire un tableau de nomenclature d'une feuille.

- En bref : entrée `{doc, table_id}` ; sortie `{}` ; annulation : remet le tableau
- Erreurs : `table_not_found`
- Story : S17.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `table_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `table_not_found`.

Schéma : [`commands/schedule.unplace.schema.json`](commands/schedule.unplace.schema.json)

### `schedule.update`

**write** : Modifie une nomenclature : titre, colonnes, tri, regroupement, niveaux ou numérotation.

- En bref : entrée `{doc, schedule_id, name?, columns?, sort?, group?, level_ids?, numbering?}` ; sortie `{schedule_id}` ; annulation : valeurs et repères précédents
- `null` sur `level_ids` : tous les niveaux ; sur `numbering` : plus de numérotation (les repères posés restent) ; `columns: []` : colonnes par défaut
- Pose les repères des objets ajoutés depuis la dernière commande de la nomenclature
- Erreurs : `schedule_not_found`, `unknown_column`, `level_not_found`, `invalid_input`
- Story : S17.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `columns` | tableau de ScheduleColumn ou `null` | non | Colonnes ; `[]` : celles par défaut. |
| `doc` | texte | oui | Document visé. |
| `group` | booléen ou `null` | non |  |
| `level_ids` | tableau de texte ou `null` | non | Niveaux retenus ; `null` : tous. |
| `name` | texte ou `null` | non |  |
| `numbering` | ScheduleNumbering ou `null` | non | Numérotation ; `null` : sans numérotation (les repères posés restent). |
| `schedule_id` | texte | oui |  |
| `sort` | tableau de ScheduleSort ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `schedule_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `schedule_not_found`, `unknown_column`.

Schéma : [`commands/schedule.update.schema.json`](commands/schedule.update.schema.json)

## Coupes (`section.*`)

Coupes verticales (S06.4). Le projet garde la définition de chaque coupe (niveau de tracé, ligne,
sens de vue, profondeur, échelle) ; le dessin est recalculé depuis le modèle à chaque lecture et
suit donc toute modification. La ligne est intersectée avec chaque couche des murs (raccords
compris, ouvertures percées à leur hauteur), des planchers (trémies retirées) et avec les marches
des escaliers : une partie coupée par couche, avec son matériau, contour en trait fort ; au rendu,
chaque partie reçoit la hachure de son matériau, et une couche plus mince que 0,5 mm sur le papier
est remplie sans hachure. Au-delà du plan, murs, planchers et marches sont dessinés en trait fin
jusqu'à la profondeur réglée, arêtes cachées retirées (méthode des élévations). Traits de niveau et
altitudes de part et d'autre. Ligne brisée : les segments parallèles au premier sont des plans de
coupe, les autres des décrochements qui ne coupent rien. Repère du dessin : `u` en mm depuis le
point de la ligne le plus à gauche de l'observateur, `z` altitude absolue. L'identifiant d'une
coupe sert de vue pour `view.render` ; en plan, chaque niveau montre la ligne de coupe en tirets,
ses extrémités en trait fort, une flèche dans le sens de vue et le nom à chaque bout.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `section.create` | write | Crée une coupe le long d'une ligne tracée en plan (brisée si plus de deux points), regardée d'un côté. |
| `section.delete` | write | Supprime une coupe. |
| `section.drawing` | read | Renvoie le dessin vectoriel d'une coupe : parties coupées par matériau, objets vus au-delà, traits de niveau. |
| `section.list` | read | Liste les coupes du projet. |
| `section.restore` | write | Remet les coupes du projet (annulation des commandes de coupe). |
| `section.update` | write | Modifie la ligne, le sens de vue, la profondeur, le nom ou l'échelle d'une coupe. |

### `section.create`

**write** : Crée une coupe le long d'une ligne tracée en plan (brisée si plus de deux points), regardée d'un côté.

- En bref : entrée `{doc, level_id, line: [[x, y]…], look: "left"|"right", depth?, name?, scale?, view_id?}` ; sortie `{view_id}` ; inverse : `section.restore`
- `look` : côté regardé dans le sens du premier segment ; nom automatique `A`, `B`, `C`… (puis `A2`…) ; points confondus à moins de 1 mm fusionnés, `invalid_section_line` s'il reste moins de deux points ; profondeur absente : sans limite ; échelle par défaut 1:50.
- Story : S06.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non | Profondeur de vue en mm au-delà du plan de coupe ; absente : sans limite. |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui | Niveau sur lequel la ligne est tracée ; la coupe traverse tous les niveaux. |
| `line` | tableau de tableau de nombre | oui | Ligne de coupe `[[x, y]…]` en mm, au moins deux points distincts ; plus de deux : coupe brisée, les segments parallèles au premier coupent, les autres sont des décrochements (REQ-02). |
| `look` | `left`, `right` | oui | Sens de vue : côté de la ligne regardé (`left`, `right`, dans le sens du premier segment). |
| `name` | texte ou `null` | non | Nom ; par défaut la première lettre libre (`A`, `B`, `C`…). |
| `scale` | entier ou `null` (min 1, max 100000) | non | Dénominateur de l'échelle (50 par défaut). |
| `view_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui | Vue de la coupe : identifiant de la coupe. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_section_line`, `level_not_found`.

Schéma : [`commands/section.create.schema.json`](commands/section.create.schema.json)

### `section.delete`

**write** : Supprime une coupe.

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `section.restore`
- Story : S06.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Coupe visée. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/section.delete.schema.json`](commands/section.delete.schema.json)

### `section.drawing`

**read** : Renvoie le dessin vectoriel d'une coupe : parties coupées par matériau, objets vus au-delà, traits de niveau.

- En bref : entrée `{doc, view_id}` ; sortie `{view_id, name, scale, paper_mm: [largeur, hauteur], drawing: {cuts: [{polygon, material_id?, object_id, thickness}], lines: [{a, b, kind: "visible"|"cut"|"level", object_id?}], texts: [{at, text, height_mm}], bbox}}`
- `thickness` : plus petite dimension de la partie coupée, en mm ; marches d'un escalier coupé : une seule partie au profil en marches.
- Story : S06.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Coupe visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `drawing` | SectionDrawing | oui | Dessin vectoriel : parties coupées `[u, z]` avec leur matériau, traits (coupés, vus, niveaux), textes. |
| `name` | texte | oui |  |
| `paper_mm` | tableau de nombre | oui | Taille du dessin sur le papier `[largeur, hauteur]` en mm, à l'échelle. |
| `scale` | texte | oui | Échelle `1:50`. |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/section.drawing.schema.json`](commands/section.drawing.schema.json)

### `section.list`

**read** : Liste les coupes du projet.

- En bref : entrée `{doc}` ; sortie `{sections: [{id, name, level_id, line, look, depth?, scale}]}`
- Story : S06.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `sections` | tableau de Section | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/section.list.schema.json`](commands/section.list.schema.json)

### `section.restore`

**write** : Remet les coupes du projet (annulation des commandes de coupe).

- En bref : inverse commun des commandes `section.*` : remet la liste complète des coupes
- Story : S06.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `sections` | tableau de Section | oui | Coupes du projet à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/section.restore.schema.json`](commands/section.restore.schema.json)

### `section.update`

**write** : Modifie la ligne, le sens de vue, la profondeur, le nom ou l'échelle d'une coupe.

- En bref : entrée `{doc, view_id, line?, look?, depth?: mm|null, name?, scale?}` ; sortie `{view_id}` ; inverse : `section.restore`
- Story : S06.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `depth` | nombre ou `null` | non | Profondeur de vue en mm ; `null` : sans limite. |
| `doc` | texte | oui | Document visé. |
| `line` | tableau de tableau de nombre ou `null` | non | Nouvelle ligne de coupe `[[x, y]…]` en mm. |
| `look` | `left`, `right` ou `null` | non | Sens de vue. |
| `name` | texte ou `null` | non |  |
| `scale` | entier ou `null` (min 1, max 100000) | non | Dénominateur de l'échelle. |
| `view_id` | texte | oui | Coupe visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui | Vue de la coupe : identifiant de la coupe. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_section_line`, `view_not_found`.

Schéma : [`commands/section.update.schema.json`](commands/section.update.schema.json)

## Sélection partagée (`selection.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `selection.get` | read | Donne la sélection du document : objets, catégorie, niveau et commande qui modifie leurs propriétés. |
| `selection.set` | session | Fixe la sélection du document, partagée par toutes ses vues et par l'assistant : remplace, ajoute, retire ou bascule des objets. |

### `selection.get`

**read** : Donne la sélection du document : objets, catégorie, niveau et commande qui modifie leurs propriétés.

- En bref : entrée `{doc}` ; sortie identique à `selection.set`
- Les objets supprimés depuis sont retirés de la réponse
- Story : S14.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `object_ids` | tableau de texte | oui | Objets sélectionnés, dans l'ordre de sélection. |
| `selection` | tableau de Selected | oui | Les mêmes, avec leur catégorie, leur niveau et leur commande de modification. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/selection.get.schema.json`](commands/selection.get.schema.json)

### `selection.set`

**session** : Fixe la sélection du document, partagée par toutes ses vues et par l'assistant : remplace, ajoute, retire ou bascule des objets.

- En bref : entrée `{doc, object_ids, mode?}` (`mode` : `replace` par défaut, `add`, `remove`, `toggle` : ajoute ou retire selon le cas, comme Maj+clic) ; sortie `{object_ids, selection: [{id, category, level_id, update_command?}]}`
- Sélection du document tenue par la session (hors historique) : l'interface, la CLI et un client MCP connecté voient la même
- `update_command` : commande `*.update` dont le schéma construit l'inspecteur de l'objet (absente pour une catégorie sans modification)
- Un repère de désordre se sélectionne aussi (catégorie `defect`, S24.19)
- Erreur : `object_not_found` (pointeur `/object_ids/<i>`, rien n'est changé)
- Story : S14.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `mode` | `replace`, `add`, `remove`, `toggle` | non | `replace` (par défaut), `add`, `remove` ou `toggle`. |
| `object_ids` | tableau de texte | oui | Objets du projet (murs, ouvertures, pièces, planchers, trémies, escaliers, appareils), lucarnes, fenêtres de toit, repères de désordre, cotes et repères d'altitude posés en plan. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `object_ids` | tableau de texte | oui | Objets sélectionnés, dans l'ordre de sélection. |
| `selection` | tableau de Selected | oui | Les mêmes, avec leur catégorie, leur niveau et leur commande de modification. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`.

Schéma : [`commands/selection.set.schema.json`](commands/selection.set.schema.json)

## Tantièmes (`shares.*`)

Répartition d'une base (1000, 10000…) entre les lots au prorata de leur surface pondérée, pour
préparer l'état descriptif de division.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `shares.compute` | read | Calcule la surface pondérée de chaque lot et répartit la base en tantièmes entiers dont la somme égale la base (plus forts restes). |
| `shares.export` | read | Exporte les surfaces pondérées et les tantièmes par lot en XLSX, ODS ou CSV. |

### `shares.compute`

**read** : Calcule la surface pondérée de chaque lot et répartit la base en tantièmes entiers dont la somme égale la base (plus forts restes).

- En bref : entrée `{doc, base}` ; sortie `{lots: [{lot_id, number, name?, rooms: [{room_id, name, usage?, floor_mm2, coefficient, weighted_mm2}], floor_mm2, rooms_weighted_mm2, coefficient, weighted_mm2, shares}], base, total, warnings: [{code, lot_id?, number?, room_id?, name?}]}`
- Surface pondérée d'un lot : somme, sur ses pièces fermées, de la surface au sol (`surface.report`, état projeté) multipliée par le coefficient de l'usage, puis multipliée par le coefficient de situation du lot. Les parties communes ne reçoivent pas de tantièmes.
- Arrondi par la méthode des plus forts restes : la somme des tantièmes égale la base ; à reste égal, le plus petit identifiant de lot l'emporte.
- `total` : somme des tantièmes répartis. `warnings` : `room_not_closed` (pièce d'un lot non fermée, absente du calcul : les tantièmes sont faux tant qu'elle n'est pas refermée), `no_weighted_area` (surfaces pondérées toutes nulles : tantièmes à 0, `total` à 0).
- Erreurs : `doc_not_found`, `invalid_input` (base nulle), `empty_lot` (lot sans pièce fermée ; paramètres `lot_id`, `number`), `invalid_coefficient` (coefficient enregistré hors bornes)
- Story : S05.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base` | entier (min 1) | oui | Base de répartition (1000, 10000…). |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base` | entier (min 0) | oui |  |
| `lots` | tableau de SharesLot | oui | Lots, parties communes exceptées, dans l'ordre du projet. |
| `total` | entier (min 0) | oui | Somme des tantièmes répartis : la base, ou 0 sans lot ou sans surface pondérée. |
| `warnings` | tableau de SharesWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `empty_lot`, `invalid_coefficient`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command shares.compute '{"base":1000}'
```

Sortie de la commande :

```json
{
  "base": 1000,
  "lots": [],
  "total": 0,
  "warnings": []
}
```

Schéma : [`commands/shares.compute.schema.json`](commands/shares.compute.schema.json)

### `shares.export`

**read** : Exporte les surfaces pondérées et les tantièmes par lot en XLSX, ODS ou CSV.

- En bref : entrée `{doc, path, format: "xlsx"|"ods"|"csv", base, locale?}` ; sortie `{path, rows, warnings}` (avertissements de `shares.compute`)
- Une feuille, une ligne par lot : numéro, nom, surface au sol, surface pondérée des pièces, coefficient de situation, surface pondérée (formule ARRONDI), tantièmes ; total des tantièmes en formule SOMME. CSV : mêmes colonnes, sans total. Sous le tableau, une note par pièce non fermée, donc non comptée.
- Erreurs : `doc_not_found`, `invalid_input`, `empty_lot`, `invalid_coefficient`, `no_weighted_area` (rien à répartir : aucun fichier écrit), `write_failed`
- Story : S05.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `base` | entier (min 1) | oui | Base de répartition. |
| `doc` | texte | oui | Document visé. |
| `format` | `xlsx`, `ods`, `csv` | oui |  |
| `locale` | texte ou `null` | non | Langue des libellés et des nombres (`fr`, `en`…) ; absente : celle du projet. |
| `path` | texte | oui | Fichier à écrire. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui |  |
| `rows` | entier (min 0) | oui | Lots écrits. |
| `warnings` | tableau de SharesWarning | oui | Avertissements de `shares.compute`, écrits aussi sous le tableau. |

Erreurs : `command_not_found`, `doc_not_found`, `empty_lot`, `invalid_coefficient`, `invalid_input`, `no_weighted_area`, `write_failed`.

Schéma : [`commands/shares.export.schema.json`](commands/shares.export.schema.json)

## Feuilles de mise en page (`sheet.*`)

Feuilles de mise en page (S11.1) : formats ISO 216 A4 (210 × 297) à A0 (841 × 1189) ou format
personnalisé en mm (5000 mm de côté au plus), portrait (grand côté vertical) ou paysage, marges
réglables (10 mm par défaut) et cadre tracé à leur distance des bords. Repère d'une feuille : mm
papier, origine au coin bas gauche, `y` vers le haut. Le numéro d'une feuille est sa place dans le
projet, à partir de 1 : réordonner ou supprimer renumérote les autres. Le projet ne garde que les
réglages ; le dessin de la feuille est recalculé depuis le modèle à chaque lecture, par une scène
vectorielle unique (`plancraft_render::sheet::sheet_scene`) qui sert à l'écran (`view.render` de
la feuille) et servira à l'export PDF (S11.3). Formats ANSI et échelles impériales : S22.5 ;
cartouche : S11.2.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `sheet.create` | write | Crée une feuille de mise en page (A4 à A0 ou format personnalisé, portrait ou paysage) avec ses marges et son cadre. |
| `sheet.delete` | write | Supprime une feuille et ses fenêtres de vue. |
| `sheet.list` | read | Liste les feuilles dans l'ordre de leur numéro, avec format, cadre et fenêtres de vue (échelle, centre, partie visible, rognage). |
| `sheet.restore` | write | Remet les feuilles du projet (annulation des commandes de feuilles et de fenêtres de vue). |
| `sheet.revision.add` | write | Ajoute à une ou plusieurs feuilles un indice de révision (A, B, C… ou 01, 02…) avec sa date, son auteur et l'objet de la modification. |
| `sheet.revision.list` | read | Donne l'historique des indices de révision d'une feuille, du plus ancien au plus récent, et l'indice en cours. |
| `sheet.table.move` | write | Déplace un tableau posé sur une feuille (coin haut gauche, en mm papier). |
| `sheet.update` | write | Modifie le nom, le format, l'orientation, les marges ou le numéro d'une feuille. |

### `sheet.create`

**write** : Crée une feuille de mise en page (A4 à A0 ou format personnalisé, portrait ou paysage) avec ses marges et son cadre.

- En bref : entrée `{doc, name, format: "A4"|"A3"|"A2"|"A1"|"A0"|"custom", width_mm?, height_mm?, orientation: "portrait"|"landscape", margins_mm?: mm|[haut, droite, bas, gauche], sheet_id?}` ; sortie `{sheet_id, number}` ; inverse : `sheet.restore`
- `width_mm` et `height_mm` seulement (et obligatoirement) pour `custom` ; ils sont rangés selon l'orientation. Marges qui ne laissent aucun cadre : `invalid_input`.
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `A4`, `A3`, `A2`, `A1`, `A0` ou `custom` | oui | Format : `A4` à `A0` (ISO 216) ou `custom` (avec `width_mm` et `height_mm`). |
| `height_mm` | nombre ou `null` | non | Hauteur d'un format personnalisé, en mm. |
| `margins_mm` | nombre ou tableau de nombre ou `null` | non | Marges en mm : une valeur ou `[haut, droite, bas, gauche]` ; 10 mm par défaut. |
| `name` | texte | oui | Nom de la feuille. |
| `orientation` | `portrait`, `landscape` | oui | Orientation : `portrait` (grand côté vertical) ou `landscape`. |
| `sheet_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `width_mm` | nombre ou `null` | non | Largeur d'un format personnalisé, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `number` | entier (min 0) | oui | Numéro de la feuille (place dans le projet, à partir de 1). |
| `sheet_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command sheet.create '{"format":"A3","name":"Plans","orientation":"landscape","sheet_id":"01900000-0000-7000-8000-000000000011"}'
```

Sortie de la commande :

```json
{
  "number": 1,
  "sheet_id": "01900000-0000-7000-8000-000000000011"
}
```

Schéma : [`commands/sheet.create.schema.json`](commands/sheet.create.schema.json)

### `sheet.delete`

**write** : Supprime une feuille et ses fenêtres de vue.

- En bref : entrée `{doc, sheet_id}` ; sortie `{}` ; inverse : `sheet.restore` ; supprime aussi les fenêtres de vue de la feuille
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `sheet_id` | texte | oui | Feuille visée. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `sheet_not_found`.

Schéma : [`commands/sheet.delete.schema.json`](commands/sheet.delete.schema.json)

### `sheet.list`

**read** : Liste les feuilles dans l'ordre de leur numéro, avec format, cadre et fenêtres de vue (échelle, centre, partie visible, rognage).

- En bref : entrée `{doc}` ; sortie `{sheets: [{sheet_id, number, name, format, orientation, size_mm: [largeur, hauteur], margins_mm, frame_mm: [xmin, ymin, xmax, ymax], viewports: [{viewport_id, view_id, kind: "plan"|"elevation"|"section"|"missing", view_name?, rect_mm, scale?, scale_override?, center?, center_fixed, window?, clipped, hidden_names?}]}]}`
- `scale` : échelle effective ; `window` : partie du dessin visible dans le cadre ; `clipped` : le dessin déborde du cadre et y est rogné ; `hidden_names` : noms de repères de coupe ou d'élévation trop grands pour le cadre, non dessinés ; `missing` : l'élévation ou la coupe posée a été supprimée (cadre vide).
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `sheets` | tableau de ListedSheet | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/sheet.list.schema.json`](commands/sheet.list.schema.json)

### `sheet.restore`

**write** : Remet les feuilles du projet (annulation des commandes de feuilles et de fenêtres de vue).

- En bref : inverse commun des commandes `sheet.*` et `viewport.*` : remet la liste complète des feuilles, fenêtres comprises
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `sheets` | tableau de Sheet | oui | Feuilles du projet à remettre, fenêtres comprises. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/sheet.restore.schema.json`](commands/sheet.restore.schema.json)

### `sheet.revision.add`

**write** : Ajoute à une ou plusieurs feuilles un indice de révision (A, B, C… ou 01, 02…) avec sa date, son auteur et l'objet de la modification.

- En bref : entrée `{doc, sheet_ids, description, author?, date?, scheme?}` ; sortie `{revisions: [{sheet_id, index}], date}` ; inverse : `sheet.restore` (retire les indices de toutes les feuilles)
- Le même indice (objet, auteur, date) est ajouté à chaque feuille de `sheet_ids` en une commande ; chaque feuille suit sa propre suite, donc les indices peuvent différer
- Suites : `letters` (`A`, `B`… `Z`, puis `AA`, par défaut) ou `numbers` (`01`, `02`…) ; `scheme` n'est retenu que pour une feuille sans indice
- Date `AAAA-MM-JJ`, aujourd'hui par défaut (figée pour le rejeu)
- Le cartouche affiche le dernier indice et sa date
- Erreurs : `revision_description_required` (objet vide), `revision_scheme_locked` (feuille déjà indicée dans l'autre suite), `sheet_not_found` (chemin `/sheet_ids/<i>`), `invalid_input` (date)
- Stories : S11.2, S11.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `author` | texte ou `null` | non | Auteur de la modification. |
| `date` | texte ou `null` | non | Date `AAAA-MM-JJ` ; par défaut aujourd'hui. |
| `description` | texte | oui | Objet de la modification ; vide : `revision_description_required`. |
| `doc` | texte | oui | Document visé. |
| `scheme` | `letters`, `numbers` ou `null` | non | Suite des indices (`letters` : A, B… ; `numbers` : 01, 02…), retenue pour les feuilles qui n'ont encore aucun indice (S11.8/REQ-02). |
| `sheet_ids` | tableau de texte | oui | Feuilles qui reçoivent l'indice (S11.8/REQ-05). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `date` | texte | oui | Date des indices. |
| `revisions` | tableau de AddedRevision | oui | Indice ajouté à chaque feuille, dans l'ordre de `sheet_ids`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `revision_description_required`, `revision_scheme_locked`, `sheet_not_found`.

Schéma : [`commands/sheet.revision.add.schema.json`](commands/sheet.revision.add.schema.json)

### `sheet.revision.list`

**read** : Donne l'historique des indices de révision d'une feuille, du plus ancien au plus récent, et l'indice en cours.

- En bref : entrée `{doc, sheet_id}` ; sortie `{revisions, scheme, current?}` ; lecture seule
- Indices du plus ancien au plus récent, avec date, auteur et objet ; `current` = dernier indice
- Erreurs : `sheet_not_found`
- Story : S11.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `sheet_id` | texte | oui | Feuille visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `current` | texte ou `null` | non | Dernier indice, affiché par le cartouche ; aucun sans révision. |
| `revisions` | tableau de Revision | oui | Indices du plus ancien au plus récent. |
| `scheme` | `letters`, `numbers` | oui | Suite des indices de la feuille. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `sheet_not_found`.

Schéma : [`commands/sheet.revision.list.schema.json`](commands/sheet.revision.list.schema.json)

### `sheet.table.move`

**write** : Déplace un tableau posé sur une feuille (coin haut gauche, en mm papier).

- En bref : entrée `{doc, table_id, position: [x, y]}` (coin haut gauche, mm papier, arrondi au 0,1 mm) ; sortie `{table_id, position}` ; annulation `sheet.restore`
- Erreurs : `table_not_found` (tableau posé nulle part, projet inchangé) ; `invalid_input` (`/position` hors de la feuille)
- L'éditeur de feuilles du bureau l'appelle une seule fois au relâchement d'un tableau glissé ; il pose les vues par `viewport.add` et les nomenclatures par `schedule.place` au point cliqué
- Story : S24.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `position` | tableau de nombre | oui | Nouveau coin haut gauche du tableau, en mm sur la feuille ; arrondi au 0,1 mm. |
| `table_id` | texte | oui | Tableau posé sur une feuille (`schedule.place`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `position` | tableau de nombre | oui |  |
| `table_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `table_not_found`.

Schéma : [`commands/sheet.table.move.schema.json`](commands/sheet.table.move.schema.json)

### `sheet.update`

**write** : Modifie le nom, le format, l'orientation, les marges ou le numéro d'une feuille.

- En bref : entrée `{doc, sheet_id, name?, format?, width_mm?, height_mm?, orientation?, margins_mm?, order?}` ; sortie `{sheet_id}` ; inverse : `sheet.restore`
- `order` : nouveau numéro (de 1 au nombre de feuilles) ; les autres feuilles suivent.
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `A4`, `A3`, `A2`, `A1`, `A0` ou `custom` ou `null` | non |  |
| `height_mm` | nombre ou `null` | non | Hauteur d'un format personnalisé, en mm. |
| `margins_mm` | nombre ou tableau de nombre ou `null` | non | Marges en mm : une valeur ou `[haut, droite, bas, gauche]`. |
| `name` | texte ou `null` | non |  |
| `order` | entier ou `null` (min 1) | non | Nouveau numéro (place dans le projet, à partir de 1) ; les autres feuilles suivent. |
| `orientation` | `portrait`, `landscape` ou `null` | non |  |
| `sheet_id` | texte | oui | Feuille visée. |
| `width_mm` | nombre ou `null` | non | Largeur d'un format personnalisé, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `sheet_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `sheet_not_found`.

Schéma : [`commands/sheet.update.schema.json`](commands/sheet.update.schema.json)

## Terrain (`site.*`)

Terrain du projet (S20.1) : une parcelle au plus, la direction du nord et les altitudes NGF du
terrain naturel et du niveau 0 de la maison. La parcelle est un contour fermé et simple dans le
repère du plan, dessiné (`points`) ou saisi par cotes (`legs`). Saisie par cotes : départ à
`origin` (`[0, 0]` par défaut), cap initial selon l'axe +X du plan ; chaque côté tourne d'abord à
gauche de `angle_deg` degrés (angle de déviation, négatif vers la droite), puis avance de
`length_mm` ; tous les côtés sont donnés et le dernier doit revenir au départ à 10 mm près
(sinon `parcel_not_closed`, avec l'écart `gap_mm`). Nord : degrés dans le sens horaire depuis le
haut de la feuille (axe +Y du plan), ramenés dans `[0, 360)`. Altitudes saisies en mètres NGF,
enregistrées en millimètres arrondis au millimètre. En plan, la parcelle est tracée au
rez-de-chaussée et, quand le nord est réglé, chaque niveau montre une flèche nord avec la lettre
N, à droite du dessin. Toutes les commandes `site.*` s'annulent par `site.restore`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `site.feature.delete` | write | Retire un élément du terrain. |
| `site.feature.place` | write | Pose un élément du terrain : accès, stationnement, clôture, arbre ou raccordement (eau, électricité, assainissement, télécoms, gaz). |
| `site.get` | read | Renvoie le terrain du projet : parcelle avec surface et périmètre, nord, altitudes NGF. |
| `site.parcel.import_cadastre` | write | Crée ou remplace la parcelle du projet par son contour officiel du cadastre, avec en option les bâtiments existants ; place le plan dans sa position géographique. |
| `site.parcel.set` | write | Crée ou remplace la parcelle du projet : contour dessiné ou saisi par cotes (longueurs et déviations à gauche). |
| `site.parcel.update` | write | Déplace un sommet de la parcelle. |
| `site.restore` | write | Remet le terrain du projet (annulation des commandes de terrain). |
| `site.set_altitude` | write | Règle l'altitude NGF du terrain naturel et celle du niveau 0 de la maison (mètres). |
| `site.set_location` | write | Place le projet sur la carte : latitude, longitude et fuseau horaire (déduit du lieu si absent). |
| `site.set_north` | write | Règle la direction du nord en plan (degrés, sens horaire depuis le haut de la feuille). |

### `site.feature.delete`

**write** : Retire un élément du terrain.

- En bref : entrée `{doc, feature_id}` ; sortie `{}` ; inverse : `site.restore` ; élément inconnu : `feature_not_found`
- Story : S20.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `feature_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `feature_not_found`, `invalid_input`.

Schéma : [`commands/site.feature.delete.schema.json`](commands/site.feature.delete.schema.json)

### `site.feature.place`

**write** : Pose un élément du terrain : accès, stationnement, clôture, arbre ou raccordement (eau, électricité, assainissement, télécoms, gaz).

- En bref : entrée `{doc, kind, position?: [x, y], points?: [[x, y]…], props?: {rotation_deg?, size_mm?, label?}}` ; sortie `{feature_id}` ; inverse : `site.restore`
- `kind` : `access` (flèche dont la pointe est à `position`, orientée par `rotation_deg`), `parking` (rectangle de 2,5 × 5 m centré sur `position`, ou contour `points` de 3 sommets ou plus), `fence` (ligne brisée `points`), `tree` (cercle de `size_mm`, 4 m par défaut), raccordements `water`, `electricity`, `sewer`, `telecom`, `gas` (point de branchement `position`, ou tracé `points` depuis le réseau : symbole au premier point, sigle du réseau). Exactement un de `position` ou `points` (`invalid_input` sinon).
- Story : S20.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `feature_id` | texte ou `null` | non | Identifiant imposé (rejeu). |
| `kind` | `access`, `parking`, `fence`, `tree`, `water`, `electricity`, `sewer`, `telecom`, `gas` | oui |  |
| `points` | tableau de tableau de nombre ou `null` | non | Tracé en mm : clôture, tracé de raccordement depuis le réseau (2 points ou plus), contour d'un stationnement (3 points ou plus). |
| `position` | tableau de nombre ou `null` | non | Position en mm (accès, arbre, stationnement de 2,5 × 5 m, point de raccordement). |
| `props` | FeatureProps ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `feature_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/site.feature.place.schema.json`](commands/site.feature.place.schema.json)

### `site.get`

**read** : Renvoie le terrain du projet : parcelle avec surface et périmètre, nord, altitudes NGF.

- En bref : entrée `{doc}` ; sortie `{parcel: {id, polygon, area_mm2, perimeter_mm, area_m2, perimeter_m}|null, north_deg, ground_ngf_m, level0_ngf_m}` ; lecture seule
- `area_m2` et `perimeter_m` arrondis à 0,01 (affichage, REQ-04).
- `parcel.source` : provenance d'une parcelle importée du cadastre (référence, millésime, contenance), absente pour un contour saisi à la main (S24.15, panneau Terrain).
- `timezone_manual` : le fuseau diffère de celui déduit du lieu ; le panneau Terrain le redonne à `site.set_location` quand seule la position change.
- Story : S20.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `features` | tableau de SiteFeature | oui | Éléments du terrain (S20.3). |
| `ground_ngf_m` | nombre ou `null` | non | Altitude du terrain naturel en mètres NGF, ou `null`. |
| `level0_ngf_m` | nombre ou `null` | non | Altitude NGF du niveau 0, en mètres, ou `null`. |
| `location` | Location ou `null` | non | Position géographique (S06.8). |
| `north_deg` | nombre ou `null` | non | Direction du nord en degrés (sens horaire depuis le haut de la feuille), ou `null`. |
| `parcel` | ParcelOutput ou `null` | non | Parcelle, ou `null`. |
| `plans` | tableau de SitePlan | oui | Vues de plan de masse (S20.3). |
| `sun` | SunSetting ou `null` | non | Instant d'ensoleillement montré en 3D (S06.8). |
| `timezone_manual` | booléen | oui | Fuseau horaire choisi à la main : il diffère de celui déduit du lieu. À redonner à `site.set_location` pour le garder. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/site.get.schema.json`](commands/site.get.schema.json)

### `site.parcel.import_cadastre`

**write** : Crée ou remplace la parcelle du projet par son contour officiel du cadastre, avec en option les bâtiments existants ; place le plan dans sa position géographique.

- En bref : entrée `{doc, parcel_id, buildings?: bool}` (identifiant cadastral à 14 caractères donné par `cadastre.search`) ; sortie `{parcel_id, area_mm2, source, geo, buildings, north_deg}` ; inverse : `site.restore`
- Remplace la parcelle par son contour officiel du plan cadastral (service WFS de la Géoplateforme de l'IGN, données PCI Express sous Licence Ouverte Etalab 2.0). Coordonnées projetées en Lambert-93 (EPSG:2154 ; outre-mer : UTM, EPSG:5490, 2972, 2975, 4471), puis ramenées au repère du plan en mm autour d'une origine arrondie au mètre, enregistrée dans `site.geo` (gardée si le plan est déjà placé dans la même projection).
- `area_mm2` : surface du contour ; `source.contenance_m2` : contenance cadastrale (surface fiscale), qui peut en différer. `source` donne aussi la référence, le millésime (`vintage`, édition des données publiée par le service, `null` si illisible), la date d'import et la licence.
- `buildings: true` : emprises des bâtiments existants qui recouvrent la parcelle d'au moins 1 m², enregistrées comme contours de référence (`site.reference_buildings`, nature `hard` ou `light`) et tracées avec la parcelle ; sans l'option, les contours de référence précédents sont retirés.
- Nord : posé d'après la convergence des méridiens au centre de la parcelle si le nord du projet n'est pas encore réglé (`north_deg` de la sortie), inchangé sinon (`north_deg: null`). De même, la position du soleil (`site.set_location`) prend le centre de la parcelle si elle n'est pas encore réglée (S24.15).
- Service injoignable, délai dépassé ou réponse illisible : `cadastre_unreachable` (`service`), projet inchangé ; parcelle inconnue : `parcel_not_found`. Commande longue (tâche MCP).
- L'historique enregistre le résultat lu : annuler puis rétablir, ou rejouer l'historique, ne refait aucune requête.
- Story : S20.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `buildings` | booléen | non | Importe aussi les emprises des bâtiments existants qui recouvrent la parcelle (REQ-04). |
| `doc` | texte | oui | Document visé. |
| `parcel_id` | texte | oui | Identifiant cadastral de la parcelle (14 caractères), donné par `cadastre.search`. |
| `resolved` | Imported ou `null` | non | Réservé à l'historique : résultat déjà lu, rejoué sans requête. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface du contour en mm² (géométrique ; la contenance cadastrale est dans `source`). |
| `buildings` | entier (min 0) | oui | Nombre d'emprises de bâtiments importées. |
| `geo` | GeoReference | oui | Position géographique du plan. |
| `north_deg` | nombre ou `null` | non | Nord posé par l'import (degrés), `null` si le nord du projet était déjà réglé. |
| `parcel_id` | texte | oui | Identifiant de la parcelle dans le projet. |
| `source` | ParcelSource | oui | Provenance : référence, millésime, date d'import, licence, contenance. |

Erreurs : `cadastre_unreachable`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `parcel_not_found`.

Schéma : [`commands/site.parcel.import_cadastre.schema.json`](commands/site.parcel.import_cadastre.schema.json)

### `site.parcel.set`

**write** : Crée ou remplace la parcelle du projet : contour dessiné ou saisi par cotes (longueurs et déviations à gauche).

- En bref : entrée `{doc, points?: [[x, y]…], legs?: [{length_mm, angle_deg}], origin?, parcel_id?}` ; sortie `{parcel_id, area_mm2, perimeter_mm}` ; inverse : `site.restore`
- Exactement un de `points` ou `legs` (`invalid_input` sinon) ; `origin` seulement avec `legs`. Le premier point n'est pas à répéter (répété, il est retiré). Une parcelle existante est remplacée, avec un nouvel identifiant. Contour de moins de trois sommets, d'aire nulle ou qui se recoupe : `invalid_polygon`.
- Story : S20.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `legs` | tableau de LegInput ou `null` | non | Saisie par cotes : longueurs et déviations successives, tous les côtés compris ; le contour doit se refermer à 10 mm près. Exclusif de `points`. |
| `origin` | tableau de nombre ou `null` | non | Point de départ de la saisie par cotes, en mm (`[0, 0]` par défaut). |
| `parcel_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `points` | tableau de tableau de nombre ou `null` | non | Contour dessiné `[[x, y]…]` en mm, fermé implicitement (le premier point n'est pas à répéter) ; exclusif de `legs`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface en mm². |
| `parcel_id` | texte | oui |  |
| `perimeter_mm` | nombre | oui | Périmètre en mm. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `parcel_not_closed`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command site.parcel.set '{"legs":[{"angle_deg":0,"length_mm":20000},{"angle_deg":90,"length_mm":30000},{"angle_deg":90,"length_mm":20000},{"angle_deg":90,"length_mm":30000}]}'
```

Sortie de la commande :

```json
{
  "area_mm2": 600000000.0,
  "parcel_id": "01a24f84-4c00-7000-8000-000000000003",
  "perimeter_mm": 100000.0
}
```

Schéma : [`commands/site.parcel.set.schema.json`](commands/site.parcel.set.schema.json)

### `site.parcel.update`

**write** : Déplace un sommet de la parcelle.

- En bref : entrée `{doc, vertex_index, point: [x, y]}` ; sortie `{area_mm2}` ; inverse : `site.restore`
- Sommet posé sur un voisin ou contour qui se recoupe : `invalid_polygon` ; projet sans parcelle : `parcel_not_found`.
- Story : S20.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `point` | tableau de nombre | oui | Nouvelle position du sommet, en mm. |
| `vertex_index` | entier (min 0) | oui | Sommet déplacé, à partir de 0. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Nouvelle surface en mm². |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `parcel_not_found`.

Schéma : [`commands/site.parcel.update.schema.json`](commands/site.parcel.update.schema.json)

### `site.restore`

**write** : Remet le terrain du projet (annulation des commandes de terrain).

- En bref : inverse commun des commandes `site.*` : remet le terrain complet
- Story : S20.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `site` | Site | oui | Terrain à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/site.restore.schema.json`](commands/site.restore.schema.json)

### `site.set_altitude`

**write** : Règle l'altitude NGF du terrain naturel et celle du niveau 0 de la maison (mètres).

- En bref : entrée `{doc, ground_ngf_m?: m|null, level0_ngf_m?: m|null}` ; sortie `{ground_ngf_m, level0_ngf_m}` ; inverse : `site.restore`
- Valeur absente : inchangée ; `null` : effacée ; au moins une des deux ; de -500 à 9000 m.
- Story : S20.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `ground_ngf_m` | nombre ou `null` | non | Altitude du terrain naturel en mètres NGF ; `null` l'efface, absente : inchangée. |
| `level0_ngf_m` | nombre ou `null` | non | Altitude NGF du niveau 0 de la maison, en mètres ; `null` l'efface, absente : inchangée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ground_ngf_m` | nombre ou `null` | non | Altitude du terrain naturel en mètres NGF, ou `null`. |
| `level0_ngf_m` | nombre ou `null` | non | Altitude NGF du niveau 0, en mètres, ou `null`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command site.set_altitude '{"ground_ngf_m":245.3,"level0_ngf_m":245.5}'
```

Sortie de la commande :

```json
{
  "ground_ngf_m": 245.3,
  "level0_ngf_m": 245.5
}
```

Schéma : [`commands/site.set_altitude.schema.json`](commands/site.set_altitude.schema.json)

### `site.set_location`

**write** : Place le projet sur la carte : latitude, longitude et fuseau horaire (déduit du lieu si absent).

- En bref : entrée `{doc, lat, lon, timezone?}` ; sortie `{lat, lon, timezone}` ; inverse : `site.restore`
- Position arrondie au millionième de degré. Fuseau IANA ; absent : déduit du lieu pour la France métropolitaine et l'outre-mer, sinon fuseau théorique de la longitude (`Etc/GMT±n`, sans heure d'été) : donner le fuseau réel hors de France. Latitude hors de -90 à 90, longitude hors de -180 à 180 ou fuseau inconnu : `invalid_location`. Le nord du projet ne change pas.
- Story : S06.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lat` | nombre | oui | Latitude en degrés, de -90 à 90 (nord positif). |
| `lon` | nombre | oui | Longitude en degrés, de -180 à 180 (est positif). |
| `timezone` | texte ou `null` | non | Fuseau horaire IANA (`Europe/Paris`) ; par défaut celui du lieu (France et outre-mer), sinon le fuseau théorique de la longitude. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lat` | nombre | oui |  |
| `lon` | nombre | oui |  |
| `timezone` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_location`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command site.set_location '{"lat":47.32,"lon":5.04}'
```

Sortie de la commande :

```json
{
  "lat": 47.32,
  "lon": 5.04,
  "timezone": "Europe/Paris"
}
```

Schéma : [`commands/site.set_location.schema.json`](commands/site.set_location.schema.json)

### `site.set_north`

**write** : Règle la direction du nord en plan (degrés, sens horaire depuis le haut de la feuille).

- En bref : entrée `{doc, angle_deg}` (-360 à 360) ; sortie `{angle_deg}` dans `[0, 360)` ; inverse : `site.restore`
- Story : S20.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre | oui | Direction du nord en plan, en degrés dans le sens horaire depuis le haut de la feuille (axe +Y) : 0 = nord en haut, 90 = nord à droite ; de -360 à 360, ramené dans `[0, 360)`. |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre | oui | Angle enregistré, dans `[0, 360)`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command site.set_north '{"angle_deg":-15}'
```

Sortie de la commande :

```json
{
  "angle_deg": 345.0
}
```

Schéma : [`commands/site.set_north.schema.json`](commands/site.set_north.schema.json)

## Plan de masse (`siteplan.*`)

Plan de masse (S20.3) : vue de la parcelle avec le bâti projeté (emprise au sol après travaux,
murs et pièces fermées de tous les niveaux, en aplat), le bâti existant (emprise avant travaux
si elle diffère, bâtiments importés du cadastre, en tirets), les éléments du terrain, l'altitude
du terrain naturel et celle du niveau 0 (mètres NGF), la flèche nord (nord en haut tant qu'il
n'est pas réglé). Symboles et textes ont une taille fixe sur le papier (textes de 2,5 mm). Son
identifiant sert de vue : `view.render`, fenêtre de feuille (`viewport.add`) à son échelle.
Rangé dans le terrain : toutes les commandes s'annulent par `site.restore`. Sans parcelle :
`parcel_missing`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `siteplan.create` | write | Crée une vue de plan de masse : parcelle, bâti projeté et existant, éléments du terrain, altitudes et nord (1/200 par défaut). |
| `siteplan.delete` | write | Supprime une vue de plan de masse. |
| `siteplan.setback_dims` | write | Cote sur le plan de masse la distance minimale du bâti à chaque limite de la parcelle. |

### `siteplan.create`

**write** : Crée une vue de plan de masse : parcelle, bâti projeté et existant, éléments du terrain, altitudes et nord (1/200 par défaut).

- En bref : entrée `{doc, scale?, name?}` (1/200 par défaut, 1/500 proposé, toute échelle de 1 à 100 000) ; sortie `{view_id, scale}` ; inverse : `site.restore`
- Nom par défaut « Plan de masse », numéroté s'il est pris.
- Story : S20.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `name` | texte ou `null` | non | Nom ; par défaut « Plan de masse », numéroté s'il est déjà pris. |
| `scale` | entier ou `null` (min 1, max 100000) | non | Dénominateur de l'échelle : 200 (par défaut) ou 500 proposés, toute échelle de 1 à 100 000 acceptée. |
| `view_id` | texte ou `null` | non | Identifiant imposé (rejeu). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `scale` | entier (min 0) | oui | Échelle retenue. |
| `view_id` | texte | oui | Identifiant de la vue : à passer à `view.render`, `siteplan.setback_dims` ou à une fenêtre de feuille. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `parcel_missing`.

Schéma : [`commands/siteplan.create.schema.json`](commands/siteplan.create.schema.json)

### `siteplan.delete`

**write** : Supprime une vue de plan de masse.

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `site.restore`
- Story : S20.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Plan de masse visé. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/siteplan.delete.schema.json`](commands/siteplan.delete.schema.json)

### `siteplan.setback_dims`

**write** : Cote sur le plan de masse la distance minimale du bâti à chaque limite de la parcelle.

- En bref : entrée `{doc, view_id}` ; sortie `{dimensions: [{facade, boundary, facing, distance_mm, from, to}]}` ; inverse : `site.restore`
- Une cote par limite (côté `boundary` de la parcelle) : plus courte distance entre ce côté et une arête (`facade`) de l'emprise du bâti projeté, au millimètre, du point `from` de la façade au point `to` de la limite. `facing` : orientation de la limite vue de la parcelle (`N`, `NE`… d'après le nord du projet). Les cotes sont recalculées à chaque rendu ; sans bâti, aucune.
- Story : S20.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Plan de masse visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimensions` | tableau de SetbackDim | oui | Un retrait par limite de la parcelle ; vide si le projet n'a pas encore de bâti. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `parcel_missing`, `view_not_found`.

Schéma : [`commands/siteplan.setback_dims.schema.json`](commands/siteplan.setback_dims.schema.json)

## Esquisse par blocs de pièces (`sketch.*`)

Esquisse d'un niveau en blocs de pièces (`Level.sketch_blocks`) : chaque bloc est le contour
intérieur d'une future pièce (côtés horizontaux ou verticaux), avec un nom et un usage. Les blocs se
posent en s'accrochant aux blocs voisins, puis `sketch.convert` les remplace par des murs
extérieurs, des cloisons et des pièces nommées. Le domaine s'appelle `sketch` parce que `block.*`
désigne la bibliothèque de l'utilisateur (S14.5).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `sketch.convert` | write | Convertit les blocs d'esquisse en murs extérieurs, cloisons et pièces nommées, en gardant leurs dimensions intérieures. |
| `sketch.create` | write | Pose un bloc de pièce dans l'esquisse d'un niveau (contour intérieur, nom, usage), accroché aux blocs voisins. |
| `sketch.delete` | write | Supprime un bloc d'esquisse. |
| `sketch.list` | read | Liste les blocs d'esquisse avec leur surface. |
| `sketch.restore` | write | Remet les blocs d'esquisse d'un niveau (annulation des commandes d'esquisse). |
| `sketch.update` | write | Déplace, redimensionne, renomme un bloc d'esquisse ou change son usage. |

### `sketch.convert`

**write** : Convertit les blocs d'esquisse en murs extérieurs, cloisons et pièces nommées, en gardant leurs dimensions intérieures.

- En bref : entrée `{doc, level_id, block_ids?, exterior_type_id?, partition_type_id?, wall_ids?}` ; sortie `{walls, rooms}` (murs extérieurs puis cloisons ; pièces dans l'ordre des blocs) ; inverse : `command.sequence` qui retire murs et pièces et rend les blocs, en une étape
- Les blocs gardent leurs dimensions intérieures : le contour extérieur devient la face intérieure des murs extérieurs (corps vers l'extérieur) ; deux blocs voisins sont écartés de l'épaisseur de la cloison, posée sur l'axe de l'écart ; les pièces détectées prennent le nom et l'usage de leur bloc ; les blocs convertis quittent l'esquisse ; les murs déjà présents ne changent pas
- Erreurs : `doc_not_found`, `level_not_found`, `block_not_found`, `blocks_overlap` (paramètre `block_ids` : les blocs en cause), `invalid_polygon`, `walltype_not_found`, `wall_too_short`
- Story : S13.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_ids` | tableau de texte ou `null` | non | Blocs à convertir ; par défaut tous ceux du niveau. |
| `doc` | texte | oui | Document visé. |
| `exterior_type_id` | texte ou `null` | non | Type des murs extérieurs ; par défaut des murs de l'épaisseur des préférences du projet. |
| `level_id` | texte | oui | Niveau des blocs. |
| `partition_type_id` | texte ou `null` | non | Type des cloisons ; par défaut la cloison 72/48. |
| `wall_ids` | tableau de texte ou `null` | non | Identifiants imposés des murs créés, dans l'ordre de la sortie (rejeu). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rooms` | tableau de texte | oui | Pièces des blocs, dans l'ordre des blocs convertis. |
| `walls` | tableau de texte | oui | Murs créés : murs extérieurs puis cloisons. |

Erreurs : `block_not_found`, `blocks_overlap`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `level_not_found`, `wall_too_short`, `walltype_not_found`.

Schéma : [`commands/sketch.convert.schema.json`](commands/sketch.convert.schema.json)

### `sketch.create`

**write** : Pose un bloc de pièce dans l'esquisse d'un niveau (contour intérieur, nom, usage), accroché aux blocs voisins.

- En bref : entrée `{doc, level_id, points, name, usage?, snap?, block_id?}` ; les côtés à moins de `snap` mm (défaut 100, 0 : sans) des côtés d'un bloc voisin s'y posent (translation du bloc) ; sortie `{block_id, points, area_mm2}` ; inverse : `sketch.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_polygon` (moins de 4 sommets, côté oblique ou nul), `invalid_input` (nom vide après retrait des espaces, identifiant déjà pris, `snap` négatif)
- Story : S13.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui | Niveau de l'esquisse. |
| `name` | texte | oui | Nom de la pièce (« Séjour »). |
| `points` | tableau de tableau de nombre | oui | Contour intérieur de la pièce `[x, y]` en mm, côtés horizontaux ou verticaux (au moins 4 sommets). |
| `snap` | nombre ou `null` (min 0.0) | non | Distance en mm sous laquelle les côtés se posent sur ceux des blocs voisins (défaut 100 ; 0 : pas d'accrochage). |
| `usage` | `living`, `dining`, `kitchen`, `bedroom`, `office`, `bathroom`, `shower_room`, `wc`, `hallway`, `entrance`, `laundry`, `storage`, `dressing`, `garage`, `cellar`, `attic`, `technical_room`, `veranda`, `other` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface intérieure du bloc, en mm² (REQ-02). |
| `block_id` | texte | oui |  |
| `points` | tableau de tableau de nombre | oui | Contour posé, après accrochage. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `level_not_found`.

Schéma : [`commands/sketch.create.schema.json`](commands/sketch.create.schema.json)

### `sketch.delete`

**write** : Supprime un bloc d'esquisse.

- En bref : entrée `{doc, block_id}` ; sortie `{}` ; inverse : `sketch.restore`
- Erreurs : `doc_not_found`, `block_not_found`
- Story : S13.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |

Sortie :

Aucun champ.

Erreurs : `block_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/sketch.delete.schema.json`](commands/sketch.delete.schema.json)

### `sketch.list`

**read** : Liste les blocs d'esquisse avec leur surface.

- En bref : entrée `{doc, level_id?}` ; sortie `{blocks: [{block_id, level_id, name, usage?, points, area_mm2}], total_mm2}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S13.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau ; par défaut tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `blocks` | tableau de BlockInfo | oui |  |
| `total_mm2` | nombre | oui | Surface totale des blocs listés, en mm². |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/sketch.list.schema.json`](commands/sketch.list.schema.json)

### `sketch.restore`

**write** : Remet les blocs d'esquisse d'un niveau (annulation des commandes d'esquisse).

- En bref : entrée `{doc, level_id, blocks}` ; remet les blocs du niveau tels quels (annulation commune des commandes `sketch.*`) ; sortie `{}`
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S13.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `blocks` | tableau de SketchBlock | oui | Blocs du niveau à remettre, tels quels. |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/sketch.restore.schema.json`](commands/sketch.restore.schema.json)

### `sketch.update`

**write** : Déplace, redimensionne, renomme un bloc d'esquisse ou change son usage.

- En bref : entrée `{doc, block_id, points?, name?, usage?, snap?}` (`usage: null` efface l'usage) ; le nouveau contour s'accroche comme à la création ; sortie `{block_id, points, area_mm2}` ; inverse : `sketch.restore`
- Erreurs : `doc_not_found`, `block_not_found`, `invalid_polygon`, `invalid_input`
- Story : S13.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `block_id` | texte | oui |  |
| `doc` | texte | oui | Document visé. |
| `name` | texte ou `null` | non |  |
| `points` | tableau de tableau de nombre ou `null` | non | Nouveau contour (déplacement, redimensionnement), accroché comme à la création. |
| `snap` | nombre ou `null` (min 0.0) | non |  |
| `usage` | `living`, `dining`, `kitchen`, `bedroom`, `office`, `bathroom`, `shower_room`, `wc`, `hallway`, `entrance`, `laundry`, `storage`, `dressing`, `garage`, `cellar`, `attic`, `technical_room`, `veranda`, `other` ou `null` | non | Usage ; `null` l'efface. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface intérieure du bloc, en mm² (REQ-02). |
| `block_id` | texte | oui |  |
| `points` | tableau de tableau de nombre | oui | Contour posé, après accrochage. |

Erreurs : `block_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`.

Schéma : [`commands/sketch.update.schema.json`](commands/sketch.update.schema.json)

## Planchers (`slab.*`)

Chaque niveau a un plancher **de niveau** (`basis: {kind: "level"}`), créé avec lui, qui couvre
l'emprise extérieure de ses murs : murs, doublages et espaces qu'ils ferment, réunis. Un plancher
peut aussi suivre une pièce (`{kind: "room", room_id}`) ou un contour saisi (`{kind: "free"}`).
Les contours liés sont recalculés avec les pièces, dans la même opération d'historique que la
commande qui a changé les murs ; un plancher dont la pièce disparaît (fusion) garde son dernier
contour et devient libre. Contour : anneaux remplis pair-impair, en mm. Sans type, un plancher a
l'épaisseur de plancher du niveau. Le dessus est à l'altitude du niveau plus le décalage
(`offset`, négatif pour un décaissé) : c'est le sol fini des pièces qu'il porte. Sol fini d'une
pièce : son plancher de pièce, sinon le plancher libre qui la couvre au moins à moitié, sinon le
plancher du niveau.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `slab.create` | write | Crée un plancher sur un niveau, qui suit une pièce ou un contour saisi, avec son type et son décalage. |
| `slab.delete` | write | Supprime un plancher. |
| `slab.list` | read | Liste les planchers avec épaisseur et altitudes, le sol fini de chaque pièce et les ressauts. |
| `slab.restore` | write | Remet les planchers d'un niveau tels qu'ils étaient (annulation). |
| `slab.update` | write | Modifie le type, le décalage ou le contour d'un plancher (un contour saisi le rend libre). |

### `slab.create`

**write** : Crée un plancher sur un niveau, qui suit une pièce ou un contour saisi, avec son type et son décalage.

- En bref : entrée `{doc, level_id, room_id? | polygon?: [[x, y]…], floortype_id?, offset?}` (une pièce ou un contour, pas les deux) ; sortie `{slab_id, thickness}` ; inverse : `slab.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `room_not_found`, `floortype_not_found`, `invalid_polygon` (moins de trois points, aire nulle, côtés qui se coupent), `invalid_input`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `floortype_id` | texte ou `null` | non | Type de plancher ; absent : dalle de l'épaisseur de plancher du niveau. |
| `level_id` | texte | oui |  |
| `offset` | nombre ou `null` | non | Décalage du dessus par rapport à l'altitude du niveau, en mm (négatif : décaissé). |
| `polygon` | tableau de tableau de nombre ou `null` | non | Contour libre `[[x, y]…]` en mm (REQ-03) ; exclusif de `room_id`. |
| `room_id` | texte ou `null` | non | Pièce dont le plancher suit le contour (REQ-02) ; exclusif de `polygon`. |
| `slab_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `slab_id` | texte | oui |  |
| `thickness` | nombre | oui | Épaisseur en mm. |

Erreurs : `command_not_found`, `doc_not_found`, `floortype_not_found`, `invalid_input`, `invalid_polygon`, `level_not_found`, `room_not_found`.

Schéma : [`commands/slab.create.schema.json`](commands/slab.create.schema.json)

### `slab.delete`

**write** : Supprime un plancher.

- En bref : entrée `{doc, slab_id}` ; sortie `{}` ; inverse : `slab.restore`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `slab_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `slab_not_found`.

Schéma : [`commands/slab.delete.schema.json`](commands/slab.delete.schema.json)

### `slab.list`

**read** : Liste les planchers avec épaisseur et altitudes, le sol fini de chaque pièce et les ressauts.

- En bref : entrée `{doc, level_id?}` ; sortie `{slabs: [{slab_id, level_id, basis, floortype_id?, offset, thickness, top, bottom, polygon}], rooms: [{room_id, level_id, finished_floor}], steps: [{level_id, room_ids: [haute, basse], height}]}` ; `steps` = ressauts entre pièces voisines (de part et d'autre d'un même mur), avertissement `warning-floor-step`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rooms` | tableau de RoomFloor | oui | Sol fini de chaque pièce. |
| `slabs` | tableau de ListedSlab | oui |  |
| `steps` | tableau de FloorStep | oui | Ressauts entre pièces voisines (REQ-08), avertissement `warning-floor-step`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/slab.list.schema.json`](commands/slab.list.schema.json)

### `slab.restore`

**write** : Remet les planchers d'un niveau tels qu'ils étaient (annulation).

- En bref : entrée `{doc, level_id, slabs}` ; remet les planchers d'un niveau tels quels ; sert d'annulation ; sortie `{}` ; inverse : `slab.restore`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `slabs` | tableau de Slab | oui | Planchers du niveau, tels quels. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/slab.restore.schema.json`](commands/slab.restore.schema.json)

### `slab.update`

**write** : Modifie le type, le décalage ou le contour d'un plancher (un contour saisi le rend libre).

- En bref : entrée `{doc, slab_id, floortype_id?, offset?, polygon?}` ; un contour saisi rend le plancher libre ; sortie `{slab_id}` ; inverse : `slab.restore`
- Story : S04.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `floortype_id` | texte ou `null` | non | Nouveau type de plancher. |
| `offset` | nombre ou `null` | non | Nouveau décalage du dessus, en mm. |
| `polygon` | tableau de tableau de nombre ou `null` | non | Nouveau contour `[[x, y]…]` : le plancher devient libre (il ne suit plus sa pièce). |
| `slab_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `slab_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `floortype_not_found`, `invalid_input`, `invalid_polygon`, `slab_not_found`.

Schéma : [`commands/slab.update.schema.json`](commands/slab.update.schema.json)

## Trémies (`slab_opening.*`)

Trémie : vide percé dans les planchers d'un niveau (escalier, gaine, conduit, vide sur séjour).
Elle appartient au niveau et retire **toutes les couches de tous les planchers** qu'elle recouvre
(plancher du niveau et plancher de pièce superposés, ou planchers voisins) : `slab.list` donne
pour chaque plancher son `net_polygon`, contour moins les trémies. Le contour doit rester dans les
planchers visés (à 1 mm² près). Un garde-corps simple peut border certains côtés (le côté `i` va
du sommet `i` au sommet `i + 1`) ; sa hauteur vient du référentiel : règle
`<pays>.safety.guardrail_height`, paramètre `min_height`, à la date de dernière modification du
projet. En vue plan : contour et croix de vide sur le niveau, garde-corps en trait épais, contour
en pointillé sur le niveau juste en dessous.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `slab_opening.create` | write | Perce une trémie (escalier, gaine, conduit, vide) dans les planchers d'un niveau, avec un garde-corps facultatif. |
| `slab_opening.delete` | write | Rebouche une trémie. |
| `slab_opening.list` | read | Liste les trémies avec usage, surface, garde-corps et planchers percés. |
| `slab_opening.restore` | write | Remet les trémies d'un niveau telles qu'elles étaient (annulation). |
| `slab_opening.update` | write | Modifie le contour, l'usage ou le garde-corps d'une trémie. |

### `slab_opening.create`

**write** : Perce une trémie (escalier, gaine, conduit, vide) dans les planchers d'un niveau, avec un garde-corps facultatif.

- En bref : entrée `{doc, slab_id | level_id, polygon: [[x, y]…], usage: "stairs"|"shaft"|"flue"|"void", guard?: {sides: [index]}, opening_id?}` ; sortie `{opening_id, area_mm2, guard_height?, warnings}` ; `warnings` porte `rule_unverified` si la hauteur vient d'une règle non vérifiée ; inverse : `slab_opening.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `slab_not_found`, `opening_outside_slab` (surface hors plancher en `area_mm2`), `invalid_polygon` (contour qui se recoupe), `invalid_input` (côté inexistant, `slab_id` et `level_id` ensemble ou absents), `rule_missing_for_country`
- Story : S04.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `guard` | GuardInput ou `null` | non |  |
| `level_id` | texte ou `null` | non |  |
| `opening_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `polygon` | tableau de tableau de nombre | oui | Contour `[[x, y]…]` en mm. |
| `slab_id` | texte ou `null` | non | Plancher à percer ; exclusif de `level_id` (tous les planchers du niveau). |
| `usage` | `stairs`, `shaft`, `flue`, `void` | oui | `stairs`, `shaft`, `flue` ou `void`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface de la trémie en mm². |
| `guard_height` | nombre ou `null` | non | Hauteur du garde-corps posé, en mm. |
| `opening_id` | texte | oui |  |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified` si la hauteur vient d'une règle non vérifiée. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `level_not_found`, `opening_outside_slab`, `rule_missing_for_country`, `slab_not_found`.

Schéma : [`commands/slab_opening.create.schema.json`](commands/slab_opening.create.schema.json)

### `slab_opening.delete`

**write** : Rebouche une trémie.

- En bref : entrée `{doc, opening_id}` ; rebouche la trémie ; sortie `{}` ; inverse : `slab_opening.restore`
- Erreurs : `doc_not_found`, `opening_not_found`
- Story : S04.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `opening_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_not_found`.

Schéma : [`commands/slab_opening.delete.schema.json`](commands/slab_opening.delete.schema.json)

### `slab_opening.list`

**read** : Liste les trémies avec usage, surface, garde-corps et planchers percés.

- En bref : entrée `{doc, level_id?}` ; sortie `{openings: [{opening_id, level_id, polygon, usage, area_mm2, guard?, slab_ids}]}` ; `slab_ids` = planchers percés ; sert à la déduction des surfaces selon l'usage (S05.2)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `openings` | tableau de ListedOpening | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/slab_opening.list.schema.json`](commands/slab_opening.list.schema.json)

### `slab_opening.restore`

**write** : Remet les trémies d'un niveau telles qu'elles étaient (annulation).

- En bref : entrée `{doc, level_id, openings}` ; remet les trémies d'un niveau telles quelles ; annulation commune des commandes de trémies
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `openings` | tableau de SlabOpening | oui | Trémies du niveau, telles quelles. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/slab_opening.restore.schema.json`](commands/slab_opening.restore.schema.json)

### `slab_opening.update`

**write** : Modifie le contour, l'usage ou le garde-corps d'une trémie.

- En bref : entrée `{doc, opening_id, polygon?, usage?, guard?}` ; `guard: {sides: []}` retire le garde-corps ; un contour modifié doit rester dans les planchers du niveau ; sortie `{opening_id, warnings}` ; inverse : `slab_opening.restore`
- Erreurs : `doc_not_found`, `opening_not_found`, `opening_outside_slab`, `invalid_polygon`, `invalid_input`, `rule_missing_for_country`
- Story : S04.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `guard` | GuardInput ou `null` | non | Garde-corps ; `{sides: []}` le retire. |
| `opening_id` | texte | oui |  |
| `polygon` | tableau de tableau de nombre ou `null` | non |  |
| `usage` | `stairs`, `shaft`, `flue`, `void` ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `opening_id` | texte | oui |  |
| `warnings` | tableau de RuleWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `opening_not_found`, `opening_outside_slab`, `rule_missing_for_country`.

Schéma : [`commands/slab_opening.update.schema.json`](commands/slab_opening.update.schema.json)

## Accrochages (`snap.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `snap.get` | read | Donne les réglages d'accrochage du projet : modes actifs, pas de grille et d'angle, grille affichée. |
| `snap.restore` | write | Remet des réglages d'accrochage (annulation de snap.set). |
| `snap.set` | write | Change les réglages d'accrochage du projet : modes, pas de grille (au moins 1 mm), pas d'angle (1 à 90°). |

### `snap.get`

**read** : Donne les réglages d'accrochage du projet : modes actifs, pas de grille et d'angle, grille affichée.

- En bref : entrée `{doc}` ; sortie `{modes: {endpoint, midpoint, perpendicular, intersection, grid, angle, guide, ghost}, grid_mm, angle_deg, grid_visible}` ; lecture
- Défauts d'un projet neuf : tous les modes actifs sauf la grille, grille 100 mm, angle 15°, grille masquée ; réglages enregistrés dans le projet (`Project.snap`, format v56)
- Priorité quand plusieurs accroches sont à portée (8 px) : extrémité, intersection, milieu, perpendiculaire, repère, grille ; sans accroche, l'angle contraint la direction depuis le point précédent ; Alt maintenu suspend tout
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre (min 1.0, max 90.0) | non | Pas des angles contraints, en degrés (1 à 90). |
| `grid_mm` | nombre (min 1.0) | non | Pas de la grille, en millimètres (au moins 1 mm). |
| `grid_visible` | booléen | non | La vue dessine la grille. |
| `modes` | SnapModes | non |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command snap.get '{}'
```

Sortie de la commande :

```json
{
  "angle_deg": 15.0,
  "grid_mm": 100.0,
  "grid_visible": false,
  "modes": {
    "angle": true,
    "endpoint": true,
    "ghost": true,
    "grid": false,
    "guide": true,
    "intersection": true,
    "midpoint": true,
    "perpendicular": true
  }
}
```

Schéma : [`commands/snap.get.schema.json`](commands/snap.get.schema.json)

### `snap.restore`

**write** : Remet des réglages d'accrochage (annulation de snap.set).

- En bref : entrée `{doc, snap}` ; remet des réglages d'accrochage (inverse de `snap.set`)
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `snap` | SnapSettings | oui | Réglages à remettre. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre (min 1.0, max 90.0) | non | Pas des angles contraints, en degrés (1 à 90). |
| `grid_mm` | nombre (min 1.0) | non | Pas de la grille, en millimètres (au moins 1 mm). |
| `grid_visible` | booléen | non | La vue dessine la grille. |
| `modes` | SnapModes | non |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command snap.restore '{"snap":{"angle_deg":15.0,"grid_mm":250.0,"grid_visible":false,"modes":{"angle":true,"endpoint":true,"ghost":true,"grid":true,"guide":true,"intersection":true,"midpoint":true,"perpendicular":true}}}'
```

Sortie de la commande :

```json
{
  "angle_deg": 15.0,
  "grid_mm": 250.0,
  "grid_visible": false,
  "modes": {
    "angle": true,
    "endpoint": true,
    "ghost": true,
    "grid": true,
    "guide": true,
    "intersection": true,
    "midpoint": true,
    "perpendicular": true
  }
}
```

Schéma : [`commands/snap.restore.schema.json`](commands/snap.restore.schema.json)

### `snap.set`

**write** : Change les réglages d'accrochage du projet : modes, pas de grille (au moins 1 mm), pas d'angle (1 à 90°).

- En bref : entrée `{doc, modes?, grid_mm?, angle_deg?, grid_visible?}` ; sortie comme `snap.get` ; un mode absent garde sa valeur ; annulation : `snap.restore` remet les réglages précédents
- Erreur : `invalid_input` (pas de grille sous 1 mm, pas d'angle hors de 1° à 90°)
- Interface : F9 bascule la grille (affichée et accrochée), F10 l'accrochage d'angle
- Story : S24.18

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre ou `null` | non | Pas des angles contraints, en degrés (1 à 90). |
| `doc` | texte | oui | Document visé. |
| `grid_mm` | nombre ou `null` | non | Pas de la grille, en millimètres (au moins 1 mm). |
| `grid_visible` | booléen ou `null` | non | La vue dessine la grille. |
| `modes` | ModesInput ou `null` | non | Modes à activer (`true`) ou désactiver (`false`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_deg` | nombre (min 1.0, max 90.0) | non | Pas des angles contraints, en degrés (1 à 90). |
| `grid_mm` | nombre (min 1.0) | non | Pas de la grille, en millimètres (au moins 1 mm). |
| `grid_visible` | booléen | non | La vue dessine la grille. |
| `modes` | SnapModes | non |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command snap.set '{"grid_mm":250,"modes":{"grid":true}}'
```

Sortie de la commande :

```json
{
  "angle_deg": 15.0,
  "grid_mm": 250.0,
  "grid_visible": false,
  "modes": {
    "angle": true,
    "endpoint": true,
    "ghost": true,
    "grid": true,
    "guide": true,
    "intersection": true,
    "midpoint": true,
    "perpendicular": true
  }
}
```

Schéma : [`commands/snap.set.schema.json`](commands/snap.set.schema.json)

## Escaliers (`stair.*`)

Escalier droit, quart tournant (gauche ou droite) ou demi-tour entre deux niveaux, enregistré sur
son niveau de départ. Seuls les paramètres sont gardés : hauteur à monter (différence des sols
finis sous le pied et sous l'arrivée), nombre de hauteurs, giron, tracé et contrôles sont
recalculés à chaque lecture et suivent les niveaux et les trémies. Sans nombre imposé, le nombre
de hauteurs est celui qui approche le plus la hauteur visée ; sans giron imposé, le giron est le
milieu de la plage de Blondel, réduit pour tenir dans `max_run` si besoin ; si aucune
combinaison ne tient (Blondel et hauteur maximale), l'escalier est créé au giron qui tient, avec
`stair_blondel_out_of_range`. Ligne de foulée à 50 cm du limon intérieur (au milieu pour un
escalier droit ou étroit) ; balancement : le giron est constant sur la ligne de foulée et
l'orientation des nez tourne progressivement autour du virage. Hauteur visée, plage de Blondel et
échappée viennent du référentiel (`<pays>.stairs.riser_height`, `.blondel`, `.headroom`), règles
de l'art (`nature: "practice"`), non réglementaires pour une maison individuelle.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `stair.check` | read | Contrôle un escalier : hauteur de marche, loi de Blondel, échappée, trémie d'arrivée. |
| `stair.create` | write | Crée un escalier droit, quart tournant ou demi-tour entre deux niveaux : marches, giron, emprise et reculement calculés. |
| `stair.delete` | write | Supprime un escalier. |
| `stair.list` | read | Liste les escaliers avec leurs paramètres et leur calcul. |
| `stair.restore` | write | Remet les escaliers d'un niveau tels qu'ils étaient (annulation). |
| `stair.update` | write | Modifie un escalier (forme, position, largeur, marches, giron, place disponible). |

### `stair.check`

**read** : Contrôle un escalier : hauteur de marche, loi de Blondel, échappée, trémie d'arrivée.

- En bref : entrée `{doc, stair_id}` ; sortie `{stair_id, checks: [{id, value?, min?, max?, rule_id?, status: "pass"|"fail"|"no_rule", code?}], opening_id?, warnings}` ; contrôles `riser_height`, `blondel` (2 h + g), `headroom` (échappée minimale le long de la ligne de foulée, verticalement depuis chaque nez de marche : sous une trémie du niveau d'arrivée jusqu'au plafond de ce niveau, ailleurs jusqu'à la sous-face de son plancher) et `opening` ; codes `stair_riser_too_high`, `stair_blondel_out_of_range`, `stair_headroom_too_low`, `stair_no_opening` ; `opening_id` = trémie traversée (lien escalier-trémie)
- Erreurs : `doc_not_found`, `stair_not_found`, `level_not_found`, `rule_missing_for_country`
- Story : S04.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `stair_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `checks` | tableau de StairCheck | oui |  |
| `opening_id` | texte ou `null` | non | Trémie du niveau d'arrivée traversée par l'escalier (lien escalier-trémie, S04.2/REQ-10). |
| `stair_id` | texte | oui |  |
| `warnings` | tableau de RuleWarning | oui | `rule_unverified` pour chaque règle non vérifiée utilisée. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `rule_missing_for_country`, `stair_not_found`.

Schéma : [`commands/stair.check.schema.json`](commands/stair.check.schema.json)

### `stair.create`

**write** : Crée un escalier droit, quart tournant ou demi-tour entre deux niveaux : marches, giron, emprise et reculement calculés.

- En bref : entrée `{doc, from_level_id, to_level_id, shape: "straight"|"quarter_left"|"quarter_right"|"half", origin: [x, y], direction_deg, width, risers?, going?, stringer?, max_run?, stair_id?}` ; `origin` = milieu de la première contremarche, `width` limons compris, `max_run` = reculement disponible ; sortie `{stair_id, rise, risers, riser_height, going, footprint, run, warnings}` ; inverse : `stair.restore`
- Erreurs : `doc_not_found`, `level_not_found`, `invalid_input` (niveau d'arrivée identique ou plus bas, dimensions nulles, virage qui ne tient pas dans les girons), `rule_missing_for_country`
- Story : S04.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `direction_deg` | nombre | oui | Direction de montée, en degrés. |
| `doc` | texte | oui | Document visé. |
| `from_level_id` | texte | oui | Niveau de départ. |
| `going` | nombre ou `null` | non | Giron imposé en mm. |
| `max_run` | nombre ou `null` | non | Reculement disponible en mm. |
| `origin` | tableau de nombre | oui | Milieu de la première contremarche, en mm. |
| `risers` | entier ou `null` (min 0) | non | Nombre de hauteurs imposé. |
| `shape` | `straight`, `quarter_left`, `quarter_right`, `half` | oui | `straight`, `quarter_left`, `quarter_right` ou `half`. |
| `stair_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `stringer` | nombre ou `null` | non | Épaisseur des limons en mm (0 par défaut). |
| `to_level_id` | texte | oui | Niveau d'arrivée. |
| `width` | nombre | oui | Largeur en mm, limons compris. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `footprint` | tableau de tableau de nombre | oui | Emprise au sol `[[x, y]…]`. |
| `going` | nombre | oui |  |
| `rise` | nombre | oui | Hauteur à monter en mm. |
| `riser_height` | nombre | oui |  |
| `risers` | entier (min 0) | oui | Nombre de hauteurs de marche. |
| `run` | nombre | oui | Longueur de reculement en mm. |
| `stair_id` | texte | oui |  |
| `warnings` | tableau de RuleWarning | oui | `stair_blondel_out_of_range`, `rule_unverified`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `rule_missing_for_country`.

Schéma : [`commands/stair.create.schema.json`](commands/stair.create.schema.json)

### `stair.delete`

**write** : Supprime un escalier.

- En bref : entrée `{doc, stair_id}` ; sortie `{}` ; inverse : `stair.restore`
- Erreurs : `doc_not_found`, `stair_not_found`
- Story : S04.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `stair_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `stair_not_found`.

Schéma : [`commands/stair.delete.schema.json`](commands/stair.delete.schema.json)

### `stair.list`

**read** : Liste les escaliers avec leurs paramètres et leur calcul.

- En bref : entrée `{doc, level_id?}` ; sortie `{stairs: [{stair_id, from_level_id, stair, computed?, error?}]}` ; `computed` comme la sortie de `stair.create`, absent avec `error` si l'escalier ne se calcule plus (niveau d'arrivée supprimé)
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau de départ ; par défaut tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `stairs` | tableau de ListedStair | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/stair.list.schema.json`](commands/stair.list.schema.json)

### `stair.restore`

**write** : Remet les escaliers d'un niveau tels qu'ils étaient (annulation).

- En bref : entrée `{doc, level_id, stairs}` ; remet les escaliers d'un niveau tels quels ; annulation commune des commandes d'escaliers
- Erreurs : `doc_not_found`, `level_not_found`
- Story : S04.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `stairs` | tableau de Stair | oui | Escaliers du niveau, tels quels. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/stair.restore.schema.json`](commands/stair.restore.schema.json)

### `stair.update`

**write** : Modifie un escalier (forme, position, largeur, marches, giron, place disponible).

- En bref : entrée `{doc, stair_id, to_level_id?, shape?, origin?, direction_deg?, width?, risers?, going?, stringer?, max_run?, reset?: ["risers"|"going"|"max_run"]}` ; `reset` rend un paramètre automatique ; sortie comme `stair.create` ; inverse : `stair.restore`
- Erreurs : `doc_not_found`, `stair_not_found`, `level_not_found`, `invalid_input`, `rule_missing_for_country`
- Story : S04.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `direction_deg` | nombre ou `null` | non |  |
| `doc` | texte | oui | Document visé. |
| `going` | nombre ou `null` | non |  |
| `max_run` | nombre ou `null` | non |  |
| `origin` | tableau de nombre ou `null` | non |  |
| `reset` | tableau de `risers`, `going`, `max_run` | non | Paramètres imposés à rendre automatiques : `risers`, `going`, `max_run`. |
| `risers` | entier ou `null` (min 0) | non |  |
| `shape` | `straight`, `quarter_left`, `quarter_right`, `half` ou `null` | non |  |
| `stair_id` | texte | oui |  |
| `stringer` | nombre ou `null` | non |  |
| `to_level_id` | texte ou `null` | non |  |
| `width` | nombre ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `footprint` | tableau de tableau de nombre | oui | Emprise au sol `[[x, y]…]`. |
| `going` | nombre | oui |  |
| `rise` | nombre | oui | Hauteur à monter en mm. |
| `riser_height` | nombre | oui |  |
| `risers` | entier (min 0) | oui | Nombre de hauteurs de marche. |
| `run` | nombre | oui | Longueur de reculement en mm. |
| `stair_id` | texte | oui |  |
| `warnings` | tableau de RuleWarning | oui | `stair_blondel_out_of_range`, `rule_unverified`. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `rule_missing_for_country`, `stair_not_found`.

Schéma : [`commands/stair.update.schema.json`](commands/stair.update.schema.json)

## Outils du métier Structure (`structure.*`)

Aides des outils à la souris du métier Structure (S24.5) : reprise du contour d'une pièce fermée
(Maj+clic des outils Plancher, Trémie et Faux plafond). Le contrôle d'un escalier en aperçu passe par
`stair.create` et `stair.check` exécutés sur une copie du document, sans commande à part.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `structure.room_outline` | read | Donne le contour de la pièce fermée qui contient un point (reprise d'un contour à la souris). |

### `structure.room_outline`

**read** : Donne le contour de la pièce fermée qui contient un point (reprise d'un contour à la souris).

- En bref : entrée `{doc, level_id, point: [x, y]}` ; sortie `{room_id, polygon: [[x, y]…]}`, anneau extérieur de la pièce fermée qui contient le point, tel que `room.list` le donne (face intérieure des murs et doublages), sans répéter le premier sommet ; lecture seule
- Erreurs : `doc_not_found`, `level_not_found`, `structure_no_room` (aucune pièce fermée ne contient le point)
- Story : S24.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui | Niveau des pièces. |
| `point` | tableau de nombre | oui | Point cliqué, en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `polygon` | tableau de tableau de nombre | oui | Anneau extérieur de la pièce, sans répéter le premier sommet, en mm. |
| `room_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `structure_no_room`.

Schéma : [`commands/structure.room_outline.schema.json`](commands/structure.room_outline.schema.json)

## Ensoleillement (`sun.*`)

Soleil du projet (S06.8) : position calculée par l'algorithme public de la NOAA (d'après
J. Meeus), à moins de 0,5° de l'algorithme SPA du NREL, réfraction comprise, pour la position
réglée par `site.set_location`. Azimut compté depuis le nord géographique dans le sens horaire ;
sur le plan, le nord du projet (`site.set_north`) s'y ajoute. Sans position : `location_missing`.
Hors périmètre : masques lointains (relief, immeubles voisins), apports solaires.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `sun.set` | write | Règle la date et l'heure locales dont le soleil éclaire la vue 3D (azimut, hauteur, ombres). |
| `sun.study` | read | Écrit une série d'images de la vue 3D au fil d'une journée, à intervalle donné. |

### `sun.set`

**write** : Règle la date et l'heure locales dont le soleil éclaire la vue 3D (azimut, hauteur, ombres).

- En bref : entrée `{doc, datetime}` ; sortie `{datetime, azimuth_deg, elevation_deg, plan_bearing_deg, warnings}` ; inverse : `site.restore`
- `datetime` : heure locale du fuseau du projet `AAAA-MM-JJTHH:MM[:SS]`, ou avec décalage (`…Z`, `…+02:00`) convertie en heure locale ; une heure sautée au passage à l'heure d'été est prise une heure plus tard. La vue 3D prend alors la lumière et les ombres du soleil à cet instant ; ombres longues comprises quand il est bas.
- Soleil sous l'horizon : avertissement `sun_below_horizon` et éclairage de nuit (ambiant seul, sans ombre).
- Story : S06.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `datetime` | texte | oui | Date et heure locales au fuseau du projet, `AAAA-MM-JJTHH:MM[:SS]` ; avec un décalage (`…+02:00`, `…Z`), convertie en heure locale. |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `azimuth_deg` | nombre | oui | Azimut du soleil, degrés depuis le nord géographique dans le sens horaire. |
| `datetime` | texte | oui | Heure locale enregistrée, `AAAA-MM-JJTHH:MM:SS`. |
| `elevation_deg` | nombre | oui | Hauteur du soleil au-dessus de l'horizon, degrés (réfraction comprise). |
| `plan_bearing_deg` | nombre | oui | Azimut du soleil sur le plan, degrés dans le sens horaire depuis le haut de la feuille (nord du projet pris en compte). |
| `warnings` | tableau de SunWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `location_missing`.

Schéma : [`commands/sun.set.schema.json`](commands/sun.set.schema.json)

### `sun.study`

**read** : Écrit une série d'images de la vue 3D au fil d'une journée, à intervalle donné.

- En bref : entrée `{doc, date, from, to, step_min, camera?, dir, width_px?, height_px?}` ; sortie `{images: [{time, path, azimuth_deg, elevation_deg}]}` ; lecture seule, tâche longue
- Une image PNG par pas de `from` à `to` compris (heures locales `HH:MM`), vue par la caméra de la vue 3D `camera` (`3d` par défaut), 1280 × 720 pixels par défaut ; 200 images au plus. Fichiers `sun-AAAA-MM-JJ-HHMM.png` dans le dossier `dir`, qui doit exister (sinon `write_failed`). Le réglage de `sun.set` n'est pas modifié. Les images sont écrites une fois toutes calculées : une étude annulée n'en laisse aucune (S24.15).
- Story : S06.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `camera` | texte ou `null` | non | Vue 3D dont la caméra est prise (`3d` par défaut). |
| `date` | texte | oui | Jour étudié, `AAAA-MM-JJ`. |
| `dir` | texte | oui | Dossier existant où écrire les images. |
| `doc` | texte | oui | Document visé. |
| `from` | texte | oui | Heure locale de la première image, `HH:MM`. |
| `height_px` | entier ou `null` (min 16, max 4096) | non | Hauteur des images en pixels (720 par défaut). |
| `step_min` | entier (min 1, max 1440) | oui | Pas entre deux images, en minutes. |
| `to` | texte | oui | Heure locale de la dernière image au plus, `HH:MM`. |
| `width_px` | entier ou `null` (min 16, max 4096) | non | Largeur des images en pixels (1280 par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `images` | tableau de StudyImage | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `location_missing`, `render_unavailable`, `view_not_found`, `write_failed`.

Schéma : [`commands/sun.study.schema.json`](commands/sun.study.schema.json)

## Surfaces (`surface.*`)

Surfaces au sol et habitable des pièces, calculées à la lecture (rien n'est rangé). La surface au
sol est l'aire du contour de la pièce, mesuré au nu intérieur des murs et cloisons. La surface
habitable suit la règle `<pays>.surface.habitable` du référentiel, à la date de dernière
modification du projet : usages et niveaux exclus en entier, puis ouvrages déduits, puis parties
de hauteur sous le seuil. Les surfaces sont en mm² ; l'arrondi au centième de m² se fait à
l'affichage, sur le total exact.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `surface.methods.list` | read | Liste les méthodes de calcul des surfaces du pack du projet (surface habitable, Carrez, surface de plancher…), avec leur référence et la méthode par défaut. |
| `surface.report` | read | Donne, par niveau et pour le projet, la surface au sol et la surface habitable de chaque pièce, avec le motif de chaque exclusion. |

### `surface.methods.list`

**read** : Liste les méthodes de calcul des surfaces du pack du projet (surface habitable, Carrez, surface de plancher…), avec leur référence et la méthode par défaut.

- En bref : entrée `{doc}` ; sortie `{methods: [{id, label_key, reference, default}]}` : méthodes du pack de la juridiction du projet (celles du parent pour une région qui n'en déclare pas) ; lecture seule
- Story : S23.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé : les méthodes du pack de sa juridiction. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `methods` | tableau de ListedMethod | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/surface.methods.list.schema.json`](commands/surface.methods.list.schema.json)

### `surface.report`

**read** : Donne, par niveau et pour le projet, la surface au sol et la surface habitable de chaque pièce, avec le motif de chaque exclusion.

- En bref : entrée `{doc, level_id?, phase?: "existing"|"projected"}` (défaut `projected`) ; sortie `{rule?: {id, country, verified}, phase, levels: [{level_id, name, rooms: [{room_id, name, floor_mm2, habitable_mm2?, exclusions: [{reason_key, category?, area_mm2}], height_assumed?, not_closed?}], totals: {floor_mm2, habitable_mm2?}}], totals, warnings: [{code, rule_id?, room_id?}]}`
- Usages exclus (catégories de la règle) : `garage` (`garages`), `cellar` (`cellars`), `attic` (`unfinished_attics`, combles non aménagés), `veranda` (`verandas`) ; niveaux de type cave (`cellars`) et sous-sol (`basements`) : `reason.excluded_use`, `reason.excluded_level`.
- Ouvrages déduits si la règle les liste : trémies d'escalier et emprises des escaliers (`steps_and_stairwells`, `reason.stairs`), gaines et conduits (`ducts`, `reason.ducts`) ; une trémie de vide n'a pas de plancher et se déduit toujours (`reason.slab_opening`).
- Hauteur : sans plafond défini, hauteur sous plafond du niveau, avec `height_assumed` ; partie sous le seuil `min_height` : `reason.height_below_min`.
- `warnings` : `rule_unverified` (avec `rule_id`), `rule_missing_for_country` (surfaces au sol seules, sans `habitable_mm2`), `height_assumed` et `room_not_closed` (avec `room_id`) ; une pièce non fermée reste listée, hors des totaux.
- `phase` : pièces recalculées avec les murs de la phase (S16.1) ; un mur démoli disparaît en `projected`.
- `method` (S23.4) : méthode du pack de la juridiction du projet (`fr.habitable` par défaut en France, `fr.carrez`, `fr.plancher`) ; la sortie rappelle `method: {id, label_key, reference}` pour l'en-tête des tableaux ; `habitable_mm2` est alors la surface selon cette méthode. Chaque méthode est une règle du domaine `surface` décrite par ses paramètres (`min_height`, `deductions`, `excluded`), déclarée dans le manifeste du pack (`surface_methods`) : aucun code propre au pays. Un pack sans méthode : surface habitable, sans `method`.
- Erreurs : `doc_not_found`, `level_not_found`, `unknown_method` (méthode absente du pack)
- Story : S05.2, S23.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement ce niveau. |
| `method` | texte ou `null` | non | Méthode de calcul du pack du projet (`fr.habitable`, `fr.carrez`, `ch.sia416`) ; absente : la méthode par défaut du pack (S23.4). |
| `phase` | `existing`, `projected` | non | `existing` ou `projected` (par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `levels` | tableau de LevelSurface | oui |  |
| `method` | ReportMethod ou `null` | non | Méthode appliquée (S23.4) ; absente quand le pack n'en déclare aucune. |
| `phase` | `existing`, `projected` | oui |  |
| `rule` | ReportRule ou `null` | non | Règle appliquée ; absente sans règle pour le pays. |
| `totals` | Totals | oui |  |
| `warnings` | tableau de ReportWarning | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `unknown_method`.

Schéma : [`commands/surface.report.schema.json`](commands/surface.report.schema.json)

## Takeoff (`takeoff.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `takeoff.compute` | read | Renvoie les lignes de métré du projet (catégorie d'ouvrage, quantité, unité, objets d'origine) et leurs totaux, regroupés par niveau, pièce, lot, phase ou lot de travaux. |
| `takeoff.export` | read | Exporte les lignes de métré, sans prix, en XLSX, ODS ou CSV. |
| `takeoff.rules` | read | Renvoie les règles de métré en vigueur : unité, seuil de déduction des vides et lot de travaux de chaque catégorie. |
| `takeoff.shape.create` | write | Dessine une forme de métré sur un niveau : surface (polygone fermé, en m²) ou longueur (polyligne, en ml, et surface verticale si une hauteur est donnée), nommée et rattachée à une pièce, un lot et une phase. |
| `takeoff.shape.delete` | write | Supprime une forme de métré. |
| `takeoff.shape.restore` | write | Remet les formes de métré d'un niveau telles qu'elles étaient (annulation). |
| `takeoff.shape.update` | write | Modifie une forme de métré : tracé, nom, catégorie, lot de travaux, lot, phase ou hauteur. |

### `takeoff.compute`

**read** : Renvoie les lignes de métré du projet (catégorie d'ouvrage, quantité, unité, objets d'origine) et leurs totaux, regroupés par niveau, pièce, lot, phase ou lot de travaux.

- En bref : entrée `{doc, group_by?, categories?, level_ids?, rules?, phase_filter?, locale?}` ; sortie `{lines, totals, recomputed}` ; requête
- Lignes : `line_id`, catégorie, lot de travaux (`trade`), clé de libellé, nom lisible (`name`), code de la sorte (`kind`) et matériau éventuels, quantité, unité, pièce, lot, niveau, phase, objets d'origine (`object_ids`)
- `name` (lignes et totaux) : ouvrage, sorte et matériau dans la langue `locale`, à défaut celle du projet (« Appareil électrique · Prise 16 A ») ; c'est ce texte que montrent le panneau et les tableaux exportés, `kind` garde le code qui sert aux prix
- Catégories : `wall_layer` et `partition` (une ligne par couche, m² de face = longueur du tracé × hauteur, avec le pignon jusqu'au rampant et la suite du mur qui dépasse d'un toit plus bas, même sans `wall.attach_to_roof` ; vides déduits au-delà du seuil), `lining` (une ligne par couche hors lame d'air, dans la pièce bordée), `floor_covering` et `ceiling` (m² de la pièce, matériau de finition s'il y en a un), `skirting` (ml : périmètre de la pièce moins les portes qui y donnent), `slab` (m³ net), `door`, `window`, `stair`, `electrical` (u, par sorte ; un bloc de n postes compte n), `finish` (m² par face finie, S06.7 ; le pignon ne compte que sur la face extérieure, et sur les deux faces si le mur est attaché à la toiture ; la suite du mur au-dessus d'un toit plus bas, toujours sur la seule face extérieure), `partial_demolition` (m³ de mur démoli pour une baie neuve dans un mur conservé, lot `demolition`, état `demolished`) et `infill` (m³ de rebouchage d'une baie existante démolie, état `new`), S16.3 ; volumes arrondis au millième
- Phase (S16.3) : chaque ligne d'un objet à phase porte `kept`, `demolished`, `new`, ou `temporary` pour un objet provisoire (étaiement, protection), compté à part ; `phase_filter` ne garde que les lignes des états donnés (les lignes sans phase, pièces et finitions, sont alors écartées)
- `group_by` : `level`, `room`, `lot`, `phase`, `trade`, combinables ; `totals` additionne par groupe et par ouvrage (catégorie, sorte, matériau, unité) ; sans `group_by`, totaux du projet
- Règles : `data/takeoff/rules.fr.json`, puis la copie de l'utilisateur dans le stockage de l'application (`takeoff/rules.json`, même forme, champs partiels), puis `rules` de l'appel, catégorie par catégorie
- Cache par objet : seules les lignes des objets touchés sont recalculées (`recomputed`) ; les finitions sont recalculées à chaque appel
- Formes de métré (S17.2) : une ligne par forme, nommée (`label`), dans sa catégorie, en m² (surface) ou ml (longueur), plus une ligne m² de surface verticale pour une longueur qui a une hauteur ; unité de la forme, lot de travaux de la forme, sinon de la règle de la catégorie, sinon `other` ; les totaux séparent les ouvrages par nom
- Toitures (S15.3) : `roofing` (lot `roofing`) : une ligne m² par pan (`kind` `pan`, surface rampante dessus compris débords, lucarnes et fenêtres de toit déduites au-delà de `deduct_openings_over_m2`), une ligne m² par lucarne, de toute forme (`kind` `pan`, surface rampante de son toit, seulement si son percement est déduit du pan), une ligne ml par sorte de ligne de toiture (`ridge`, `hip`, `valley`, `rake`, `eave`, longueurs sur la pente ; lucarnes comprises : `valley` compte aussi leur raccord avec le pan, `rake` le bord haut d'un chien-assis) et, si la règle donne `units_per_m2` (produit de couverture choisi), une ligne `element` en u (surface nette × éléments par m², arrondi à l'unité supérieure) ; `flashing` (lot `roofing`) : gouttières `gutter` (ml d'égout) et descentes `downpipe` (u : une par tranche commencée de `downpipe_every_m` mètres de chaque longueur continue d'égout, 12 par défaut ; un tronçon de moins de 3 m coupé par une lucarne se raccorde à son voisin), et pour un toit d'annexe (S15.15) le solin `wall_flashing` (ml, tout le raccord contre la maison) et, là où l'eau y arrive, le chéneau `box_gutter` (ml), avec ses descentes ; une lucarne qui atteint l'égout interrompt l'égout et la gouttière sur sa largeur ; `framing` (lot `framing`) : bois de charpente S15.2 en ml et en m³ par type et section (`kind` `rafter:63x175`)
- Sanitaires et meubles : comptés quand ils existeront dans le modèle (E09, S14.4)
- Erreurs : `level_not_found`, `invalid_input` (unité inconnue, seuil négatif, `downpipe_every_m` ou `units_per_m2` non positif)
- Story : S17.1, S17.2, S16.3, S15.3, S15.7, S15.15

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `categories` | tableau de texte ou `null` | non | Catégories retenues ; absentes : toutes. |
| `doc` | texte | oui | Document visé. |
| `group_by` | tableau de `level`, `room`, `lot`, `phase`, `trade` | non | Regroupements des totaux ; absents : totaux du projet. |
| `level_ids` | tableau de texte ou `null` | non | Niveaux retenus ; absents : tous. |
| `locale` | texte ou `null` | non | Langue des noms (`fr`, `en`…) ; absente : celle du projet. |
| `phase_filter` | tableau de `kept`, `demolished`, `new`, `temporary` ou `null` | non | États de phase retenus (S16.3) ; absents : toutes les lignes. Une ligne sans phase (pièce, finition) est écartée dès qu'un filtre est donné. |
| `rules` | tableau de RuleOverride | non | Règles modifiées pour ce calcul, catégorie par catégorie. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lines` | tableau de Line | oui |  |
| `recomputed` | entier (min 0) | oui | Objets dont les lignes ont été recalculées (les autres viennent du cache). |
| `totals` | tableau de Total | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/takeoff.compute.schema.json`](commands/takeoff.compute.schema.json)

### `takeoff.export`

**read** : Exporte les lignes de métré, sans prix, en XLSX, ODS ou CSV.

- En bref : entrée `{doc, path, format, group_by?, locale?}` ; sortie `{path, sheets?, rows}` ; requête
- Lignes de métré sans prix : libellé, lot de travaux, phase, pièce, niveau, quantité, unité ; une feuille par regroupement en XLSX et ODS
- Erreurs : `write_failed`
- Story : S17.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `format` | `xlsx`, `ods`, `csv` | oui |  |
| `group_by` | tableau de `lot`, `phase`, `trade` | non | Une feuille par groupe (classeurs) ; absents : une seule feuille. |
| `locale` | texte ou `null` | non | Langue des libellés et des nombres ; absente : celle du projet. |
| `path` | texte | oui | Fichier à écrire. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `path` | texte | oui |  |
| `rows` | entier (min 0) | oui | Lignes de métré ou d'estimation écrites. |
| `sheets` | tableau de texte ou `null` | non | Feuilles du classeur ; absentes en CSV. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `write_failed`.

Schéma : [`commands/takeoff.export.schema.json`](commands/takeoff.export.schema.json)

### `takeoff.rules`

**read** : Renvoie les règles de métré en vigueur : unité, seuil de déduction des vides et lot de travaux de chaque catégorie.

- En bref : entrée `{doc}` ; sortie `{rules: [{category, unit, trade, deduct_openings_over_m2?, deduct_door_widths?}]}` ; requête
- Règles en vigueur : fichier fourni complété par celui de l'utilisateur
- Story : S17.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `rules` | tableau de Rule | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/takeoff.rules.schema.json`](commands/takeoff.rules.schema.json)

### `takeoff.shape.create`

**write** : Dessine une forme de métré sur un niveau : surface (polygone fermé, en m²) ou longueur (polyligne, en ml, et surface verticale si une hauteur est donnée), nommée et rattachée à une pièce, un lot et une phase.

- En bref : entrée `{doc, level_id, points, closed, name, category, trade?, lot_id?, phase?, height?}` ; sortie `{shape_id, quantity, unit, vertical_area?, room_id?}` ; annulation : supprime la forme
- Surface : polygone fermé d'au moins 3 sommets (le premier peut être répété à la fin), en m² ; longueur : polyligne ouverte d'au moins 2 sommets, en ml ; `height` (longueur seulement) donne aussi la surface verticale en m²
- Rattachement : pièce qui contient le centre de gravité de la surface ou le milieu de la polyligne, retrouvée à chaque calcul ; lot donné, sinon celui de la pièce ; phase `kept`, `demolished` ou `new`
- Les formes ne sont pas des objets du bâtiment : seuls `takeoff.compute` et la vue fournie « Métrés » les montrent
- Erreurs : `level_not_found`, `lot_not_found`, `invalid_polygon` (polygone qui se recoupe ou de surface nulle), `invalid_input` (polyligne de longueur nulle, nom ou catégorie vides, hauteur sur une surface)
- Story : S17.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte | oui | Catégorie d'ouvrage (ex. `floor_covering`, ou une catégorie libre). |
| `closed` | booléen | oui | `true` : surface (polygone fermé) ; `false` : longueur (polyligne ouverte). |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` (min 0.0) | non | Hauteur d'une longueur en mm (surface verticale) ; refusée pour une surface. |
| `level_id` | texte | oui |  |
| `lot_id` | texte ou `null` | non | Lot du projet ; absent : celui de la pièce qui contient la forme. |
| `name` | texte | oui | Nom de l'ouvrage (ex. `Ragréage`). |
| `phase` | `kept`, `demolished`, `new` ou `null` | non | Phase de l'ouvrage. |
| `points` | tableau de tableau de nombre | oui | Sommets `[x, y]` en mm : au moins 3 pour une surface, 2 pour une longueur. |
| `shape_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `trade` | texte ou `null` | non | Lot de travaux ; absent : celui de la règle de la catégorie, sinon `other`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `quantity` | nombre | oui | Surface en m² ou longueur en ml, arrondie au centième. |
| `room_id` | texte ou `null` | non | Pièce qui contient la forme. |
| `shape_id` | texte | oui |  |
| `unit` | texte | oui | `m2` (surface) ou `ml` (longueur). |
| `vertical_area` | nombre ou `null` | non | Surface verticale en m² d'une longueur qui a une hauteur. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `level_not_found`, `lot_not_found`.

Schéma : [`commands/takeoff.shape.create.schema.json`](commands/takeoff.shape.create.schema.json)

### `takeoff.shape.delete`

**write** : Supprime une forme de métré.

- En bref : entrée `{doc, shape_id}` ; sortie `{}` ; annulation : recrée la forme
- Erreurs : `shape_not_found`
- Story : S17.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `shape_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `shape_not_found`.

Schéma : [`commands/takeoff.shape.delete.schema.json`](commands/takeoff.shape.delete.schema.json)

### `takeoff.shape.restore`

**write** : Remet les formes de métré d'un niveau telles qu'elles étaient (annulation).

- En bref : entrée `{doc, level_id, shapes}` ; sortie `{}` ; remet les formes d'un niveau telles quelles (inverse des trois commandes précédentes)
- Erreurs : `level_not_found`
- Story : S17.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui |  |
| `shapes` | tableau de TakeoffShape | oui | Formes de métré du niveau, telles quelles. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/takeoff.shape.restore.schema.json`](commands/takeoff.shape.restore.schema.json)

### `takeoff.shape.update`

**write** : Modifie une forme de métré : tracé, nom, catégorie, lot de travaux, lot, phase ou hauteur.

- En bref : entrée `{doc, shape_id, points?, closed?, name?, category?, trade?, lot_id?, phase?, height?}` ; sortie comme `takeoff.shape.create` ; annulation : valeurs précédentes
- `null` sur `trade`, `lot_id`, `phase` ou `height` retire la valeur ; fermer une polyligne oublie sa hauteur
- Erreurs : `shape_not_found`, `lot_not_found`, `invalid_polygon`, `invalid_input`
- Story : S17.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non |  |
| `closed` | booléen ou `null` | non |  |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` | non | Hauteur d'une longueur en mm ; `null` : sans surface verticale. |
| `lot_id` | texte ou `null` | non | Lot du projet ; `null` : celui de la pièce. |
| `name` | texte ou `null` | non |  |
| `phase` | `kept`, `demolished`, `new` ou `null` | non | Phase ; `null` : sans phase. |
| `points` | tableau de tableau de nombre ou `null` | non |  |
| `shape_id` | texte | oui |  |
| `trade` | texte ou `null` | non | Lot de travaux ; `null` : celui de la règle de la catégorie. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `quantity` | nombre | oui | Surface en m² ou longueur en ml, arrondie au centième. |
| `room_id` | texte ou `null` | non | Pièce qui contient la forme. |
| `shape_id` | texte | oui |  |
| `unit` | texte | oui | `m2` (surface) ou `ml` (longueur). |
| `vertical_area` | nombre ou `null` | non | Surface verticale en m² d'une longueur qui a une hauteur. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_polygon`, `lot_not_found`, `shape_not_found`.

Schéma : [`commands/takeoff.shape.update.schema.json`](commands/takeoff.shape.update.schema.json)

## Gabarits (`template.*`)

Un gabarit est un point de départ de projet. Gabarit fourni : `maison-individuelle` (RDC et R+1,
calques par défaut). Gabarits de l'utilisateur : archives `.plancraft` du stockage de
l'application (`templates/<id>.plancraft`), nommés par le nom de leur projet. Un gabarit ne garde
jamais la fiche client ni l'adresse du chantier.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `template.list` | read | Liste les gabarits de projet : fournis et enregistrés par l'utilisateur. |
| `template.save` | session | Enregistre le projet comme gabarit de l'utilisateur, sans fiche client et, par défaut, sans objets dessinés. |

### `template.list`

**read** : Liste les gabarits de projet : fournis et enregistrés par l'utilisateur.

- En bref : entrée `{language?}` (langue des noms des gabarits fournis, défaut `fr`) ; sortie `{templates: [{template_id, name, source: "builtin"|"user"}]}`
- Story : S01.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `language` | texte ou `null` | non | Langue des noms des gabarits fournis (défaut `fr`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `templates` | tableau de ListedTemplate | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/template.list.schema.json`](commands/template.list.schema.json)

### `template.save`

**session** : Enregistre le projet comme gabarit de l'utilisateur, sans fiche client et, par défaut, sans objets dessinés.

- En bref : entrée `{doc, name, include_objects?}` ; enregistre le projet comme gabarit de l'utilisateur : niveaux, calques, préférences, bibliothèques et fiche concepteur (avec son logo) ; avec `include_objects: true`, les objets dessinés aussi ; nom unique sans tenir compte de la casse ; sortie `{template_id}` ; hors historique
- Erreurs : `doc_not_found`, `template_name_taken`, `io_error`
- Story : S01.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `include_objects` | booléen | non | Garder aussi les objets dessinés (REQ-04) ; par défaut : niveaux, calques, préférences et fiche concepteur seulement. |
| `name` | texte | oui | Nom du gabarit, unique. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `template_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `io_error`, `template_name_taken`.

Schéma : [`commands/template.save.schema.json`](commands/template.save.schema.json)

## Thème et jetons de design (`theme.*`)

Jetons de design : fichier unique `design/tokens.json` (couleurs claires et sombres des métiers, des
phases, de l'encre, de la sélection et des surfaces ; polices ; rayons ; espacements). Les variables
de style des interfaces en sont générées à la construction (`apps/shared/tokens`), et le contrôle
`scripts/checks/tokens_check.py` vérifie les couleurs des icônes, les contrastes et les polices.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `theme.get` | read | Donne le thème choisi, le thème appliqué et les jetons de design : couleurs des métiers et des phases, encre, sélection, polices, rayons, espacements. |
| `theme.set` | session | Choisit le thème de l'interface : clair, sombre ou celui du système ; préférence de l'utilisateur, hors du projet. |

### `theme.get`

**read** : Donne le thème choisi, le thème appliqué et les jetons de design : couleurs des métiers et des phases, encre, sélection, polices, rayons, espacements.

- En bref : entrée `{}` ; sortie `{theme, resolved, tokens}` ; `resolved` = `light` ou `dark` (pour `system`, celui que l'hôte a lu du système, clair par défaut) ; `tokens` = arbre de `design/tokens.json` avec la valeur du thème appliqué pour chaque couleur et la famille pour chaque police (`tokens.trade.electricity` = `#C2410C` en clair)
- Story : S14.7

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `resolved` | `light`, `dark` | oui |  |
| `theme` | `light`, `dark` ou `system` | oui |  |
| `tokens` | valeur JSON | oui | Jetons du thème appliqué : `trade.*`, `phase.*`, `ink`, `selection`, `surface.*`, `font.*` (familles), `radius.*`, `space.*`. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/theme.get.schema.json`](commands/theme.get.schema.json)

### `theme.set`

**session** : Choisit le thème de l'interface : clair, sombre ou celui du système ; préférence de l'utilisateur, hors du projet.

- En bref : entrée `{theme}` (`light`, `dark` ou `system`) ; sortie `{theme}` ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- La préférence est gardée dans les données de l'utilisateur (`preferences/theme.json`) et reprise à la session suivante ; sans préférence, le thème est `system`
- Erreur : `invalid_input` (thème inconnu, le thème ne change pas)
- Story : S14.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `theme` | `light`, `dark` ou `system` | oui | `light`, `dark` ou `system`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `theme` | `light`, `dark` ou `system` | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command theme.set '{"theme":"dark"}'
```

Sortie de la commande :

```json
{
  "theme": "dark"
}
```

Schéma : [`commands/theme.set.schema.json`](commands/theme.set.schema.json)

## Thermal (`thermal.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `thermal.check` | read | Contrôle les parois et menuiseries neuves ou modifiées de la phase projetée : R des murs et planchers et Uw, Ud, Sw des menuiseries comparés aux exigences de la zone climatique du chantier. |
| `thermal.report` | read | Liste les parois déperditives, murs, planchers et toitures (entre une pièce chauffée et l'extérieur ou une pièce non chauffée) avec leur surface, leur résistance R, leur coefficient U et leur orientation, et les menuiseries qu'elles portent avec Uw et Sw. |
| `thermal.restore` | write | Rétablit les données thermiques du projet telles quelles (annulation). |

### `thermal.check`

**read** : Contrôle les parois et menuiseries neuves ou modifiées de la phase projetée : R des murs et planchers et Uw, Ud, Sw des menuiseries comparés aux exigences de la zone climatique du chantier.

- En bref : entrée `{doc, postal_code?}` ; sortie `{zone, column, department, zone_rule_id, rule_ids, findings: [{rule_id, object_id, key, found, required}], warnings, data_missing, not_checked: [{object_id, reason}], lines: [{object_id, room_id, state, rule_id?, gaps: [{key, found, required}], reasons}]}` ; `lines` donne un état par ligne de `thermal.report`, dans son ordre (murs, planchers, menuiseries) : `gap`, `missing` (donnée manquante), `review` (voir `reasons`), `ok` (comparée et suffisante), `existing` (existante, non comparée) ou `no_rule` ; département tiré du code postal donné, sinon de l'adresse du chantier (`info.site_address` ; 20000-20199 : 2A, 20200 et plus : 2B), zone par `fr.thermal.climate_zone`, colonne d'exigences `h1`, `h2` ou `h3` (H3 au-dessus de l'altitude de la règle, d'après `site.ground_ngf` : `h2`). Seuls les éléments neufs de la phase projetée sont contrôlés : mur ou plancher neuf qui a une couche isolante, mur existant qui reçoit un doublage isolant neuf ou un mur isolé neuf accolé, ouverture neuve. Un isolant ajouté en changeant le type d'une paroi existante ne se voit pas : le dessiner en doublage neuf ou marquer la paroi neuve (`phase.set`). R des couches (sans arrondi ni résistances superficielles ; `found` est arrondi vers le bas) sous le minimum de `fr.thermal.opaque_min_r` : `wall_r` (mur vers l'extérieur ou un local non chauffé), `low_floor_r` (plancher bas), `attic_floor_r` (combles), `flat_roof_r` (toiture-terrasse). Menuiseries (`fr.thermal.glazing`) : `window_uw` (fenêtre de plus de la petite surface, ou porte-fenêtre, au-dessus de `window_uw_max`), `door_ud` (entrée d'une maison individuelle au-dessus de `entrance_door_ud_max` : porte d'une pièce Entrée ; Ud donné comme `uw` par `opening.set_thermal`), `window_sw` (baie à volet dont Sw, protection déployée, dépasse `mobile_protection_sw_max`). `data_missing` : éléments travaillés sans λ, R ou Uw, et toitures (leurs couches ne sont pas dans le modèle). `not_checked` : éléments laissés à l'examen, `reason` parmi `small_window` (la règle vise Ug), `area_at_threshold`, `altitude_at_threshold`, `ground_floor` (terre-plein ou vide sanitaire), `buried_wall` (mur neuf ou isolé à neuf dit enterré), `insulated_ceiling` (faux plafond isolé sous un plancher existant, sous le minimum : un faux plafond n'a pas de phase), `upper_floor` (local non chauffé autre que des combles), `solar_protection` (volet sans Sw), `roof_window` (la règle fournie ne dit pas si elle vise les fenêtres de toit), `unheated_side` (menuiserie vers un local non chauffé), `door` (autre porte extérieure, ou porte d'un immeuble), `no_insulation` (mur ou plancher neuf sans couche isolante : la règle vise les travaux d'isolation), `professional_sw` (Sw d'une baie d'un lot professionnel). `warnings` porte `rule_unverified` par règle appliquée non vérifiée, `existing_building_only` pour un projet au profil neuf, `thermal_altitude_unknown` en H3 sans altitude (exigences de basse altitude appliquées), `thermal_existing_insulation` (parois existantes isolées, sous le minimum ou de résistance inconnue, non contrôlées, `count`), `rule_missing_for_country` quand le pays n'a pas la règle des parois ou des menuiseries, et reprend de `thermal.report` `thermal_room_open`, `thermal_room_unclosed`, `thermal_resistance_thickness` et `thermal_ceilings_overlap` : « aucun écart » ne vaut que sans eux. Lecture seule.
- Erreurs : `doc_not_found`, `climate_zone_unknown` (`postal_code` donné, sinon adresse du chantier : pas d'adresse de chantier, adresse d'un autre pays que le projet, ou code postal hors métropole), `rule_missing_for_country` (pays ou date sans table des zones)
- Story : S19.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `postal_code` | texte ou `null` | non | Code postal du chantier ; par défaut, celui de l'adresse du projet. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `column` | texte | oui | Colonne d'exigences appliquée : `h1`, `h2` ou `h3`. |
| `data_missing` | tableau de texte | oui | Éléments travaillés qu'on n'a pas pu contrôler faute de λ, R ou Uw (S19.3). |
| `department` | texte | oui |  |
| `findings` | tableau de Finding | oui |  |
| `lines` | tableau de CheckedLine | oui | Une entrée par ligne de `thermal.report`, dans le même ordre : murs, planchers, menuiseries. |
| `not_checked` | tableau de NotChecked | oui | Éléments travaillés que la règle laisse à l'examen, avec le motif. |
| `rule_ids` | tableau de texte | oui |  |
| `warnings` | tableau de Warning | oui | `rule_unverified` pour chaque règle appliquée non vérifiée ; `existing_building_only` pour un projet au profil neuf ; `thermal_altitude_unknown` en H3 sans altitude du chantier (exigences de basse altitude appliquées) ; `thermal_existing_insulation` (parois existantes isolées sous le minimum, non contrôlées) ; `rule_missing_for_country` (parois ou menuiseries non contrôlées, faute de règle) ; `thermal_room_open` et `thermal_room_unclosed` (pièces ouvertes) et `thermal_resistance_thickness`, `thermal_ceilings_overlap`, comme dans `thermal.report`. |
| `zone` | texte | oui | Zone climatique du département (`H1a`…`H3`). |
| `zone_rule_id` | texte | oui | Règle qui donne la zone. |

Erreurs : `climate_zone_unknown`, `command_not_found`, `doc_not_found`, `invalid_input`, `rule_missing_for_country`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command thermal.check '{"postal_code":"21000"}'
```

Sortie de la commande :

```json
{
  "column": "h1",
  "data_missing": [],
  "department": "21",
  "findings": [],
  "lines": [],
  "not_checked": [],
  "rule_ids": [
    "fr.thermal.climate_zone",
    "fr.thermal.opaque_min_r",
    "fr.thermal.glazing"
  ],
  "warnings": [
    {
      "code": "rule_unverified",
      "message_key": "warning-rule-unverified",
      "params": {
        "rule_id": "fr.thermal.climate_zone"
      }
    }
  ],
  "zone": "H1c",
  "zone_rule_id": "fr.thermal.climate_zone"
}
```

Schéma : [`commands/thermal.check.schema.json`](commands/thermal.check.schema.json)

### `thermal.report`

**read** : Liste les parois déperditives, murs, planchers et toitures (entre une pièce chauffée et l'extérieur ou une pièce non chauffée) avec leur surface, leur résistance R, leur coefficient U et leur orientation, et les menuiseries qu'elles portent avec Uw et Sw.

- En bref : entrée `{doc, level_id?}` ; sortie `{walls: [{wall_id, level_id, side, room_id, other_room_id?, boundary, behind_wall_ids, from, to, area_mm2, layers: [{material_id?, thickness_mm, r_m2k_w?}], r_layers_m2k_w?, r_m2k_w?, u_w_m2k?, orientation_deg, thermal_data_missing}], windows: [{opening_id, wall_id?, roof_id?, kind?, level_id, room_id, area_mm2, boundary, orientation_deg, uw?, sw?, thermal_data_missing}], floors: [{kind, slab_id?, roof_id?, ceiling_id?, level_id, room_id, other_room_id?, boundary?, area_mm2, layers, r_layers_m2k_w?, r_m2k_w?, u_w_m2k?, thermal_data_missing}], rooms: [{room_id, level_id, heated}], warnings}` ; `floors` : planchers et toitures d'une pièce chauffée, `kind` parmi `low_floor` (sur local non chauffé ou sur vide), `ground_floor` (niveau le plus bas : sol ou vide sanitaire, sans U), `upper_floor` (sous combles ou local non chauffé), `flat_roof`, `roof` (toiture sans couches connues : donnée manquante) ; chaque mur est parcouru par pas de 100 mm : une portion est déperditive quand un côté est une pièce chauffée et l'autre l'extérieur (`exterior`) ou une pièce non chauffée (`unheated`) ; sans pièce en face, `contact` du mur (`wall.update`), ou du mur accolé le plus froid qui en a un, remplace l'extérieur : `heated_building` et `ground` (R des couches, sans `r_m2k_w` ni U), ou `unheated` sans `other_room_id` ; les menuiseries de ces murs restent `exterior` ; `side` = face côté chauffé ; couches de l'extérieur (face droite) vers l'intérieur, doublages compris ; R d'une couche = R fourni, sinon épaisseur / λ ; `r_m2k_w` = somme + résistances superficielles de `data/thermal/surface_resistances.json` (flux horizontal ; vers un local non chauffé, Rse = Rsi) ; `area_mm2` = longueur × hauteur du mur moins la part des baies dans la portion ; là où un autre mur touche celui-ci, la portion suit ce qui borde le mur juste à côté ; un mur accolé (parallèle à 30° près, à 300 mm au plus) est traversé : la paroi est découpée de face, chaque ligne garde les murs qui y sont pleins (`wall_id` le plus proche de la pièce, `behind_wall_ids` les autres), avec leurs couches et la lame d'air ; une menuiserie compte là où aucun mur plus froid ne la cache ; une fenêtre de toit au-dessus d'une pièce chauffée (au moins un tiers de sa surface) est listée avec `roof_id`, sans `wall_id` ni `kind`, et déduite de la toiture ; un plancher non saisi garde sa ligne, sans `slab_id` ni couches ; `orientation_deg` = azimut de la face froide depuis le nord (`site.north_deg`, nord en haut sinon), sens horaire ; `warnings` porte toujours `thermal_indicative` (ponts thermiques non comptés), `thermal_surface_unverified` tant que les résistances superficielles fournies ne sont pas vérifiées, `thermal_resistance_thickness` pour un matériau dont le R, donné sans épaisseur, sert à plusieurs épaisseurs, `thermal_room_open` pour une pièce que des démolitions ouvrent, ou déjà ouverte et dont les murs ne bordent plus 60 % du tour (extension effacée) : comptée comme l'extérieur, `thermal_room_unclosed` pour une autre pièce, chauffée ou non, déjà ouverte dans le dessin, ou d'un niveau importé sans murs (comptée avec son dernier contour), et `thermal_data_missing` pour une paroi dont une couche n'a ni λ ni R (mur sans type compris) et pour une menuiserie sans Uw. L'isolant d'un faux plafond (`dropceiling.create`, `insulation`) s'ajoute aux couches là où il est, sous le plancher haut d'une pièce chauffée ou, dans la pièce non chauffée du dessous, sous un plancher bas : cette part a sa ligne, avec `ceiling_id` ; sa plaque et l'air au-dessus ne sont pas comptés, et une toiture reste en donnée manquante ; deux faux plafonds isolés qui se recouvrent donnent `thermal_ceilings_overlap`, un seul isolant étant compté dans la partie commune.
- Erreurs : `doc_not_found`
- Story : S19.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `floors` | tableau de ReportFloor | oui | Planchers et toitures, par pièce chauffée. |
| `rooms` | tableau de ReportRoom | oui | Pièces et leur état chauffé. |
| `walls` | tableau de ReportWall | oui |  |
| `warnings` | tableau de Warning | oui | Toujours `thermal_indicative` (hors ponts thermiques), `thermal_surface_unverified` tant que les résistances superficielles fournies ne sont pas vérifiées ; `thermal_data_missing` (paroi ou menuiserie sans donnée), `thermal_resistance_thickness` (une résistance donnée sans épaisseur sert à plusieurs épaisseurs du même matériau), `thermal_room_open` (pièce que des démolitions ouvrent, ou dont presque tous les murs ont disparu : comptée comme l'extérieur), `thermal_room_unclosed` (pièce déjà ouverte dans le dessin : comptée avec son dernier contour), `thermal_ceilings_overlap` (deux faux plafonds isolés d'un niveau se recouvrent : un seul isolant y est compté). |
| `windows` | tableau de ReportWindow | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command thermal.report '{}'
```

Sortie de la commande :

```json
{
  "floors": [],
  "rooms": [],
  "walls": [],
  "warnings": [
    {
      "code": "thermal_indicative",
      "message_key": "warning-thermal-indicative",
      "params": {}
    },
    {
      "code": "thermal_surface_unverified",
      "message_key": "warning-thermal-surface-unverified",
      "params": {}
    }
  ],
  "windows": []
}
```

Schéma : [`commands/thermal.report.schema.json`](commands/thermal.report.schema.json)

### `thermal.restore`

**write** : Rétablit les données thermiques du projet telles quelles (annulation).

- En bref : entrée `{doc, thermal}` ; remet les données thermiques du projet telles quelles ; annulation commune de `material.set_thermal`, `opening.set_thermal` et `room.set_heated`
- Erreurs : `doc_not_found`
- Story : S19.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `thermal` | Thermal | oui | Données thermiques du projet, telles quelles. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command thermal.restore '{"thermal":{}}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/thermal.restore.schema.json`](commands/thermal.restore.schema.json)

## Titleblock (`titleblock.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `titleblock.apply` | write | Pose un modèle de cartouche sur les feuilles désignées ; les champs se remplissent depuis le projet. |
| `titleblock.list` | read | Liste les modèles de cartouche fournis, avec leurs champs (automatiques et libres). |
| `titleblock.set_fields` | write | Remplit les champs libres du cartouche d'une feuille (une valeur vide efface le champ). |

### `titleblock.apply`

**write** : Pose un modèle de cartouche sur les feuilles désignées ; les champs se remplissent depuis le projet.

- En bref : entrée `{doc, titleblock_id, sheet_ids}` ; sortie `{count}` ; inverse : `sheet.restore` (cartouches précédents)
- Le cartouche se dessine dans le coin bas droit du cadre (réduit s'il ne tient pas), le tableau des indices au-dessus ; un changement de modèle garde les champs libres que le nouveau modèle connaît
- `sheet.list` donne pour chaque feuille le cartouche résolu (`titleblock.fields` : nom, libellé traduit, valeur) et les indices
- Erreurs : `titleblock_not_found`, `sheet_not_found` (chemin `/sheet_ids/<i>`)
- Story : S11.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `sheet_ids` | tableau de texte | oui | Feuilles qui reçoivent le cartouche. |
| `titleblock_id` | texte | oui | Modèle de cartouche (`titleblock.list`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Nombre de feuilles qui portent le cartouche. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `sheet_not_found`, `titleblock_not_found`.

Schéma : [`commands/titleblock.apply.schema.json`](commands/titleblock.apply.schema.json)

### `titleblock.list`

**read** : Liste les modèles de cartouche fournis, avec leurs champs (automatiques et libres).

- En bref : entrée `{doc}` ; sortie `{titleblocks: [{titleblock_id, name, fields, free_fields, size_mm}]}` ; lecture seule
- Modèles fournis : `compact` (bandeau 180 × 60 mm) et `column` (colonne 70 × 130 mm), décrits en données dans `data/titleblocks/<id>.json` (zones et champs) ; noms dans la langue du projet
- Champs automatiques, lus dans le projet à chaque dessin : `company`, `logo`, `client`, `site_address`, `project`, `sheet_title`, `sheet_number` (`1/3`), `scale` (échelles des fenêtres, `Échelles multiples` au-delà de 3), `date` (date de l'indice en cours, sinon jour de la dernière modification), `revision`
- Story : S11.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `titleblocks` | tableau de ListedTemplate | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/titleblock.list.schema.json`](commands/titleblock.list.schema.json)

### `titleblock.set_fields`

**write** : Remplit les champs libres du cartouche d'une feuille (une valeur vide efface le champ).

- En bref : entrée `{doc, sheet_id, fields: {nom: valeur}}` ; sortie `{sheet_id}` ; inverse : `sheet.restore` (valeurs précédentes)
- Seuls les champs libres du modèle posé sont acceptés (`phase`, `drawn_by`, `checked_by` selon le modèle) ; une valeur vide efface le champ
- Erreurs : `unknown_field` (champ automatique, inconnu, ou feuille sans cartouche), `sheet_not_found`
- Story : S11.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `fields` | objet | oui | Valeurs des champs libres, par nom ; une valeur vide efface le champ. |
| `sheet_id` | texte | oui | Feuille visée (elle doit porter un cartouche). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `sheet_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `sheet_not_found`, `unknown_field`.

Schéma : [`commands/titleblock.set_fields.schema.json`](commands/titleblock.set_fields.schema.json)

## Outil actif (`tool.*`)

L'outil actif est un état de l'application (hors projet et hors historique), partagé par
l'interface, la CLI et un client MCP connecté (`mcp --connect`). La barre de commande de
l'application de bureau (`apps/shared/ui/commandbar/`) le montre : pastille et nom traduit de
l'outil, une pastille par paramètre tirée du schéma d'entrée de sa commande, nom de la commande
tel qu'au registre.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `tool.get` | read | Outil actif de l'application, sa commande et ses paramètres. |
| `tool.set` | session | Active un outil de l'application avec ses paramètres, validés contre le schéma de sa commande ; partagé par l'interface, la ligne de commande et l'assistant. |

### `tool.get`

**read** : Outil actif de l'application, sa commande et ses paramètres.

- En bref : entrée `{}` ; sortie `{tool?, command?, params}` (`tool` absent tant qu'aucun outil n'a été choisi) ; lecture seule
- Story : S14.10

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `command` | texte ou `null` | non | Commande de l'outil, nom du registre (jamais traduit). |
| `gesture` | `point`, `host`, `segment`, `polyline`, `polygon`, `rectangle`, `apply`, `anchors` ou `null` | non | Geste de l'outil (S24.1) : `point`, `host`, `segment`, `polyline`, `polygon`, `rectangle` ou `apply`. |
| `params` | objet | oui |  |
| `points` | tableau de tableau de nombre | non | Points déjà saisis du geste en cours (mm) ; absent : aucun. |
| `tool` | texte ou `null` | non | Outil actif ; absent : aucun outil choisi depuis le lancement. |
| `typed` | texte | non | Longueur en cours de saisie au clavier ; absente : aucune. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/tool.get.schema.json`](commands/tool.get.schema.json)

### `tool.set`

**session** : Active un outil de l'application avec ses paramètres, validés contre le schéma de sa commande ; partagé par l'interface, la ligne de commande et l'assistant.

- En bref : entrée `{tool, params?}` ; sortie `{tool, command?, params}` ; état d'application, sans annulation
- `tool` : identifiant d'un outil déclaré au registre (`command.list`, bloc `tools`), ou `select` (aucune commande)
- `params` : valeurs de l'entrée de la commande de l'outil (longueurs en mm), ajoutées aux valeurs propres de l'outil (`kind` des fenêtres, des prises…) ; validées contre le schéma de la commande sans ses champs obligatoires (le tracé fournit points et cible)
- Erreurs : `tool_not_found` (`/tool`), `invalid_input` (`/params/<champ>`, ou `/params` pour un champ inconnu) ; dans les deux cas l'outil actif ne change pas
- Story : S14.10

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `params` | objet ou `null` | non | Valeurs de l'entrée de la commande de l'outil (longueurs en mm), validées contre son schéma ; elles complètent les valeurs de l'outil. Absent : celles de l'outil seules. |
| `tool` | texte | oui | Outil à activer : un identifiant d'outil du registre (`command.list`), ou `select`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `command` | texte ou `null` | non | Commande de l'outil, nom du registre (jamais traduit). |
| `gesture` | `point`, `host`, `segment`, `polyline`, `polygon`, `rectangle`, `apply`, `anchors` ou `null` | non | Geste de l'outil (S24.1) : `point`, `host`, `segment`, `polyline`, `polygon`, `rectangle` ou `apply`. |
| `params` | objet | oui |  |
| `points` | tableau de tableau de nombre | non | Points déjà saisis du geste en cours (mm) ; absent : aucun. |
| `tool` | texte ou `null` | non | Outil actif ; absent : aucun outil choisi depuis le lancement. |
| `typed` | texte | non | Longueur en cours de saisie au clavier ; absente : aucune. |

Erreurs : `command_not_found`, `invalid_input`, `tool_not_found`.

Schéma : [`commands/tool.set.schema.json`](commands/tool.set.schema.json)

## Visite guidée (`tour.*`)

Visite de l'interface en 6 étapes, déclarées dans `data/ui/tour.json` (rail des métiers, vue, barre
de commande, inspecteur, journal, exporter) ; chaque étape vise une zone marquée `data-tour="<id>"`
et ses textes sont les clés `tour-*` de `locales/<langue>/tour.ftl`. Composant partagé
`apps/shared/ui/tour/Tour.svelte`.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `tour.set` | session | Enregistre l'état de la visite guidée : terminée, passée ou à reproposer ; préférence de l'utilisateur, hors du projet. |
| `tour.status` | read | Donne l'état de la visite guidée (nouvelle, terminée ou passée), s'il faut la proposer au démarrage et ses étapes. |

### `tour.set`

**session** : Enregistre l'état de la visite guidée : terminée, passée ou à reproposer ; préférence de l'utilisateur, hors du projet.

- En bref : entrée `{state, step?}` ; sortie `{state}` ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- L'état est gardé dans les données de l'utilisateur (`preferences/tour.json`) ; `new` fait reproposer la visite
- Erreur : `invalid_input` (`step` hors de 1 au nombre d'étapes)
- Story : S25.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `state` | `new`, `done`, `skipped` | oui | `new` (la visite sera reproposée), `done` ou `skipped`. |
| `step` | entier ou `null` (min 1) | non | Dernière étape affichée, de 1 au nombre d'étapes. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `state` | `new`, `done`, `skipped` | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command tour.set '{"state":"skipped","step":2}'
```

Sortie de la commande :

```json
{
  "state": "skipped"
}
```

Schéma : [`commands/tour.set.schema.json`](commands/tour.set.schema.json)

### `tour.status`

**read** : Donne l'état de la visite guidée (nouvelle, terminée ou passée), s'il faut la proposer au démarrage et ses étapes.

- En bref : entrée `{}` ; sortie `{state, step?, offer, steps}` ; `state` = `new`, `done` ou `skipped`
- `offer` est vrai tant que la visite n'a été ni terminée ni passée : l'écran d'accueil propose alors la visite et le projet d'exemple
- `steps` : étapes de la visite dans l'ordre, avec `id`, `target`, `title_key` et `body_key`
- Story : S25.6

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `offer` | booléen | oui | Vrai si l'écran d'accueil doit proposer la visite et l'exemple (REQ-05, REQ-08). |
| `state` | `new`, `done`, `skipped` | oui | `new` (à proposer au démarrage), `done` ou `skipped`. |
| `step` | entier ou `null` (min 0) | non | Dernière étape affichée (à partir de 1). |
| `steps` | tableau de TourStep | oui | Étapes de la visite, dans l'ordre (REQ-06). |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/tour.status.schema.json`](commands/tour.status.schema.json)

## Panneaux de l'interface (`ui.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `ui.layout.get` | read | Donne la disposition des panneaux : ouverts par emplacement, onglet actif, tailles. |
| `ui.layout.set` | session | Enregistre la disposition des panneaux ; préférence de l'utilisateur, hors du projet. |
| `ui.panels.list` | read | Donne les panneaux de l'interface visibles dans le mode courant : nom, icône, emplacement, commandes qui les rafraîchissent. |
| `ui.views.close` | session | Ferme un onglet de vue ; l'onglet du plan ne se ferme pas. |
| `ui.views.list` | read | Donne les onglets de vues ouverts dans la zone de dessin, le partage et l'onglet actif de chaque moitié. |
| `ui.views.open` | session | Ouvre une vue (3D, coupe, élévation, feuille) dans un onglet actif, ou active son onglet déjà ouvert. |
| `ui.views.split` | session | Partage la zone de dessin en deux vues côte à côte, part de gauche entre 20 et 80 %. |

### `ui.layout.get`

**read** : Donne la disposition des panneaux : ouverts par emplacement, onglet actif, tailles.

- En bref : entrée `{}` ; sortie `{slots: {left, right, bottom}, active: {slot: id}, sizes: {slot: px}}` ; lecture
- Disposition enregistrée par `ui.layout.set` (données de l'utilisateur `ui/layout.json`), sinon panneaux déclarés `open` ; un panneau inconnu d'une disposition enregistrée est ignoré
- Story : S24.2

Entrée :

Aucun champ.

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `active` | objet | non | Onglet actif par emplacement. |
| `sizes` | objet | non | Taille de chaque emplacement, en pixels. |
| `slots` | objet | oui | Panneaux ouverts par emplacement, dans l'ordre des onglets. |

Erreurs : `command_not_found`, `invalid_input`.

Schéma : [`commands/ui.layout.get.schema.json`](commands/ui.layout.get.schema.json)

### `ui.layout.set`

**session** : Enregistre la disposition des panneaux ; préférence de l'utilisateur, hors du projet.

- En bref : entrée `{slots, active?, sizes?}` ; sortie la disposition gardée, onglet actif complété ; hors historique (préférence de l'utilisateur, rien n'est écrit dans le projet)
- Erreur : `invalid_input` (panneau inconnu, chemin `/slots/<emplacement>`)
- Les panneaux appellent le registre par `ui_call(command, args)` (bureau : commande Tauri ; navigateur : `app.call`), jamais par une fonction propre au panneau
- Story : S24.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `active` | objet | non | Onglet actif par emplacement. |
| `sizes` | objet | non | Taille de chaque emplacement, en pixels. |
| `slots` | objet | oui | Panneaux ouverts par emplacement, dans l'ordre des onglets. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `active` | objet | non | Onglet actif par emplacement. |
| `sizes` | objet | non | Taille de chaque emplacement, en pixels. |
| `slots` | objet | oui | Panneaux ouverts par emplacement, dans l'ordre des onglets. |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command ui.layout.set '{"slots":{"bottom":[],"left":[],"right":["inspector","library"]}}'
```

Sortie de la commande :

```json
{
  "active": {
    "right": "inspector"
  },
  "sizes": {},
  "slots": {
    "bottom": [],
    "left": [],
    "right": [
      "inspector",
      "library"
    ]
  }
}
```

Schéma : [`commands/ui.layout.set.schema.json`](commands/ui.layout.set.schema.json)

### `ui.panels.list`

**read** : Donne les panneaux de l'interface visibles dans le mode courant : nom, icône, emplacement, commandes qui les rafraîchissent.

- En bref : entrée `{mode?, lang?}` ; sortie `{panels: [{id, component, name, icon, slot, refresh}]}` ; lecture
- Les panneaux sont déclarés dans `data/ui/panels.json` (schéma `data/ui/panels.schema.json`) ; sans `mode`, celui de `mode.get` ; un panneau `advanced` n'est pas listé en mode simple ; `name` traduit par la clé `panel-<id>-name` (`fr` par défaut)
- Le contrôle `scripts/checks/panels_check.py` vérifie en CI que chaque panneau déclaré a son composant dans `apps/shared/ui/panels/registry.js`, son icône et ses noms traduits
- Story : S24.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `lang` | texte ou `null` | non | Langue des noms (`fr` par défaut). |
| `mode` | `simple`, `advanced` ou `null` | non | Mode de l'interface ; par défaut le mode choisi (`mode.get`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `panels` | tableau de Panel | oui |  |

Erreurs : `command_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --command ui.panels.list '{"mode":"simple"}'
```

Sortie de la commande :

```json
{
  "panels": [
    {
      "component": "outline",
      "icon": "layers",
      "id": "outline",
      "name": "Objets",
      "refresh": [
        "project.tree",
        "view.visibility.get",
        "selection.get"
      ],
      "slot": "right"
    },
    {
      "component": "inspector",
      "icon": "sliders",
      "id": "inspector",
      "name": "Propriétés",
      "refresh": [
        "selection.get"
      ],
      "slot": "right"
    },
    {
      "component": "library",
      "icon": "metier-furniture",
      "id": "library",
      "name": "Bibliothèque",
      "refresh": [
        "library.search",
        "block.list"
      ],
      "slot": "right"
    },
    {
      "component": "journal",
      "icon": "history",
      "id": "journal",
      "name": "Journal",
      "refresh": [
        "history.list"
      ],
      "slot": "right"
    },
    {
      "component": "levels",
      "icon": "levels",
      "id": "levels",
      "name": "Niveaux et calques",
      "refresh": [
        "level.list",
        "layer.list"
      ],
      "slot": "right"
    },
    {
      "component": "materials",
      "icon": "brush",
      "id": "materials",
      "name": "Matériaux",
      "refresh": [
        "material.list",
        "material.areas"
      ],
      "slot": "right"
    },
    {
      "component": "sheets",
      "icon": "sheet",
      "id": "sheets",
      "name": "Feuilles",
      "refresh": [
        "sheet.list",
        "view.list"
      ],
      "slot": "right"
    },
    {
      "component": "diagnostics",
      "icon": "alert",
      "id": "diagnostics",
      "name": "Diagnostics",
      "refresh": [
        "diagnostic.list"
      ],
      "slot": "right"
    },
    {
      "component": "defects",
      "icon": "defect",
      "id": "defects",
      "name": "Désordres",
      "refresh": [
        "defect.list"
      ],
      "slot": "right"
    },
    {
      "component": "dossier",
      "icon": "export",
      "id": "dossier",
      "name": "Dossier acquéreur",
      "refresh": [
        "lot.report"
      ],
      "slot": "right"
    },
    {
      "component": "rooms",
      "icon": "metier-rooms",
      "id": "rooms",
      "name": "Pièces",
      "refresh": [
        "surface.report",
        "lot.report"
      ],
      "slot": "right"
    },
    {
      "component": "takeoff",
      "icon": "table",
      "id": "takeoff",
      "name": "Métrés",
      "refresh": [
        "takeoff.compute",
        "estimate.build"
      ],
      "slot": "bottom"
    },
    {
      "component": "checks",
      "icon": "check",
      "id": "checks",
      "name": "Conformité",
      "refresh": [
        "checks.run"
      ],
      "slot": "right"
    },
    {
      "component": "help",
      "icon": "search",
      "id": "help",
      "name": "Aide",
      "refresh": [],
      "slot": "right"
    },
    {
      "component": "energy",
      "icon": "metier-hvac",
      "id": "energy",
      "name": "Énergie",
      "refresh": [
        "thermal.report",
        "ventilation.check"
      ],
      "slot": "bottom"
    },
    {
      "component": "site",
      "icon": "metier-terrain",
      "id": "site",
      "name": "Terrain",
      "refresh": [
        "site.get"
      ],
      "slot": "right"
    }
  ]
}
```

Schéma : [`commands/ui.panels.list.schema.json`](commands/ui.panels.list.schema.json)

### `ui.views.close`

**session** : Ferme un onglet de vue ; l'onglet du plan ne se ferme pas.

- En bref : entrée `{doc, tab_id}` ; sortie `{tabs}` (onglets restants) ; hors historique, le projet ne change pas
- Erreurs : `tab_not_found` ; `tab_not_closable` (le plan)
- Story : S24.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `tab_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `tabs` | tableau de texte | oui | Onglets restants. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `tab_not_closable`, `tab_not_found`.

Schéma : [`commands/ui.views.close.schema.json`](commands/ui.views.close.schema.json)

### `ui.views.list`

**read** : Donne les onglets de vues ouverts dans la zone de dessin, le partage et l'onglet actif de chaque moitié.

- En bref : entrée `{doc}` ; sortie `{tabs: [{tab_id, kind, id?, title, pane}], split, ratio, active: {left, right?}}` ; lecture
- `kind` : `plan`, `3d`, `section`, `elevation` ou `sheet` ; le plan du niveau actif est toujours le premier onglet et ne se ferme pas
- Onglets de la session, sinon ceux gardés pour ce projet dans les données de l'utilisateur (`ui/tabs/<empreinte du chemin>.json`, projet enregistré seulement), sinon le plan seul ; un onglet dont la vue n'existe plus est retiré (REQ-12)
- Story : S24.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `active` | Active | oui |  |
| `hidden_objects` | objet | non | Objets masqués un à un à l'écran, par vue plan (S24.22). |
| `hidden_trades` | objet | non | Métiers masqués à l'écran, par vue plan (S24.21) ; identifiants de [`crate::visibility::Trade`], un inconnu est ignoré. |
| `ratio` | nombre | oui |  |
| `shown_objects` | objet | non | Objets montrés malgré leur métier masqué, par vue plan. |
| `split` | booléen | oui |  |
| `tabs` | tableau de Tab | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command ui.views.list '{}'
```

Sortie de la commande :

```json
{
  "active": {
    "left": "plan"
  },
  "ratio": 0.5,
  "split": false,
  "tabs": [
    {
      "kind": "plan",
      "pane": "left",
      "tab_id": "plan",
      "title": "Plan"
    }
  ]
}
```

Schéma : [`commands/ui.views.list.schema.json`](commands/ui.views.list.schema.json)

### `ui.views.open`

**session** : Ouvre une vue (3D, coupe, élévation, feuille) dans un onglet actif, ou active son onglet déjà ouvert.

- En bref : entrée `{doc, view: {kind, id?}, pane?}` ; sortie `{tab_id, title}` ; hors historique (affichage)
- Une vue déjà ouverte est activée sans second onglet ; `pane: "right"` l'ouvre dans la moitié droite et partage la zone de dessin
- Erreurs : `view_not_found` (vue absente du projet, onglets inchangés) ; `invalid_input` (`/view/id` manquant pour une coupe, une élévation, une feuille ou un plan de masse)
- `site_plan` : plan de masse (S20.3) ; le panneau Terrain ouvre ainsi celui qu'il vient de créer (S24.15)
- Les outils Coupe et Élévation de l'application ouvrent la vue créée par cette commande (REQ-09, REQ-10)
- Story : S24.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `pane` | `left`, `right` ou `null` | non | Moitié où ouvrir l'onglet ; `right` partage la zone de dessin. |
| `view` | ViewRef | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `tab_id` | texte | oui |  |
| `title` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command ui.views.open '{"view":{"kind":"3d"}}'
```

Sortie de la commande :

```json
{
  "tab_id": "3d",
  "title": "3D"
}
```

Schéma : [`commands/ui.views.open.schema.json`](commands/ui.views.open.schema.json)

### `ui.views.split`

**session** : Partage la zone de dessin en deux vues côte à côte, part de gauche entre 20 et 80 %.

- En bref : entrée `{doc, split, ratio?}` ; sortie `{split, ratio}` ; hors historique
- `ratio` : part de la moitié gauche, ramenée entre 0,2 et 0,8 ; dans la moitié 3D, la souris pilote `view.3d.orbit` (sans historique)
- Story : S24.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `ratio` | nombre ou `null` | non | Part de la moitié gauche, ramenée entre 0,2 et 0,8. |
| `split` | booléen | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `ratio` | nombre | oui |  |
| `split` | booléen | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command ui.views.split '{"split":true}'
```

Sortie de la commande :

```json
{
  "ratio": 0.5,
  "split": true
}
```

Schéma : [`commands/ui.views.split.schema.json`](commands/ui.views.split.schema.json)

## Calques de fond (`underlay.*`)

Un calque de fond (décalque) est une image (PNG, JPEG, TIFF, WebP) ou une page de PDF posée sous
les objets d'un niveau pour redessiner l'existant. Son contenu est une ressource du projet
(`assets/` de l'archive ; un TIFF est stocké converti en PNG, un PDF tel quel). Un point
`[u, v]` de l'image, en pixels (u vers la droite, v vers le bas ; page de PDF mesurée à
150 points par pouce), est au point du projet `offset + mm_per_px · R(rotation_deg) · (u, −v)`.
`view.render` dessine les calques affichés du niveau sous ses objets, à leur opacité ; une page
de PDF y est rasterisée à la finesse du zoom.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `underlay.calibrate` | write | Cale un calque de fond : deux points de l'image et leur distance réelle donnent l'échelle ; un angle et une ancre l'orientent et le placent. |
| `underlay.delete` | write | Supprime un calque de fond. |
| `underlay.detect_lines` | read | Détecte les segments rectilignes d'un calque de fond calé et les regroupe en murs probables (axe, épaisseur), en mm du projet. |
| `underlay.import` | write | Pose une image (PNG, JPEG, TIFF, WebP) ou une page de PDF comme calque de fond d'un niveau, à décalquer. |
| `underlay.read_dimensions` | read | Lit les textes de cote d'une page de PDF vectoriel : texte, valeur en mm et position. |
| `underlay.scale` | write | Met un fond de plan à l'échelle : deux points de la vue et leur distance réelle ; le premier point reste en place. |
| `underlay.update` | write | Règle l'opacité, le verrou, la visibilité ou la position d'un calque de fond. |

### `underlay.calibrate`

**write** : Cale un calque de fond : deux points de l'image et leur distance réelle donnent l'échelle ; un angle et une ancre l'orientent et le placent.

- En bref : entrée `{doc, underlay_id, p1_px, p2_px, distance_mm, angle_deg?, anchor?: {px, at}}` ; sortie `{underlay_id, mm_per_px}` ; inverse : `underlay.update` avec le calage d'avant
- Échelle : `distance_mm` divisée par la distance en pixels de p1 à p2 ; `angle_deg` : angle voulu du segment p1 → p2 dans le projet (0 : vers +x, sens trigonométrique) ; `anchor` : point de l'image posé à une position du projet, sinon p1 garde sa position
- Erreurs : `calibration_points_identical`, `underlay_not_found`, `underlay_locked`
- Story : S12.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `anchor` | UnderlayAnchor ou `null` | non | Point de l'image à poser à une position du projet ; absent : p1 reste où il était. |
| `angle_deg` | nombre ou `null` | non | Angle voulu du segment p1 → p2 dans le projet, en degrés (sens trigonométrique, 0 : vers +x) ; absent : rotation inchangée. |
| `distance_mm` | nombre | oui | Distance réelle entre les deux points, en mm. |
| `doc` | texte | oui | Document visé. |
| `p1_px` | tableau de nombre | oui | Premier point de l'image `[u, v]`, en pixels. |
| `p2_px` | tableau de nombre | oui | Second point de l'image, en pixels. |
| `underlay_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `mm_per_px` | nombre | oui | Échelle obtenue : mm du projet par pixel de l'image. |
| `underlay_id` | texte | oui |  |

Erreurs : `calibration_points_identical`, `command_not_found`, `doc_not_found`, `invalid_input`, `underlay_locked`, `underlay_not_found`.

Schéma : [`commands/underlay.calibrate.schema.json`](commands/underlay.calibrate.schema.json)

### `underlay.delete`

**write** : Supprime un calque de fond.

- En bref : entrée `{doc, underlay_id}` ; sortie `{}` ; inverse : `underlay.import` avec la ressource et le placement d'avant (fond vectoriel : `import.dxf`, calques masqués compris)
- La ressource sort du projet si plus rien ne s'en sert (autre fond, texture, photo) ; `keep_asset` la garde dans tous les cas (annulation d'un import fait depuis une ressource déjà là)
- Annuler rend d'abord la ressource, avec son nom d'origine (`command.sequence`)
- Story : S12.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `keep_asset` | booléen | non | Garde la ressource dans le projet même si plus rien ne s'en sert (annulation d'un import fait depuis une ressource déjà là). |
| `underlay_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `underlay_not_found`.

Schéma : [`commands/underlay.delete.schema.json`](commands/underlay.delete.schema.json)

### `underlay.detect_lines`

**read** : Détecte les segments rectilignes d'un calque de fond calé et les regroupe en murs probables (axe, épaisseur), en mm du projet.

- En bref : entrée `{doc, underlay_id, min_length_mm?, angle_snap_deg?}` ; sortie `{source, segments: [{a, b, confidence, kind, width_mm}], wall_candidates: [{axis, thickness_mm, confidence}]}` ; lecture seule, rien n'est créé
- Le calque doit être calé (`underlay.calibrate`, `mm_per_px` donné à l'import ou à `underlay.update`, ou fond DXF) : sinon `underlay_not_calibrated`. Coordonnées de sortie en mm dans le projet
- `source` : `vector` (traits du DXF, ou du PDF vectoriel) ou `raster` (image ou PDF numérisé : détecteur de segments a contrario, d'après Grompone von Gioi et al., *LSD: a Line Segment Detector*, IPOL 2012). `kind` : `stroke` (trait fin, axe du trait) ou `edge` (bord d'une surface pleine, mur poché)
- `min_length_mm` : longueur minimale (100 par défaut) ; `angle_snap_deg` : arrondit les directions au multiple donné (ex. 90 pour un plan orthogonal)
- Murs candidats : paires de lignes parallèles se faisant face, épaisseur 40 à 700 mm, axes raccordés aux angles. Une aide : l'agent ou l'utilisateur vérifie avant `wall.create`
- Story : S13.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `angle_snap_deg` | nombre ou `null` (min 0.0, max 180.0) | non | Pas d'angle, en degrés (ex. 90 ou 45) : les segments presque orientés sur un multiple sont redressés (à moins de la moitié du pas, 5° au plus). |
| `doc` | texte | oui | Document visé. |
| `min_length_mm` | nombre ou `null` (min 0.0) | non | Longueur minimale des segments rendus, en mm (100 par défaut). |
| `underlay_id` | texte | oui | Calque de fond calé (`underlay.calibrate`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `segments` | tableau de DetectedSegment | oui | Segments rectilignes, du plus long au plus court. |
| `source` | `vector`, `raster` | oui |  |
| `wall_candidates` | tableau de WallCandidateOut | oui | Paires de traits parallèles proches : murs probables, du plus sûr au moins sûr. |

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_underlay_file`, `underlay_not_calibrated`, `underlay_not_found`.

Schéma : [`commands/underlay.detect_lines.schema.json`](commands/underlay.detect_lines.schema.json)

### `underlay.import`

**write** : Pose une image (PNG, JPEG, TIFF, WebP) ou une page de PDF comme calque de fond d'un niveau, à décalquer.

- En bref : entrée `{doc, level_id, page?, opacity?, lines?, name?}` et une source : `path` ou `asset_id` ; sortie `{underlay_id, asset_id, width_px, height_px}` ; inverse : `underlay.delete`
- Avant calage : 10 mm par pixel, coin haut gauche en `[0, hauteur]` (l'image occupe le quart `x ≥ 0, y ≥ 0`), opacité 0,5
- `lines: true` (page de PDF seulement) : les tracés de la page deviennent des segments accrochables (`lines` du calque, en pixels)
- `underlay_id`, `mm_per_px`, `rotation_deg`, `offset`, `locked`, `visible` : identifiant et placement imposés (annulation de `underlay.delete`, rejeu)
- Commande longue : servie en tâche aux clients MCP qui le demandent
- Erreurs : `unsupported_media_type` (GIF, BMP…), `page_not_found`, `invalid_underlay_file`, `level_not_found`, `asset_too_large`
- Story : S12.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte ou `null` | non | Ressource déjà chargée dans le document (empreinte SHA-256, `asset.add`). |
| `calibrated` | booléen ou `null` | non | Calé à l'échelle (S13.1) ; par défaut : vrai si `mm_per_px` est donné. |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte | oui | Niveau sous lequel poser le calque. |
| `lines` | booléen ou `null` | non | Page de PDF vectorielle : importer aussi ses traits comme segments accrochables (REQ-12). |
| `locked` | booléen ou `null` | non | Verrouillé dès l'import. |
| `mm_per_px` | nombre ou `null` | non | Échelle initiale, mm par pixel (10 par défaut). |
| `name` | texte ou `null` | non | Nom affiché ; par défaut le nom du fichier. |
| `offset` | tableau de nombre ou `null` | non | Position initiale du coin haut gauche, en mm ; par défaut l'image occupe le quart `x ≥ 0, y ≥ 0` à partir de l'origine. |
| `opacity` | nombre ou `null` (min 0.0, max 1.0) | non | Opacité de 0 à 1 (0,5 par défaut). |
| `page` | entier ou `null` (min 1) | non | Page du PDF, à partir de 1 (1 par défaut). |
| `path` | texte ou `null` | non | Fichier de l'hôte : PNG, JPEG, TIFF, WebP ou PDF (exactement une source parmi `path` et `asset_id`). |
| `rotation_deg` | nombre ou `null` | non | Rotation initiale en degrés (0 par défaut). |
| `underlay_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation d'une suppression) ; par défaut un nouveau. |
| `visible` | booléen ou `null` | non | Affiché (vrai par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `asset_id` | texte | oui | Ressource du projet qui porte l'image (empreinte SHA-256). |
| `height_px` | entier (min 0) | oui | Hauteur de l'image en pixels. |
| `underlay_id` | texte | oui |  |
| `width_px` | entier (min 0) | oui | Largeur de l'image en pixels (page de PDF : à 150 points par pouce). |

Erreurs : `asset_not_found`, `asset_too_large`, `command_not_found`, `doc_not_found`, `file_not_found`, `invalid_input`, `invalid_underlay_file`, `io_error`, `level_not_found`, `page_not_found`, `unsupported_media_type`.

Schéma : [`commands/underlay.import.schema.json`](commands/underlay.import.schema.json)

### `underlay.read_dimensions`

**read** : Lit les textes de cote d'une page de PDF vectoriel : texte, valeur en mm et position.

- En bref : entrée `{doc, underlay_id}` ; sortie `{dimensions: [{text, value_mm?, position, position_px, angle_deg}]}` ; lecture seule
- PDF vectoriel seulement (textes de la page) : sinon `underlay_not_vector`. Pour une image, lire les cotes sur l'image elle-même
- `value_mm` : `4,25` ou `4.25` sans unité = mètres ; `425 cm`, `4250 mm` ; exposant des centimètres `2,50⁵` = 2 505 mm ; un entier sans unité reste sans valeur (centimètres ou millimètres selon le plan)
- Story : S13.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `underlay_id` | texte | oui | Calque de fond issu d'une page de PDF vectoriel. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dimensions` | tableau de ReadDimension | oui |  |

Erreurs : `asset_not_found`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_underlay_file`, `underlay_not_found`, `underlay_not_vector`.

Schéma : [`commands/underlay.read_dimensions.schema.json`](commands/underlay.read_dimensions.schema.json)

### `underlay.scale`

**write** : Met un fond de plan à l'échelle : deux points de la vue et leur distance réelle ; le premier point reste en place.

- En bref : entrée `{doc, level_id, start, end, distance_mm, underlay_id?}` ; sortie `{underlay_id, mm_per_px}` ; inverse : `underlay.update` avec le calage d'avant
- Même calage que `underlay.calibrate`, d'après deux points de la vue en mm du projet au lieu de pixels de l'image : `start` garde sa place, la rotation ne change pas
- Sans `underlay_id` : le calque affiché du dessus sous `start`, en laissant passer un calque verrouillé s'il y en a un autre dessous ; l'historique retient le calque trouvé
- Erreurs : `no_underlay_here`, `underlay_not_found`, `underlay_locked`, `calibration_points_identical`
- Story : S12.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `distance_mm` | nombre | oui | Longueur réelle entre les deux points, en mm. |
| `doc` | texte | oui | Document visé. |
| `end` | tableau de nombre | oui | Second bout, dans le projet (mm). |
| `level_id` | texte | oui | Niveau du calque. |
| `start` | tableau de nombre | oui | Premier bout de la longueur connue, dans le projet (mm). |
| `underlay_id` | texte ou `null` | non | Calque visé ; absent : le calque affiché du dessus, sous le premier point. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `mm_per_px` | nombre | oui | Échelle obtenue : mm du projet par pixel de l'image. |
| `underlay_id` | texte | oui |  |

Erreurs : `calibration_points_identical`, `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `no_underlay_here`, `underlay_locked`, `underlay_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command underlay.scale '{"distance_mm":5000,"end":[2000,0],"level_id":"01a24f84-4c00-7000-8000-000000000002","start":[0,0]}'
```

Sortie de la commande :

```json
{
  "mm_per_px": 5000.0,
  "underlay_id": "01a24f84-4c00-7000-8000-000000000004"
}
```

Schéma : [`commands/underlay.scale.schema.json`](commands/underlay.scale.schema.json)

### `underlay.update`

**write** : Règle l'opacité, le verrou, la visibilité ou la position d'un calque de fond.

- En bref : entrée `{doc, underlay_id, opacity?, locked?, visible?, offset?, mm_per_px?, rotation_deg?, layers?}` ; sortie `{underlay_id}` ; inverse : `underlay.update` avec les valeurs d'avant
- Verrouillé, le calque refuse calage et déplacement (`underlay_locked`), sauf s'il est déverrouillé dans le même appel
- `layers: {nom: bool}` (fond vectoriel DXF, S12.4) : affiche ou masque chaque calque du dessin ; un nom inconnu refuse tout l'appel (`underlay_layer_not_found`)
- Story : S12.1, S12.4

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `calibrated` | booléen ou `null` | non | Calé à l'échelle (S13.1) ; par défaut, donner `mm_per_px` cale le calque. |
| `doc` | texte | oui | Document visé. |
| `layers` | objet ou `null` | non | Fond vectoriel (DXF, S12.4/REQ-08) : calques affichés (`true`) ou masqués (`false`), par nom. |
| `locked` | booléen ou `null` | non | Verrou : un calque verrouillé ne se cale ni ne se déplace. |
| `mm_per_px` | nombre ou `null` | non | Échelle, mm par pixel (rétablir un calage). |
| `offset` | tableau de nombre ou `null` | non | Nouvelle position du coin haut gauche de l'image, en mm. |
| `opacity` | nombre ou `null` (min 0.0, max 1.0) | non | Opacité de 0 à 1. |
| `rotation_deg` | nombre ou `null` | non | Rotation en degrés (rétablir un calage). |
| `underlay_id` | texte | oui |  |
| `visible` | booléen ou `null` | non | Affiché dans les vues. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `underlay_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `underlay_layer_not_found`, `underlay_locked`, `underlay_not_found`.

Schéma : [`commands/underlay.update.schema.json`](commands/underlay.update.schema.json)

## Variantes d'aménagement (`variant.*`)

Options A/B/C d'un même projet (cuisine ouverte ou fermée…), sans le dupliquer. La variante
principale est le projet lui-même : son identifiant est celui du projet. Une autre variante ne
garde que ses différences avec la principale, élément par élément (mur, ouverture, pièce, tout
objet à identifiant rangé dans une liste), le reste champ par champ. Une modification de la
principale passe dans les autres variantes, sauf aux éléments qu'elles ont modifiés (décision
de Cédric, 2026-12-05). Toutes les commandes éditent la variante courante. Ressources, dates et
identifiant du projet sont communs. 10 variantes au plus, principale comprise.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `variant.compare` | read | Compare des variantes : surfaces, nombre de pièces, coût estimé et image du plan au même cadrage. |
| `variant.create` | write | Crée une variante d'aménagement à partir de la variante courante (ou d'une autre, ou d'une proposition), sans toucher la courante. |
| `variant.delete` | write | Supprime une variante ; si c'est la courante, bascule d'abord sur la principale. |
| `variant.list` | read | Liste les variantes du projet, la principale en tête, avec la courante et le nombre de différences. |
| `variant.restore` | write | Remet une variante supprimée (annulation de variant.delete). |
| `variant.switch` | write | Bascule sur une variante : elle devient celle qui est montrée et éditée. |

### `variant.compare`

**read** : Compare des variantes : surfaces, nombre de pièces, coût estimé et image du plan au même cadrage.

- En bref : entrée `{doc, variant_ids, level_id?, width?, height?}` ; sortie `{variants: [{variant_id, name, habitable_mm2?, floor_mm2, rooms, estimate_ht_cents?, plan_png?}], warnings}` ; lecture seule
- Surfaces de l'état projeté (`surface.report`), pièces de tous les niveaux, coût hors taxes sans marge (`estimate.build`, absent sans prix), plan du niveau (le premier par défaut) en PNG base64 au même cadrage pour toutes les variantes, 640 × 480 par défaut
- Sans moteur de rendu : indicateurs seuls, `warnings: ["render_unavailable"]`
- Story : S13.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `height` | entier ou `null` (min 1, max 2048) | non | Hauteur de chaque image (480 par défaut). |
| `level_id` | texte ou `null` | non | Niveau montré ; par défaut le premier. |
| `variant_ids` | tableau de texte | oui | Variantes à comparer (2 à 10 ; l'identifiant du projet désigne la principale). |
| `width` | entier ou `null` (min 1, max 2048) | non | Largeur de chaque image (640 par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `variants` | tableau de VariantFigures | oui |  |
| `warnings` | tableau de texte | oui | `render_unavailable` : pas d'images sur cette machine. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_project`, `level_not_found`, `variant_not_found`.

Schéma : [`commands/variant.compare.schema.json`](commands/variant.compare.schema.json)

### `variant.create`

**write** : Crée une variante d'aménagement à partir de la variante courante (ou d'une autre, ou d'une proposition), sans toucher la courante.

- En bref : entrée `{doc, name, from?, proposal_id?, variant_id?, overrides?}` ; sortie `{variant_id, changes}` ; inverse : `variant.delete`
- Part de la variante courante, ou de `from` ; ne bascule pas : `variant.switch` ensuite
- `proposal_id` (S13.2) : la variante est la variante courante avec la proposition appliquée ; la courante ne change pas. L'historique enregistre les différences obtenues (`overrides`), pas la proposition, qui est un état de session
- `changes` : nombre d'entrées qui diffèrent de la principale
- Erreurs : `too_many_variants` (`max`), `variant_name_taken`, `variant_not_found` (`from`), `proposal_not_found`
- Story : S13.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `from` | texte ou `null` | non | Variante de départ ; par défaut la variante courante (REQ-01). |
| `name` | texte | oui | Nom affiché (« B — cuisine ouverte »). |
| `overrides` | objet ou `null` | non | Différences imposées avec la principale (rejeu d'une variante créée d'une proposition). |
| `proposal_id` | texte ou `null` | non | Proposition de l'assistant (S13.2) : la variante est la variante de départ avec la proposition appliquée ; la variante courante n'est pas touchée (REQ-06). |
| `variant_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `changes` | entier (min 0) | oui | Nombre d'entrées (éléments ou réglages) qui diffèrent de la principale. |
| `variant_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `proposal_not_found`, `too_many_variants`, `variant_name_taken`, `variant_not_found`.

Schéma : [`commands/variant.create.schema.json`](commands/variant.create.schema.json)

### `variant.delete`

**write** : Supprime une variante ; si c'est la courante, bascule d'abord sur la principale.

- En bref : entrée `{doc, variant_id}` ; sortie `{}` ; inverse : `variant.restore`
- Variante courante : bascule d'abord sur la principale. La principale ne se supprime pas (`cannot_delete_main`)
- Story : S13.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `variant_id` | texte | oui | Variante à supprimer (pas la principale). |

Sortie :

Aucun champ.

Erreurs : `cannot_delete_main`, `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_project`, `variant_not_found`.

Schéma : [`commands/variant.delete.schema.json`](commands/variant.delete.schema.json)

### `variant.list`

**read** : Liste les variantes du projet, la principale en tête, avec la courante et le nombre de différences.

- En bref : entrée `{doc}` ; sortie `{variants: [{variant_id, name, main, active, changes}]}` ; lecture seule
- La principale en tête (nom « Principale » dans la langue du projet si aucun nom n'est donné)
- Story : S13.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `variants` | tableau de VariantInfo | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/variant.list.schema.json`](commands/variant.list.schema.json)

### `variant.restore`

**write** : Remet une variante supprimée (annulation de variant.delete).

- En bref : entrée `{doc, variant, index, activate, back?}` ; sortie `{variant_id}` ; inverse : `variant.delete`
- Annulation de `variant.delete` : remet la variante avec ses différences, à son rang, et la remet courante si elle l'était
- Story : S13.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `activate` | booléen | non | La remettre courante. |
| `back` | Back ou `null` | non | Ce qu'il faut remettre pour revenir exactement à l'état d'avant, quand elle était courante. |
| `doc` | texte | oui | Document visé. |
| `index` | entier (min 0) | oui | Rang dans la liste des variantes. |
| `variant` | Variant | oui | Variante supprimée, avec ses différences. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `variant_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_project`.

Schéma : [`commands/variant.restore.schema.json`](commands/variant.restore.schema.json)

### `variant.switch`

**write** : Bascule sur une variante : elle devient celle qui est montrée et éditée.

- En bref : entrée `{doc, variant_id, back?}` ; sortie `{variant_id}` ; inverse : `variant.switch` vers la variante d'avant, avec `back` : suivi des variantes et ordre des éléments remis à l'identique (rien n'y est gardé des variantes que la bascule ne touche pas)
- La variante devient celle qui est montrée et éditée ; les pièces et planchers sont recalculés si ses murs diffèrent
- Story : S13.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `back` | Back ou `null` | non | Ce qu'il faut remettre pour revenir exactement à l'état d'avant (annulation d'une bascule). |
| `doc` | texte | oui | Document visé. |
| `variant_id` | texte | oui | Variante à montrer et éditer (identifiant du projet : la principale). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `variant_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_project`, `variant_not_found`.

Schéma : [`commands/variant.switch.schema.json`](commands/variant.switch.schema.json)

## Ventilation (`ventilation.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `ventilation.check` | read | Contrôle la ventilation du logement pièce par pièce : bouche d'extraction dans chaque pièce humide, entrée d'air dans chaque pièce principale, débits extraits selon le nombre de pièces principales et passage de transit d'air sous les portes intérieures. |
| `ventilation.restore` | write | Rétablit les données de ventilation du projet telles quelles (annulation). |

### `ventilation.check`

**read** : Contrôle la ventilation du logement pièce par pièce : bouche d'extraction dans chaque pièce humide, entrée d'air dans chaque pièce principale, débits extraits selon le nombre de pièces principales et passage de transit d'air sous les portes intérieures.

- En bref : entrée `{doc, lot_id?}` ; sortie `{rule_ids, findings: [{rule_id, room_id, key, found, required, opening_id?}], warnings, dwellings: [{lot_id?, main_rooms}], rooms: [{room_id, required_m3h?, provided_m3h?, ok, rule_id}]}` ; logement = le lot donné, sinon chaque lot de type logement qui a des pièces, contrôlé à part, sinon les pièces hors lot ; pièces principales = séjour, salle à manger, chambre, bureau ; pièces humides = cuisine, salle de bains, salle d'eau, WC ; bouches d'extraction (`extract_vent`) et entrées d'air (`air_inlet`) rattachées à la pièce où elles sont posées (S19.1). Écarts (`key`) : `extract_missing` (pièce humide sans bouche ; dans un logement d'une pièce principale, une salle de bains contiguë à un WC dont la bouche extrait 15 m³/h passe) et `air_inlet_missing` (pièce principale sans entrée d'air), règle `fr.ventilation.principles` ; `extract_rate` (somme des débits des bouches sous le débit de `fr.ventilation.extract_rates` pour le nombre de pièces principales, 1 à 5 et plus ; `bathroom_*` pour chaque salle de bains ou de douche, `other_wet_room_*` pour une salle d'eau où un lavabo ou une vasque est posé, sans baignoire ni douche ; WC multiples à partir de `multiple_wc_from`, cuvette posée ou suspendue dans une autre pièce comprise) et `extract_rate_unknown` (bouche sans débit, `found` nul) ; `air_transfer_missing` (porte entre deux pièces du logement, dont une humide ou principale, sans détalonnage ni grille, `room_id` = pièce humide si elle en touche une ; une ouverture libre laisse passer l'air, une porte vers un garage, une cave, des combles ou une véranda reste étanche). État projeté : une porte démolie ou une pièce effacée ne compte pas. « Aucun écart » ne vaut que sans avertissement : `ventilation_usage_undefined` (pièces sans usage), `ventilation_no_main_room`, `ventilation_no_kitchen`, `ventilation_open_bedroom` (séjour sans chambre : ouvert sur une chambre, il compterait pour deux pièces), `ventilation_no_shower` (salle d'eau au débit plus bas, faute de douche posée), `ventilation_rooms_without_lot`, `ventilation_no_dwelling` (toutes les pièces sont dans des lots d'un autre type), `ventilation_room_open` (pièce ouverte, non contrôlée), `thermal_room_unclosed` (contrôlée avec son dernier contour), `rule_missing_for_country` (rien n'est contrôlé sans règle pour le pays), `rule_unverified` par règle appliquée non vérifiée. Lecture seule.
- Erreurs : `doc_not_found`, `lot_not_found`
- Story : S19.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lot_id` | texte ou `null` | non | Lot contrôlé ; absent : chaque lot de type logement, ou les pièces hors lot s'il n'y en a pas. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `dwellings` | tableau de DwellingOutput | oui | Logements contrôlés. |
| `findings` | tableau de Finding | oui |  |
| `rooms` | tableau de RoomAirflow | oui | Pièces principales et de service, avec leur débit exigé et posé. |
| `rule_ids` | tableau de texte | oui | Règles appliquées. |
| `warnings` | tableau de Warning | oui | `rule_unverified` (règle appliquée non vérifiée), `rule_missing_for_country` ; ce que le contrôle n'a pas pu lire : `ventilation_usage_undefined` (pièces sans usage), `ventilation_no_main_room`, `ventilation_no_kitchen`, `ventilation_open_bedroom` (séjour sans chambre : ouvert sur une chambre, il compterait pour deux pièces), `ventilation_no_shower` (salle d'eau avec un lavabo, sans baignoire ni douche : débit plus bas), `ventilation_rooms_without_lot`, `ventilation_no_dwelling` (toutes les pièces sont dans des lots d'un autre type), `ventilation_room_open` (pièce ouverte, non contrôlée) et `thermal_room_unclosed` (contrôlée avec son dernier contour). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `lot_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command ventilation.check '{}'
```

Sortie de la commande :

```json
{
  "dwellings": [],
  "findings": [],
  "rooms": [],
  "rule_ids": [],
  "warnings": []
}
```

Schéma : [`commands/ventilation.check.schema.json`](commands/ventilation.check.schema.json)

### `ventilation.restore`

**write** : Rétablit les données de ventilation du projet telles quelles (annulation).

- En bref : entrée `{doc, ventilation}` ; remet les données de ventilation du projet telles quelles ; annulation de `opening.set_air_transfer`
- Erreurs : `doc_not_found`
- Story : S19.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `ventilation` | Ventilation | oui | Données de ventilation du projet, telles quelles. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command ventilation.restore '{"ventilation":{}}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/ventilation.restore.schema.json`](commands/ventilation.restore.schema.json)

## Vue (`view.*`)

État d'affichage d'un document : la vue plan `plan` et la vue 3D `3d` (S06.2), créées avec le projet. Longueurs
en millimètres, repère du projet (y vers le haut). Le zoom 1 montre le plan à sa taille papier
(échelle `1:50` par défaut, 96 pixels par pouce) ; les traits sont en millimètres papier. Seul
`view.plan.set` entre dans l'historique : zoomer, déplacer et cadrer ne s'annulent pas. Styles
fournis : `standard` (murs hachurés), `electricite` (murs en gris clair, symboles électriques en
noir) et `plomberie` (murs en gris clair, appareils sanitaires et réseaux en noir).

Vues enregistrées (S06.6) : réglages nommés rangés dans le projet (niveau, calques visibles, phase,
échelle, style, cadrage), sans copie du modèle. Un projet neuf en reçoit cinq : Plan général,
Électricité, Plomberie, Démolition (phase `demolition`) et Projet (phase `project`). Leur
identifiant sert aussi de vue à `view.render`. La phase est rangée dès maintenant ; les objets
seront filtrés et habillés selon elle avec les phases d'objets (E16).

| Commande | Nature | Résumé |
| --- | --- | --- |
| `view.3d.get` | read | Décrit la vue 3D : mode, caméra, angle de champ, hauteur d'œil, niveaux affichés. |
| `view.3d.mode` | session | Règle la vue 3D : orbite ou visite, hauteur d'œil, niveaux affichés. |
| `view.3d.orbit` | session | Tourne la caméra de la vue 3D autour du point visé et l'en rapproche ou l'en éloigne. |
| `view.3d.pick` | read | Donne l'objet visible sous un pixel de la vue 3D, le même que la sélection en plan. |
| `view.3d.set_camera` | session | Place la caméra de la vue 3D à une position, tournée vers un point visé. |
| `view.3d.walk` | session | Fait avancer, reculer, pivoter ou glisser de côté la caméra de visite, à hauteur d'œil, sans traverser les murs. |
| `view.app` | read | Ouvre la vue plan ou 3D interactive du projet dans le client IA (MCP Apps), ou en donne l'image PNG et un résumé. |
| `view.apply` | session | Applique une vue enregistrée à une vue ouverte : niveau, calques visibles, phase, échelle, style et cadrage. |
| `view.delete` | write | Supprime une vue enregistrée. |
| `view.export` | read | Exporte une vue en SVG à l'échelle (calques nommés, textes éditables) ou en PNG haute définition, fond blanc ou transparent. |
| `view.fit` | session | Cadre dans la vue tous les objets du niveau affiché. |
| `view.get` | read | Décrit la vue plan : niveau, style, échelle, centre, zoom, partie visible, pas de grille. |
| `view.list` | read | Liste les vues enregistrées du projet avec leur nom, leur sorte et leurs réglages. |
| `view.pan` | session | Déplace la vue plan. |
| `view.plan.pick` | read | Donne l'objet sous un pixel d'une image de la vue plan, pour le sélectionner. |
| `view.plan.set` | write | Règle la vue plan : niveau affiché ou plan de toiture, hauteur de coupe, style, échelle, grille. |
| `view.render` | read | Rend une vue du projet en image PNG, cadrée sur une zone ou des objets, avec repères facultatifs. |
| `view.restore` | write | Remet les vues enregistrées (annulation des commandes de vues enregistrées). |
| `view.save` | write | Enregistre une vue nommée (niveau, calques visibles, phase, échelle, style, cadrage), à partir d'une vue ouverte. |
| `view.set_ghost_level` | write | Affiche en grisé un niveau voisin (inférieur, supérieur ou choisi) sous le niveau actif de la vue plan, ou le retire. |
| `view.show_level` | session | Montre un autre niveau ou le plan de toiture, sans modifier le projet. |
| `view.update` | write | Modifie le nom ou les réglages d'une vue enregistrée. |
| `view.visibility.get` | read | Donne les métiers montrés et masqués dans une vue plan, avec le nombre d'objets de chacun au niveau affiché. |
| `view.visibility.set` | session | Choisit les métiers dessinés dans une vue plan (murs, pièces, électricité, eau, aménagement, cotes), sans changer le projet. |
| `view.zoom` | session | Zoome la vue plan autour d'un point qui reste fixe à l'écran. |

### `view.3d.get`

**read** : Décrit la vue 3D : mode, caméra, angle de champ, hauteur d'œil, niveaux affichés.

- En bref : entrée `{doc, view_id?}` ; sortie `{view_id, mode, position, target, fov_deg, auto, eye_height, visible_levels?, show_roof, cut_height_mm?, height_range, shadows, sun_preview?}` ; `auto` : caméra du cadrage automatique (aucune posée), sur tout le projet même quand des niveaux sont masqués ; `height_range` : altitudes basse et haute du projet, faîtages compris
- Story : S06.2, S24.24

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | non | Vue 3D visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `auto` | booléen | oui | La caméra est le cadrage automatique (aucune caméra posée). |
| `cut_height_mm` | nombre ou `null` | non | Altitude de coupe, en mm ; absente : pas de coupe. |
| `eye_height` | nombre | oui |  |
| `fov_deg` | nombre | oui |  |
| `height_range` | tableau de nombre | oui | Altitudes du projet entier, en mm : bornes utiles de la coupe. |
| `mode` | `orbit`, `walk` | oui |  |
| `position` | tableau de nombre | oui | Caméra effective (posée ou automatique). |
| `shadows` | booléen | oui |  |
| `show_roof` | booléen | oui | Toitures dessinées. |
| `sun_preview` | texte ou `null` | non | Instant du soleil en aperçu ; absent : soleil du projet. |
| `target` | tableau de nombre | oui |  |
| `view_id` | texte | oui |  |
| `visible_levels` | tableau de texte ou `null` | non | Niveaux affichés ; absent : tous. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.3d.get.schema.json`](commands/view.3d.get.schema.json)

### `view.3d.mode`

**session** : Règle la vue 3D : orbite ou visite, hauteur d'œil, niveaux affichés.

- En bref : entrée `{doc, view_id?, mode?: "orbit"|"walk", eye_height?: mm, visible_levels?: [id] | null, show_roof?, cut_height_mm?: mm | null, shadows?, sun_preview?: "AAAA-MM-JJTHH:MM" | null}` ; sortie `{view_id}` ; passer en `walk` pose l'œil à `eye_height` (1 600 par défaut) au-dessus du plancher du niveau affiché le plus proche de l'altitude 0, dans sa plus grande pièce : au point visé s'il y est, sinon au milieu ; le regard est horizontal, gardé s'il est dégagé, sinon tourné du côté le plus ouvert de la pièce ; sans pièce, au point visé ; en visite, changer `eye_height` garde le plancher ; `visible_levels: null` remontre tous les niveaux ; revenir à `orbit` reprend la caméra d'avant la visite
- `show_roof: false` ne dessine plus toitures, lucarnes, fenêtres de toit ni pointes de pignon ; `cut_height_mm` (altitude) retire ce qui la dépasse, murs et planchers coupés remplis, sans recalculer la maison ; `shadows: false` éteint les ombres ; `sun_preview` montre le soleil d'un instant sans rien écrire (`sun.set` l'enregistre). La caméra ne bouge pas, même automatique
- Affichage de la vue, hors historique : `view.render`, `view.export`, `render.image` et `view.3d.pick` le suivent ; `sun.study` garde ses propres heures et ses ombres
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `location_missing` (aperçu du soleil sans lieu), `invalid_input` : rien ne change
- Story : S06.2, S24.24

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cut_height_mm` | nombre ou `null` | non | Altitude de coupe, en mm : ce qui la dépasse n'est pas dessiné ; `null` : pas de coupe. |
| `doc` | texte | oui | Document visé. |
| `eye_height` | nombre ou `null` (min 300.0, max 3000.0) | non | Hauteur d'œil de la visite, en mm au-dessus du plancher. |
| `mode` | `orbit`, `walk` ou `null` | non | `orbit` (rotation autour du point visé) ou `walk` (visite à hauteur d'œil). |
| `shadows` | booléen ou `null` | non | Dessiner les ombres portées. |
| `show_roof` | booléen ou `null` | non | Dessiner les toitures, lucarnes et fenêtres de toit. |
| `sun_preview` | texte ou `null` | non | Aperçu du soleil à cet instant (heure locale `AAAA-MM-JJTHH:MM`), sans l'enregistrer ; `null` : soleil du projet (`sun.set`). |
| `view_id` | texte | non | Vue 3D visée. |
| `visible_levels` | tableau de texte ou `null` | non | Niveaux affichés ; `null` : tous. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `location_missing`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.3d.mode '{"cut_height_mm":4000,"show_roof":false}'
```

Sortie de la commande :

```json
{
  "view_id": "3d"
}
```

Schéma : [`commands/view.3d.mode.schema.json`](commands/view.3d.mode.schema.json)

### `view.3d.orbit`

**session** : Tourne la caméra de la vue 3D autour du point visé et l'en rapproche ou l'en éloigne.

- En bref : entrée `{doc, view_id?, yaw_deg?, pitch_deg?, zoom?}` ; tourne la caméra autour du point visé (`yaw_deg` positif : sens trigonométrique vu de dessus ; élévation bornée à ±85°), puis multiplie sa distance par `zoom` (100 mm au moins) ; sortie `{view_id, position, target}`. L'interface traduit le glisser de la souris en degrés (S14.1).
- Story : S06.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `pitch_deg` | nombre | non | Rotation en élévation, en degrés (positif : la caméra monte), bornée à ±85°. |
| `view_id` | texte | non | Vue 3D visée. |
| `yaw_deg` | nombre | non | Rotation autour de la verticale du point visé, en degrés (positif : sens trigonométrique vu de dessus). |
| `zoom` | nombre ou `null` (min 0.01, max 100.0) | non | Facteur de distance au point visé (0,5 : deux fois plus près). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `position` | tableau de nombre | oui |  |
| `target` | tableau de nombre | oui |  |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.3d.orbit.schema.json`](commands/view.3d.orbit.schema.json)

### `view.3d.pick`

**read** : Donne l'objet visible sous un pixel de la vue 3D, le même que la sélection en plan.

- En bref : entrée `{doc, view_id?, pixel: [x, y], viewport?: [largeur, hauteur]}` (1 024 × 768 par défaut, comme `view.render`) ; lance un rayon depuis la caméra de la vue ; sortie `{object_id?, part?, point?, face?: {object_id, face?}}` : l'objet visible le plus proche (le même identifiant que dans la vue plan ; sur une zone de revêtement mural, partie `finish_zone`, celui de son mur), la partie touchée (`wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`, `stair`, `ceiling`) et le point en mm ; `face` : la face à passer à `material.pick` ou `material.apply` (le sol de la pièce au-dessus d'un plancher, le mur porteur d'un doublage) ; rien sur le ciel ou le sol ; un plafond ne se touche que par en dessous. Sans GPU ; enregistrée avec le rendu (`plancraft_render::command::registry`).
- Erreurs : `doc_not_found`, `view_not_found`
- Story : S06.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `pixel` | tableau de nombre | oui | Pixel cliqué `[x, y]`, origine en haut à gauche. |
| `view_id` | texte | non | Vue 3D visée (`3d` par défaut). |
| `viewport` | tableau de entier (min 0) ou `null` | non | Taille de l'image en pixels `[largeur, hauteur]` (1024 × 768 par défaut, comme `view.render`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `face` | PickFace ou `null` | non | Face touchée, pour `material.pick` et `material.apply` (S24.14). |
| `object_id` | texte ou `null` | non | Objet touché, le même identifiant que dans la vue plan ; absent : rien (ciel, sol). |
| `part` | texte ou `null` | non | Partie touchée : `wall`, `lining`, `frame`, `glass`, `door`, `slab`, `guardrail`, `stair`, `ceiling`. |
| `point` | tableau de nombre ou `null` | non | Point touché `[x, y, z]` en mm. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.3d.pick.schema.json`](commands/view.3d.pick.schema.json)

### `view.3d.set_camera`

**session** : Place la caméra de la vue 3D à une position, tournée vers un point visé.

- En bref : vue 3D (S06.2), état d'affichage hors historique ; entrée `{doc, view_id?: "3d", position: [x, y, z], target: [x, y, z], fov_deg?}` en mm, z altitude absolue, angle de champ vertical de 10 à 120° (50 par défaut) ; sortie `{view_id}`. Chaque document ouvert a une vue 3D `3d` ; sans caméra posée, elle cadre tout le projet visible depuis le sud-ouest, en surplomb.
- Erreurs : `doc_not_found`, `view_not_found`, `invalid_input` (position et point visé confondus)
- Story : S06.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `fov_deg` | nombre ou `null` (min 10.0, max 120.0) | non | Angle de champ vertical en degrés. |
| `position` | tableau de nombre | oui | Position de la caméra `[x, y, z]` en mm (z : altitude absolue). |
| `target` | tableau de nombre | oui | Point visé `[x, y, z]` en mm. |
| `view_id` | texte | non | Vue 3D visée (`3d` : vue créée avec le document). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.3d.set_camera '{"position":[-6000,-8000,5000],"target":[4000,3000,1200],"view_id":"3d"}'
```

Sortie de la commande :

```json
{
  "view_id": "3d"
}
```

Schéma : [`commands/view.3d.set_camera.schema.json`](commands/view.3d.set_camera.schema.json)

### `view.3d.walk`

**session** : Fait avancer, reculer, pivoter ou glisser de côté la caméra de visite, à hauteur d'œil, sans traverser les murs.

- En bref : entrée `{doc, view_id?, forward?, right?, turn_deg?}` (mm, degrés ; `turn_deg` positif : vers la gauche, appliqué avant le pas) ; sortie `{view_id, position, target, blocked}`. En visite, la hauteur ne change pas et la marche s'arrête à 250 mm des murs du niveau sous l'œil ou glisse le long d'eux (`blocked: true`) ; une baie dont l'allège est à 200 mm au plus se franchit (portes, portes-fenêtres). En orbite, caméra et point visé glissent ensemble sans collision. L'interface traduit les touches (flèches, ZQSD/WASD) en pas (S14.1).
- Story : S06.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `forward` | nombre | non | Pas en avant (négatif : en arrière), en mm, dans la direction du regard. |
| `right` | nombre | non | Pas de côté vers la droite (négatif : vers la gauche), en mm. |
| `turn_deg` | nombre | non | Rotation du regard en degrés (positif : vers la gauche), appliquée avant le pas. |
| `view_id` | texte | non | Vue 3D visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `blocked` | booléen | oui | Un mur a arrêté ou dévié la marche (REQ-05). |
| `position` | tableau de nombre | oui |  |
| `target` | tableau de nombre | oui |  |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.3d.walk.schema.json`](commands/view.3d.walk.schema.json)

### `view.app`

**read** : Ouvre la vue plan ou 3D interactive du projet dans le client IA (MCP Apps), ou en donne l'image PNG et un résumé.

- En bref : vue du projet dans le client IA (extension MCP Apps) ; entrée `{doc, mode?: "plan"|"3d", level_id?, image?: bool, width?, height?}` ; sortie `{resource_uri, doc, mode, level_id?, image_png?, summary}` ; `resource_uri` = `ui://plancraft/view`, ressource d'interface HTML autonome (type `text/html;profile=mcp-app`, sans réseau, CSP stricte) que l'outil MCP désigne dans `_meta.ui.resourceUri` ; `summary` résume le projet dans sa langue (niveaux, murs, ouvertures, pièces) ; `image: true` (par défaut) rend aussi l'image PNG de la vue (comme `view.render`) ; par MCP, un client qui déclare l'extension `io.modelcontextprotocol/ui` reçoit le résumé seul (la vue demande ses images par `view.render`), un autre client l'image et le résumé en contenu ; la vue ne passe que par des outils : `view.render`, `view.plan.pick`, `view.3d.pick`, `view.3d.orbit` (glisser en 3D) et `selection.set`, puis transmet l'objet cliqué à l'agent (`ui/update-model-context`) ; CLI : image PNG en base64 seulement ; lecture seule
- Erreurs : `doc_not_found`, `level_not_found`, `image_too_large`, `render_unavailable`
- Story : S02.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `height` | entier ou `null` (min 1) | non | Hauteur de l'image en pixels (768 par défaut, 4096 au plus). |
| `image` | booléen | non | Rendre l'image PNG de la vue (par défaut). Le serveur MCP passe `false` quand le client affiche la ressource d'interface, qui demande elle-même ses images. |
| `level_id` | texte ou `null` | non | Niveau montré ; par défaut celui de la vue. |
| `mode` | `plan`, `3d` | non | `plan` (par défaut) ou `3d`. |
| `width` | entier ou `null` (min 1) | non | Largeur de l'image en pixels (1024 par défaut, 4096 au plus). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé, repris pour la vue. |
| `image_png` | texte ou `null` | non | Image PNG de la vue, encodée en base64 (absente si `image` vaut `false`). |
| `level_id` | texte ou `null` | non | Niveau demandé. |
| `mode` | `plan`, `3d` | oui | Mode affiché. |
| `resource_uri` | texte | oui | Ressource d'interface à afficher (`ui://plancraft/view`). |
| `summary` | texte | oui | Résumé du projet dans sa langue. |

Erreurs : `command_not_found`, `doc_not_found`, `image_too_large`, `invalid_input`, `level_not_found`, `render_unavailable`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.app '{"image":false}'
```

Sortie de la commande :

```json
{
  "doc": "doc-1",
  "mode": "plan",
  "resource_uri": "ui://plancraft/view",
  "summary": "Projet « Maison » : 1 niveau(x), 0 mur(s), 0 ouverture(s), 0 pièce(s). Vue plan."
}
```

Schéma : [`commands/view.app.schema.json`](commands/view.app.schema.json)

### `view.apply`

**session** : Applique une vue enregistrée à une vue ouverte : niveau, calques visibles, phase, échelle, style et cadrage.

- En bref : entrée `{doc, view_id, target_view_id?}` (vue ouverte, `plan` par défaut) ; sortie `{}` ; état d'affichage seulement, hors historique
- Recopie niveau (s'il est enregistré et existe encore), calques masqués (tous les calques hors des visibles), phase, échelle, style ; cadre `bbox` s'il est enregistré. `view.get` rend aussi `phase`.
- Story : S06.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `target_view_id` | texte ou `null` | non | Vue ouverte qui reprend ses réglages (par défaut `plan`). |
| `view_id` | texte | oui | Vue enregistrée à appliquer. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.apply.schema.json`](commands/view.apply.schema.json)

### `view.delete`

**write** : Supprime une vue enregistrée.

- En bref : entrée `{doc, view_id}` ; sortie `{}` ; inverse : `view.restore` ; refus `view_in_use` si la vue est posée sur une feuille (S11.1) : retirer d'abord la fenêtre de vue.
- Story : S06.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Vue enregistrée. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_in_use`, `view_not_found`.

Schéma : [`commands/view.delete.schema.json`](commands/view.delete.schema.json)

### `view.export`

**read** : Exporte une vue en SVG à l'échelle (calques nommés, textes éditables) ou en PNG haute définition, fond blanc ou transparent.

- En bref : entrée `{doc, view: "plan"|"elevation"|"section"|"3d", view_id?, level_id?, format: "svg"|"png", path, scale?, width_px?, height_px?, background?: "white"|"transparent"}` ; sortie `{path, width, height, unit, scale}` (mm pour le SVG, pixels pour le PNG) ; sans annulation (fichier écrit)
- Vue prise comme `view.render` la dessine : plan (vue ouverte ou enregistrée, `plan` par défaut), élévation ou coupe (`view_id` obligatoire), vue 3D (`3d` par défaut, PNG seulement) ; dessin entier avec une marge, sans grille ni niveau fantôme
- SVG : tracés vectoriels en mm du projet, taille physique = étendue ÷ échelle (`scale` imposée ou celle de la vue ; elle fixe aussi la taille des annotations) ; un groupe nommé par catégorie (`walls`, `dimensions`, `labels`, `rooms`…, avec son nom traduit en `<title>`) ; textes en vrais textes (police DejaVu Sans déclarée), éditables ; calques de fond non repris
- PNG : `width_px` et `height_px`, un seul : l'autre aux proportions du dessin, aucun : grand côté de 2048 pixels (3D : 16:9) ; 16 384 pixels de côté au plus, rendus par tuiles au-delà de la taille de texture du GPU ; fond blanc par défaut (ciel en 3D), `transparent` : canal alpha
- Commande longue : servie en tâche aux clients MCP qui le demandent
- Navigateur (S14.22) : fichier écrit dans la mémoire de la page puis proposé au téléchargement ; PNG dessiné par le rendu logiciel, 8192 pixels de côté au plus ; PNG de la vue 3D pas encore disponible (`render_unavailable`)
- Erreurs : `unsupported_view` (3D en SVG), `image_too_large` (chemin `/width_px` ou `/height_px`), `render_too_large` (navigateur, plus de 8192 pixels de côté, chemin `/width_px`), `invalid_input` (`view_id` manquant), `view_not_found`, `level_not_found`, `invalid_scale`, `render_unavailable`, `io_error`
- Story : S12.10, S14.22

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `background` | `transparent`, `white` ou `null` | non | Fond : `white` ou `transparent` ; par défaut blanc (ciel en 3D). |
| `doc` | texte | oui | Document visé. |
| `format` | `svg`, `png` | oui | Format du fichier : `svg` (vues 2D) ou `png`. |
| `height_px` | entier ou `null` (min 1) | non | Hauteur du PNG en pixels (16 384 au plus) ; seule : largeur aux proportions du dessin. Sans taille : grand côté de 2048 pixels. |
| `level_id` | texte ou `null` | non | Niveau montré (plan, 3D) ; par défaut celui de la vue. |
| `path` | texte | oui | Fichier écrit. |
| `scale` | texte ou `null` | non | Échelle `1:50` ; par défaut celle de la vue. Fixe la taille physique du SVG et la taille des annotations. |
| `view` | `plan`, `elevation`, `section`, `3d` | oui | Sorte de vue : `plan`, `elevation`, `section` ou `3d`. |
| `view_id` | texte ou `null` | non | Vue : plan → vue ouverte ou enregistrée (`plan` par défaut) ; élévation, coupe → son identifiant (obligatoire) ; 3D → vue 3D ouverte (`3d` par défaut). |
| `width_px` | entier ou `null` (min 1) | non | Largeur du PNG en pixels (16 384 au plus) ; seule : hauteur aux proportions du dessin. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `height` | nombre | oui | Hauteur : mm pour le SVG, pixels pour le PNG. |
| `path` | texte | oui |  |
| `scale` | texte | oui | Échelle `1:50` ; `perspective` pour la vue 3D. |
| `unit` | texte | oui | `mm` (SVG) ou `px` (PNG). |
| `width` | nombre | oui | Largeur : mm pour le SVG, pixels pour le PNG. |

Erreurs : `command_not_found`, `doc_not_found`, `image_too_large`, `invalid_input`, `invalid_scale`, `io_error`, `level_not_found`, `render_too_large`, `render_unavailable`, `unsupported_view`, `view_not_found`.

Schéma : [`commands/view.export.schema.json`](commands/view.export.schema.json)

### `view.fit`

**session** : Cadre dans la vue tous les objets du niveau affiché.

- En bref : entrée `{doc, view_id, object_ids?}` ; cadre les objets donnés (murs, pièces : S24.7 ; parcelle : S24.15 ; dalles et toitures : S24.20 ; faux plafonds : #696 ; repères de désordre : S24.19, ouvertures et fenêtres de toit : S24.20, avec 2 m autour) ou tout le niveau affiché, avec 5 % de marge ; niveau vide : la parcelle, sinon cadre de 10 × 10 m autour de l'origine ; sortie `{view_id, bbox}`
- Erreurs : `doc_not_found`, `view_not_found`, `object_not_found`
- Story : S06.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `object_ids` | tableau de texte ou `null` | non | Objets à cadrer ; par défaut tous les objets du niveau affiché. |
| `view_id` | texte | oui | Vue visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre | oui | Rectangle cadré `[xmin, ymin, xmax, ymax]` en mm ; niveau vide : la parcelle, à défaut 10 m × 10 m depuis l'origine. |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `view_not_found`.

Schéma : [`commands/view.fit.schema.json`](commands/view.fit.schema.json)

### `view.get`

**read** : Décrit la vue plan : niveau, style, échelle, centre, zoom, partie visible, pas de grille.

- En bref : entrée `{doc, view_id}` ; sortie `{view_id, level_id, cut_height, style_id, scale, grid, center, zoom, viewport, visible, grid_step, roof_plan}` ; dans le plan de toiture, `level_id` est le niveau que couvre le toit le plus haut ; sans niveau choisi, `level_id` est celui le plus proche de l'altitude 0 ; `visible` = emprise `[xmin, ymin, xmax, ymax]` à l'écran, `grid_step` = pas de grille en mm
- Story : S06.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Vue visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `center` | tableau de nombre | oui |  |
| `cut_height` | nombre | oui |  |
| `ghost` | `below`, `above` ou texte ou `null` | non | Choix du niveau fantôme (`below`, `above` ou un identifiant) ; absent : aucun. |
| `ghost_level_id` | texte ou `null` | non | Niveau fantôme effectivement dessiné. |
| `grid` | booléen | oui |  |
| `grid_step` | nombre | oui | Pas de la grille en mm. |
| `hidden_layers` | tableau de texte | oui | Calques masqués dans la vue (S01.5). |
| `level_id` | texte ou `null` | non | Niveau affiché (après repli sur le rez-de-chaussée). |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Phase montrée (S06.6, E16). |
| `roof_plan` | booléen | oui | Le plan de toiture est affiché ; `level_id` est alors le niveau que couvre le toit le plus haut. |
| `scale` | texte | oui | Échelle `1:50`. |
| `style_id` | texte | oui |  |
| `view_id` | texte | oui |  |
| `viewport` | tableau de entier (min 0) | oui |  |
| `visible` | tableau de nombre | oui | Partie visible `[xmin, ymin, xmax, ymax]` en mm. |
| `zoom` | nombre | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.get.schema.json`](commands/view.get.schema.json)

### `view.list`

**read** : Liste les vues enregistrées du projet avec leur nom, leur sorte et leurs réglages.

- En bref : entrée `{doc}` ; sortie `{views: [{view_id, name, kind: "plan", builtin?, level_id?, layers?, phase?, scale: "1:50", style_id, bbox?}]}`
- Story : S06.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `views` | tableau de ListedView | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/view.list.schema.json`](commands/view.list.schema.json)

### `view.pan`

**session** : Déplace la vue plan.

- En bref : entrée `{doc, view_id, dx, dy}` en mm ; déplace le centre de la vue ; sortie `{view_id}`
- Story : S06.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `dx` | nombre | oui | Déplacement du centre de la vue vers la droite, en mm du projet. |
| `dy` | nombre | oui | Déplacement du centre de la vue vers le haut, en mm du projet. |
| `view_id` | texte | oui | Vue visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Schéma : [`commands/view.pan.schema.json`](commands/view.pan.schema.json)

### `view.plan.pick`

**read** : Donne l'objet sous un pixel d'une image de la vue plan, pour le sélectionner.

- En bref : entrée `{doc, view?: "plan"|view_id, level_id?, pixel: [x, y], viewport?: [largeur, hauteur], screen_filters?}` (1 024 × 768 par défaut, comme `view.render`) ; sortie `{object_id?, category?, point}` : l'objet sous le pixel d'une image de `view.render` rendue avec les mêmes `view`, `level_id`, `screen_filters` et taille (même cadrage), à 4 pixels près, le plus récent dessiné en cas de recouvrement (un mur passe devant la pièce qu'il borde) ; `category` = catégorie dessinée (`wall`, `opening`, `room`…) ; `point` = point cliqué en mm ; rien hors des objets ; sans GPU ; enregistrée avec le rendu
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `image_too_large`
- Story : S02.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau, comme `view.render`. |
| `pixel` | tableau de nombre | oui | Pixel cliqué `[x, y]`, origine en haut à gauche. |
| `screen_filters` | booléen | non | Image rendue avec les métiers montrés à l'écran seulement, comme `view.render`. |
| `view` | texte | non | Vue plan visée (`plan` par défaut), comme `view.render`. |
| `viewport` | tableau de entier (min 0) ou `null` | non | Taille de l'image en pixels `[largeur, hauteur]` (1 024 × 768 par défaut, comme `view.render`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `category` | texte ou `null` | non | Catégorie dessinée de l'objet (`wall`, `opening`, `room`…). |
| `object_id` | texte ou `null` | non | Objet sous le pixel ; absent : rien. |
| `point` | tableau de nombre | oui | Point cliqué `[x, y]` en mm. |

Erreurs : `command_not_found`, `doc_not_found`, `image_too_large`, `invalid_input`, `level_not_found`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.plan.pick '{"pixel":[512,384]}'
```

Sortie de la commande :

```json
{
  "point": [
    4000.0,
    4000.0
  ]
}
```

Schéma : [`commands/view.plan.pick.schema.json`](commands/view.plan.pick.schema.json)

### `view.plan.set`

**write** : Règle la vue plan : niveau affiché ou plan de toiture, hauteur de coupe, style, échelle, grille.

- En bref : entrée `{doc, view_id, level_id?, cut_height?, style_id?, scale?: "1:50", grid?, viewport?: [largeur, hauteur], roof_plan?}` ; sortie `{view_id, roof_plan}` ; inverse : `view.plan.set` aux valeurs précédentes
- `roof_plan: true` (S24.23) remplace le niveau par le plan de toiture : tous les toits vus de dessus, du plus bas au plus haut, avec leurs pentes, sur les murs qu'ils couvrent en gris ; la vue se cadre sur les toits. Donner `level_id` ou `roof_plan: false` revient au niveau et à son cadrage. `level.list` ne change pas : la toiture n'est pas un niveau. `view.render` avec `level_id` ou `object_ids` rend le niveau, même dans ce plan
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `roof_not_found` (projet sans toiture), `style_not_found`, `invalid_scale`
- Story : S06.1, S24.23

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cut_height` | nombre ou `null` (min 0.0) | non | Hauteur de coupe au-dessus du plancher, en mm. |
| `doc` | texte | oui | Document visé. |
| `grid` | booléen ou `null` | non | Grille affichée. |
| `level_id` | texte ou `null` | non | Niveau affiché. |
| `roof_plan` | booléen ou `null` | non | Plan de toiture : tous les toits vus de dessus, quel que soit leur niveau. Choisir un niveau en sort. |
| `scale` | texte ou `null` | non | Échelle `1:50`. |
| `style_id` | texte ou `null` | non | Style d'affichage : `standard`, `electricite` ou `plomberie`. |
| `view_id` | texte | oui | Vue visée (`plan` : vue créée avec le document). |
| `viewport` | tableau de entier (min 0) ou `null` | non | Taille de la fenêtre en pixels `[largeur, hauteur]`. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `roof_plan` | booléen | oui | Le plan de toiture est affiché. |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_scale`, `level_not_found`, `roof_not_found`, `style_not_found`, `view_not_found`.

Schéma : [`commands/view.plan.set.schema.json`](commands/view.plan.set.schema.json)

### `view.render`

**read** : Rend une vue du projet en image PNG, cadrée sur une zone ou des objets, avec repères facultatifs.

- En bref : image PNG d'une vue pour une IA ; entrée `{doc, view?: "plan"|view_id, level_id?, bbox?, object_ids?, width?, height?, labels?, screen_filters?}` ; sortie `{png_base64, width, height, scale, level_id, bbox}` ; taille par défaut 1024 × 768, 4096 pixels de côté au plus ; cadrage sur la zone, sur les objets (leur niveau par défaut) ou, sans l'un ni l'autre, sur tout le niveau ; `labels: true` superpose en bleu l'identifiant court de chaque objet visible ; par MCP, l'image est aussi rendue en contenu image du résultat ; `view` peut être l'identifiant d'une élévation (S06.3) ou d'une coupe (S06.4) : dessin cadré en entier, sans grille ; `screen_filters: true` ne dessine que les métiers montrés à l'écran (S24.21), tous sinon ; `view` peut aussi être l'identifiant d'une feuille (S11.1) : toute la feuille au 1:1 en mm papier (`scale` `1:1`, `bbox` `[0, 0, largeur, hauteur]`), image aux proportions du papier, grand côté de 2048 pixels par défaut ; `view: "3d"` rend la vue 3D (S06.2) en perspective avec ombres, `scale: "perspective"`, depuis la caméra de la vue ou, avec `object_ids` ou `bbox`, cadrée automatiquement dessus ; `level_id` n'y montre que ce niveau ; commande enregistrée avec le rendu (`plancraft_render::command::registry`), pas dans le registre sans GPU ; dans le navigateur, images 2D dessinées par le rendu logiciel du cœur (mêmes maillages, même échantillonnage), vue `3d` pas encore disponible (`render_unavailable`)
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `object_not_found`, `image_too_large`, `render_too_large` (navigateur, plus de 8192 pixels de côté), `render_unavailable` (aucun adaptateur graphique, même logiciel)
- Story : S02.4, S06.2 (vue `3d`), S14.22 (navigateur)

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre ou `null` | non | Zone à cadrer `[xmin, ymin, xmax, ymax]` en mm. |
| `doc` | texte | oui | Document visé. |
| `height` | entier ou `null` (min 1) | non | Hauteur en pixels (768 par défaut, 4096 au plus). |
| `labels` | booléen | non | Superpose l'identifiant court de chaque objet visible (vue plan). |
| `level_id` | texte ou `null` | non | Niveau ; par défaut celui de la vue (ou celui des objets cadrés). En 3D : seul ce niveau est montré. |
| `object_ids` | tableau de texte ou `null` | non | Objets à cadrer. |
| `screen_filters` | booléen | non | Vue plan : ne dessine que les métiers et les objets montrés à l'écran (`view.visibility.set`) ; sans ce choix, tout est dessiné. |
| `view` | texte | non | Vue : `plan` (vue plan du document), `3d` (vue 3D du document, S06.2), identifiant d'une élévation (S06.3), d'une vue enregistrée (S06.6), d'une feuille de mise en page (S11.1), d'un plan de masse (S20.3) ou d'une autre vue ouverte. |
| `width` | entier ou `null` (min 1) | non | Largeur en pixels (1024 par défaut, 4096 au plus ; feuille : proportions du papier, grand côté de 2048 par défaut). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre | oui | Partie du projet montrée `[xmin, ymin, xmax, ymax]` en mm (en 3D : emprise en plan des niveaux montrés). |
| `height` | entier (min 0) | oui |  |
| `level_id` | texte ou `null` | non |  |
| `png_base64` | texte | oui | Image PNG encodée en base64 (contenu image en MCP). |
| `scale` | texte | oui | Échelle de la vue `1:50` ; `perspective` pour la vue 3D. |
| `width` | entier (min 0) | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `image_too_large`, `invalid_input`, `level_not_found`, `object_not_found`, `render_too_large`, `render_unavailable`, `view_not_found`.

Schéma : [`commands/view.render.schema.json`](commands/view.render.schema.json)

### `view.restore`

**write** : Remet les vues enregistrées (annulation des commandes de vues enregistrées).

- En bref : entrée `{doc, views}` ; remet la liste des vues enregistrées (annulation des trois commandes ci-dessus)
- Story : S06.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `views` | tableau de SavedView | oui | Vues enregistrées à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/view.restore.schema.json`](commands/view.restore.schema.json)

### `view.save`

**write** : Enregistre une vue nommée (niveau, calques visibles, phase, échelle, style, cadrage), à partir d'une vue ouverte.

- En bref : entrée `{doc, name, from_view_id?, level_id?, layers?, phase?: "existing"|"demolition"|"project"|"overlay", scale?: "1:50", style_id?, bbox?: [xmin, ymin, xmax, ymax], view_id?}` ; sortie `{view_id}` ; inverse : `view.restore`
- Rejeu : l'identifiant créé est enregistré dans l'historique (S26.4) ; un historique plus ancien le retrouve par le nom ou le texte de l'objet
- Les réglages partent de la vue ouverte `from_view_id` (`plan` par défaut) : niveau affiché, calques non masqués (absent s'il n'y a rien de masqué : tous les calques, même ceux créés ensuite), phase, échelle, style, partie visible ; les champs donnés les remplacent. Nom unique sans tenir compte de la casse.
- Plan de toiture affiché : refusé sans `level_id` (`roof_view_not_saved`), une vue enregistrée montre un niveau
- Erreurs : `doc_not_found`, `view_not_found`, `roof_view_not_saved`, `view_name_taken`, `level_not_found`, `layer_not_found`, `style_not_found`, `invalid_scale`, `invalid_input`
- Story : S06.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre ou `null` | non | Cadrage `[xmin, ymin, xmax, ymax]` en mm. |
| `doc` | texte | oui | Document visé. |
| `from_view_id` | texte ou `null` | non | Vue ouverte dont les réglages sont repris (par défaut `plan`) ; les champs donnés ci-dessous les remplacent. |
| `layers` | tableau de texte ou `null` | non | Calques visibles. |
| `level_id` | texte ou `null` | non |  |
| `name` | texte | oui | Nom, unique dans le projet. |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non |  |
| `scale` | texte ou `null` | non | Échelle `1:50`. |
| `style_id` | texte ou `null` | non | Style : `standard`, `electricite`, `plomberie`. |
| `view_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_scale`, `layer_not_found`, `level_not_found`, `roof_view_not_saved`, `style_not_found`, `view_name_taken`, `view_not_found`.

Schéma : [`commands/view.save.schema.json`](commands/view.save.schema.json)

### `view.set_ghost_level`

**write** : Affiche en grisé un niveau voisin (inférieur, supérieur ou choisi) sous le niveau actif de la vue plan, ou le retire.

- En bref : entrée `{doc, view_id, ghost_level_id}` ; `ghost_level_id` vaut l'identifiant d'un niveau, `"below"` (niveau immédiatement inférieur au niveau affiché), `"above"` (immédiatement supérieur) ou `null` (plus de fantôme) ; le fantôme suit le niveau affiché, il disparaît s'il n'y a pas de niveau voisin ou si le niveau choisi est le niveau affiché ; dessiné en contours bleu-gris (style `ghost`), sans fonds ni repères, jamais sélectionnable ; l'outil mur s'accroche à ses extrémités et à ses faces (`wall_snap_targets`) ; `view.get` rend `ghost` et `ghost_level_id` ; `view.render` le dessine ; sortie `{view_id}` ; annulation : valeur précédente
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`
- Story : S01.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `ghost_level_id` | `below`, `above` ou texte ou `null` | non | Niveau fantôme : identifiant d'un niveau, `below` (niveau immédiatement inférieur), `above` (immédiatement supérieur), ou `null` pour ne plus afficher de fantôme. |
| `view_id` | texte | oui | Vue visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `view_not_found`.

Schéma : [`commands/view.set_ghost_level.schema.json`](commands/view.set_ghost_level.schema.json)

### `view.show_level`

**session** : Montre un autre niveau ou le plan de toiture, sans modifier le projet.

- En bref : entrée `{doc, view_id, level_id?}` ; montre le niveau `level_id`, ou le plan de toiture (S24.23) sans `level_id` ; sortie `{view_id, roof_plan}` ; sans annulation : ni le projet, ni son historique, ni les opérations à rétablir ne changent
- C'est la commande du choix de niveau de l'application ; `view.plan.set` règle le même niveau comme une opération annulable, avec le style, l'échelle et la hauteur de coupe
- Erreurs : `doc_not_found`, `view_not_found`, `level_not_found`, `roof_not_found` (projet sans toiture)
- Story : S24.6, S24.23

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Niveau à montrer ; absent : le plan de toiture. |
| `view_id` | texte | oui | Vue visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `roof_plan` | booléen | oui | Le plan de toiture est affiché. |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `roof_not_found`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.show_level '{"level_id":"01a24f84-4c00-7000-8000-000000000002","view_id":"plan"}'
```

Sortie de la commande :

```json
{
  "roof_plan": false,
  "view_id": "plan"
}
```

Schéma : [`commands/view.show_level.schema.json`](commands/view.show_level.schema.json)

### `view.update`

**write** : Modifie le nom ou les réglages d'une vue enregistrée.

- En bref : entrée `{doc, view_id, name?, level_id?, layers?, phase?, scale?, style_id?, bbox?}` ; `null` pour `level_id`, `layers`, `phase` ou `bbox` remet « celui de la vue où elle est appliquée », « tous les calques », « tous les objets » ; sortie `{view_id}` ; inverse : `view.restore`
- Story : S06.6

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bbox` | tableau de nombre ou `null` | non | Cadrage ; `null` : celui de la vue où elle est appliquée. |
| `doc` | texte | oui | Document visé. |
| `layers` | tableau de texte ou `null` | non | Calques visibles ; `null` : tous. |
| `level_id` | texte ou `null` | non | Niveau ; `null` : celui de la vue où elle est appliquée. |
| `name` | texte ou `null` | non |  |
| `phase` | `existing`, `demolition`, `project`, `overlay` ou `null` | non | Phase ; `null` : tous les objets. |
| `scale` | texte ou `null` | non | Échelle `1:50`. |
| `style_id` | texte ou `null` | non |  |
| `view_id` | texte | oui | Vue enregistrée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_scale`, `layer_not_found`, `level_not_found`, `style_not_found`, `view_name_taken`, `view_not_found`.

Schéma : [`commands/view.update.schema.json`](commands/view.update.schema.json)

### `view.visibility.get`

**read** : Donne les métiers montrés et masqués dans une vue plan, avec le nombre d'objets de chacun au niveau affiché.

- En bref : entrée `{doc, view_id}` ; sortie `{trades: [{id, visible, partial, count}], hidden, shown}`, un état par métier dans l'ordre des boutons : `structure` (murs, ouvertures, planchers, escaliers, toitures), `rooms` (pièces, étiquettes, calepinages), `electricity`, `water` (réseaux, production d'eau chaude), `kitchen_bath` (aménagement : cuisine, bains, mobilier), `dimensions` (cotes, textes, repères de coupe et d'élévation) ; `count` compte les objets du niveau affiché ; `hidden` : objets masqués un à un ; `shown` : objets montrés un à un alors que leur métier ou leur mur est masqué ; `partial` : le métier n'est montré qu'en partie
- Erreurs : `doc_not_found`, `view_not_found`
- Story : S24.21

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `view_id` | texte | oui | Vue plan visée (`plan`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `hidden` | tableau de texte | oui | Objets masqués un à un. |
| `shown` | tableau de texte | non | Objets montrés un à un malgré leur métier masqué. |
| `trades` | tableau de TradeState | oui | Un état par métier, dans l'ordre des boutons. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.visibility.get '{"view_id":"plan"}'
```

Sortie de la commande :

```json
{
  "hidden": [],
  "trades": [
    {
      "count": 1,
      "id": "structure",
      "visible": true
    },
    {
      "count": 0,
      "id": "rooms",
      "visible": true
    },
    {
      "count": 0,
      "id": "electricity",
      "visible": true
    },
    {
      "count": 0,
      "id": "water",
      "visible": true
    },
    {
      "count": 0,
      "id": "kitchen_bath",
      "visible": true
    },
    {
      "count": 0,
      "id": "dimensions",
      "visible": true
    }
  ]
}
```

Schéma : [`commands/view.visibility.get.schema.json`](commands/view.visibility.get.schema.json)

### `view.visibility.set`

**session** : Choisit les métiers dessinés dans une vue plan (murs, pièces, électricité, eau, aménagement, cotes), sans changer le projet.

- En bref : entrée `{doc, view_id, trades?, hide?, show?}` ; `trades` est la liste des métiers dessinés, les autres sont masqués ; `hide` et `show` masquent ou montrent des objets un à un (un mur emporte ses ouvertures, niches et doublages ; montrer un objet ne montre que lui, même si son métier ou son mur reste masqué) ; sortie `{trades, hidden}` ; hors historique et hors fichier, gardé avec les onglets de vues du projet
- Portée : la vue plan à l'écran ; `view.render` et `view.plan.pick` la suivent sur demande (`screen_filters: true`) ; `view.app`, `view.export`, les feuilles, les vues enregistrées et les aperçus de proposition ou de validation montrent toujours tout ; un appareil sanitaire se voit dès que `water` ou `kitchen_bath` est montré ; un calque masqué le reste même si son métier est montré ; terrain et désordres de visite ne sont jamais masqués
- Un objet masqué ne se choisit plus au clic et quitte la sélection ; il y revient quand il se montre de nouveau, si la sélection n'a pas été changée ni vidée entre-temps ; choisir un outil montre de nouveau son métier
- Erreurs : `doc_not_found`, `view_not_found`, `object_not_found`, `invalid_input` (métier inconnu) : rien ne change
- Story : S24.21, S24.22

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `hide` | tableau de texte ou `null` | non | Objets à masquer un à un ; un mur emporte ses ouvertures, ses niches et ses doublages. |
| `show` | tableau de texte ou `null` | non | Objets à montrer de nouveau, avec le mur qui les porte ; le reste d'un métier masqué le reste. |
| `trades` | tableau de `structure`, `rooms`, `electricity`, `water`, `kitchen_bath`, `dimensions` ou `null` | non | Métiers dessinés, les autres sont masqués ; absent : inchangés. |
| `view_id` | texte | oui | Vue plan visée (`plan`). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `hidden` | tableau de texte | oui | Objets masqués un à un. |
| `trades` | tableau de `structure`, `rooms`, `electricity`, `water`, `kitchen_bath`, `dimensions` | oui | Métiers dessinés, dans l'ordre des boutons. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `object_not_found`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.visibility.set '{"trades":["structure","rooms","water"],"view_id":"plan"}'
```

Sortie de la commande :

```json
{
  "hidden": [],
  "trades": [
    "structure",
    "rooms",
    "water"
  ]
}
```

Schéma : [`commands/view.visibility.set.schema.json`](commands/view.visibility.set.schema.json)

### `view.zoom`

**session** : Zoome la vue plan autour d'un point qui reste fixe à l'écran.

- En bref : entrée `{doc, view_id, factor, center?: [x, y]}` ; le point `center` (centre de la fenêtre par défaut) reste fixe à l'écran ; zoom borné entre 0,01 et 1 000 ; sortie `{view_id, zoom}`
- Story : S06.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `center` | tableau de nombre ou `null` | non | Point du projet qui reste fixe à l'écran, en mm ; par défaut le centre de la vue. |
| `doc` | texte | oui | Document visé. |
| `factor` | nombre (min 0.0001, max 10000.0) | oui | Facteur multiplicatif (2 : deux fois plus grand). |
| `view_id` | texte | oui | Vue visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `view_id` | texte | oui |  |
| `zoom` | nombre | oui | Zoom obtenu (1 = 100 % papier), borné entre 0,01 et 1 000. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `view_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command view.zoom '{"factor":2,"view_id":"plan"}'
```

Sortie de la commande :

```json
{
  "view_id": "plan",
  "zoom": 2.0
}
```

Schéma : [`commands/view.zoom.schema.json`](commands/view.zoom.schema.json)

## Fenêtres de vue (`viewport.*`)

Fenêtres de vue (S11.1) : une vue enregistrée (S06.6, dessinée en plan avec son niveau, ses
calques, sa phase et sa légende de phase), une élévation (S06.3) ou une coupe (S06.4) posée dans un
cadre `[x, y, largeur, hauteur]` de la feuille. Un point du dessin va au centre du cadre plus son
écart au centre de la vue divisé par l'échelle : une longueur L du modèle mesure L / échelle sur la
feuille. Échelles proposées 1:5, 1:10, 1:20, 1:50, 1:100, 1:200, 1:500, et toute échelle entière
libre ; sans échelle, celle de la vue. Sans centre réglé, la fenêtre centre l'emprise des objets du
niveau de la vue (limitée à son cadrage enregistré), ou le dessin entier d'une élévation ou d'une
coupe, recalculé quand le modèle change. Le dessin est rogné au cadre ; s'il déborde, l'avertissement
`viewport_clipped` le signale. Un nom de repère de coupe ou d'élévation trop grand pour la fenêtre
n'est pas dessiné : l'avertissement `marker_name_hidden` donne son nom. Le dessin d'une feuille utilise le style standard ; la vue 3D
arrivera avec S06.2.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `viewport.add` | write | Pose une vue enregistrée, une élévation ou une coupe dans un cadre de la feuille, à l'échelle choisie. |
| `viewport.delete` | write | Retire une fenêtre de vue de sa feuille. |
| `viewport.update` | write | Modifie le cadre, l'échelle ou le centrage d'une fenêtre de vue. |

### `viewport.add`

**write** : Pose une vue enregistrée, une élévation ou une coupe dans un cadre de la feuille, à l'échelle choisie.

- En bref : entrée `{doc, sheet_id, view_id, rect_mm: [x, y, largeur, hauteur], scale?: "1:50"|50, center?: [x, y], networks?: ["electrical"|"plumbing"], viewport_id?}` ; sortie `{viewport_id, warnings}` ; inverse : `sheet.restore`
- Cadre vide ou hors de la feuille : `invalid_input`.
- `networks` (S08.7) : réseaux dessinés par-dessus la vue, le bâtiment en gris. Sur une coupe ou une élévation, `plumbing` ajoute les conduites et `electrical` le cheminement de principe (`elec.route.list`), à leur altitude ; sur un plan, `electrical` ajoute le cheminement du niveau. Une mention sous l'échelle nomme chaque réseau.
- La vue garde son style ; son nom et son échelle s'écrivent centrés en bas du cadre. Un plan de métier (`electricite`, `plomberie`, `toiture`) laisse de côté les repères de coupe et d'élévation. Le style `toiture` écrit la pente de chaque pan, en degrés et en pourcentage, à côté d'une flèche dans le sens de l'écoulement.
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `center` | tableau de nombre ou `null` | non | Point du dessin au centre du cadre, en mm ; par défaut le centre du dessin. |
| `doc` | texte | oui | Document visé. |
| `networks` | tableau de `electrical`, `plumbing` | non | Réseaux dessinés par-dessus la vue, le reste en gris : `electrical` (cheminement de principe depuis l'arrivée et le tableau), `plumbing` (conduites) ; par défaut aucun. |
| `rect_mm` | tableau de nombre | oui | Cadre `[x, y, largeur, hauteur]` en mm sur la feuille, coin bas gauche en `x, y`. |
| `scale` | texte ou entier (min 0) ou `null` | non | Échelle `"1:50"` ou dénominateur ; par défaut celle de la vue. Proposées : 1:5, 1:10, 1:20, 1:50, 1:100, 1:200, 1:500 ; toute autre échelle entière est acceptée. |
| `sheet_id` | texte | oui | Feuille visée. |
| `view_id` | texte | oui | Vue posée : vue enregistrée (S06.6), élévation (S06.3) ou coupe (S06.4). |
| `viewport_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `viewport_id` | texte | oui |  |
| `warnings` | tableau de Warning | oui | `viewport_clipped` si le dessin déborde du cadre (il y est rogné) ; `marker_name_hidden` si le nom d'un repère de coupe ou d'élévation est trop grand pour le cadre (il n'est pas dessiné). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_scale`, `sheet_not_found`, `view_not_found`.

Schéma : [`commands/viewport.add.schema.json`](commands/viewport.add.schema.json)

### `viewport.delete`

**write** : Retire une fenêtre de vue de sa feuille.

- En bref : entrée `{doc, viewport_id}` ; sortie `{}` ; inverse : `sheet.restore`
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `viewport_id` | texte | oui | Fenêtre visée. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `viewport_not_found`.

Schéma : [`commands/viewport.delete.schema.json`](commands/viewport.delete.schema.json)

### `viewport.update`

**write** : Modifie le cadre, l'échelle ou le centrage d'une fenêtre de vue.

- En bref : entrée `{doc, viewport_id, rect_mm?, scale?: "1:50"|50|null, center?: [x, y]|null, networks?}` ; sortie `{viewport_id, warnings}` ; inverse : `sheet.restore`
- `null` rend l'échelle de la vue ou le centrage automatique ; `networks` vide : aucun réseau.
- Story : S11.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `center` | tableau de nombre ou `null` | non | Point du dessin au centre du cadre ; `null` : centre du dessin, recalculé. |
| `doc` | texte | oui | Document visé. |
| `networks` | tableau de `electrical`, `plumbing` ou `null` | non | Réseaux dessinés par-dessus la vue ; liste vide : aucun. |
| `rect_mm` | tableau de nombre ou `null` | non | Cadre `[x, y, largeur, hauteur]` en mm sur la feuille. |
| `scale` | texte ou entier (min 0) ou `null` | non | Échelle `"1:50"` ou dénominateur ; `null` : celle de la vue. |
| `viewport_id` | texte | oui | Fenêtre visée. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `viewport_id` | texte | oui |  |
| `warnings` | tableau de Warning | oui | `viewport_clipped` si le dessin déborde du cadre (il y est rogné) ; `marker_name_hidden` si le nom d'un repère de coupe ou d'élévation est trop grand pour le cadre (il n'est pas dessiné). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_scale`, `viewport_not_found`.

Schéma : [`commands/viewport.update.schema.json`](commands/viewport.update.schema.json)

## Rapport de visite (`visit.*`)

| Commande | Nature | Résumé |
| --- | --- | --- |
| `visit.report` | read | Écrit le rapport de visite en PDF : plans repérés, puis une fiche par désordre avec ses photos (position GPS retirée sauf demande). |

### `visit.report`

**read** : Écrit le rapport de visite en PDF : plans repérés, puis une fiche par désordre avec ses photos (position GPS retirée sauf demande).

- En bref : entrée `{doc, path, keep_gps?}` ; sortie `{path, pages}` ; tâche longue par MCP
- PDF : une page A4 paysage par niveau repéré (plan à la plus grande échelle qui le fait tenir), puis une fiche A4 portrait par désordre (type, gravité, direction, commentaire, photos deux par ligne, pages de suite si besoin)
- Les photos ne sont reprises que par leurs pixels : métadonnées EXIF et position GPS absentes du PDF ; `keep_gps: true` écrit la position lue dans chaque photo sur la fiche
- Erreur : `write_failed`
- Story : S21.3

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `keep_gps` | booléen ou `null` | non | Écrire sur les fiches la position GPS lue dans les photos ; retirée par défaut. |
| `path` | texte | oui | Fichier `.pdf` écrit. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `pages` | entier (min 0) | oui | Pages : une par niveau repéré, puis au moins une par désordre. |
| `path` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `write_failed`.

Schéma : [`commands/visit.report.schema.json`](commands/visit.report.schema.json)

## Murs (`wall.*`)

Longueurs en millimètres, coordonnées dans le repère du niveau (x vers la droite, y vers le
haut). Un mur n'enregistre que ses paramètres ; contours et raccords sont calculés : extrémités
confondues à 1 mm près (L, ou étoile à partir de trois murs), extrémité posée dans le corps d'un
autre mur (T : elle s'arrête sur sa face, le mur touché reste entier), axes qui se croisent (X :
le mur le plus récent perd la partie commune). Deux murs à moins de 5° ne se prolongent pas : ils
sont coupés d'équerre. `alignment` : `center` (défaut), la ligne est l'axe ; `left`, la ligne est
la face gauche (corps à droite dans le sens du tracé) ; `right`, l'inverse.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `wall.attach_to_roof` | write | Attache des murs à la toiture : leur haut suit la sous-face des pans (découpé ou élevé jusqu'aux rampants). |
| `wall.create` | write | Trace des murs droits suivant une ligne de points, raccordés en L, T et X. |
| `wall.delete` | write | Supprime un ou plusieurs murs ; les raccords des murs voisins sont recalculés. |
| `wall.detach_from_roof` | write | Détache des murs de la toiture : ils reprennent leur hauteur propre. |
| `wall.edit_restore` | write | Remet les murs d'un niveau et leurs éléments accrochés (annulation de l'édition des murs). |
| `wall.extend` | write | Prolonge ou raccourcit un mur jusqu'au tracé d'un mur cible. |
| `wall.finish_zone.create` | write | Pose un revêtement (faïence, crédence, soubassement) sur une partie de face de mur, entre deux hauteurs, éventuellement sur plusieurs murs contigus. |
| `wall.finish_zone.delete` | write | Supprime une zone de revêtement mural. |
| `wall.finish_zone.list` | read | Liste les zones de revêtement mural avec leurs surfaces brute et nette. |
| `wall.finish_zone.restore` | write | Remet une zone de revêtement mural (annulation). |
| `wall.finish_zone.update` | write | Modifie les limites ou le matériau d'une zone de revêtement mural. |
| `wall.join` | write | Réunit deux murs alignés bout à bout, de même type, en un seul mur portant toutes leurs baies. |
| `wall.list` | read | Liste les murs avec leurs paramètres et leur contour calculé, raccords compris. |
| `wall.offset` | write | Décale perpendiculairement une chaîne de murs raccordés ; les murs voisins raccordés suivent. |
| `wall.restore` | write | Remet des murs supprimés avec leurs identifiants et leur rang (annulation). |
| `wall.roof_links.restore` | write | Rétablit les murs attachés à une toiture (annulation). |
| `wall.roof_outline` | read | Donne le contour d'un mur dans son plan, découpé ou élevé par la toiture qu'il suit. |
| `wall.set_type` | write | Applique un type de mur (ou aucun) à des murs, avec une ligne de référence. |
| `wall.split` | write | Coupe un mur en deux à une distance de son départ ; baies, niches, doublages et accroches rejoignent leur morceau. |
| `wall.update` | write | Modifie un mur (extrémités, épaisseur, hauteur, alignement) ; les raccords suivent. |

### `wall.attach_to_roof`

**write** : Attache des murs à la toiture : leur haut suit la sous-face des pans (découpé ou élevé jusqu'aux rampants).

- En bref : entrée `{doc, wall_ids, roof_id?}` ; sans `roof_id`, chaque mur suit la toiture qui couvre son tracé (son niveau d'abord, puis les autres) ; sortie `{attached: [{wall_id, roof_id, outline, area_mm2, top_mm}]}`, `outline` en `[t, z]` (t le long du tracé, z altitude absolue) ; inverse : `wall.roof_links.restore`
- Le mur garde sa hauteur propre dans le modèle ; son haut suit la sous-face des pans le long de son tracé (découpé là où elle est plus basse, élevé là où elle est plus haute), recalculé à chaque lecture (changement de pente ou de hauteur). Hors des pans, le mur garde sa hauteur. Métrés et 3D utilisent ce contour ; les murs sur un pignon sont déjà prolongés par la toiture.
- Erreurs : `doc_not_found`, `wall_not_found`, `roof_not_found`, `no_roof_above`, `invalid_input`
- Story : S03.10

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `roof_id` | texte ou `null` | non | Toiture à suivre ; absente : celle qui couvre chaque mur. |
| `wall_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `attached` | tableau de AttachedWall | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_roof_above`, `roof_not_found`, `wall_not_found`.

Schéma : [`commands/wall.attach_to_roof.schema.json`](commands/wall.attach_to_roof.schema.json)

### `wall.create`

**write** : Trace des murs droits suivant une ligne de points, raccordés en L, T et X.

- En bref : entrée `{doc, level_id, points: [[x, y], …] (≥ 2), closed?, thickness?, height?, alignment?, wall_ids?}` ; N points donnent N−1 murs, `closed` ajoute le mur du dernier point au premier ; épaisseur par défaut : `preferences.wall_thickness` du projet ; hauteur par défaut : hauteur d'étage du niveau ; sortie `{wall_ids}` ; inverse : `wall.delete` des murs créés
- Erreurs : `doc_not_found`, `level_not_found`, `wall_too_short` (deux points à moins de 1 mm, `path` = le second point), `invalid_input` (épaisseur ou hauteur ≤ 0, chaîne fermée de moins de 3 points)
- Story : S03.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `alignment` | `center`, `left`, `right` ou `null` | non | `center` (défaut) : la ligne est l'axe ; `left` : la ligne est la face gauche (corps à droite dans le sens du tracé) ; `right` : l'inverse. |
| `closed` | booléen ou `null` | non | Relier aussi le dernier point au premier (au moins 3 points). |
| `doc` | texte | oui | Document visé. |
| `height` | nombre ou `null` | non | Hauteur en mm ; par défaut la hauteur d'étage du niveau. |
| `level_id` | texte | oui | Niveau qui reçoit les murs. |
| `points` | tableau de tableau de nombre | oui | Points de la ligne tracée `[x, y]` en mm : N points donnent N−1 murs raccordés. |
| `thickness` | nombre ou `null` | non | Épaisseur en mm ; par défaut celle des préférences du projet. |
| `wall_ids` | tableau de texte ou `null` | non | Identifiants imposés, un par mur créé (rejeu) ; par défaut de nouveaux. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `wall_ids` | tableau de texte | oui | Murs créés, dans l'ordre du tracé. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`, `wall_too_short`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command wall.create '{"level_id":"01a24f84-4c00-7000-8000-000000000002","points":[[0,0],[5000,0],[5000,4000]]}'
```

Sortie de la commande :

```json
{
  "wall_ids": [
    "01a24f84-4c00-7000-8000-000000000003",
    "01a24f84-4c00-7000-8000-000000000004"
  ]
}
```

Schéma : [`commands/wall.create.schema.json`](commands/wall.create.schema.json)

### `wall.delete`

**write** : Supprime un ou plusieurs murs ; les raccords des murs voisins sont recalculés.

- En bref : entrée `{doc, wall_id}` ou `{doc, wall_ids: [...]}` ; sortie `{}` ; inverse : `wall.restore`
- Validation : un mur porteur (type à couche porteuse) demande `delete_load_bearing` (`delete` par défaut, ou `keep`) avec l'aperçu du niveau sans le mur ; `keep` rend `confirmation_declined` (S02.7)
- Story : S03.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `wall_id` | texte ou `null` | non | Mur à supprimer. |
| `wall_ids` | tableau de texte ou `null` | non | Plusieurs murs à supprimer d'un coup (annulation de `wall.create`). |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `confirmation_declined`, `doc_not_found`, `input_required`, `invalid_input`, `wall_not_found`.

Schéma : [`commands/wall.delete.schema.json`](commands/wall.delete.schema.json)

### `wall.detach_from_roof`

**write** : Détache des murs de la toiture : ils reprennent leur hauteur propre.

- En bref : entrée `{doc, wall_ids}` ; sortie `{detached}` (murs qui suivaient une toiture) ; inverse : `wall.roof_links.restore`
- Story : S03.10

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `wall_ids` | tableau de texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `detached` | tableau de texte | oui | Murs qui suivaient une toiture et n'en suivent plus. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/wall.detach_from_roof.schema.json`](commands/wall.detach_from_roof.schema.json)

### `wall.edit_restore`

**write** : Remet les murs d'un niveau et leurs éléments accrochés (annulation de l'édition des murs).

- En bref : remet les murs d'un niveau, ses objets, appareils et meubles, les élévations, calques, phases et finitions ; inverse des quatre commandes d'édition des murs (les pièces et planchers sont remis par la suite commune)
- Story : S03.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `cabinets` | tableau de Cabinet | oui |  |
| `doc` | texte | oui |  |
| `electrical_devices` | tableau de ElecDevice | oui |  |
| `elevations` | tableau de Elevation | oui |  |
| `finishes` | Finishes | oui |  |
| `hvac` | tableau de HvacEquipment ou `null` | non | Équipements de chauffage et de ventilation du niveau (S19.1) ; absents d'un historique plus ancien, ils restent alors tels quels. |
| `level_id` | texte | oui |  |
| `object_layers` | objet | oui |  |
| `objects` | tableau de PlacedObject | oui |  |
| `phases` | objet | oui |  |
| `wall_finish_zones` | tableau de WallFinishZone | non | Zones de revêtement mural du niveau (S03.9). |
| `walls` | tableau de Wall | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/wall.edit_restore.schema.json`](commands/wall.edit_restore.schema.json)

### `wall.extend`

**write** : Prolonge ou raccourcit un mur jusqu'au tracé d'un mur cible.

- En bref : entrée `{doc, wall_id, to_wall_id, end?: "start"|"end"}` ; déplace l'extrémité (par défaut la plus proche) jusqu'au tracé du mur cible : prolonge ou raccourcit ; quand le départ bouge, baies et accroches gardent leur place dans le plan ; sortie `{start, end}`
- Erreurs : `no_intersection` (parallèle, ou rencontre hors du tracé de la cible), `opening_out_of_wall` (une baie sortirait du mur)
- Story : S03.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `end` | `start`, `end` ou `null` | non | Extrémité déplacée ; par défaut la plus proche du tracé de la cible. |
| `to_wall_id` | texte | oui | Mur cible : l'extrémité va jusqu'à son tracé. |
| `wall_id` | texte | oui | Mur à prolonger ou raccourcir. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `end` | tableau de nombre | oui |  |
| `start` | tableau de nombre | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `no_intersection`, `opening_out_of_wall`, `wall_not_found`, `wall_too_short`.

Schéma : [`commands/wall.extend.schema.json`](commands/wall.extend.schema.json)

### `wall.finish_zone.create`

**write** : Pose un revêtement (faïence, crédence, soubassement) sur une partie de face de mur, entre deux hauteurs, éventuellement sur plusieurs murs contigus.

- En bref : entrée `{doc, segments: [{wall_id, side, start, end}], bottom, top, material_id, zone_id?}` ; pose un matériau par-dessus la finition de la face, de `bottom` à `top` (mm depuis le plancher fini) et de `start` à `end` le long de la ligne tracée ; les morceaux suivants doivent être sur des murs qui touchent le précédent par une extrémité (`walls_not_contiguous`) ; limites hors de la face : `zone_out_of_wall` ; sortie `{zone_id, area_mm2}`, surface nette (ouvertures plus grandes que le seuil de la règle de métré `finish_zone` déduites) ; inverse : `wall.finish_zone.delete`
- Story : S03.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bottom` | nombre | oui | Hauteur basse en mm depuis le plancher fini. |
| `doc` | texte | oui | Document visé. |
| `material_id` | texte | oui | Matériau posé. |
| `segments` | tableau de ZoneSegment | oui | Morceaux `{wall_id, side, start, end}` sur des murs contigus d'un même niveau, dans l'ordre. |
| `top` | nombre | oui | Hauteur haute en mm. |
| `zone_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface nette en mm² (ouvertures déduites selon la règle de métré). |
| `zone_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`, `wall_not_found`, `walls_not_contiguous`, `zone_out_of_wall`.

Schéma : [`commands/wall.finish_zone.create.schema.json`](commands/wall.finish_zone.create.schema.json)

### `wall.finish_zone.delete`

**write** : Supprime une zone de revêtement mural.

- En bref : entrée `{doc, zone_id}` ; sortie `{}` ; inverse : `wall.finish_zone.restore`
- Story : S03.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `zone_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `zone_not_found`.

Schéma : [`commands/wall.finish_zone.delete.schema.json`](commands/wall.finish_zone.delete.schema.json)

### `wall.finish_zone.list`

**read** : Liste les zones de revêtement mural avec leurs surfaces brute et nette.

- En bref : entrée `{doc, level_id?}` ; sortie `{zones: [{zone_id, level_id, segments, bottom, top, material_id, gross_area_mm2, area_mm2}]}` ; les morceaux d'un mur supprimé ne comptent plus
- Story : S03.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `zones` | tableau de ListedZone | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/wall.finish_zone.list.schema.json`](commands/wall.finish_zone.list.schema.json)

### `wall.finish_zone.restore`

**write** : Remet une zone de revêtement mural (annulation).

- En bref : entrée `{doc, level_id, index?, zone, textures?}` ; remplace la zone de même identifiant ou la remet au rang donné, avec le placement de son motif s'il est fourni ; sert d'annulation ; sortie `{}`
- Story : S03.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non |  |
| `level_id` | texte | oui |  |
| `textures` | objet ou `null` | non | Placement du motif de la zone (S06.9) ; absent : inchangé. |
| `zone` | WallFinishZone | oui | Zone complète : remplace celle de même identifiant, ou est remise au rang donné. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/wall.finish_zone.restore.schema.json`](commands/wall.finish_zone.restore.schema.json)

### `wall.finish_zone.update`

**write** : Modifie les limites ou le matériau d'une zone de revêtement mural.

- En bref : entrée `{doc, zone_id, segments?, bottom?, top?, material_id?}` ; mêmes contrôles que la création ; sortie `{zone_id, area_mm2}` ; inverse : `wall.finish_zone.restore` (zone précédente)
- Story : S03.9

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `bottom` | nombre ou `null` | non |  |
| `doc` | texte | oui | Document visé. |
| `material_id` | texte ou `null` | non |  |
| `segments` | tableau de ZoneSegment ou `null` | non |  |
| `top` | nombre ou `null` | non |  |
| `zone_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui | Surface nette en mm² (ouvertures déduites selon la règle de métré). |
| `zone_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`, `wall_not_found`, `walls_not_contiguous`, `zone_not_found`, `zone_out_of_wall`.

Schéma : [`commands/wall.finish_zone.update.schema.json`](commands/wall.finish_zone.update.schema.json)

### `wall.join`

**write** : Réunit deux murs alignés bout à bout, de même type, en un seul mur portant toutes leurs baies.

- En bref : entrée `{doc, wall_ids: [a, b]}` ; réunit deux murs alignés (0,5° et 1 mm) qui se touchent bout à bout, de mêmes type, épaisseur (ou même pente, S03.7), hauteur, catégorie, alignement et contact (#696) ; deux murs typés doivent être tracés dans le même sens ; le premier est gardé, dans son sens ; les éléments du second suivent (côtés et charnières échangés s'il était tracé à l'envers) ; doublages identiques contigus fusionnés ; sortie `{wall_id}`
- Erreurs : `walls_not_aligned`, `walls_differ`, `walls_not_touching`
- Story : S03.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `wall_ids` | tableau de texte | oui | Les deux murs à réunir ; le premier est gardé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `wall_id` | texte | oui | Mur réuni (identifiant du premier). |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `wall_not_found`, `walls_differ`, `walls_not_aligned`, `walls_not_touching`.

Schéma : [`commands/wall.join.schema.json`](commands/wall.join.schema.json)

### `wall.list`

**read** : Liste les murs avec leurs paramètres et leur contour calculé, raccords compris.

- En bref : entrée `{doc, level_id?}` ; sortie `{walls: [{wall_id, level_id, start, end, thickness, height, alignment, length, walltype_id?, category?, contact?, outline, layers}]}` ; `contact` absent pour un mur sur l'air extérieur ; `category` = `partition` pour une cloison (absent pour un mur) ; `outline` = contour calculé, raccords compris (plusieurs polygones si un mur plus ancien le croise) ; `layers` = couches raccordées `{material_id?, load_bearing, outline}`, une seule pour un mur simple
- Story : S03.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `level_id` | texte ou `null` | non | Seulement les murs de ce niveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `walls` | tableau de ListedWall | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/wall.list.schema.json`](commands/wall.list.schema.json)

### `wall.offset`

**write** : Décale perpendiculairement une chaîne de murs raccordés ; les murs voisins raccordés suivent.

- En bref : entrée `{doc, wall_ids, distance}` ; les murs doivent former une seule chaîne raccordée bout à bout (ouverte ou fermée), dont le sens est celui du premier mur ; `distance` positive vers sa droite (son extérieur) ; les sommets intérieurs sont recalculés ; un mur voisin dont une extrémité est sur un sommet suit ce sommet, un mur raccordé en T est prolongé ou raccourci jusqu'au tracé décalé ; sortie `{changed}`
- Erreurs : `walls_not_chained`, `opening_out_of_wall`
- Story : S03.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `distance` | nombre | oui | Décalage en mm, perpendiculaire aux tracés : positif vers la droite du premier mur (son extérieur), négatif vers sa gauche. |
| `doc` | texte | oui | Document visé. |
| `wall_ids` | tableau de texte | oui | Murs de la chaîne, raccordés bout à bout ; le sens du premier donne celui de la chaîne. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `changed` | tableau de texte | oui | Murs modifiés : ceux de la chaîne, puis les voisins raccordés qui ont suivi. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_out_of_wall`, `wall_not_found`, `wall_too_short`, `walls_not_chained`.

Schéma : [`commands/wall.offset.schema.json`](commands/wall.offset.schema.json)

### `wall.restore`

**write** : Remet des murs supprimés avec leurs identifiants et leur rang (annulation).

- En bref : entrée `{doc, walls: [{level_id, index, wall}]}` ; remet des murs supprimés avec leur identifiant et leur rang ; sert surtout d'annulation à `wall.delete` ; sortie `{}` ; inverse : `wall.delete`
- Story : S03.1

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `walls` | tableau de RestoredWall | oui | Murs à remettre, par niveau et rang croissants. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/wall.restore.schema.json`](commands/wall.restore.schema.json)

### `wall.roof_links.restore`

**write** : Rétablit les murs attachés à une toiture (annulation).

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `levels` | tableau de LevelLinks | oui | Liens complets des niveaux, remis tels quels. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `level_not_found`.

Schéma : [`commands/wall.roof_links.restore.schema.json`](commands/wall.roof_links.restore.schema.json)

### `wall.roof_outline`

**read** : Donne le contour d'un mur dans son plan, découpé ou élevé par la toiture qu'il suit.

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `wall_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `area_mm2` | nombre | oui |  |
| `outline` | tableau de tableau de nombre | oui |  |
| `roof_id` | texte ou `null` | non | Toiture suivie ; absente : mur non attaché (contour rectangulaire de sa hauteur propre). |
| `top_mm` | nombre | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `wall_not_found`.

Schéma : [`commands/wall.roof_outline.schema.json`](commands/wall.roof_outline.schema.json)

### `wall.set_type`

**write** : Applique un type de mur (ou aucun) à des murs, avec une ligne de référence.

- En bref : entrée `{doc, wall_ids, walltype_id | null, reference?: "core_exterior" | "core_interior" | "center"}` ; le mur prend l'épaisseur du type ; `reference` place la ligne tracée sur la face extérieure, la face intérieure ou le milieu de la partie porteuse (de la première à la dernière couche porteuse), sinon l'alignement du mur s'applique à l'épaisseur totale ; `null` rend les murs simples ; sortie `{count}` ; inverse : `wall.set_type` avec `restore` (états précédents)
- Story : S03.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `reference` | `core_exterior`, `core_interior`, `center` ou `null` | non | Ligne de référence sur la partie porteuse du type ; sans elle, l'alignement du mur. |
| `restore` | tableau de WallTypeState ou `null` | non | États à remettre tels quels (annulation) ; remplace les autres champs. |
| `wall_ids` | tableau de texte | non | Murs visés. |
| `walltype_id` | texte ou `null` | non | Type à appliquer ; `null` rend les murs simples (épaisseur gardée). |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `count` | entier (min 0) | oui | Murs modifiés. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `wall_not_found`, `walltype_not_found`.

Schéma : [`commands/wall.set_type.schema.json`](commands/wall.set_type.schema.json)

### `wall.split`

**write** : Coupe un mur en deux à une distance de son départ ; baies, niches, doublages et accroches rejoignent leur morceau.

- En bref : entrée `{doc, wall_id, at}` ; coupe à `at` mm du départ ; le premier morceau garde l'identifiant, le second en reçoit un neuf ; baies, niches, accroches au-delà de la coupe passent au second morceau (distance diminuée de `at`) ; un doublage ou une zone de revêtement à cheval est coupé en deux ; l'épaisseur variable (S03.7) est partagée au point de coupe ; sortie `{wall_ids: [id, id]}` ; inverse : `wall.edit_restore`
- Erreurs : `split_out_of_range` (à moins de 1 mm d'une extrémité), `split_through_opening` (coupe dans une baie, un logement de galandage ou une niche)
- Story : S03.11

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `at` | nombre | oui | Distance du point de coupe depuis le départ du mur, en mm. |
| `doc` | texte | oui | Document visé. |
| `new_ids` | tableau de texte ou `null` | non | Identifiants imposés (rejeu) : second morceau puis doublages coupés. |
| `wall_id` | texte | oui | Mur à scinder. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `wall_ids` | tableau de texte | oui | Les deux morceaux : le premier garde l'identifiant d'origine. |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `split_out_of_range`, `split_through_opening`, `wall_not_found`.

Schéma : [`commands/wall.split.schema.json`](commands/wall.split.schema.json)

### `wall.update`

**write** : Modifie un mur (extrémités, épaisseur, hauteur, alignement) ; les raccords suivent.

- En bref : entrée `{doc, wall_id, start?, end?, thickness?, height?, alignment?, thickness_end?, batter?: {left?, right?}, shape?, contact?}` ; seules les propriétés fournies changent, les raccords suivent ; `thickness` refusée (`invalid_input`) sur un mur typé ; ouvertures et doublages gardent leur distance au départ du mur : `opening_out_of_wall` si le mur raccourci coupe une ouverture, `opening_too_high` si le mur abaissé passe sous un linteau de fenêtre, `wall_too_thin` si un galandage ne tient plus, `niche_too_deep` si une niche traverserait le mur aminci ; sortie `{wall_id}` ; inverse : `wall.update` aux valeurs précédentes
- Mur ancien (S03.7) : `thickness` est l'épaisseur au départ, `thickness_end` celle de la fin (interpolée entre les deux, mur simple seulement) ; `batter` = fruit de chaque face, retrait horizontal en tête en mm (positif vers l'intérieur du mur), montré en coupe et en 3D, surfaces de face réelles dans les métrés ; `shape` remplace toute la forme (`{}` : mur droit d'épaisseur constante) ; épaisseur nulle ou négative à une extrémité, en pied ou en tête : `invalid_thickness`. `wall.list` donne `thickness_end` et `batter` `[gauche, droite]`
- Contact (#696) : `contact` dit ce que touche le mur là où aucune pièce n'est dessinée derrière lui, jamais déduit : `open_air` (défaut), `heated_building` (mitoyen : ni perte ni exigence), `unheated_building` (contrôlé comme sur un local non chauffé) ou `ground` (enterré : R sans U, isolation neuve à l'examen). Pour une partie d'un mur, `wall.split` d'abord ; les deux moitiés gardent le contact du mur coupé
- Story : S03.1, S03.7

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `alignment` | `center`, `left`, `right` ou `null` | non |  |
| `batter` | BatterInput ou `null` | non | Fruit de chaque face en mm (retrait horizontal en tête, positif vers l'intérieur). |
| `contact` | `open_air`, `heated_building`, `unheated_building`, `ground` ou `null` | non | Ce qui touche le mur du côté sans pièce dessinée (#696) : air extérieur, bâtiment voisin chauffé (mitoyen) ou non chauffé, terre. Change le rapport et le contrôle thermiques. |
| `doc` | texte | oui | Document visé. |
| `end` | tableau de nombre ou `null` | non | Nouvelle fin `[x, y]` en mm. |
| `height` | nombre ou `null` | non | Hauteur en mm. |
| `shape` | WallShape ou `null` | non | Forme complète (remplace `thickness_end` et `batter`) ; `{}` rend le mur droit d'épaisseur constante. Sert surtout d'annulation. |
| `start` | tableau de nombre ou `null` | non | Nouveau début `[x, y]` en mm. |
| `thickness` | nombre ou `null` | non | Épaisseur en mm. |
| `thickness_end` | nombre ou `null` | non | Épaisseur à l'extrémité de fin en mm (mur ancien, S03.7) : l'épaisseur varie depuis `thickness` au départ ; mur simple seulement. |
| `wall_id` | texte | oui | Mur à modifier. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `wall_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `invalid_thickness`, `niche_too_deep`, `opening_out_of_wall`, `opening_too_high`, `wall_not_found`, `wall_too_short`, `wall_too_thin`.

Schéma : [`commands/wall.update.schema.json`](commands/wall.update.schema.json)

## Types de murs (`walltype.*`)

Un type de mur est une liste de couches de l'extérieur vers l'intérieur : `{material_id, thickness,
function, load_bearing}`, avec `function` parmi `structure`, `insulation`, `finish`, `air`.
L'extérieur est à droite du sens du tracé : un contour tracé dans le sens trigonométrique a son
extérieur dehors. Épaisseur du type = somme des couches ; les murs du type la suivent. Un projet
neuf reçoit la bibliothèque de son pays (`data/walltypes/fr.json` : parpaing 20, brique 20, pierre
50, béton 20, ossature bois, chacun avec et sans doublage ; cloisons 72/48 et 98/48), aux identifiants fixes d'un projet à
l'autre. Matériaux : `data/materials.json`. Aux raccords, chaque limite de couche rejoint celle à la
même distance de la face en regard : à composition égale, couche porteuse contre couche porteuse.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `walltype.create` | write | Crée un type de mur multicouche (couches de l'extérieur vers l'intérieur). |
| `walltype.delete` | write | Supprime un type de mur qu'aucun mur n'utilise. |
| `walltype.list` | read | Liste les types de murs du projet avec leurs couches et leur épaisseur. |
| `walltype.restore` | write | Remet un type de mur tel qu'il était (annulation). |
| `walltype.update` | write | Modifie un type de mur ; les murs de ce type suivent sa nouvelle épaisseur. |

### `walltype.create`

**write** : Crée un type de mur multicouche (couches de l'extérieur vers l'intérieur).

- En bref : entrée `{doc, name, layers, name_key?, walltype_id?, index?}` ; sortie `{walltype_id, thickness}` ; inverse : `walltype.delete`
- Erreurs : `doc_not_found`, `invalid_input` (couche d'épaisseur ≤ 0, aucune couche), `material_not_found`
- Story : S03.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `index` | entier ou `null` (min 0) | non | Rang dans la liste des types (annulation) ; par défaut à la fin. |
| `layers` | tableau de Layer | oui | Couches de l'extérieur vers l'intérieur. |
| `name` | texte | oui |  |
| `name_key` | texte ou `null` | non | Clé de traduction du nom (annulation de la suppression d'un type de la bibliothèque). |
| `walltype_id` | texte ou `null` | non | Identifiant imposé (rejeu, annulation) ; par défaut un nouveau. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `thickness` | nombre | oui | Épaisseur totale en mm. |
| `walltype_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`.

Schéma : [`commands/walltype.create.schema.json`](commands/walltype.create.schema.json)

### `walltype.delete`

**write** : Supprime un type de mur qu'aucun mur n'utilise.

- En bref : entrée `{doc, walltype_id}` ; sortie `{}` ; inverse : `walltype.create` au même rang
- Erreurs : `doc_not_found`, `walltype_not_found`, `walltype_in_use` (au moins un mur du type)
- Story : S03.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `walltype_id` | texte | oui |  |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `walltype_in_use`, `walltype_not_found`.

Schéma : [`commands/walltype.delete.schema.json`](commands/walltype.delete.schema.json)

### `walltype.list`

**read** : Liste les types de murs du projet avec leurs couches et leur épaisseur.

- En bref : entrée `{doc}` ; sortie `{types: [{walltype_id, name, name_key?, thickness, layers, walls}]}` ; `walls` = nombre de murs du type
- Story : S03.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `types` | tableau de ListedType | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`.

Schéma : [`commands/walltype.list.schema.json`](commands/walltype.list.schema.json)

### `walltype.restore`

**write** : Remet un type de mur tel qu'il était (annulation).

- En bref : entrée `{doc, walltype}` (type complet) ; remet un type tel qu'il était, clé de traduction comprise ; sert d'annulation à `walltype.update` ; inverse : `walltype.restore`
- Story : S03.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui |  |
| `walltype` | WallType | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `thickness` | nombre | oui |  |
| `walls_updated` | entier (min 0) | oui | Murs du type mis à la nouvelle épaisseur. |
| `walltype_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `walltype_not_found`.

Schéma : [`commands/walltype.restore.schema.json`](commands/walltype.restore.schema.json)

### `walltype.update`

**write** : Modifie un type de mur ; les murs de ce type suivent sa nouvelle épaisseur.

- En bref : entrée `{doc, walltype_id, name?, layers?}` ; sortie `{walltype_id, thickness, walls_updated}` ; les murs du type prennent la nouvelle épaisseur ; inverse : `walltype.restore`
- Story : S03.2

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `layers` | tableau de Layer ou `null` | non | Nouvelles couches, de l'extérieur vers l'intérieur. |
| `name` | texte ou `null` | non |  |
| `walltype_id` | texte | oui |  |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `thickness` | nombre | oui |  |
| `walls_updated` | entier (min 0) | oui | Murs du type mis à la nouvelle épaisseur. |
| `walltype_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `material_not_found`, `walltype_not_found`.

Schéma : [`commands/walltype.update.schema.json`](commands/walltype.update.schema.json)

## Pondération des surfaces (`weighting.*`)

Coefficients de pondération d'une division en lots : un par usage de pièce, un de situation par
lot (étage, orientation, vue). Valeurs indicatives fournies (`data/lots/weighting.json`) sans
caractère normatif ; le géomètre valide la répartition.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `weighting.restore` | write | Remet la pondération des surfaces (annulation). |
| `weighting.set` | write | Règle les coefficients de pondération par usage de pièce et les coefficients de situation par lot (étage, orientation, vue). Valeurs indicatives sans caractère normatif. |

### `weighting.restore`

**write** : Remet la pondération des surfaces (annulation).

- En bref : entrée `{doc, weighting}` ; remet la pondération du projet (annulation de `weighting.set`).
- Erreurs : `doc_not_found`, `invalid_coefficient` (mêmes bornes que `weighting.set`, chemin sous `/weighting`)
- Story : S05.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `weighting` | Weighting | oui | Pondération du projet à remettre. |

Sortie :

Aucun champ.

Erreurs : `command_not_found`, `doc_not_found`, `invalid_coefficient`, `invalid_input`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command weighting.restore '{"weighting":{}}'
```

Sortie de la commande :

```json
{}
```

Schéma : [`commands/weighting.restore.schema.json`](commands/weighting.restore.schema.json)

### `weighting.set`

**write** : Règle les coefficients de pondération par usage de pièce et les coefficients de situation par lot (étage, orientation, vue). Valeurs indicatives sans caractère normatif.

- En bref : entrée `{doc, room_types?: {usage: coef|null}, lots?: {lot_id: coef|null}}` ; sortie `{weighting: {room_types, lots}}` (coefficients en vigueur : chaque usage fourni ou saisi, chaque lot du projet)
- `null` remet la valeur fournie (usage) ou 1 (lot). Un usage sans valeur, ou une pièce sans usage, compte pour 1. Coefficient accepté : de 0 à 100.
- Erreurs : `doc_not_found`, `invalid_coefficient` (chemin `/room_types/<usage>` ou `/lots/<id>`), `lot_not_found`
- Annulation : `weighting.restore` avec la pondération précédente.
- Story : S05.8

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `lots` | objet ou `null` | non | Coefficient de situation par lot ; `null` : revient à 1. |
| `room_types` | objet ou `null` | non | Coefficient par usage de pièce ; `null` : revient à la valeur fournie. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `weighting` | WeightingOutput | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_coefficient`, `invalid_input`, `lot_not_found`.

Exemple :

```sh
plancraft-cli run --project maison.plancraft --command weighting.set '{"room_types":{"cellar":0.4}}'
```

Sortie de la commande :

```json
{
  "weighting": {
    "lots": {},
    "room_types": {
      "attic": 0.5,
      "cellar": 0.4,
      "garage": 0.5,
      "laundry": 0.8,
      "storage": 0.5,
      "technical_room": 0.5,
      "veranda": 0.6
    }
  }
}
```

Schéma : [`commands/weighting.set.schema.json`](commands/weighting.set.schema.json)

## Fenêtres (`window.*`)

Une fenêtre est une ouverture (voir `opening.*`) : même repérage que les portes (`offset`, tableau),
plus l'allège `sill` en mm depuis le plancher fini du niveau. Types : `single` (un vantail),
`double` (deux vantaux), `tilt_turn` (oscillo-battante), `sliding` (coulissante), `fixed` (fixe),
`french_door` (porte-fenêtre, allège forcée à 0). Linteau = allège + hauteur ; il ne doit pas
dépasser la hauteur du mur, coffre de volet extérieur compris. Volet roulant `shutter` : `{kind:
"roller", box: "inside" | "outside", box_height}` ; un coffre intérieur est pris dans la hauteur de
la baie, un coffre extérieur se pose au-dessus du linteau. `setting` place la menuiserie au nu
intérieur (`inner`, face gauche du tracé), extérieur (`outer`, face droite) ou en tableau
(`middle`, défaut). En plan : menuiserie, vantaux ouvrants vers `opens_to`, lignes d'allège, coffre
en tirets.

| Commande | Nature | Résumé |
| --- | --- | --- |
| `window.place` | write | Pose une fenêtre ou une porte-fenêtre dans un mur, avec allège, volet roulant et position de la menuiserie. |

### `window.place`

**write** : Pose une fenêtre ou une porte-fenêtre dans un mur, avec allège, volet roulant et position de la menuiserie.

- En bref : entrée `{doc, wall_id, offset, width, height, sill?, kind, shutter?, setting?, hinge_side?, opens_to?, frame?, opening_id?}` (allège par défaut 950) ; sortie `{opening_id, head_height}` ; inverse : `opening.delete`
- Erreurs : `doc_not_found`, `wall_not_found`, `opening_out_of_wall`, `opening_overlap`, `opening_too_high` (linteau, ou coffre extérieur, au-dessus du mur), `invalid_input` (type de porte, coffre intérieur plus haut que la baie, cotes ≤ 0)
- Story : S03.5

Entrée :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `doc` | texte | oui | Document visé. |
| `frame` | nombre ou `null` (min 0.0) | non | Dormant en mm de chaque côté du tableau (défaut 0). |
| `height` | nombre | oui | Hauteur de baie en mm. |
| `hinge_side` | `start`, `end` ou `null` | non | Côté des paumelles d'une fenêtre à un vantail : `start` (défaut) ou `end`. |
| `kind` | `swing`, `double_swing`, `sliding_surface`, `pocket`, `single`, `double`, `tilt_turn`, `sliding`, `fixed`, `french_door`, `free` | oui | `single`, `double`, `tilt_turn`, `sliding`, `fixed` ou `french_door`. |
| `offset` | nombre | oui | Distance en mm entre le départ du mur et le bord du tableau. |
| `opening_id` | texte ou `null` | non | Identifiant imposé (rejeu) ; par défaut un nouveau. |
| `opens_to` | `left`, `right` ou `null` | non | Face vers laquelle les vantaux s'ouvrent : `left` (défaut, l'intérieur) ou `right`. |
| `setting` | `inner`, `outer`, `middle` ou `null` | non | Menuiserie au nu intérieur (`inner`), extérieur (`outer`) ou en tableau (`middle`, défaut). |
| `shutter` | Shutter ou `null` | non | Volet roulant : `{kind: "roller", box: "inside" \| "outside", box_height}`. |
| `sill` | nombre ou `null` (min 0.0) | non | Allège en mm depuis le plancher fini (défaut 950 ; forcée à 0 pour une porte-fenêtre). |
| `wall_id` | texte | oui | Mur hôte. |
| `width` | nombre | oui | Largeur de tableau en mm. |

Sortie :

| Champ | Type | Obligatoire | Description |
| --- | --- | --- | --- |
| `head_height` | nombre | oui | Hauteur du linteau en mm : allège plus hauteur de baie. |
| `opening_id` | texte | oui |  |

Erreurs : `command_not_found`, `doc_not_found`, `invalid_input`, `opening_out_of_wall`, `opening_overlap`, `opening_too_high`, `wall_not_found`.

Schéma : [`commands/window.place.schema.json`](commands/window.place.schema.json)
