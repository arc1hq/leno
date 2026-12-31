import { createHash } from "node:crypto"
import { cpSync, existsSync, readFileSync, readdirSync } from "node:fs"
import { join, resolve } from "node:path"
import type { Plugin } from "vite"
import { root } from "./files.ts"

const built = resolve(root, "target/web-wasm")
const names = ["leno", "guides", "gpui"]
// The host refuses files over 25 MiB. Stop while there is still room.
const limit = 23 * 1024 * 1024

function filesOf(name: string) {
  const script = readFileSync(resolve(built, name + ".js"), "utf8")
  const folders = [...script.matchAll(/["']\.\/(snippets\/[^/"']+)\//g)].map((match) => match[1]!)
  const snippets = [...new Set(folders)].flatMap((folder) =>
    readdirSync(resolve(built, folder), { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isFile())
      .map((entry) => join(entry.parentPath, entry.name).slice(built.length + 1)),
  )
  // Both renderers look for their fonts next to their own script.
  const fonts = name === "guides" ? [] : readdirSync(built).filter((file) => file.endsWith(".ttf"))
  return [name + ".js", name + "_bg.wasm", ...fonts, ...snippets].sort()
}

// The scripts of a runtime import each other by name, so the hash is in the name of their folder.
function folderOf(name: string) {
  const hash = createHash("sha256")
  for (const file of filesOf(name)) {
    const body = readFileSync(resolve(built, file))
    if (body.length > limit) throw Error(file + " is over 23 MiB, and the host stops at 25 MiB")
    hash.update(file + "\0" + body.length + "\0").update(body)
  }
  return "assets/" + name + "-" + hash.digest("hex").slice(0, 16)
}

/** `virtual:runtimes` has the folder of each WebAssembly module that `npm run previews` built. */
export function runtimes(): Plugin {
  let build = false
  return {
    name: "leno:runtimes",
    config: () => ({ server: { fs: { allow: [root] } } }),
    configResolved(config) {
      build = config.command === "build"
      if (!existsSync(built)) throw Error("Run `npm run previews` once before you build the site.")
    },
    resolveId(id) {
      if (id === "virtual:runtimes") return "\0" + id
    },
    load(id) {
      if (id !== "\0virtual:runtimes") return
      const folders = names.map((name) => [name, build ? "/" + folderOf(name) + "/" : "/@fs" + built + "/"])
      return "export default " + JSON.stringify(Object.fromEntries(folders))
    },
    writeBundle({ dir }) {
      if (this.environment.name !== "client") return
      for (const name of names)
        for (const file of filesOf(name)) cpSync(resolve(built, file), resolve(dir!, folderOf(name), file))
      for (const file of ["rune-license.txt", "Inter-LICENSE.txt", "rust-licenses.txt"])
        cpSync(resolve(built, file), resolve(dir!, "wasm", file))
    },
  }
}
