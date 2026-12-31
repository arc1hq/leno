// Runs the tests of all files side by side. Each has a browser and a server of its own.
// Usage: node test/run.mjs [NAME...]. The names are those of the files, without ".test.mjs".
import { describe } from "node:test"
import { readdirSync } from "node:fs"
import { availableParallelism } from "node:os"

const all = readdirSync(import.meta.dirname).filter((file) => file.endsWith(".test.mjs"))
const names = process.argv.slice(2)
const files = names.length ? names.map((name) => name + ".test.mjs") : all
describe("site", { concurrency: Math.min(8, availableParallelism() + 1) }, async () => {
  for (const file of files) await import("./" + file)
})
