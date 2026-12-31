// Builds the live previews as WebAssembly into target/web-wasm. The site only copies them.
import { execFileSync } from "node:child_process"
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { homedir } from "node:os"
import { resolve } from "node:path"

const target = "wasm32-unknown-unknown"
const workspace = resolve(import.meta.dirname, "../../..")
const crates = { leno: "leno_preview", guides: "leno_guides", gpui: "leno_gpui_preview" }
const packages = ["leno-preview", "leno-guides", "leno-gpui-preview"]
const output = resolve(workspace, "target/web-wasm")

function findBindgen() {
  const lock = readFileSync(resolve(workspace, "Cargo.lock"), "utf8")
  const version = lock.match(/name = "wasm-bindgen"\nversion = "([^"]+)"/)![1]
  const local = resolve(workspace, "target/web-tools/wasm-bindgen")
  const bindgen = process.env.WASM_BINDGEN || (existsSync(local) ? local : "wasm-bindgen")
  try {
    const found = execFileSync(bindgen, ["--version"], { encoding: "utf8" }).trim()
    if (found === "wasm-bindgen " + version) return bindgen
  } catch {
    // Reported below.
  }
  throw Error("Run cargo install wasm-bindgen-cli --locked --version " + version)
}

function compile() {
  const flags =
    process.env.CARGO_ENCODED_RUSTFLAGS?.split("\x1f") ?? process.env.RUSTFLAGS?.split(/\s+/) ?? []
  const rustFlags = [
    ...flags.filter(Boolean),
    "--remap-path-prefix=" + homedir() + "=/home",
    "--remap-path-prefix=" + workspace + "=/leno",
  ].join("\x1f")
  execFileSync(
    "cargo",
    [
      ...["build", "--locked", "-j", "2", "--profile", "web", "--target", target],
      ...packages.flatMap((name) => ["-p", name]),
    ],
    { stdio: "inherit", env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: rustFlags } },
  )
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--locked", "--filter-platform", target, "--format-version=1"], {
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    }),
  ) as { target_directory: string; packages: { name: string; manifest_path: string }[] }
  return { ...metadata, folder: resolve(metadata.target_directory, target, "web") }
}

const bindgen = findBindgen()
const { folder, packages: known } = compile()
const staging = output + "-new"
rmSync(staging, { recursive: true, force: true })
mkdirSync(staging, { recursive: true })
for (const [name, crate] of Object.entries(crates)) {
  execFileSync(
    bindgen,
    [
      ...["--target", "web", "--remove-name-section", "--no-typescript"],
      ...["--out-dir", staging, "--out-name", name],
      resolve(folder, crate + ".wasm"),
    ],
    { stdio: "inherit" },
  )
}
const text = known.find(({ name }) => name === "rune-text")!.manifest_path
const assets = resolve(text, "../assets")
for (const weight of ["Regular", "Medium", "SemiBold"]) {
  const font = "Inter-" + weight + ".ttf"
  copyFileSync(resolve(assets, "web", font), resolve(staging, font))
}
copyFileSync(resolve(assets, "../../../LICENSE"), resolve(staging, "rune-license.txt"))
copyFileSync(resolve(assets, "Inter-LICENSE.txt"), resolve(staging, "Inter-LICENSE.txt"))
const list = execFileSync(
  process.execPath,
  [resolve(workspace, "docs/rust-licenses.mjs"), "--target", target, ...packages],
  { maxBuffer: 64 * 1024 * 1024 },
)
writeFileSync(resolve(staging, "rust-licenses.txt"), list)
rmSync(output, { recursive: true, force: true })
renameSync(staging, output)
