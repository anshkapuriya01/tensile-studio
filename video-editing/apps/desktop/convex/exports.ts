import { MINUTE, RateLimiter } from "@convex-dev/rate-limiter"
import { v } from "convex/values"
import { components } from "./_generated/api"
import { mutation } from "./_generated/server"

// Best-effort product counts only. No account, client ID, arbitrary dimensions,
// filenames, error strings or client-supplied timestamps.
const limiter = new RateLimiter(components.rateLimiter, {
  exports: { kind: "fixed window", rate: 300, period: MINUTE },
})
export const count = mutation({
  args: { succeeded: v.boolean() },
  returns: v.null(),
  handler: async (ctx, { succeeded }) => {
    if (!(await limiter.limit(ctx, "exports")).ok) return null
    const day = new Date().toISOString().slice(0, 10)
    const row = await ctx.db
      .query("dailyExports")
      .withIndex("by_day", (q) => q.eq("day", day))
      .unique()
    const totals = {
      completed: (row?.completed ?? 0) + Number(succeeded),
      failed: (row?.failed ?? 0) + Number(!succeeded),
    }
    if (row) await ctx.db.patch("dailyExports", row._id, totals)
    else await ctx.db.insert("dailyExports", { day, ...totals })
    return null
  },
})
