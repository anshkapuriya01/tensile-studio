"use node"

import sharp from "sharp"
import { ConvexError, v } from "convex/values"
import { internal } from "./_generated/api"
import { action } from "./_generated/server"
import type { Id } from "./_generated/dataModel"
import { sharedFields } from "./schema"
import {
  maxBytes,
  maxImages,
  maxSide,
  maxLinkChars,
  maxSample,
} from "../community-limits"

// Never store the submitted bytes. Decode a single bounded frame and strip
// metadata, animation and any trailing data by encoding just its pixels.
async function still(bytes: ArrayBuffer) {
  const input = Buffer.from(bytes)
  const invalid = new ConvexError(
    "Choose a smaller still image. Videos and animations aren’t supported."
  )
  if (input.length > maxBytes || input.toString("latin1", 8, 12) !== "WEBP")
    throw invalid
  try {
    const image = sharp(input, {
      limitInputPixels: maxSide ** 2,
      failOn: "warning",
    })
    const { format, width, height, pages } = await image.metadata()
    if (
      format !== "webp" ||
      (pages && pages > 1) ||
      Math.max(width, height) > maxSide
    )
      throw invalid
    const output = await image.webp({ quality: 80 }).toBuffer()
    if (output.length > maxBytes) throw invalid
    return new Uint8Array(output).buffer
  } catch {
    throw invalid
  }
}

export const share = action({
  args: { ...sharedFields, images: v.array(v.bytes()) },
  returns: v.id("styles"),
  handler: async (ctx, args): Promise<Id<"styles">> => {
    if (args.images.length > maxImages)
      throw new ConvexError("Choose up to three still images.")
    const { links = [], caption } = args
    if (
      links.join("").length > maxLinkChars ||
      links.some((link) => {
        const url = URL.parse(link)
        return (
          !url ||
          !/^https?:$/.test(url.protocol) ||
          !!url.username ||
          !!url.password
        )
      })
    )
      throw new ConvexError("Check your reference links.")
    if (
      caption &&
      (caption.sample.length > maxSample ||
        Object.values(caption.look).some(
          (value) => value && value.length >= 512
        ))
    )
      throw new ConvexError("The caption sample is too large.")
    await ctx.runMutation(internal.community.checkPublish, {})
    const images = await Promise.all(args.images.map(still))
    return await ctx.runMutation(internal.community.insert, { ...args, images })
  },
})
