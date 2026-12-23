// Libellés communs du site. Ajouter une langue : une entrée ici et un dossier src/pages/<code>/.
export const ui = {
  fr: {
    skip: "Aller au contenu",
    nav: [
      { href: "/fonctionnalites/", label: "Fonctionnalités" },
      { href: "/apercu/", label: "Aperçu" },
      { href: "/feuille-de-route/", label: "Feuille de route" },
      { href: "/contribuer/", label: "Contribuer" },
    ],
    support: "Soutenir",
    supportHref: "/soutenir/",
    other: { code: "en", label: "EN", href: "/en/", name: "English" },
    footer: "PlanCraft, logiciel libre porté par l'association P'tite Tête (loi 1901).",
    footerLinks: [
      { href: "https://github.com/Association-P-tite-Tete/plancraft", label: "Code source" },
      { href: "/a-propos/", label: "À propos" },
      { href: "/contact/", label: "Contact" },
      { href: "/soutenir/", label: "Soutenir" },
      { href: "/mentions-legales/", label: "Mentions légales" },
    ],
  },
  en: {
    skip: "Skip to content",
    nav: [
      { href: "/en/#features", label: "Features" },
      { href: "/en/#preview", label: "Preview" },
      { href: "/en/#contribute", label: "Contribute" },
    ],
    support: "Support",
    supportHref: "/en/#support",
    other: { code: "fr", label: "FR", href: "/", name: "Français" },
    footer: "PlanCraft, free software by the P'tite Tête non-profit association (France).",
    footerLinks: [
      { href: "https://github.com/Association-P-tite-Tete/plancraft", label: "Source code" },
      { href: "/en/about/", label: "About" },
      { href: "/en/contact/", label: "Contact" },
      { href: "/mentions-legales/", label: "Legal notice (FR)" },
    ],
  },
} as const;

export type Lang = keyof typeof ui;
