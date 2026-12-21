export function titleFromPrompt(prompt: string) {
  const clean = prompt.replace(/[\p{Cc}\p{Cf}\p{Z}]+/gu, " ").trim();
  if (!clean || clean.startsWith("/")) return undefined;
  const characters = Array.from(clean);
  if (characters.length <= 64) return clean;
  const excerpt = characters.slice(0, 63).join("");
  const lastSpace = excerpt.lastIndexOf(" ");
  return (lastSpace > 36 ? excerpt.slice(0, lastSpace) : excerpt).trimEnd() + "…";
}

export function promptFromHook(value: unknown) {
  if (!value || typeof value !== "object") return;
  if (
    "hook_event_name" in value &&
    value.hook_event_name === "UserPromptSubmit" &&
    "prompt" in value &&
    typeof value.prompt === "string"
  )
    return value.prompt;
  if (
    "hookEventName" in value &&
    value.hookEventName === "PreInvocation" &&
    "lastUserInput" in value &&
    typeof value.lastUserInput === "string" &&
    (!("rootConversationId" in value) ||
      ("conversationId" in value && value.rootConversationId === value.conversationId))
  )
    return value.lastUserInput;
}
