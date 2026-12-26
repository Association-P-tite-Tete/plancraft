"""Contrôle des textes traduisibles (S22.1/REQ-06, REQ-07).

- REQ-06 : une chaîne affichable écrite en dur dans le code Rust (hors tests) fait échouer le
  contrôle, avec le fichier et la ligne. Une chaîne « affichable » est un littéral qui contient
  une lettre accentuée ou deux mots séparés par une espace. Ne sont pas visés : les tests, les
  messages de panique et d'assertion, les journaux, la documentation, le balisage (XML, SVG) et
  les exceptions commentées de `i18n_exceptions.txt`. Les chaînes déjà présentes à l'arrivée de
  S22.1 sont listées dans `i18n_baseline.txt` (dette à reprendre dans les catalogues) : elles ne
  bloquent pas, toute nouvelle chaîne bloque.
- REQ-07 : une clé du catalogue source (français) qui n'est plus utilisée par le code est signalée
  en avertissement (annotation GitHub), sans échec.

Lancer : python3 scripts/checks/i18n_lint.py [--update-baseline]
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
HERE = pathlib.Path(__file__).resolve().parent
SOURCE_LANG = "fr"

STRING = re.compile(r'"((?:[^"\\\n]|\\.)*)"')
WORDS = re.compile(r"[A-Za-zÀ-ÿ]{2,} [A-Za-zÀ-ÿ]{2,}")
ACCENT = re.compile(r"[À-ÖØ-öø-ÿŒœ]")
# Lignes dont les chaînes ne sont pas montrées à l'utilisateur final : paniques et assertions
# (bogues), journaux (développeurs), documentation et schémas (générés à part), erreurs internes.
NOT_DISPLAYED = re.compile(
    r"panic!|\.expect\(|assert|unreachable!|todo!|unimplemented!|log::|tracing::|"
    r"#\[doc|#\[schemars|#\[serde|description\s*="
)
# Appels d'affichage : tout littéral qui contient une lettre y est un texte montré.
DISPLAY_CALL = re.compile(
    r"\b(?:label|title|text|tooltip|heading|button|caption|placeholder|hint)\s*\(\s*"
    r'"((?:[^"\\\n]|\\.)*)"'
)
# Balisage (XML, SVG, HTML) : texte technique, jamais traduit.
MARKUP = re.compile(r"<[A-Za-z/?!]")


def strip_comment(line):
    """La ligne sans son commentaire `//` final (hors des chaînes)."""
    out, quoted, i = [], False, 0
    while i < len(line):
        c = line[i]
        if quoted and c == "\\":
            out.append(line[i : i + 2])
            i += 2
            continue
        if c == '"':
            quoted = not quoted
        if not quoted and line.startswith("//", i):
            break
        out.append(c)
        i += 1
    return "".join(out)


def displayable(text):
    return bool(ACCENT.search(text) or WORDS.search(text)) and not MARKUP.search(text)


def source_files(root):
    """Fichiers Rust de production : `crates/*/src`, sans `build.rs` ni dossiers de tests."""
    for f in sorted((root / "crates").glob("*/src/**/*.rs")):
        yield f


def hardcoded(root):
    """Chaînes affichables en dur : liste de (chemin relatif, ligne, texte)."""
    found = []
    for f in source_files(root):
        rel = f.relative_to(root).as_posix()
        for n, line in enumerate(f.read_text(encoding="utf-8").split("\n"), 1):
            stripped = line.strip()
            if stripped.startswith("#[cfg(test)]"):
                break  # module de tests en fin de fichier
            if stripped.startswith("//") or NOT_DISPLAYED.search(line):
                continue
            code = strip_comment(line)
            shown = {m.group(1) for m in DISPLAY_CALL.finditer(code) if re.search(r"[A-Za-zÀ-ÿ]", m.group(1))}
            for m in STRING.finditer(code):
                if m.group(1) in shown or displayable(m.group(1)):
                    found.append((rel, n, m.group(1)))
    return found


def read_list(path):
    """Lignes `chemin` ou `chemin | texte` d'un fichier, sans commentaires ni lignes vides."""
    entries = set()
    if not path.exists():
        return entries
    for line in path.read_text(encoding="utf-8").split("\n"):
        line = line.rstrip()
        if not line or line.startswith("#"):
            continue
        if " | " in line:
            p, t = line.split(" | ", 1)
            entries.add((p.strip(), t))
        else:
            entries.add((line.strip(), None))
    return entries


def allowed(entry, lists):
    path, _, text = entry
    return any((path, None) in l or (path, text) in l for l in lists)


def catalog_keys(root, lang=SOURCE_LANG):
    """Clés du catalogue d'une langue : {clé: (fichier, ligne)}."""
    keys = {}
    for f in sorted((root / "crates/plancraft-i18n/locales" / lang).glob("*.ftl")):
        for n, line in enumerate(f.read_text(encoding="utf-8").split("\n"), 1):
            m = re.match(r"^([a-z][a-z0-9_-]*)\s*=", line)
            if m:
                keys[m.group(1)] = (f.relative_to(root).as_posix(), n)
    return keys


# Gabarit JavaScript `tool-${nom}` : le préfixe devient `tool-{` comme un `format!` Rust.
TEMPLATE = re.compile(r"`((?:[^`\\\n]|\\.)*)`")


def code_corpus(root):
    """Littéraux de tout le code Rust (sources et tests), des données JSON, des panneaux de
    l'application de bureau et de l'application navigateur (Svelte, JavaScript)."""
    literals = set()
    files = list((root / "crates").glob("*/**/*.rs")) + list((root / "data").glob("**/*.json"))
    files += list((root / "apps").glob("*/src/**/*.rs"))
    ui = []
    for ext in ("svelte", "js"):
        ui += [f for f in (root / "apps").glob(f"*/ui/src/**/*.{ext}") if "node_modules" not in f.parts]
        # Application navigateur (S14.2) : apps/web/src.
        ui += [f for f in (root / "apps").glob(f"web/src/**/*.{ext}") if "node_modules" not in f.parts]
        # Panneaux communs aux deux applications (S24.2) : apps/shared/ui.
        ui += [f for f in (root / "apps").glob(f"shared/ui/**/*.{ext}") if "node_modules" not in f.parts]
    for f in files + ui:
        if "plancraft-i18n/locales" in f.as_posix():
            continue
        text = f.read_text(encoding="utf-8", errors="replace")
        for m in STRING.finditer(text):
            literals.add(m.group(1))
        if f in ui:
            for m in TEMPLATE.finditer(text):
                literals.add(m.group(1).replace("${", "{"))
    return literals


def orphans(root):
    """Clés du catalogue source qu'aucun code n'utilise : liste de (clé, fichier, ligne)."""
    literals = code_corpus(root)
    # Préfixes de clés construites à l'exécution : "material-", "takeoff-category-{}" ou un
    # préfixe de deux segments passé à une fonction ("opening-kind").
    prefixes = set()
    for lit in literals:
        m = re.match(r"^([a-z][a-z0-9_]*(?:-[a-z0-9_]+)*-)(\{|$)", lit)
        if m:
            prefixes.add(m.group(1))
        elif re.match(r"^[a-z][a-z0-9_]*(-[a-z0-9_]+)+$", lit):
            prefixes.add(lit + "-")
    out = []
    for key, (f, n) in sorted(catalog_keys(root).items()):
        if key in literals or any(key.startswith(p) for p in prefixes):
            continue
        # Clés dérivées d'un code : error-<code>, warning-<code> (tirets pour les soulignés).
        head, _, rest = key.partition("-")
        if head in ("error", "warning") and rest and (
            rest.replace("-", "_") in literals or rest in literals
        ):
            continue
        out.append((key, f, n))
    return out


def main(argv):
    root = ROOT
    exceptions = read_list(HERE / "i18n_exceptions.txt")
    baseline_path = HERE / "i18n_baseline.txt"
    found = [e for e in hardcoded(root) if not allowed(e, [exceptions])]
    if "--update-baseline" in argv:
        lines = sorted({f"{p} | {t}" for p, _, t in found})
        header = (
            "# Chaînes affichables écrites en dur avant S22.1 : dette à reprendre dans les\n"
            "# catalogues (crates/plancraft-i18n/locales). Format : chemin | texte. Ne pas allonger :\n"
            "# toute nouvelle chaîne va dans un catalogue. Régénérer après une reprise :\n"
            "# python3 scripts/checks/i18n_lint.py --update-baseline\n"
        )
        baseline_path.write_text(header + "\n".join(lines) + "\n", encoding="utf-8")
        print(f"{len(lines)} chaînes dans {baseline_path.relative_to(root)}")
        return 0
    baseline = read_list(baseline_path)
    new = [e for e in found if not allowed(e, [baseline])]
    for key, f, n in orphans(root):
        print(f"::warning file={f},line={n}::clé orpheline « {key} » : plus utilisée par le code")
    for p, n, t in new:
        print(f"::error file={p},line={n}::chaîne affichée écrite en dur « {t} » : la mettre dans "
              f"un catalogue (crates/plancraft-i18n/locales) et passer par i18n::translate")
        print(f"{p}:{n}: chaîne en dur « {t} »")
    debt = len(found) - len(new)
    print(f"i18n : {len(new)} nouvelle(s) chaîne(s) en dur, {debt} dans la dette connue")
    return 1 if new else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
