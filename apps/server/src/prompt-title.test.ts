import { expect, it } from "vite-plus/test";
import { promptFromHook, titleFromPrompt } from "./prompt-title.ts";

it("uses the supported provider events and skips Antigravity subagents", () => {
  expect(promptFromHook({ hook_event_name: "UserPromptSubmit", prompt: "Update tests" })).toBe(
    "Update tests",
  );
  expect(
    promptFromHook({
      hookEventName: "PreInvocation",
      rootConversationId: "a",
      conversationId: "a",
      lastUserInput: "Rename project",
    }),
  ).toBe("Rename project");
  expect(
    promptFromHook({
      hookEventName: "PreInvocation",
      rootConversationId: "a",
      conversationId: "b",
      lastUserInput: "Internal agent input",
    }),
  ).toBeUndefined();
  expect(promptFromHook({ hook_event_name: "Stop", prompt: "Output" })).toBeUndefined();
});

it("uses a bounded, single-line title and skips slash commands", () => {
  expect(titleFromPrompt(" \n Fix the flaky \t test ")).toBe("Fix the flaky test");
  expect(titleFromPrompt("/help")).toBeUndefined();
  expect(Array.from(titleFromPrompt("🧪".repeat(100)) ?? "")).toHaveLength(64);
});
