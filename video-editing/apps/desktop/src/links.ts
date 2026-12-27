export function webAddress(text?: string) {
  if (!text || !/^https?:\/\//i.test(text)) return
  const url = URL.parse(text)
  if (url && !url.username && !url.password) return url
}

export function* webLinks(text: string) {
  for (const match of text.matchAll(/https?:\/\/[^\s<>"“”]+/gi)) {
    const raw = match[0]
    let extra = 0
    for (const c of raw) {
      if (c === "(") extra--
      if (c === ")") extra++
    }
    let end = raw.length
    while (end) {
      const c = raw[end - 1]
      if (c === ")" && extra > 0) extra--
      else if (!".,!?;:'’".includes(c)) break
      end--
    }
    const label = raw.slice(0, end)
    const url = webAddress(label)
    if (url) yield { label, start: match.index, url }
  }
}
