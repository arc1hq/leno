// Lists the Rust crates compiled into a binary, with their license texts.
//
//   node docs/rust-licenses.mjs --target wasm32-unknown-unknown leno-preview leno-gpui-preview leno-guides > rust-licenses.txt
//
// Build scripts and procedural macros are left out because they are not part of
// the binary. Options after `--` go to `cargo tree`, for example `-- --features x`.
// Exits with an error if a crate names no license.
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync, realpathSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..")
const isLicense = /(licen[cs]e|copying|copyright|notice|\bofl\b)/i
const isText = /(^[^.]+|[-_.](mit|apache|zlib|boost|bsd|isc)[^.]*|\.(txt|md|licen[cs]e))$/i
const skipped = new Set([".git", "benches", "examples", "node_modules", "src", "target", "tests"])

function cargo(...args) {
  return execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 })
}

function licenseFiles(dir, nested) {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) return nested && !skipped.has(entry.name) ? licenseFiles(path, true) : []
    return isLicense.test(entry.name) && isText.test(entry.name) ? [path] : []
  })
}

// A crate from Git often keeps its license at the root of the checkout.
function findLicenses(pkg) {
  const dir = dirname(pkg.manifest_path)
  const found = licenseFiles(dir, true)
  if (pkg.license_file) found.push(join(dir, pkg.license_file))
  if (pkg.source?.startsWith("git+")) {
    let top = dir
    while (!existsSync(join(top, ".git")) && dirname(top) !== top) top = dirname(top)
    if (top !== dir && existsSync(join(top, ".git"))) found.push(...licenseFiles(top, false))
  }
  return [...new Set(found.filter(existsSync).map((path) => realpathSync(path)))].sort()
}

export function rustLicenses(crates, target, extra = []) {
  const packages = JSON.parse(cargo("metadata", "--format-version", "1", "--locked")).packages
  const own = new Set(packages.filter((p) => p.source === null).map((p) => p.name))
  const used = new Set()
  for (const crate of crates) {
    const tree = cargo(
      ...["tree", "--locked", "--package", crate, "--target", target],
      ...["--edges", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}", ...extra],
    )
    for (const line of tree.split("\n")) {
      const [name, version] = line.split(" ")
      if (name && !own.has(name)) used.add(name + " " + version.slice(1))
    }
  }

  const listed = packages
    .filter((p) => used.has(p.name + " " + p.version))
    .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))
  const unlicensed = listed.filter((p) => !p.license && !p.license_file)
  if (unlicensed.length) {
    throw Error("No license named by " + unlicensed.map((p) => p.name).join(", "))
  }

  const texts = new Map()
  const lines = listed.map((pkg) => {
    const id = pkg.name + " " + pkg.version
    const files = findLicenses(pkg)
    for (const file of files) {
      const text = readFileSync(file, "utf8").replaceAll("\r\n", "\n").trim()
      const key = text.replaceAll(/\s+/g, " ")
      if (!texts.has(key)) texts.set(key, { text, users: new Set() })
      texts.get(key).users.add(id)
    }
    const from = pkg.repository ?? "https://crates.io/crates/" + pkg.name
    const by = files.length ? "" : ". No license file in the package. Authors: " +
      (pkg.authors.join(", ") || "not stated")
    return id + ": " + (pkg.license ?? "see its license file") + ", " + from + by
  })
  const rule = "\n\n" + "-".repeat(80) + "\n\n"
  return [
    "Rust crates compiled into " + crates.join(", ") + " for " +
      target + 
      "\n\nEvery binary also contains the Rust standard library, MIT OR Apache-2.0, by the Rust Project" +
      "\ncontributors. A crate without its own license file uses a standard text found below.\n\n" +
      lines.join("\n"),
    ...[...texts.values()].map(({ text, users }) => [...users].join(", ") + "\n\n" + text),
  ].join(rule) + "\n"
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  const args = process.argv.slice(2)
  const split = args.includes("--") ? args.indexOf("--") : args.length
  const [flag, target, ...crates] = args.slice(0, split)
  if (flag !== "--target" || !crates.length) {
    console.error("Usage: rust-licenses.mjs --target <triple> <crate>... [-- <cargo tree options>]")
    process.exit(2)
  }
  process.stdout.write(rustLicenses(crates, target, args.slice(split + 1)))
}
