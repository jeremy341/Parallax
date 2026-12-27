// What every action answers with. The server checks the csrf value, the role and the input; this only carries it back.
import { revalidatePath } from "next/cache";
import { ApiError, type Api } from "../api";
import { getApi } from "../server";

export type Result<T> = { ok: true; data: T } | { ok: false; status: number; error: string; code: string | null };

export async function run<T>(change: (api: Api) => Promise<T>): Promise<Result<T>> {
  try {
    const data = await change(await getApi());
    revalidatePath("/", "layout");
    return { ok: true, data };
  } catch (error) {
    if (!(error instanceof ApiError)) throw error;
    // Someone else may have taken it: read it again. "changed" waits for the Reload button, or the form
    // that says so would be swapped out under the reviewer.
    if (error.status === 409 && error.code !== "changed") revalidatePath("/", "layout");
    return { ok: false, status: error.status, error: error.message, code: error.code };
  }
}
