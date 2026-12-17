// Contrôle de l'export glTF du projet de référence (S12.5/REQ-01) par le validateur glTF
// officiel de Khronos (paquet npm gltf-validator, Apache-2.0), outil de CI jamais lié au
// produit. Échec si le validateur signale une erreur ; résumé en Markdown sur la sortie.
//
// Usage : node scripts/ci/check_gltf.cjs target/tmp/plancraft-reference.glb
"use strict";

const fs = require("fs");
const validator = require("gltf-validator");

async function main() {
  const path = process.argv[2];
  if (!path) {
    console.error("usage : node check_gltf.cjs <fichier.glb>");
    process.exit(2);
  }
  const bytes = new Uint8Array(fs.readFileSync(path));
  const report = await validator.validateBytes(bytes, { maxIssues: 200 });
  const issues = report.issues;
  const info = report.info || {};
  console.log("### Validation glTF (Khronos glTF-Validator " + report.validatorVersion + ")");
  console.log("");
  console.log("| Mesure | Valeur |");
  console.log("| --- | --- |");
  console.log("| Fichier | " + path + " (" + bytes.length + " octets) |");
  console.log("| Version | " + info.version + " |");
  console.log("| Générateur | " + info.generator + " |");
  console.log("| Matériaux | " + info.materialCount + " |");
  console.log("| Triangles | " + info.totalTriangleCount + " |");
  console.log("| Textures | " + (info.resources || []).filter((r) => r.pointer.startsWith("/images")).length + " |");
  console.log("| Erreurs | " + issues.numErrors + " |");
  console.log("| Avertissements | " + issues.numWarnings + " |");
  console.log("| Infos | " + issues.numInfos + " |");
  for (const m of issues.messages) {
    if (m.severity <= 1) {
      console.log("- " + ["erreur", "avertissement"][m.severity] + " " + m.code + " " + (m.pointer || "") + " : " + m.message);
    }
  }
  const textures = (info.resources || []).filter((r) => r.pointer.startsWith("/images")).length;
  if (issues.numErrors > 0 || info.version !== "2.0" || textures < 1 || !(info.totalTriangleCount > 0)) {
    console.error("Export glTF non conforme");
    process.exit(1);
  }
}

main().catch((e) => {
  console.error("Validation impossible : " + e);
  process.exit(1);
});
