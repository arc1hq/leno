// Usage: serve.mjs FOLDER ADDRESS_FILE. Serves a folder on a free local port and writes its address to the file.
// A file "x.status" that holds a number makes the server answer "x" with it.
import { readFile, writeFile } from "node:fs/promises"
import { createServer } from "node:http"
import { join, normalize } from "node:path"

const [folder, addressFile] = process.argv.slice(2)
const server = createServer(async (request, response) => {
  try {
    const path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname))
    const type = path.endsWith(".json") ? "application/json" : "application/octet-stream"
    const status = await readFile(join(folder, path + ".status"), "utf8").catch(() => "")
    if (status) return response.writeHead(Number(status)).end("Asked to fail")
    const body = await readFile(join(folder, path))
    response.writeHead(200, { "content-type": type }).end(body)
  } catch {
    response.writeHead(404).end("Not found")
  }
})
server.listen(0, "127.0.0.1", () => writeFile(addressFile, "http://127.0.0.1:" + server.address().port))
