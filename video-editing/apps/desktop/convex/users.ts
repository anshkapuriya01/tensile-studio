import { v } from "convex/values"
import { getAuthUserId } from "@convex-dev/auth/server"
import { components } from "./_generated/api"
import { internalMutation, query, type QueryCtx } from "./_generated/server"

export const createUser = internalMutation({
  args: {
    method: v.object({
      name: v.literal("usernamePassword"),
      profile: v.object({}),
    }),
  },
  returns: v.id("users"),
  handler: (ctx) => ctx.db.insert("users", {}),
})

export async function viewer(ctx: QueryCtx) {
  const userId = await getAuthUserId(ctx)
  if (!userId) return null
  const name = await ctx.runQuery(components.authUsername.public.getUsername, {
    userId,
  })
  return name ? { userId, name } : null
}

export const username = query({
  args: {},
  returns: v.union(v.string(), v.null()),
  handler: async (ctx) => (await viewer(ctx))?.name ?? null,
})
