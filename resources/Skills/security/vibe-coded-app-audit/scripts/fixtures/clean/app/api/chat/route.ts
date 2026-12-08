import OpenAI from "openai";
import { auth } from "@/auth";
import { ratelimit } from "@/lib/ratelimit";
const openai = new OpenAI({ apiKey: process.env.OPENAI_API_KEY });

export async function POST(req: Request) {
  const session = await auth();
  if (!session) return new Response(null, { status: 401 });
  const { success } = await ratelimit.limit(session.user.id);
  if (!success) return new Response(null, { status: 429 });
  const { message } = await req.json();
  const completion = await openai.chat.completions.create({
    model: "gpt-4o-mini",
    max_tokens: 500,
    messages: [{ role: "system", content: "You are a helpful assistant." }, { role: "user", content: String(message).slice(0, 4000) }],
  });
  return Response.json(completion.choices[0].message);
}
