// Validation glTF des allers-retours et du corpus (S12.9/REQ-06) par le validateur officiel de
// Khronos (paquet npm gltf-validator, Apache-2.0), outil de CI jamais lié au produit. Valide
// chaque .glb exporté dans le dossier donné et chaque .glb ou .gltf du corpus (tampons voisins
// lus par le validateur). Échec si un fichier a une erreur.
//
// Usage : node scripts/ci/interop_gltf.cjs target/tmp/interop tests/corpus/gltf
"use strict";

const fs = require("fs");
const path = require("path");
const validator = require("gltf-validator");

async function main() {
  const dirs = process.argv.slice(2);
  const files = dirs.flatMap((d) =>
    fs.readdirSync(d).filter((f) => /\.(glb|gltf)$/i.test(f)).sort().map((f) => path.join(d, f)),
  );
  if (files.length === 0) {
    console.error("aucun fichier glTF dans " + dirs.join(", "));
    process.exit(1);
  }
  let failed = 0;
  console.log("### glTF validés par le validateur Khronos\n");
  console.log("| Fichier | Version | Triangles | Erreurs | Avertissements |");
  console.log("| --- | --- | --- | --- | --- |");
  const notes = [];
  for (const file of files) {
    const bytes = new Uint8Array(fs.readFileSync(file));
    const report = await validator.validateBytes(bytes, {
      uri: path.basename(file),
      maxIssues: 100,
      externalResourceFunction: (uri) =>
        new Promise((resolve, reject) => {
          fs.readFile(path.join(path.dirname(file), decodeURIComponent(uri)), (err, data) =>
            err ? reject(err.toString()) : resolve(new Uint8Array(data)),
          );
        }),
    });
    const info = report.info || {};
    const issues = report.issues;
    console.log(`| ${file} | ${info.version} | ${info.totalTriangleCount} | ${issues.numErrors} | ${issues.numWarnings} |`);
    for (const m of issues.messages.filter((m) => m.severity === 0)) {
      notes.push(`- ${file} : ${m.code} ${m.pointer || ""} : ${m.message}`);
    }
    if (issues.numErrors > 0) failed += 1;
  }
  if (notes.length) console.log("\n" + notes.join("\n"));
  process.exit(failed ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
