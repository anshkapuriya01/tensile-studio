"use client";
import DOMPurify from "isomorphic-dompurify";
import { createClient } from "@supabase/supabase-js";

export const supabase = createClient(process.env.NEXT_PUBLIC_SUPABASE_URL!, process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY!);

export function Comment({ comment }: { comment: { html: string; text: string } }) {
  return (
    <>
      <p>{comment.text}</p>
      <div dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(comment.html) }} />
    </>
  );
}
