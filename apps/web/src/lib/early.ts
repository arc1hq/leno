declare global {
  interface Window {
    /** Whether the reader asked for the search, until the page takes over. */
    early?: { search: boolean; stop: () => void }
  }
}

// A reader can ask for the search before the page has started. This remembers it.
export const earlyScript = `(function(w){var e=w.early={search:false,stop:function(){w.removeEventListener("keydown",key);w.removeEventListener("click",click)}};function key(v){if(v.altKey||v.shiftKey||v.isComposing)return;if(v.metaKey||v.ctrlKey?v.key.toLowerCase()==="k":v.key==="/"&&!v.target.matches("input,textarea,select")){v.preventDefault();e.search=true}}function click(v){if(v.target.closest("#search"))e.search=true}w.addEventListener("keydown",key);w.addEventListener("click",click)})(window)`

/** Ends the early listening, and tells whether the reader asked for the search. */
export function takeEarlySearch() {
  const early = window.early
  early?.stop()
  delete window.early
  return early?.search ?? false
}
