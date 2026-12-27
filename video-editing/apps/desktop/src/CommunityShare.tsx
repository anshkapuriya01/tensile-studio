import { SearchField } from "./SearchField"
import { useEffect, useMemo, useState } from "react"
import { useAction } from "convex/react"
import { ConvexError } from "convex/values"
import { ArrowRight01Icon } from "@hugeicons/core-free-icons"
import { api } from "../convex/_generated/api"
import {
  maxDetail,
  maxImages,
  maxLinkChars,
  maxSample,
} from "../community-limits"
import { styleHandle } from "../style-name.mjs"
import { samples, type Style } from "./prompt"
import { Icon } from "./Icon"
import { CaptionPreview, StylePreview } from "./StylePreview"
import { compress, stills, type Post } from "./communityStyles"

export function ChooseStyle({ choose }: { choose: (style: Style) => void }) {
  const [search, filter] = useState("")
  const matches = samples.filter((s) =>
    [s.name, s.displayName, s.summary, s.project]
      .join(" ")
      .toLowerCase()
      .includes(search.trim().replace(/^#/, "").toLowerCase())
  )
  return (
    <>
      <SearchField
        autoFocus
        placeholder="Search My styles"
        command="Search My styles"
        value={search}
        onChange={filter}
      />
      <div className="community-choices scroll-fade">
        {matches.map((s) => (
          <button key={s.name} onClick={() => choose(s)}>
            <StylePreview style={s} compact />
            <span>
              {s.displayName || s.name}
              <small>{s.project || "#" + s.name}</small>
            </span>
            <Icon icon={ArrowRight01Icon} size={16} />
          </button>
        ))}
        {!matches.length && (
          <p>
            {search
              ? "No matching styles"
              : "Create a style in My styles first."}
          </p>
        )}
      </div>
    </>
  )
}

export function Publish({
  style,
  user,
  done,
  busy,
  working,
  close,
}: {
  style: Style
  user: string
  done: (id: Post["id"]) => void
  busy: boolean
  working: (value: boolean) => void
  close: () => void
}) {
  const share = useAction(api.publish.share)
  const options = useMemo(() => stills(style), [style])
  const [selected, select] = useState(new Map<string, ArrayBuffer>())
  const [unavailable, skip] = useState<string[]>([])
  const [preparing, prepare] = useState(options.length > 0)
  const [problem, warn] = useState("")
  const [links, includeLinks] = useState(() => {
    let remaining = maxLinkChars
    return (style.links || []).filter((href) => {
      if (href.length > remaining) return false
      remaining -= href.length
      return true
    })
  })
  const linkChars = links.join("").length
  const sampleFits = (style.sample?.length || 0) <= maxSample
  const [includeCaption, setCaption] = useState(sampleFits && !!style.sample)

  // Prepare on the Mac before publication. If an image is missing or too
  // large, use the next eligible image, with the original cover first.
  useEffect(() => {
    if (!options.length) return
    let cancelled = false
    async function defaults() {
      const images = new Map<string, ArrayBuffer>()
      const skipped: string[] = []
      for (const file of options) {
        if (cancelled || images.size === maxImages) break
        try {
          images.set(file, await compress(style.id!, file))
        } catch {
          skipped.push(file)
        }
      }
      if (cancelled) return
      select(images)
      skip(skipped)
      prepare(false)
    }
    void defaults()
    return () => {
      cancelled = true
    }
  }, [options, style.id])

  async function toggle(media: string) {
    const images = new Map(selected)
    if (images.delete(media)) return select(images)
    prepare(true)
    try {
      images.set(media, await compress(style.id!, media))
      select(images)
    } catch {
      skip([...unavailable, media])
    } finally {
      prepare(false)
    }
  }
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault()
        if (busy || preparing) return
        const data = new FormData(e.currentTarget)
        const title = String(data.get("title")).trim()
        const summary = String(data.get("summary")).trim()
        const detail = String(data.get("detail")).trim()
        if (!styleHandle(title))
          return warn("Include a letter or number in the name.")
        if (
          title.length > 48 ||
          summary.length > 240 ||
          detail.length > maxDetail
        )
          return warn(
            "Shorten the name, description or instructions before sharing."
          )
        if (!detail && !selected.size && !links.length)
          return warn("Add instructions, a link or a still image.")
        working(true)
        warn("")
        try {
          const id = await share({
            title,
            summary,
            detail,
            links,
            images: [...selected.values()],
            ...(includeCaption && style.sample
              ? { caption: { sample: style.sample, look: style.look || {} } }
              : {}),
          })
          done(id)
        } catch (error) {
          warn(
            error instanceof ConvexError
              ? String(error.data)
              : "Couldn’t publish. Check your connection and try again."
          )
        } finally {
          working(false)
        }
      }}
    >
      <div className="style-fields scroll-fade">
        <p>
          Anyone can save this copy by <b>@{user}</b>. Review the selected
          references and remove private details before publishing.
        </p>
        <label>
          Style name
          <input
            autoFocus
            name="title"
            required
            maxLength={48}
            defaultValue={style.displayName || style.name}
          />
        </label>
        <label>
          Description
          <input
            name="summary"
            maxLength={240}
            placeholder="What does this style do?"
            defaultValue={style.summary}
          />
        </label>
        <label>
          Style instructions
          <textarea
            name="detail"
            rows={5}
            maxLength={maxDetail}
            defaultValue={style.detail}
          />
        </label>
        {style.sample && (
          <label className="community-option">
            <input
              type="checkbox"
              checked={includeCaption}
              disabled={!sampleFits || busy}
              onChange={(e) => setCaption(e.target.checked)}
            />
            <span>
              Caption sample{!sampleFits && " (too long)"}
              <CaptionPreview sample={style.sample} look={style.look} />
            </span>
          </label>
        )}
        {!!style.links?.length && (
          <section className="community-links">
            <b>Reference links</b>
            {style.links.map((href) => {
              const checked = links.includes(href)
              const over = !checked && linkChars + href.length > maxLinkChars
              return (
                <label className="community-option" key={href}>
                  <input
                    type="checkbox"
                    checked={checked}
                    disabled={busy || over}
                    onChange={() =>
                      includeLinks(
                        checked
                          ? links.filter((link) => link !== href)
                          : [...links, href]
                      )
                    }
                  />
                  <span>
                    {href}
                    {over && " (link limit reached)"}
                  </span>
                </label>
              )
            })}
          </section>
        )}
        <section className="community-stills">
          <b>Still images</b>
          <p>
            {preparing
              ? "Preparing images… "
              : options.length
                ? selected.size +
                  " of " +
                  options.length +
                  " selected. Up to three stills, cover first. "
                : "No still images available. "}
            Videos and other files stay on this Mac.
          </p>
          {options.length > 0 && (
            <div>
              {options.map((media, i) => {
                const index = [...selected.keys()].indexOf(media)
                const invalid = unavailable.includes(media)
                return (
                  <button
                    key={media}
                    type="button"
                    aria-pressed={index >= 0}
                    aria-label={"Include image " + (i + 1)}
                    disabled={
                      busy ||
                      preparing ||
                      invalid ||
                      (index < 0 && selected.size >= maxImages)
                    }
                    onClick={() => toggle(media)}
                  >
                    <img
                      loading="lazy"
                      alt=""
                      src={"chop://styles/" + style.id + "/" + media}
                    />
                    {invalid && <span>Unavailable</span>}
                    {index >= 0 && <span>{index ? index + 1 : "Cover"}</span>}
                  </button>
                )
              })}
            </div>
          )}
        </section>
      </div>
      {problem && <small role="alert">{problem}</small>}
      <div className="row community-footer">
        <button type="button" disabled={busy} onClick={close}>
          Cancel
        </button>
        <button
          className="community-primary"
          type="submit"
          disabled={busy || preparing}
        >
          {busy ? "Publishing…" : "Publish style"}
        </button>
      </div>
    </form>
  )
}
