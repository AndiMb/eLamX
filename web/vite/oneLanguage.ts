import type { Plugin } from "vite";

/**
 * Each area keeps its texts in both languages in one file (src/i18n/parts), so
 * a start would load the other language with its own. In a build the two
 * catalogs get a copy of these files each, and what a copy does not use - the
 * other language - falls away.
 */
export function oneLanguage(): Plugin {
  return {
    name: "elamx-one-language",
    apply: "build",
    enforce: "pre",
    async resolveId(source, importer) {
      const language = importer?.match(/\/i18n\/(?:(de|en)\.ts|parts\/index\.ts\?(de|en))$/);
      if (!importer || !language || !source.startsWith("./") || source === "./index") return null;
      const file = await this.resolve(source, importer.replace(/\?.*$/, ""), { skipSelf: true });
      return file && `${file.id}?${language[1] ?? language[2]}`;
    },
  };
}
