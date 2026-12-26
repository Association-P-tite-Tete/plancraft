#!/usr/bin/env python3
"""Contrôle indépendant des fichiers BCF 3.0 (S12.11).

Usage :
  check_bcf.py FICHIER.bcf…
      Valide chaque XML de l'archive contre les schémas XSD publics BCF 3.0 (buildingSMART,
      BCF-XML), puis relit l'archive avec une bibliothèque BCF libre tierce (bcf-client, LGPL) :
      sujets, commentaires et GlobalId des points de vue doivent être lus.
  check_bcf.py --make-orthogonal SORTIE.bcf
      Variante du corpus (caméra orthogonale, étiquettes, deux commentaires).
  check_bcf.py --make-fixture SORTIE.bcf GLOBALID
      Écrit, avec la même bibliothèque tierce, le fichier d'essai importé par
      crates/plancraft-commands/tests/bcf.rs (tests/corpus/bcf/) : un sujet sur l'objet GLOBALID (caméra, commentaire,
      capture), un sujet sur un objet absent du projet.

Outils de CI installés par pip (xmlschema, bcf-client), jamais liés au produit.
"""

import io
import struct
import sys
import tempfile
import time
import urllib.error
import urllib.request
import zipfile
import zlib
from pathlib import Path

XSD_BASE = "https://raw.githubusercontent.com/buildingSMART/BCF-XML/release_3_0/Schemas/"
XSDS = ["markup.xsd", "visinfo.xsd", "version.xsd", "extensions.xsd", "project.xsd",
        "documents.xsd", "shared-types.xsd"]
UNKNOWN = "2O2Fr$t4X7Zf8NOew3FLOH"


def download(url, target, attempts=5):
    """Télécharge un schéma ; une panne passagère du serveur (5xx, réseau) est réessayée."""
    for n in range(attempts):
        try:
            urllib.request.urlretrieve(url, target)
            return
        except urllib.error.URLError as e:
            if n == attempts - 1 or (isinstance(e, urllib.error.HTTPError) and e.code < 500):
                raise
            time.sleep(5 * 2**n)


def schema_for(name: str) -> str | None:
    if name == "bcf.version":
        return "version.xsd"
    if name == "extensions.xml":
        return "extensions.xsd"
    if name == "project.bcfp":
        return "project.xsd"
    if name == "documents.xml":
        return "documents.xsd"
    if name.endswith("/markup.bcf"):
        return "markup.xsd"
    if name.endswith(".bcfv"):
        return "visinfo.xsd"
    return None


def check(path: Path) -> None:
    import xmlschema

    tmp = Path(tempfile.mkdtemp())
    for x in XSDS:
        download(XSD_BASE + x, tmp / x)
    schemas = {x: xmlschema.XMLSchema(str(tmp / x)) for x in XSDS if x != "shared-types.xsd"}
    errors = 0
    with zipfile.ZipFile(path) as z:
        for name in z.namelist():
            xsd = schema_for(name)
            if xsd is None:
                continue
            data = z.read(name)
            for e in schemas[xsd].iter_errors(io.BytesIO(data)):
                print(f"{name} : {e.reason} ({e.path})")
                errors += 1
    if errors:
        sys.exit(f"{errors} erreur(s) de schéma BCF 3.0")
    print("schémas BCF 3.0 : conforme")

    from bcf.v3.bcfxml import BcfXml

    with BcfXml.load(path) as bcf:
        topics = bcf.topics
        if not topics:
            sys.exit("aucun sujet relu par la bibliothèque tierce")
        guids = 0
        for t in topics.values():
            assert t.topic.title, "sujet sans titre"
            for vp in t.viewpoints.values():
                guids += len(vp.get_selected_guids() or [])
        print(f"bibliothèque tierce : {len(topics)} sujet(s), {guids} GlobalId sélectionné(s)")
        if guids == 0:
            sys.exit("aucun GlobalId relu")


def png_1x1() -> bytes:
    def chunk(kind: bytes, data: bytes) -> bytes:
        c = kind + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c))

    ihdr = struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
            + chunk(b"IDAT", zlib.compress(b"\x00\xc0\x40\x30")) + chunk(b"IEND", b""))


def make_fixture(out: Path, guid: str) -> None:
    from bcf.v3 import model as mdl
    from bcf.v3.bcfxml import BcfXml
    from bcf.v3.visinfo import VisualizationInfoHandler, build_camera_from_vectors, build_components
    from xsdata.models.datatype import XmlDateTime

    bcf = BcfXml.create_new("Essai tiers")
    bcf.extensions = mdl.Extensions(
        topic_types=mdl.ExtensionsTopicTypes(topic_type=["Issue"]),
        topic_statuses=mdl.ExtensionsTopicStatuses(topic_status=["Open"]),
    )
    t = bcf.add_topic("Fissure sur le mur", "Fissure en pied de mur", "bureau-etudes", "Issue", "Open")
    vi = mdl.VisualizationInfo(
        guid="5b1a0e38-9a5f-4c1e-9a43-7f0f2f9c0b11",
        components=build_components(guid),
        perspective_camera=build_camera_from_vectors([10.0, -5.0, 3.0], [-0.8, 0.6, 0.0],
                                                     [0.0, 0.0, 1.0]),
    )
    vp = t.add_visinfo_handler(VisualizationInfoHandler(vi, snapshot=png_1x1()),
                               snapshot_filename="snapshot.png")
    t.comments = [mdl.Comment(
        guid="7d4c5e2a-1b3f-4a6d-8e9f-0a1b2c3d4e5f",
        date=XmlDateTime.from_string("2026-12-19T10:00:00Z"),
        author="bureau-etudes",
        comment="Reprendre l'enduit",
        viewpoint=mdl.CommentViewpoint(guid=vp.guid),
    )]
    t2 = bcf.add_topic("Objet hors projet", "Objet du modèle d'un autre lot", "bureau-etudes",
                       "Issue", "Open")
    t2.add_viewpoint_from_point_and_guids([1.0, 2.0, 0.0], UNKNOWN)
    bcf.save(out)
    print(f"écrit : {out}")


def make_orthogonal(out: Path) -> None:
    """Variante du corpus : caméra orthogonale, étiquettes, priorité, deux commentaires."""
    from bcf.v3 import model as mdl
    from bcf.v3.bcfxml import BcfXml
    from bcf.v3.visinfo import VisualizationInfoHandler, build_components
    from xsdata.models.datatype import XmlDateTime

    bcf = BcfXml.create_new("Essai tiers orthogonal")
    t = bcf.add_topic("Cote de la baie", "Vue de dessus", "geometre", "Request", "Closed")
    t.topic.priority = "High"
    t.topic.labels = mdl.TopicLabels(label=["Architecture", "Menuiseries"])
    cam = mdl.OrthogonalCamera(
        camera_view_point=mdl.Point(x=2.5, y=2.0, z=20.0),
        camera_direction=mdl.Direction(x=0.0, y=0.0, z=-1.0),
        camera_up_vector=mdl.Direction(x=0.0, y=1.0, z=0.0),
        view_to_world_scale=12.0,
        aspect_ratio=1.5,
    )
    vi = mdl.VisualizationInfo(guid="0c6f1f7e-3d2a-4b5c-8d9e-1f2a3b4c5d6e",
                               components=build_components(UNKNOWN), orthogonal_camera=cam)
    vp = t.add_visinfo_handler(VisualizationInfoHandler(vi))
    t.comments = [
        mdl.Comment(guid="1a2b3c4d-5e6f-4a1b-8c2d-3e4f5a6b7c8d",
                    date=XmlDateTime.from_string("2026-12-18T09:00:00Z"), author="geometre",
                    comment="Largeur relevée : 1,20 m", viewpoint=mdl.CommentViewpoint(guid=vp.guid)),
        mdl.Comment(guid="2b3c4d5e-6f7a-4b2c-9d3e-4f5a6b7c8d9e",
                    date=XmlDateTime.from_string("2026-12-18T11:30:00Z"), author="architecte",
                    comment="Corrigé"),
    ]
    bcf.save(out)
    print(f"écrit : {out}")


def main() -> None:
    if len(sys.argv) == 4 and sys.argv[1] == "--make-fixture":
        make_fixture(Path(sys.argv[2]), sys.argv[3])
    elif len(sys.argv) == 3 and sys.argv[1] == "--make-orthogonal":
        make_orthogonal(Path(sys.argv[2]))
    elif len(sys.argv) >= 2 and not sys.argv[1].startswith("--"):
        for f in sys.argv[1:]:
            print(f"== {f}")
            check(Path(f))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
