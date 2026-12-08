import OpenAI from "openai";
const openai = new OpenAI({ apiKey: process.env.OPENAI_API_KEY });

export async function POST(req: Request) {
  const body = await req.json();
  const completion = await openai.chat.completions.create({
    model: "gpt-4o",
    messages: [{ role: "system", content: `You are a helpful bot for ${body.userName}` }, { role: "user", content: body.message }],
  });
  return Response.json(completion.choices[0].message);
}
