// The Kudelma website (site/README.md). GitHub Pages serves it under the
// repository's name, so every link goes through `import.meta.env.BASE_URL`.
import { defineConfig } from "astro/config";

export default defineConfig({
  site: "https://brylie.github.io",
  base: "/LoomDSP/",
  trailingSlash: "always",
});
