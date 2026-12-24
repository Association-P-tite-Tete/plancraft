// Identité du site pour les moteurs et les agents IA (JSON-LD, schema.org).
// Uniquement des faits déjà publics : mentions légales, dépôt, profils liés par www.ptitetete.org.
export const SITE = "https://plancraft.ptitetete.org";
export const REPO = "https://github.com/Association-P-tite-Tete/plancraft";
export const EMAIL = "asso@ptitetete.org";

const ORG = `${SITE}/#association`;
const WEB = `${SITE}/#site`;
const APP = `${SITE}/#logiciel`;

const TEXTES = {
  fr: {
    accueil: "Accueil",
    app: "Logiciel libre et gratuit pour dessiner et rénover sa maison en 2D et en 3D, avec un assistant IA qui dessine et vérifie les règles. En développement, pas encore téléchargeable.",
    contact: "Informations générales",
  },
  en: {
    accueil: "Home",
    app: "Free and open-source software to design and renovate homes in 2D and 3D, with an AI assistant that draws and checks the rules. In development, not available for download yet.",
    contact: "General enquiries",
  },
};

const organisation = (lang) => ({
  "@type": "Organization",
  "@id": ORG,
  name: "P'tite Tête",
  legalName: "Association P'tite Tête",
  url: "https://www.ptitetete.org",
  logo: "https://www.ptitetete.org/cdn/shop/files/Logo_2025_simplification_Couleur.svg",
  email: EMAIL,
  address: {
    "@type": "PostalAddress",
    streetAddress: "5 Grande Rue",
    postalCode: "21220",
    addressLocality: "Urcy",
    addressCountry: "FR",
  },
  contactPoint: {
    "@type": "ContactPoint",
    contactType: TEXTES[lang].contact,
    email: EMAIL,
    url: `${SITE}${lang === "fr" ? "/contact/" : "/en/contact/"}`,
  },
  identifier: [
    { "@type": "PropertyValue", propertyID: "RNA", value: "W212013679" },
    { "@type": "PropertyValue", propertyID: "SIRET", value: "90000766700018" },
  ],
  sameAs: [
    "https://www.facebook.com/assoptitetete",
    "https://www.instagram.com/asso.ptitetete/",
    "https://www.youtube.com/@asso.ptitetete",
    "https://www.helloasso.com/associations/p-tite-tete",
    "https://github.com/Association-P-tite-Tete",
  ],
});

const site = {
  "@type": "WebSite",
  "@id": WEB,
  name: "PlanCraft",
  url: `${SITE}/`,
  inLanguage: ["fr", "en"],
  publisher: { "@id": ORG },
  about: { "@id": APP },
};

const LICENCES = ["https://spdx.org/licenses/MIT.html", "https://spdx.org/licenses/Apache-2.0.html"];

const logiciel = (lang) => [
  {
    "@type": "SoftwareApplication",
    "@id": APP,
    name: "PlanCraft",
    url: `${SITE}/`,
    description: TEXTES[lang].app,
    applicationCategory: "DesignApplication",
    operatingSystem: "Windows, macOS, Linux",
    isAccessibleForFree: true,
    creativeWorkStatus: lang === "fr" ? "En développement" : "In development",
    license: LICENCES,
    publisher: { "@id": ORG },
  },
  {
    "@type": "SoftwareSourceCode",
    "@id": `${SITE}/#code`,
    name: "PlanCraft",
    codeRepository: REPO,
    programmingLanguage: "Rust",
    license: LICENCES,
    author: { "@id": ORG },
    targetProduct: { "@id": APP },
  },
];

/**
 * Graphe JSON-LD d'une page.
 * @param {{ path: string, title: string, description?: string, lang?: "fr" | "en", type?: string,
 *   parent?: { path: string, title: string }, faq?: readonly { q: string, r: string }[] }} page
 */
export function graphe({ path, title, description, lang = "fr", type = "WebPage", parent, faq }) {
  const url = new URL(path, SITE).href;
  const racine = lang === "fr" ? "/" : "/en/";
  const graph = [
    organisation(lang),
    site,
    ...logiciel(lang),
    {
      // Une page de guide est un article technique ; les autres gardent leur type de page.
      "@type": type,
      "@id": `${url}#page`,
      url,
      [type === "TechArticle" ? "headline" : "name"]: title,
      ...(description && { description }),
      inLanguage: lang,
      isPartOf: { "@id": WEB },
      about: { "@id": type === "AboutPage" || type === "ContactPage" ? ORG : APP },
      publisher: { "@id": ORG },
    },
  ];
  if (path !== racine) {
    const etapes = [{ path: racine, title: TEXTES[lang].accueil }, ...(parent ? [parent] : []), { path, title }];
    graph.push({
      "@type": "BreadcrumbList",
      "@id": `${url}#fil`,
      itemListElement: etapes.map((e, i) => ({
        "@type": "ListItem",
        position: i + 1,
        name: e.title,
        item: new URL(e.path, SITE).href,
      })),
    });
  }
  if (faq) {
    graph.push({
      "@type": "FAQPage",
      "@id": `${url}#faq`,
      isPartOf: { "@id": WEB },
      mainEntity: faq.map((f) => ({
        "@type": "Question",
        name: f.q,
        acceptedAnswer: { "@type": "Answer", text: f.r },
      })),
    });
  }
  return { "@context": "https://schema.org", "@graph": graph };
}

/** JSON sûr dans une balise `<script>`. */
export const jsonLd = (data) => JSON.stringify(data).replace(/</g, "\\u003c");
