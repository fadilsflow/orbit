const ink = "var(--orbit-block-ink)";
const quadrants = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];

function edgeGradient(direction: "bottom" | "right", fromStart: boolean, amount: number) {
  const stops = fromStart
    ? `${ink} ${amount}%, transparent ${amount}%`
    : `transparent ${100 - amount}%, ${ink} ${100 - amount}%`;
  return `linear-gradient(to ${direction}, ${stops})`;
}

export function blockGlyphFill(character: string) {
  const code = character.charCodeAt(0);
  if (code === 0x2580) return edgeGradient("bottom", true, 50);
  if (code >= 0x2581 && code <= 0x2588)
    return edgeGradient("bottom", false, (code - 0x2580) * 12.5);
  if (code >= 0x2589 && code <= 0x258f) return edgeGradient("right", true, (0x2590 - code) * 12.5);
  if (code === 0x2590) return edgeGradient("right", false, 50);
  if (code === 0x2594) return edgeGradient("bottom", true, 12.5);
  if (code === 0x2595) return edgeGradient("right", false, 12.5);
  const quadrant = quadrants[code - 0x2596];
  if (quadrant === undefined) return undefined;
  const stops = [2, 8, 4, 1].map(
    (bit, index) =>
      `${quadrant & bit ? ink : "transparent"} ${index * 90}deg ${(index + 1) * 90}deg`,
  );
  return `conic-gradient(${stops.join(", ")})`;
}

export function observeTerminalBlocks(mount: HTMLElement) {
  // Focus and selection replace DOM rows directly, outside xterm's public render event.
  const observer = new MutationObserver((records) => {
    const spans = new Set<HTMLElement>();
    function collect(span: Node) {
      if (
        span instanceof HTMLElement &&
        span.matches(".xterm-rows > div > span:not([data-orbit-block]):not(.xterm-cursor)")
      )
        spans.add(span);
    }
    for (const record of records) {
      for (const node of record.addedNodes) {
        if (!(node instanceof HTMLElement) || !node.isConnected) continue;
        if (node.localName === "span") collect(node);
        else for (const span of node.querySelectorAll(".xterm-rows > div > span")) collect(span);
      }
    }
    const fills = [...spans].flatMap((span) => {
      const text = span.textContent ?? "";
      const runs = Array.from(text.matchAll(/([\u2580-\u259f])\1*/g)).flatMap((match) => {
        const background = blockGlyphFill(match[0]);
        return background ? [{ text: match[0], offset: match.index, background }] : [];
      });
      return runs.length ? [{ span, text, runs, color: getComputedStyle(span).color }] : [];
    });
    for (const { span, text, runs, color } of fills) {
      function piece(value: string) {
        const segment = span.cloneNode(false) as HTMLElement;
        segment.textContent = value;
        return segment;
      }
      const pieces = document.createDocumentFragment();
      let offset = 0;
      // DOM rendering can merge runs with neighboring spaces, text or other block shapes.
      for (const run of runs) {
        if (run.offset > offset) pieces.append(piece(text.slice(offset, run.offset)));
        const segment = piece(run.text);
        segment.dataset.orbitBlock = "";
        segment.style.setProperty("--orbit-block-ink", color);
        segment.style.backgroundImage = run.background;
        segment.style.backgroundSize = `${100 / run.text.length}% 100%`;
        segment.style.backgroundRepeat = "repeat-x";
        segment.style.textDecorationColor = color;
        segment.style.color = "transparent";
        pieces.append(segment);
        offset = run.offset + run.text.length;
      }
      if (offset < text.length) pieces.append(piece(text.slice(offset)));
      span.replaceWith(pieces);
    }
  });
  observer.observe(mount, { childList: true, subtree: true });
  return () => observer.disconnect();
}
