import { defineSchema, defineTable } from "convex/server"
import { v } from "convex/values"

export const sharedFields = {
  title: v.string(),
  summary: v.string(),
  detail: v.string(),
  links: v.optional(v.array(v.string())),
  caption: v.optional(
    v.object({
      sample: v.string(),
      look: v.object({
        fontFamily: v.optional(v.string()),
        fontSize: v.optional(v.string()),
        fontWeight: v.optional(v.string()),
        color: v.optional(v.string()),
        letterSpacing: v.optional(v.string()),
        textShadow: v.optional(v.string()),
        textAlign: v.optional(v.string()),
        lineHeight: v.optional(v.string()),
        top: v.optional(v.string()),
      }),
    })
  ),
}

export default defineSchema({
  users: defineTable({}),
  dailyExports: defineTable({
    day: v.string(),
    completed: v.number(),
    failed: v.number(),
  }).index("by_day", ["day"]),
  styles: defineTable({
    ...sharedFields,
    owner: v.id("users"),
    author: v.string(),
    handle: v.string(),
    searchText: v.string(),
    images: v.array(v.id("_storage")),
    likes: v.number(),
  })
    .index("by_likes", ["likes"])
    .index("by_owner", ["owner"])
    .index("by_owner_and_handle", ["owner", "handle"])
    .searchIndex("search_styles", {
      searchField: "searchText",
      filterFields: ["owner"],
    }),
  likes: defineTable({ style: v.id("styles"), user: v.id("users") }).index(
    "by_style_and_user",
    ["style", "user"]
  ),
})
