/// <reference types="vite/client" />

declare module "virtual:pages" {
  const pages: import("@/content").Page[]
  export default pages
}
declare module "virtual:contents" {
  const contents: Record<string, () => Promise<{ default: import("@/content").Content }>>
  export default contents
}
declare module "virtual:search" {
  const index: import("@/content").SearchIndex & { icons: Record<string, string> }
  export default index
}
declare module "virtual:runtimes" {
  const folders: Record<"leno" | "guides" | "gpui", string>
  export default folders
}
