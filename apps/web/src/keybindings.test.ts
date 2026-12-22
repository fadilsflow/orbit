import { shortcutDefaults } from "@orbit/contracts/ade";
import { expect, it } from "vite-plus/test";
import { shortcutAction } from "./keybindings.ts";

const key = (value: string, modifiers: Partial<KeyboardEvent> = {}) => ({
  key: value,
  code: "Key" + value.toUpperCase(),
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  getModifierState: () => false,
  ...modifiers,
});

it("distinguishes macOS split shortcuts from shell control input", () => {
  expect(shortcutAction(key("t", { ctrlKey: true }), shortcutDefaults, true)).toBe("newSession");
  expect(shortcutAction(key("d", { metaKey: true }), shortcutDefaults, true)).toBe("splitRight");
  expect(shortcutAction(key("D", { metaKey: true, shiftKey: true }), shortcutDefaults, true)).toBe(
    "splitDown",
  );
  expect(shortcutAction(key("d", { ctrlKey: true }), shortcutDefaults, true)).toBeUndefined();
});

it("handles tab cycling, shifted platform bindings, and AltGraph", () => {
  expect(shortcutAction(key("Tab", { ctrlKey: true }), shortcutDefaults, false)).toBe("recentTab");
  expect(shortcutAction(key("D", { ctrlKey: true, shiftKey: true }), shortcutDefaults, false)).toBe(
    "splitRight",
  );
  expect(shortcutAction(key("D", { altKey: true, shiftKey: true }), shortcutDefaults, false)).toBe(
    "splitDown",
  );
  expect(
    shortcutAction(
      key("d", { metaKey: true, getModifierState: (name) => name === "AltGraph" }),
      shortcutDefaults,
      true,
    ),
  ).toBeUndefined();
});

it("uses physical bracket keys for tab cycling and retains the Page Down alias", () => {
  expect(
    shortcutAction(
      key("{", { metaKey: true, shiftKey: true, code: "BracketLeft" }),
      shortcutDefaults,
      true,
    ),
  ).toBe("previousTab");
  expect(
    shortcutAction(
      key("}", { metaKey: true, shiftKey: true, code: "BracketRight" }),
      shortcutDefaults,
      true,
    ),
  ).toBe("nextTab");
  expect(shortcutAction(key("PageDown", { ctrlKey: true }), shortcutDefaults, true)).toBe(
    "nextTab",
  );
  expect(
    shortcutAction(key("ArrowLeft", { metaKey: true, altKey: true }), shortcutDefaults, true),
  ).toBe("workspaceBack");
});

it("binds Command+R for tab rename and keeps Control+R available to the shell", () => {
  expect(shortcutAction(key("r", { metaKey: true }), shortcutDefaults, true)).toBe("renameTab");
  expect(shortcutAction(key("r", { ctrlKey: true }), shortcutDefaults, true)).toBeUndefined();
  expect(shortcutAction(key("r", { ctrlKey: true }), shortcutDefaults, false)).toBeUndefined();
});

it("binds Command+, on macOS and Ctrl+, elsewhere to open settings", () => {
  expect(shortcutAction(key(",", { metaKey: true, code: "Comma" }), shortcutDefaults, true)).toBe(
    "settings",
  );
  expect(shortcutAction(key(",", { ctrlKey: true, code: "Comma" }), shortcutDefaults, false)).toBe(
    "settings",
  );
});
