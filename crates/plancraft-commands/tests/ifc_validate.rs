//! S12.12 : contrôle d'un IFC par un fichier IDS (`ifc.validate`).

use std::path::PathBuf;
use std::sync::Arc;

use plancraft_commands::{registry, Registry, SystemEnv, Workspace};
use serde_json::{json, Value};

fn tmp(name: &str, body: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ifc_validate");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p.to_string_lossy().into_owned()
}

fn corpus(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/corpus/ifc")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

fn ids(specs: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<ids xmlns="http://standards.buildingsmart.org/IDS" xmlns:xs="http://www.w3.org/2001/XMLSchema">
  <info><title>Essai</title></info>
  <specifications>{specs}</specifications>
</ids>"#
    )
}

const FIRE_RATING: &str = r#"
<specification name="Murs coupe-feu" ifcVersion="IFC4">
  <applicability minOccurs="1" maxOccurs="unbounded">
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
  </applicability>
  <requirements>
    <property dataType="IFCLABEL">
      <propertySet><simpleValue>Pset_WallCommon</simpleValue></propertySet>
      <baseName><simpleValue>FireRating</simpleValue></baseName>
    </property>
  </requirements>
</specification>
<specification name="Murs nommés" ifcVersion="IFC4">
  <applicability minOccurs="1" maxOccurs="unbounded">
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
  </applicability>
  <requirements>
    <attribute><name><simpleValue>GlobalId</simpleValue></name></attribute>
  </requirements>
</specification>"#;

struct T {
    reg: Registry<Workspace>,
    ws: Workspace,
    doc: String,
}

impl T {
    fn new() -> T {
        let reg = registry();
        let mut ws = Workspace::new(Arc::new(SystemEnv::new()));
        let doc = reg
            .execute("project.new", json!({"name": "Contrôle IDS"}), &mut ws)
            .unwrap()
            .output["doc"]
            .as_str()
            .unwrap()
            .to_owned();
        T { reg, ws, doc }
    }

    fn walls(&mut self) {
        let l0 = self.ws.docs[&self.doc].project.levels[0].id.to_string();
        self.reg
            .execute(
                "wall.create",
                json!({"doc": self.doc, "level_id": l0, "points": [[0, 0], [6000, 0], [6000, 4000], [0, 4000]], "closed": true, "thickness": 200}),
                &mut self.ws,
            )
            .unwrap();
    }

    fn validate(&mut self, input: Value) -> Result<Value, String> {
        self.reg
            .execute("ifc.validate", input, &mut self.ws)
            .map(|r| r.output)
            .map_err(|e| e.code.to_string())
    }
}

/// REQ-01, REQ-02 : le projet exporté est contrôlé ; les murs sans `FireRating` sont non
/// conformes sur la facette `property`, et conformes sur l'attribut exigé.
#[test]
fn req01_req02_projet_controle_par_objet() {
    let mut t = T::new();
    t.walls();
    let path = tmp("fire.ids", &ids(FIRE_RATING));
    let doc = t.doc.clone();
    let r = t.validate(json!({"doc": doc, "ids_path": path})).unwrap();
    assert_eq!(r["ifc_schema"], "IFC4");
    assert_eq!(r["passed"], false);
    let specs = r["specifications"].as_array().unwrap();
    assert_eq!(specs.len(), 2);
    let fire = &specs[0];
    assert_eq!(fire["passed"], false);
    assert_eq!(fire["applicable"], 4);
    let failed = fire["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 4);
    for f in failed {
        assert_eq!(f["facet"], "property");
        assert_eq!(f["entity"], "IFCWALL");
        assert_eq!(f["guid"].as_str().unwrap().len(), 22);
        assert!(f["expected"].as_str().unwrap().contains("FireRating"));
        assert_eq!(f["found"], "absent");
    }
    let named = &specs[1];
    assert_eq!(named["passed"], true);
    assert_eq!(named["conforming"].as_array().unwrap().len(), 4);
}

/// Une spécification exigée sans objet concerné échoue.
#[test]
fn req01_specification_exigee_sans_objet() {
    let mut t = T::new();
    let path = tmp("fire-vide.ids", &ids(FIRE_RATING));
    let doc = t.doc.clone();
    let r = t.validate(json!({"doc": doc, "ids_path": path})).unwrap();
    assert_eq!(r["specifications"][0]["passed"], false);
    assert_eq!(
        r["specifications"][0]["failed"][0]["facet"],
        "applicability"
    );
}

/// REQ-03 : les six facettes sont lues et évaluées sur un IFC écrit à la main.
#[test]
fn req03_six_facettes() {
    let ifc = r#"ISO-10303-21;
HEADER;
FILE_DESCRIPTION((''),'2;1');
FILE_NAME('','',(''),(''),'','','');
FILE_SCHEMA(('IFC4'));
ENDSEC;
DATA;
#1=IFCPROJECT('0YvctVUKr0kugbFTf53O9L',$,'P',$,$,$,$,$,#2);
#2=IFCUNITASSIGNMENT((#3));
#3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#4=IFCBUILDINGSTOREY('2FCZDorxHDT8NI01kdXi8P',$,'RDC',$,$,$,$,$,.ELEMENT.,0.);
#5=IFCWALL('3cUkl32yn9qRSPvBJVyWYp',$,'Mur',$,$,$,$,$,.SOLIDWALL.);
#6=IFCRELCONTAINEDINSPATIALSTRUCTURE('1a4sJb1g1Bmv2Pb2cZdJ5h',$,$,$,(#5),#4);
#7=IFCPROPERTYSET('0FL6HfC2D9n8xnsr2WEr8u',$,'Pset_WallCommon',$,(#8));
#8=IFCPROPERTYSINGLEVALUE('Width',$,IFCLENGTHMEASURE(200.),$);
#9=IFCRELDEFINESBYPROPERTIES('3Hd3d8cOH6FhQ8q3Zw1YbV',$,$,$,(#5),#7);
#10=IFCMATERIAL('Béton',$,'Concrete');
#11=IFCRELASSOCIATESMATERIAL('2ICvSa5RzF2eqWQ6cq9Nbs',$,$,$,(#5),#10);
#12=IFCCLASSIFICATION($,$,$,'Uniclass',$,$,$);
#13=IFCCLASSIFICATIONREFERENCE($,'EF_25_10',$,#12,$,$);
#14=IFCRELASSOCIATESCLASSIFICATION('1QdbM5mMf7SBu2DZWPGTH8',$,$,$,(#5),#13);
ENDSEC;
END-ISO-10303-21;
"#;
    let spec = r#"
<specification name="Six facettes" ifcVersion="IFC4">
  <applicability minOccurs="1" maxOccurs="unbounded">
    <entity><name><simpleValue>IFCWALL</simpleValue></name>
      <predefinedType><simpleValue>SOLIDWALL</simpleValue></predefinedType></entity>
  </applicability>
  <requirements>
    <attribute><name><simpleValue>Name</simpleValue></name><value><simpleValue>Mur</simpleValue></value></attribute>
    <classification><value><simpleValue>EF_25_10</simpleValue></value><system><simpleValue>Uniclass</simpleValue></system></classification>
    <property dataType="IFCLENGTHMEASURE">
      <propertySet><simpleValue>Pset_WallCommon</simpleValue></propertySet>
      <baseName><simpleValue>Width</simpleValue></baseName>
      <value><xs:restriction base="xs:double"><xs:minInclusive value="0.15"/><xs:maxInclusive value="0.25"/></xs:restriction></value>
    </property>
    <material><value><simpleValue>Concrete</simpleValue></value></material>
    <partOf relation="IFCRELCONTAINEDINSPATIALSTRUCTURE"><entity><name><simpleValue>IFCBUILDINGSTOREY</simpleValue></name></entity></partOf>
  </requirements>
</specification>
<specification name="Matériau interdit" ifcVersion="IFC4">
  <applicability minOccurs="1" maxOccurs="unbounded">
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
  </applicability>
  <requirements>
    <material cardinality="prohibited"><value><simpleValue>Béton</simpleValue></value></material>
  </requirements>
</specification>"#;
    let mut t = T::new();
    let ifc_path = tmp("six.ifc", ifc);
    let ids_path = tmp("six.ids", &ids(spec));
    let r = t
        .validate(json!({"ifc_path": ifc_path, "ids_path": ids_path}))
        .unwrap();
    let specs = r["specifications"].as_array().unwrap();
    assert_eq!(specs[0]["passed"], true, "{:#}", specs[0]);
    assert_eq!(specs[0]["conforming"], json!(["3cUkl32yn9qRSPvBJVyWYp"]));
    assert_eq!(specs[1]["passed"], false);
    assert_eq!(specs[1]["failed"][0]["facet"], "material");
    assert_eq!(specs[1]["failed"][0]["expected"], "not Béton");
}

/// REQ-04 : un fichier IFC externe est contrôlé à la place du projet.
#[test]
fn req04_fichier_ifc_externe() {
    let spec = r#"
<specification name="Murs présents" ifcVersion="IFC4">
  <applicability minOccurs="1" maxOccurs="unbounded">
    <entity><name><simpleValue>IFCWALL</simpleValue></name></entity>
  </applicability>
  <requirements>
    <partOf><entity><name><simpleValue>IFCBUILDINGSTOREY</simpleValue></name></entity></partOf>
  </requirements>
</specification>"#;
    let mut t = T::new();
    let ids_path = tmp("externe.ids", &ids(spec));
    let r = t
        .validate(json!({"ifc_path": corpus("plancraft-maison-r1-cave.ifc"), "ids_path": ids_path}))
        .unwrap();
    let s = &r["specifications"][0];
    assert!(s["applicable"].as_u64().unwrap() > 0);
    assert_eq!(s["passed"], true, "{s:#}");
}

/// REQ-05 : un IDS hors schéma est refusé avec `invalid_ids`.
#[test]
fn req05_ids_invalide() {
    let mut t = T::new();
    let doc = t.doc.clone();
    for (name, body) in [
        ("pas-xml.ids", "pas du XML <".to_string()),
        ("sans-info.ids", "<ids><specifications/></ids>".to_string()),
        (
            "facette-inconnue.ids",
            ids(
                r#"<specification name="x" ifcVersion="IFC4"><applicability><colour/></applicability></specification>"#,
            ),
        ),
        (
            "version-inconnue.ids",
            ids(
                r#"<specification name="x" ifcVersion="IFC5"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability></specification>"#,
            ),
        ),
        (
            "entite-inconnue.ids",
            ids(
                r#"<specification name="x" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWAL</simpleValue></name></entity></applicability></specification>"#,
            ),
        ),
    ] {
        let path = tmp(name, &body);
        assert_eq!(
            t.validate(json!({"doc": doc, "ids_path": path})),
            Err("invalid_ids".into()),
            "{name}"
        );
    }
}

/// Le contrôle ne change pas le projet, et `doc` et `ifc_path` s'excluent.
#[test]
fn lecture_seule_et_entree_exclusive() {
    let mut t = T::new();
    t.walls();
    let before = serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap();
    let path = tmp("fire2.ids", &ids(FIRE_RATING));
    let doc = t.doc.clone();
    t.validate(json!({"doc": doc, "ids_path": path})).unwrap();
    assert_eq!(
        serde_json::to_value(&t.ws.docs[&t.doc].project).unwrap(),
        before
    );
    assert_eq!(
        t.validate(json!({"doc": doc, "ifc_path": corpus("plancraft-maison-r1-cave.ifc"), "ids_path": path})),
        Err("invalid_input".into())
    );
    assert_eq!(
        t.validate(json!({"ids_path": path})),
        Err("invalid_input".into())
    );
}
