import folders from "virtual:runtimes"

export const asset = (runtime: keyof typeof folders, file: string) => folders[runtime] + file

// After a deployment, an open page can ask for a file that is gone, and the browser may have kept
// the 404. Ask the server again, then reload once to get the page that names today's files.
async function recover(url: string) {
  const key = "leno-reloaded"
  try {
    if (sessionStorage.getItem(key) === url) return
    await fetch(url, { cache: "reload" })
    sessionStorage.setItem(key, url)
  } catch {
    return
  }
  location.reload()
}

export async function runtime<Module>(name: keyof typeof folders): Promise<Module> {
  const script = asset(name, name + ".js")
  const wasm = asset(name, name + "_bg.wasm")
  const [module, response] = await Promise.all([
    import(/* @vite-ignore */ script).catch(async (error) => {
      await recover(script)
      throw error
    }),
    fetch(wasm),
  ])
  if (!response.ok) {
    if (response.status === 404) await recover(wasm)
    throw Error("Missing WebAssembly for " + name)
  }
  await module.default({ module_or_path: response })
  return module
}
