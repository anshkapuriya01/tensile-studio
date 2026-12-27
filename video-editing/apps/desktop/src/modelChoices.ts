// Compare numeric components within a family, e.g. 5.10 is newer than 5.9.
// Keep unversioned aliases and custom IDs directly selectable.
export function modelChoices(catalog: string[], selected: string) {
  const versions = new Map<string, string>()
  const models = [...new Set([...catalog, selected])]
    .filter(Boolean)
    .map((name) => {
      const match = /^gpt-(\d+(?:\.\d+)?)(-.*)?$/i.exec(name)
      const family = match ? "gpt" + (match[2] || "") : name
      const version = match?.[1] || ""
      const latest = versions.get(family)
      if (
        latest === undefined ||
        version.localeCompare(latest, "en", { numeric: true }) > 0
      )
        versions.set(family, version)
      return { name, family, version }
    })
  const choices: string[] = []
  const older: string[] = []
  for (const { name, family, version } of models)
    (versions.get(family) === version ? choices : older).push(name)
  return { choices, older }
}

// Show a product name and version instead of an identifier, for example
// claude-opus-5-6 as Opus 5.6. Leave unfamiliar and custom IDs untouched.
export function modelName(id: string) {
  const long = /\[1m\]$/i.test(id)
  const slug = id.replace(/\[1m\]$/i, "")
  const claude =
    /^claude-([a-z]+)-(\d{1,2})(?:-(\d{1,2}))?(?:-\d{8})?$/.exec(slug) ||
    /^(opus|sonnet|haiku|fable)$/.exec(slug)
  const gpt = /^gpt-(\d+(?:\.\d+)?)((?:-[a-z]+)*)$/.exec(slug)
  const capital = (word: string) => word[0].toUpperCase() + word.slice(1)
  const name = claude
    ? capital(claude[1]) +
      (claude[2] ? " " + claude[2] : "") +
      (claude[3] ? "." + claude[3] : "")
    : gpt
      ? [
          "GPT-" + gpt[1],
          ...gpt[2].split("-").filter(Boolean).map(capital),
        ].join(" ")
      : slug
  return long ? name + " · 1M" : name
}
