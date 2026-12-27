import { getAuthUserId } from "@convex-dev/auth/server"
import { HOUR, RateLimiter } from "@convex-dev/rate-limiter"
import {
  paginationOptsValidator,
  paginationResultValidator,
} from "convex/server"
import { ConvexError, v } from "convex/values"
import { components, internal } from "./_generated/api"
import type { Id } from "./_generated/dataModel"
import {
  query,
  internalMutation,
  mutation,
  type QueryCtx,
} from "./_generated/server"
import { sharedFields } from "./schema"
import { viewer } from "./users"
import { styleHandle, styleTitle } from "../style-name.mjs"
import { maxDetail } from "../community-limits"

const limiter = new RateLimiter(components.rateLimiter, {
  publish: { kind: "token bucket", capacity: 6, rate: 12, period: HOUR },
})

function vote(ctx: QueryCtx, style: Id<"styles">, user: Id<"users">) {
  return ctx.db
    .query("likes")
    .withIndex("by_style_and_user", (q) =>
      q.eq("style", style).eq("user", user)
    )
    .unique()
}

const card = v.object({
  ...sharedFields,
  id: v.id("styles"),
  author: v.string(),
  images: v.array(v.string()),
  likes: v.number(),
  liked: v.boolean(),
  mine: v.boolean(),
})

export const feed = query({
  args: {
    order: v.union(
      v.literal("popular"),
      v.literal("newest"),
      v.literal("mine")
    ),
    search: v.string(),
    paginationOpts: paginationOptsValidator,
  },
  returns: paginationResultValidator(card),
  handler: async (ctx, { order, search, paginationOpts }) => {
    const user = await getAuthUserId(ctx)
    const mine = order === "mine"
    if (mine && !user) return { page: [], isDone: true, continueCursor: "" }
    const all = ctx.db.query("styles")
    const text = (search.slice(0, 100).match(/[\p{L}\p{N}]+/gu) ?? [])
      .slice(0, 16)
      .join(" ")
    const sorted = text
      ? all.withSearchIndex("search_styles", (q) => {
          const byText = q.search("searchText", text)
          return mine && user ? byText.eq("owner", user) : byText
        })
      : mine && user
        ? all.withIndex("by_owner", (q) => q.eq("owner", user)).order("desc")
        : order === "popular"
          ? all.withIndex("by_likes").order("desc")
          : all.order("desc")
    const result = await sorted.paginate({
      ...paginationOpts,
      maximumRowsRead: 60,
    })
    return {
      ...result,
      page: await Promise.all(
        result.page.map(async (s) => ({
          id: s._id,
          title: s.title,
          summary: s.summary,
          detail: s.detail,
          links: s.links ?? [],
          caption: s.caption,
          author: s.author,
          likes: s.likes,
          mine: user === s.owner,
          liked: !!user && !!(await vote(ctx, s._id, user)),
          images: await Promise.all(
            s.images.map(async (id) => (await ctx.storage.getUrl(id))!)
          ),
        }))
      ),
    }
  },
})

// Called before any image decoding, including on unsuccessful attempts.
export const checkPublish = internalMutation({
  args: {},
  returns: v.null(),
  handler: async (ctx) => {
    const user = await getAuthUserId(ctx)
    if (!user) throw new ConvexError("Sign in to publish a style.")
    const limit = await limiter.limit(ctx, "publish", { key: user })
    if (!limit.ok)
      throw new ConvexError("Too many uploads. Try again in a few minutes.")
    return null
  },
})

// Only the image processor can write a post. Storage and metadata commit together.
export const insert = internalMutation({
  args: { ...sharedFields, images: v.array(v.bytes()) },
  returns: v.id("styles"),
  handler: async (ctx, args) => {
    const account = await viewer(ctx)
    if (!account) throw new ConvexError("Sign in to publish a style.")
    const { userId: owner, name: author } = account
    const title = styleTitle(args.title)
    const summary = args.summary.trim()
    const detail = args.detail.trim()
    const handle = styleHandle(title).toLowerCase()
    if (
      !handle ||
      title.length > 48 ||
      summary.length > 240 ||
      detail.length > maxDetail
    )
      throw new ConvexError(
        "Check the name, description and instruction lengths."
      )
    if (!detail && !args.images.length && !args.links?.length)
      throw new ConvexError("Include instructions, a link or an image.")
    const existing = await ctx.db
      .query("styles")
      .withIndex("by_owner_and_handle", (q) =>
        q.eq("owner", owner).eq("handle", handle)
      )
      .unique()
    if (existing)
      throw new ConvexError(
        "You’ve already shared this name. Rename the copy or unpublish the original."
      )
    const images = await Promise.all(
      args.images.map((bytes) =>
        ctx.storage.store(new Blob([bytes], { type: "image/webp" }))
      )
    )
    return await ctx.db.insert("styles", {
      owner,
      author,
      title,
      handle,
      summary,
      detail,
      images,
      links: args.links,
      caption: args.caption,
      likes: 0,
      searchText: [title, author, summary, detail].join(" "),
    })
  },
})

export const setLike = mutation({
  args: { id: v.id("styles"), liked: v.boolean() },
  returns: v.null(),
  handler: async (ctx, { id, liked }) => {
    const user = await getAuthUserId(ctx)
    if (!user) throw new ConvexError("Sign in to like a style.")
    const style = await ctx.db.get("styles", id)
    if (!style || style.owner === user)
      throw new ConvexError("You can only like other people’s styles.")
    const current = await vote(ctx, id, user)
    if (liked === !!current) return null
    if (current) await ctx.db.delete("likes", current._id)
    else await ctx.db.insert("likes", { style: id, user })
    await ctx.db.patch("styles", id, { likes: style.likes + (liked ? 1 : -1) })
    return null
  },
})

export const unpublish = mutation({
  args: { id: v.id("styles") },
  returns: v.null(),
  handler: async (ctx, { id }) => {
    const user = await getAuthUserId(ctx)
    const style = await ctx.db.get("styles", id)
    if (!style || style.owner !== user)
      throw new ConvexError("Only the author can unpublish this style.")
    for (const image of style.images) await ctx.storage.delete(image)
    await ctx.db.delete("styles", id)
    if (style.likes)
      await ctx.scheduler.runAfter(0, internal.community.clearLikes, { id })
    return null
  },
})

export const clearLikes = internalMutation({
  args: { id: v.id("styles") },
  returns: v.null(),
  handler: async (ctx, { id }) => {
    const batch = await ctx.db
      .query("likes")
      .withIndex("by_style_and_user", (q) => q.eq("style", id))
      .take(200)
    for (const like of batch) await ctx.db.delete("likes", like._id)
    if (batch.length === 200)
      await ctx.scheduler.runAfter(0, internal.community.clearLikes, { id })
    return null
  },
})
