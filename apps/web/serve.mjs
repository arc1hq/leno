import { createHash } from "node:crypto"
import { readFile } from "node:fs/promises"
import { createServer } from "node:http"
import { resolve } from "node:path"
import { createHost } from "./host.mjs"

export function serve(port, root = resolve(import.meta.dirname, "dist/client")) {
  const server = createServer(async (req, res) => {
    try {
      const url = new URL(req.url, "http://localhost")
      // Rebuilds replace the folder, so read its rules again for each page.
      const { status, headers, file } = createHost(root)(url.pathname, url.search)
      const body = file ? await readFile(file) : Buffer.from("Not found")
      if (status < 300) {
        headers.ETag = '"' + createHash("sha256").update(body).digest("hex").slice(0, 32) + '"'
        if (req.headers["if-none-match"] === headers.ETag) {
          res.writeHead(304, headers).end()
          return
        }
      }
      res.writeHead(status, headers).end(status >= 300 && status < 400 ? "" : body)
    } catch (error) {
      console.error(error)
      res.writeHead(500).end()
    }
  })
  return new Promise((done, failed) => {
    server.once("error", failed)
    server.listen(port, "127.0.0.1", () => done(server))
  })
}

if (process.argv[1] === import.meta.filename) {
  const server = await serve(Number(process.env.PORT || 4173))
  console.log("Leno at http://127.0.0.1:" + server.address().port)
}
