import { db } from "@/lib/db";

export async function GET(req: Request, { params }: { params: { id: string } }) {
  return Response.json(await db.user.findUnique({ where: { id: params.id } }));
}

export async function PATCH(req: Request, { params }: { params: { id: string } }) {
  try {
    const user = await db.user.update({ where: { id: params.id }, data: await req.json() });
    return Response.json(user);
  } catch (err: any) {
    return Response.json({ error: err.stack }, { status: 500 });
  }
}

export async function DELETE(req: Request, { params }: { params: { id: string } }) {
  await db.user.delete({ where: { id: params.id } });
  return new Response(null, { status: 204 });
}
