// Adds the Rust API docs to a built site. Build that with LENO_API=1, so that its pages link to them.
// Rustdoc includes the source, so publish this only once the source is public.
import { execFileSync } from "node:child_process"
import { cpSync, existsSync, rmSync } from "node:fs"

const target = "../../target/site-api"
// Pages of deleted items stay behind otherwise.
rmSync(target + "/doc", { recursive: true, force: true })
const crates = ["leno", "leno-theme", "leno-rune", "leno-rune-ui", "leno-gpui", "leno-gpui-ui"]
execFileSync(
  "cargo",
  [
    ...["doc", "--locked", "--no-deps", "--target-dir", target],
    ...crates.flatMap((name) => ["-p", name]),
  ],
  { stdio: "inherit" },
)
if (existsSync("dist/client")) cpSync(target + "/doc", "dist/client/api", { recursive: true })
