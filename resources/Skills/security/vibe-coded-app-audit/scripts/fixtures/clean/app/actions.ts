"use server";
import { auth } from "@/auth";
import { db } from "@/lib/db";

export async function deletePost(id: string) {
  const session = await auth();
  if (!session) throw new Error("unauthorised");
  await db.post.deleteMany({ where: { id, authorId: session.user.id } });
}
