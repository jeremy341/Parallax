// The search box's look into the queue.
import { ApiError } from "@/lib/api";
import { getApi } from "@/lib/server";

export async function GET(request: Request, { params }: { params: Promise<{ program: string }> }) {
  const { program } = await params;
  const q = new URL(request.url).searchParams.get("q")?.slice(0, 100) ?? "";
  try {
    const api = await getApi();
    const desk = await api.desk(program);
    const queue = await api.queue(program, { q, size: 8, show: desk.you.role === "fraud" ? "fraud" : "waiting" });
    return Response.json(queue.rows.map(({ id, title, username }) => ({ id, title, username })));
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    return Response.json({ error: error.message }, { status: error.status });
  }
}
