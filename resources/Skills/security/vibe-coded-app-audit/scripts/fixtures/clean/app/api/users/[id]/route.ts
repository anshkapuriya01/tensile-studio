import { z } from "zod";
import { auth } from "@/auth";
import { db } from "@/lib/db";

const Update = z.object({ name: z.string().max(80) }).strict();

export async function PATCH(req: Request, { params }: { params: { id: string } }) {
  const session = await auth();
  if (!session || session.user.id !== params.id) return new Response(null, { status: 404 });
  const input = Update.parse(await req.json());
  try {
    return Response.json(await db.user.update({ where: { id: session.user.id }, data: input }));
  } catch (err) {
    console.error(err);
    return Response.json({ error: "Internal error" }, { status: 500 });
  }
}
