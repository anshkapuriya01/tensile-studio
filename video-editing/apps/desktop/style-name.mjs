// Titles are prose. Only the # handle needs a restricted alphabet.
export function styleTitle(value) {
  return typeof value === "string"
    ? value.replace(/^\s*#/, "").trim().replace(/\s+/gu, " ")
    : ""
}

export function styleHandle(value) {
  return styleTitle(value)
    .replace(/[^\p{L}\p{N}_-]+/gu, "-")
    .replace(/^-+|-+$/g, "")
}
