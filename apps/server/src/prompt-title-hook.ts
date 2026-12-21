import { promptFromHook, titleFromPrompt } from "./prompt-title.ts";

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
    const chunks: Buffer[] = [];
    let bytes = 0;
    for await (const chunk of process.stdin) {
      const data = Buffer.from(chunk);
      bytes += data.length;
      if (bytes > 256 * 1024) break;
      chunks.push(data);
    }
    const prompt =
      bytes <= 256 * 1024
        ? promptFromHook(JSON.parse(Buffer.concat(chunks).toString("utf8")))
        : undefined;
    const title = prompt && titleFromPrompt(prompt);
    if (title) {
      const response = await fetch(`http://127.0.0.1:${port}/api/hooks/prompt-title`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ sessionId, token, title }),
        signal: AbortSignal.timeout(1200),
        redirect: "error",
      });
      if (!response.ok)
        console.error(`Orbit could not save the terminal title (HTTP ${response.status})`);
    }
  } catch {
    // Naming is optional and must never block the provider from submitting the prompt.
    console.error("Orbit could not read or save the terminal title");
  }
}
