import { execFileSync } from "node:child_process"
import { resolve } from "node:path"
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { defineConfig, loadEnv } from "vite"

// A linked worktree doesn't inherit the main checkout's ignored .env.local.
// Share only the public feed URL for dev servers. Releases stay explicit.
function developmentFeed(mode: string) {
  if (loadEnv(mode, import.meta.dirname, "VITE_").VITE_CONVEX_URL !== undefined)
    return
  try {
    const common = execFileSync(
      "git",
      ["rev-parse", "--path-format=absolute", "--git-common-dir"],
      {
        cwd: import.meta.dirname,
        encoding: "utf8",
        stdio: ["ignore", "pipe", "ignore"],
      }
    ).trim()
    return loadEnv(mode, resolve(common, "../apps/desktop"), "VITE_")
      .VITE_CONVEX_URL
  } catch {
    return undefined
  }
}

export default defineConfig({
  base: "./",
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: "prompt-editor", test: /node_modules[\\/]prosemirror-/ },
          ],
        },
      },
    },
  },
  plugins: [
    react(),
    tailwindcss(),
    {
      name: "chop-community-dev",
      apply: "serve",
      config(_, { mode }) {
        const url = developmentFeed(mode)
        if (url)
          return {
            define: { "import.meta.env.VITE_CONVEX_URL": JSON.stringify(url) },
          }
      },
    },
  ],
  resolve: {
    alias: {
      "@": resolve(import.meta.dirname, "./src"),
    },
  },
})
