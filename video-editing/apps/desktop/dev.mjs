delete process.env.ELECTRON_RUN_AS_NODE
import { createServer } from "vite"
import { spawn } from "node:child_process"
import electron from "electron"
const server = await createServer({ server: { host: "127.0.0.1" } })
await server.listen()
const child = spawn(electron, [".", server.resolvedUrls.local[0]], {
  stdio: "inherit",
})
child.on("exit", async (code) => {
  await server.close()
  process.exit(code ?? 0)
})
