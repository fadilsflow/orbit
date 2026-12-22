import type { Readable } from "node:stream";
import type { AgentActivity } from "@orbit/contracts/domain";

export function titleFromPrompt(prompt: string) {
  const clean = prompt.replace(/[\p{Cc}\p{Cf}\p{Z}]+/gu, " ").trim();
  if (!clean || clean.startsWith("/")) return undefined;
  const characters = Array.from(clean);
  if (characters.length <= 64) return clean;
  const excerpt = characters.slice(0, 63).join("");
  const lastSpace = excerpt.lastIndexOf(" ");
  return (lastSpace > 36 ? excerpt.slice(0, lastSpace) : excerpt).trimEnd() + "…";
}

export function promptHookEvent(value: unknown, native = false, fallback = "PreInvocation") {
  if (!value || typeof value !== "object" || Array.isArray(value)) return;
  const data = value as Record<string, unknown>;
  const event = data.hookEventName ?? data.hook_event_name ?? (native ? fallback : undefined);
  const cwd = typeof data.cwd === "string" ? data.cwd : undefined;
  const nativeId =
    typeof data.session_id === "string"
      ? data.session_id
      : typeof data.sessionId === "string"
        ? data.sessionId
        : undefined;
  if (event === "UserPromptSubmit" && typeof data.prompt === "string")
    return {
      prompt: data.prompt,
      cwd,
      nativeSessionId: nativeId,
      activity: titleFromPrompt(data.prompt) ? ("working" as const) : undefined,
    };
  const conversation = data.conversationId ?? data.conversation_id;
  const root = data.rootConversationId ?? data.root_conversation_id;
  if (root !== undefined && root !== conversation) return;
  const conversationId = typeof conversation === "string" ? conversation : nativeId;
  const lifecycle = (activity: AgentActivity | null) => ({
    cwd,
    nativeSessionId: conversationId,
    activity,
    prompt: undefined,
  });
  if (event === "Stop") {
    if (data.fullyIdle === false || data.fully_idle === false) return lifecycle("working");
    const reason = data.terminationReason ?? data.termination_reason;
    return lifecycle(
      data.error || (typeof reason === "string" && reason.toLowerCase() === "error")
        ? "error"
        : "done",
    );
  }
  if (event === "SessionEnd") return lifecycle(null);
  if (event === "PermissionRequest") return lifecycle("waiting");
  if (event === "PostToolUse" || event === "PostToolUseFailure") return lifecycle("working");
  if (event !== "PreInvocation" && event !== "PostInvocation") return;
  const prompt = data.lastUserInput ?? data.last_user_input;
  const path = data.transcriptPath ?? data.transcript_path;
  const transcript =
    typeof path === "string" && typeof conversation === "string"
      ? { path, conversation }
      : undefined;
  return {
    prompt: typeof prompt === "string" ? prompt : undefined,
    cwd,
    nativeSessionId: conversationId,
    transcript,
    activity: event === "PreInvocation" ? ("working" as const) : undefined,
  };
}

export const promptFromHook = (value: unknown) => promptHookEvent(value)?.prompt;

export function readPromptHook(input: Readable, native: boolean, fallback?: string) {
  return new Promise<ReturnType<typeof promptHookEvent>>((resolve, reject) => {
    const chunks: Buffer[] = [];
    let bytes = 0;
    const close = () => {
      clearTimeout(timer);
      input.off("data", consume);
      input.off("end", end);
      input.off("error", fail);
      input.pause();
    };
    const finish = (event?: ReturnType<typeof promptHookEvent>) => {
      close();
      resolve(event);
    };
    const fail = (cause: Error) => {
      close();
      reject(cause);
    };
    const end = () => finish();
    const consume = (chunk: Buffer | string) => {
      const data = Buffer.from(chunk);
      bytes += data.length;
      if (bytes > 256 * 1024) return finish();
      chunks.push(data);
      const tail = data.toString("utf8").trimEnd();
      if (!tail.endsWith("}")) return;
      let value: unknown;
      try {
        value = JSON.parse(Buffer.concat(chunks).toString("utf8"));
      } catch {
        return;
      }
      finish(promptHookEvent(value, native, fallback));
    };
    // Some Antigravity hosts keep the pipe open until the hook exits.
    const timer = setTimeout(() => finish(), 1500);
    input.on("data", consume);
    input.once("end", end);
    input.once("error", fail);
  });
}
