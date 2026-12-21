import type { ReactNode } from "react";

const glyphs = {
  orbit: (
    <>
      <circle cx="12" cy="12" r="7.7" />
      <ellipse cx="12" cy="12" rx="12" ry="4" transform="rotate(-36 12 12)" />
    </>
  ),
  portfolio: (
    <>
      <rect x="3" y="3" width="18" height="18" rx="3" />
      <path d="M3 9h18M9 9v12" />
    </>
  ),
  terminal: <path d="m4 7 5 5-5 5M12 17h8" />,
  panel: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2" />
      <path d="M9 4v16" />
    </>
  ),
  git: (
    <>
      <circle cx="6" cy="4" r="2" />
      <circle cx="6" cy="20" r="2" />
      <circle cx="18" cy="8" r="2" />
      <path d="M6 6v12m0-8c0-3 4-2 10-2" />
    </>
  ),
  history: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 6v6l4 2" />
    </>
  ),
  search: (
    <>
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="m16 16 5 5" />
    </>
  ),
  close: <path d="M18 6 6 18M6 6l12 12" />,
  plus: <path d="M12 5v14M5 12h14" />,
  code: <path d="m8 8-4 4 4 4m8-8 4 4-4 4m-3-11-2 14" />,
  back: <path d="m14 5-7 7 7 7" />,
  settings: (
    <>
      <circle cx="12" cy="12" r="3" />
      <path d="M10 2h4l.7 2.7 2 .9L19 4.3l2.7 3-1.5 2.3.6 1.7L23 12v3l-2.8.7-.8 1.5.7 2.2-3 2-2-1.5-1.6.4L13 22h-3l-.7-2.3-1.9-.8-2 1-2.6-2.8 1.1-2-.6-1.8L1 13v-3l2.6-.7.9-1.6-1-2L6 3.5l2 1.2 1.5-.6Z" />
    </>
  ),
} satisfies Record<string, ReactNode>;

export function WorkspaceIcon({ name }: { name: keyof typeof glyphs }) {
  return (
    <svg
      viewBox="0 0 24 24"
      stroke="currentColor"
      fill="none"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {glyphs[name]}
    </svg>
  );
}
