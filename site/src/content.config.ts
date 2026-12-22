// Guide utilisateur (S25.5) : pages Markdown de docs/user (français à la racine du guide,
// anglais sous /en/), publiées par Starlight sous /guide/ et /en/guide/.
import { defineCollection, z } from "astro:content";
import { glob } from "astro/loaders";
import { docsSchema } from "@astrojs/starlight/schema";

export const collections = {
  docs: defineCollection({
    loader: glob({
      pattern: "{fr,en}/*.md",
      base: "../docs/user",
      generateId: ({ entry }) => {
        const [lang, file] = entry.split("/");
        const name = file.replace(/\.md$/, "");
        const page = name === "index" ? "guide" : `guide/${name}`;
        return lang === "fr" ? page : `en/${page}`;
      },
    }),
    schema: docsSchema({
      extend: z.object({ help_id: z.string(), order: z.number() }),
    }),
  }),
};
