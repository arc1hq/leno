import { read } from "./files.ts"

const folder = "apps/web/node_modules/@phosphor-icons/core/assets/regular/"

// The inside of an icon. All of them are drawn on 256 by 256.
export const icon = (name: string) =>
  read(folder + name + ".svg").match(/<svg[^>]*>([\s\S]*)<\/svg>/)![1]!
