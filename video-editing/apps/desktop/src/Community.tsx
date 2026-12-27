import { SearchField } from "./SearchField"
import { Component, useRef, useState, type ReactNode } from "react"
import { ConvexAuthProvider, useAuthActions } from "@convex-dev/auth/react"
import {
  ConvexReactClient,
  useConvexConnectionState,
  useMutation,
  usePaginatedQuery,
  useQuery,
} from "convex/react"
import {
  ArrowDown01Icon,
  Cancel01Icon,
  HeartAddIcon,
  FavouriteIcon,
  PaintbrushIcon,
  Share08Icon,
  Link01Icon,
  ArrowUpRight01Icon,
  UserGroupIcon,
  Tick02Icon,
} from "@hugeicons/core-free-icons"
import { api } from "../convex/_generated/api"
import { CommunityAccount } from "./CommunityAccount"
import { ChooseStyle, Publish } from "./CommunityShare"
import {
  rememberSource,
  savedCopy,
  saveCopy,
  type Post,
} from "./communityStyles"
import { CaptionPreview } from "./StylePreview"
import { Icon } from "./Icon"
import type { Style } from "./prompt"
import { StyleHeader } from "./StyleHeader"
import { WorkspacePage } from "./WorkspacePage"
import "./community.css"

// This chunk and the network connection are only needed on the Community tab.
const url = import.meta.env.VITE_CONVEX_URL
const client = url ? new ConvexReactClient(url) : null
const orders = { popular: "Popular", newest: "Newest", mine: "Shared by me" }
type Order = keyof typeof orders
type Screen = "account" | "choose" | { publish: Style } | { review: string }
type Props = {
  tabs: ReactNode
  source?: Style
  back: () => void
  project?: string
  onInsert?: (style: Style) => void
}

class FeedBoundary extends Component<Props, { failed: boolean }> {
  state = { failed: false }
  static getDerivedStateFromError() {
    return { failed: true }
  }
  render() {
    if (this.state.failed || !client)
      return (
        <>
          <StyleHeader tabs={this.props.tabs} />
          <div className="style-empty" role="alert">
            <p>
              {client
                ? "Couldn’t load Community."
                : "Community isn’t connected in this build."}
            </p>
            {client && (
              <button
                className="pill"
                onClick={() => this.setState({ failed: false })}
              >
                Try again
              </button>
            )}
          </div>
        </>
      )
    return (
      <ConvexAuthProvider client={client} api={api.auth} ambientSignIns={[]}>
        <Feed {...this.props} />
      </ConvexAuthProvider>
    )
  }
}
export default FeedBoundary

function Feed({ tabs, source, back, project, onInsert }: Props) {
  const [search, filter] = useState("")
  const [order, sort] = useState<Order>("popular")
  const [screen, show] = useState<Screen | null>(
    source ? { publish: source } : null
  )
  const [likeRequest, requestLike] = useState<Post | null>(null)
  const [busy, working] = useState(false)
  const [problem, warn] = useState("")
  const [notice, announce] = useState("")
  const [removing, confirm] = useState(false)
  const opener = useRef<HTMLElement | null>(null)
  const box = useRef<HTMLDivElement>(null)
  const { signOut } = useAuthActions()
  const user = useQuery(api.users.username)
  const { isWebSocketConnected, connectionRetries, hasEverConnected } =
    useConvexConnectionState()
  const offline =
    !isWebSocketConnected && (connectionRetries > 0 || hasEverConnected)
  const setLike = useMutation(api.community.setLike)
  const unpublish = useMutation(api.community.unpublish)
  const { results, status, loadMore } = usePaginatedQuery(
    api.community.feed,
    { order, search: search.trim().replace(/^[#@]/, "") },
    { initialNumItems: 18 }
  )
  const publishing =
    screen && typeof screen === "object" && "publish" in screen
      ? screen.publish
      : null
  const reviewing = screen && typeof screen === "object" && "review" in screen
  const post = reviewing
    ? results.find((item) => item.id === screen.review)
    : undefined
  const local = post && savedCopy(post)
  const canUse = !!onInsert && (!local?.project || local.project === project)
  const auth = !!likeRequest || screen === "account" || (!reviewing && !user)
  const heading = likeRequest
    ? "Sign in to like “" + likeRequest.title + "”"
    : auth
      ? "Community account"
      : reviewing
        ? post?.title || "Style unavailable"
        : publishing
          ? "Share to Community"
          : "Choose a style"

  function open(next: Screen) {
    opener.current = document.activeElement as HTMLElement
    warn("")
    announce("")
    show(next)
  }
  function finish() {
    warn("")
    confirm(false)
    show(null)
    requestAnimationFrame(() =>
      (opener.current?.isConnected ? opener.current : box.current)?.focus({
        preventScroll: true,
      })
    )
  }
  function close() {
    if (busy) return
    if (likeRequest) {
      requestLike(null)
      if (reviewing) return
    }
    if (removing) return confirm(false)
    if (publishing && source === publishing) return back()
    if (publishing) return show("choose")
    finish()
  }
  async function like(item: Post) {
    if (!user) {
      requestLike(item)
      if (!reviewing) open("account")
      return
    }
    warn("")
    try {
      await setLike({ id: item.id, liked: !item.liked })
    } catch {
      warn("Couldn’t update your like. Try again.")
    }
  }
  async function signedIn(name: string) {
    if (screen === "account") finish()
    if (likeRequest) {
      requestLike(null)
      if (likeRequest.author === name) return
      try {
        await setLike({ id: likeRequest.id, liked: true })
      } catch {
        warn("Couldn’t update your like. Try again.")
      }
    }
  }
  async function save(item: Post, use: boolean) {
    if (busy) return
    working(true)
    warn("")
    try {
      const style = await saveCopy(item)
      if (use && onInsert) onInsert(style)
      else announce("Saved to My styles as #" + style.name)
    } catch {
      warn(
        "Couldn’t save this style. Check the connection and your library folder."
      )
    } finally {
      working(false)
    }
  }
  async function remove(item: Post) {
    working(true)
    try {
      await unpublish({ id: item.id })
      rememberSource(item.id)
      finish()
      announce("Removed from Community")
    } catch {
      warn("Couldn’t unpublish this style. Try again.")
    } finally {
      working(false)
    }
  }

  return (
    <div
      className="community"
      onKeyDown={(e) => {
        if (e.key !== "Escape" || screen || e.nativeEvent.isComposing) return
        if (search) filter("")
        else back()
      }}
    >
      <StyleHeader
        tabs={tabs}
        actions={
          <div className="row community-tools">
            {user ? (
              <button
                className="community-user"
                aria-haspopup="menu"
                title={"@" + user}
                onClick={async () => {
                  const action = await window.chop.menu([
                    { id: "mine", label: "Shared by Me" },
                    { id: "out", label: "Sign Out" },
                  ])
                  if (action === "mine") {
                    sort("mine")
                    filter("")
                    announce("")
                  }
                  if (action === "out") {
                    sort("popular")
                    announce("")
                    await signOut().catch(() =>
                      warn("Couldn’t sign out. Try again.")
                    )
                  }
                }}
              >
                <span>@{user}</span>
                <Icon icon={ArrowDown01Icon} size={13} />
              </button>
            ) : (
              <button
                disabled={offline || user === undefined}
                onClick={() => open("account")}
              >
                Sign in
              </button>
            )}
            <button
              className="new-style"
              onClick={() => open("choose")}
              disabled={offline || user === undefined}
            >
              <Icon icon={Share08Icon} size={16} />
              Share style
            </button>
          </div>
        }
      >
        <SearchField
          autoFocus
          fieldRef={box}
          maxLength={100}
          label="Search Community"
          command="Search Community"
          placeholder={
            order === "mine" ? "Search my shared styles" : "Search styles"
          }
          value={search}
          onChange={(value) => {
            filter(value)
            announce("")
          }}
        />
        <button
          className="style-scope"
          aria-label="Community view"
          aria-haspopup="menu"
          onClick={async () => {
            const value = await window.chop.menu(
              Object.entries(orders).flatMap(([id, label]) =>
                id === "mine" && !user
                  ? []
                  : [{ id, label, checked: id === order }]
              )
            )
            if (value && value in orders) {
              sort(value as Order)
              filter("")
              announce("")
            }
          }}
        >
          <span>
            {search.trim() && order !== "mine" ? "Relevance" : orders[order]}
          </span>
          <Icon icon={ArrowDown01Icon} size={14} />
        </button>
      </StyleHeader>
      <div className="page-results scroll-fade">
        {offline && <p role="status">Community is offline. Reconnecting…</p>}
        {!screen && problem && <p role="alert">{problem}</p>}
        {!screen && notice && <p role="status">{notice}</p>}
        {status === "LoadingFirstPage" ? (
          !offline && (
            <div className="style-empty" role="status">
              Loading styles…
            </div>
          )
        ) : !results.length && status === "Exhausted" ? (
          <div className="style-empty community-empty">
            {search ? (
              <>
                <p>No matching styles</p>
                <button
                  className="pill"
                  onClick={() => {
                    filter("")
                    box.current?.focus()
                  }}
                >
                  Clear search
                </button>
              </>
            ) : (
              <>
                <div className="community-marks" aria-hidden>
                  <Icon icon={PaintbrushIcon} size={24} />
                  <Icon icon={UserGroupIcon} size={30} />
                  <Icon icon={HeartAddIcon} size={24} />
                </div>
                <h2>
                  {order === "mine"
                    ? "You haven’t shared a style yet"
                    : "Share the first style"}
                </h2>
                <p>
                  Publish editing instructions and up to three stills. Anyone
                  can save a copy and use it in their next cut.
                </p>
                <button
                  className="pill"
                  disabled={offline}
                  onClick={() => open("choose")}
                >
                  Choose from My styles
                </button>
              </>
            )}
          </div>
        ) : (
          <div className="catalog">
            {results.map((item) => (
              <article className="style-card" key={item.id}>
                <button
                  className="style-summary"
                  aria-label={"View " + item.title}
                  onClick={() => open({ review: item.id })}
                >
                  {item.images.length ? (
                    <span className="style-cover">
                      <img alt="" loading="lazy" src={item.images[0]} />
                    </span>
                  ) : (
                    <span
                      className="style-symbol community-poster"
                      data-tone={item.title.codePointAt(0)! % 4}
                    >
                      <span>{item.title}</span>
                    </span>
                  )}
                  <span className="style-copy">
                    <b>{item.title}</b>
                    <span>
                      {item.summary ||
                        item.detail ||
                        (item.images.length === 1
                          ? "1 still image"
                          : item.images.length + " still images")}
                    </span>
                  </span>
                </button>
                <div className="style-actions">
                  <small className="style-meta">
                    <span title={"@" + item.author}>
                      <span>@{item.author}</span>
                    </span>
                  </small>
                  {savedCopy(item) && (
                    <span className="community-saved">
                      <Icon icon={Tick02Icon} size={14} />
                      Saved
                    </span>
                  )}
                  <LikeButton item={item} offline={offline} onLike={like} />
                </div>
              </article>
            ))}
          </div>
        )}
        {(status === "CanLoadMore" || status === "LoadingMore") && (
          <button
            className="pill community-more"
            disabled={status === "LoadingMore"}
            onClick={() => loadMore(18)}
          >
            Load more
          </button>
        )}
      </div>
      {screen && (
        <WorkspacePage close={close}>
          <div
            key={heading}
            className={
              "stylebook community-task" +
              (auth
                ? " signing-in"
                : publishing
                  ? " style-editor"
                  : reviewing
                    ? " reading-style"
                    : "")
            }
            role="region"
            aria-label="Community styles"
          >
            <div>
              <div className="row">
                <h2>{heading}</h2>
                <button
                  autoFocus={!!post && !auth}
                  aria-label="Close Community page"
                  disabled={busy}
                  onClick={close}
                >
                  <Icon icon={Cancel01Icon} size={17} />
                </button>
              </div>
              {offline && (
                <p role="status">Community is offline. Reconnecting…</p>
              )}
              {auth ? (
                user === undefined ? (
                  !offline && <p>Connecting…</p>
                ) : (
                  <CommunityAccount done={signedIn} />
                )
              ) : publishing && user ? (
                <Publish
                  style={publishing}
                  user={user}
                  busy={busy}
                  working={working}
                  close={close}
                  done={(id) => {
                    rememberSource(id, publishing)
                    sort("newest")
                    filter("")
                    finish()
                    announce("Published to Community")
                    box.current
                      ?.closest(".community")
                      ?.querySelector(".page-results")
                      ?.scrollTo(0, 0)
                  }}
                />
              ) : screen === "choose" ? (
                <ChooseStyle choose={(style) => show({ publish: style })} />
              ) : post ? (
                <CommunityDetail
                  post={post}
                  local={local}
                  canUse={canUse}
                  heart={
                    <LikeButton item={post} offline={offline} onLike={like} />
                  }
                  problem={problem}
                  busy={busy}
                  offline={offline}
                  removing={removing}
                  onConfirm={confirm}
                  onRemove={() => remove(post)}
                  onSave={(use) => save(post, use)}
                  close={close}
                />
              ) : (
                <p>This style is no longer in the feed.</p>
              )}
            </div>
          </div>
        </WorkspacePage>
      )}
    </div>
  )
}

function CommunityDetail({
  post,
  local,
  canUse,
  heart,
  problem,
  busy,
  offline,
  removing,
  onConfirm,
  onRemove,
  onSave,
  close,
}: {
  post: Post
  local?: Style
  canUse: boolean
  heart: ReactNode
  problem: string
  busy: boolean
  offline: boolean
  removing: boolean
  onConfirm: (value: boolean) => void
  onRemove: () => void
  onSave: (use: boolean) => void
  close: () => void
}) {
  return (
    <>
      <div className="community-content scroll-fade">
        <div className="row community-byline">
          <span>@{post.author}</span>
          {heart}
        </div>
        {post.summary && <p>{post.summary}</p>}
        {post.caption && <CaptionPreview {...post.caption} />}
        {post.images.map((src, i) => (
          <img
            className="community-image"
            key={src}
            alt={"Style reference " + (i + 1)}
            src={src}
          />
        ))}
        {post.links?.map((href) => (
          <button
            key={href}
            className="community-link"
            title={href}
            onClick={() => window.chop.openLink(href)}
          >
            <Icon icon={Link01Icon} size={15} />
            <span>{href}</span>
            <Icon icon={ArrowUpRight01Icon} size={14} />
          </button>
        ))}
        {post.detail && (
          <section>
            <h3>Style instructions</h3>
            <p className="community-detail">{post.detail}</p>
          </section>
        )}
      </div>
      {problem && <p role="alert">{problem}</p>}
      {removing ? (
        <>
          <p>
            Remove this style and its images from Community? Saved copies will
            stay in people’s libraries.
          </p>
          <div className="row community-footer">
            <button autoFocus disabled={busy} onClick={() => onConfirm(false)}>
              Cancel
            </button>
            <button
              className="community-danger"
              disabled={busy || offline}
              onClick={onRemove}
            >
              Unpublish style
            </button>
          </div>
        </>
      ) : (
        <>
          {local ? (
            <p role="status">
              {local.community?.id === post.id
                ? "Saved to My styles as "
                : "Original in My styles · "}
              <b>#{local.name}</b>
              {local.project && " in " + local.project}
            </p>
          ) : (
            <p>
              Review the instructions before saving. Your editing agent can read
              styles in your library.
            </p>
          )}
          <div className="row community-footer">
            {post.mine && (
              <button
                disabled={busy || offline}
                onClick={() => onConfirm(true)}
              >
                Unpublish…
              </button>
            )}
            {!local && (
              <button
                className={canUse ? "save-local" : "community-primary"}
                disabled={busy}
                onClick={() => onSave(false)}
              >
                {busy ? "Saving…" : "Save to My styles"}
              </button>
            )}
            {canUse && (
              <button
                className="community-primary"
                disabled={busy}
                onClick={() => onSave(true)}
              >
                {local ? "Use style" : "Save and use"}
              </button>
            )}
            {local && !canUse && <button onClick={close}>Done</button>}
          </div>
        </>
      )}
    </>
  )
}

function LikeButton({
  item,
  offline,
  onLike,
}: {
  item: Post
  offline: boolean
  onLike: (item: Post) => void
}) {
  const label = item.likes === 1 ? "1 like" : item.likes + " likes"
  return (
    <button
      className="community-heart"
      aria-pressed={item.liked}
      disabled={item.mine || offline}
      title={item.mine ? label : item.liked ? "Unlike" : "Like"}
      aria-label={
        item.mine
          ? label
          : (item.liked ? "Unlike " : "Like ") + item.title + ", " + label
      }
      onClick={() => onLike(item)}
    >
      <Icon icon={FavouriteIcon} size={16} strokeWidth={item.liked ? 3 : 1.7} />
      {item.likes}
    </button>
  )
}
