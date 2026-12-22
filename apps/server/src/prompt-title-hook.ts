import { readPromptHook, titleFromPrompt } from "./prompt-title.ts";
import { firstAntigravityPrompt } from "./antigravity-prompt.ts";

const source = process.argv[2];
const native = source === "antigravity";
const provider = native || source === "claude" ? source : undefined;
const hookName = process.argv[3];
// Antigravity expects a valid empty JSON reply. Write it before reading the event.
if (native) process.stdout.write(hookName === "Stop" ? '{"decision":""}\n' : "{}\n");

const {
  ORBIT_PROMPT_PORT: port,
  ORBIT_PROMPT_SESSION: sessionId,
  ORBIT_PROMPT_TOKEN: token,
} = process.env;
if (
  port &&
  /^\d{1,5}$/.test(port) &&
  Number(port) > 0 &&
  Number(port) <= 65535 &&
  sessionId &&
  token
) {
  try {
    const event = await readPromptHook(process.stdin, native, hookName).finally(() =>
      process.stdin.destroy(),
    );
    const prompt = (event && (await firstAntigravityPrompt(event))) ?? event?.prompt;
    const title = prompt && titleFromPrompt(prompt);
    const nativeSessionId =
      event?.nativeSessionId && /^[a-zA-Z0-9_-]{8,128}$/.test(event.nativeSessionId)
        ? event.nativeSessionId
        : undefined;
    if (title || (provider && event?.activity !== undefined) || (provider && nativeSessionId)) {
      const response = await fetch(`http://127.0.0.1:${port}/api/hooks/prompt-title`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({
          sessionId,
          token,
          title,
          provider,
          cwd: event?.cwd,
          activity: provider ? event?.activity : undefined,
          nativeSessionId: provider ? nativeSessionId : undefined,
        }),
        signal: AbortSignal.timeout(1000),
        redirect: "error",
      });
      if (!response.ok)
        console.error(`Orbit could not update the agent session (HTTP ${response.status})`);
    }
  } catch {
    console.error("Orbit could not read or update the agent session");
  }
}
