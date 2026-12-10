import { type RefObject, useCallback, useLayoutEffect, useState } from "react";

/** Rows rendered above and below the visible ones, so fast scrolling doesn't show gaps. */
const OVERSCAN = 10;

/**
 * Renders only the rows of a fixed-height list that are in view, so a folder
 * with tens of thousands of entries stays responsive.
 * `inset` is the scroll container's top padding, which sits above the first row.
 */
export function useVirtualRows(container: RefObject<HTMLElement | null>, count: number, rowHeight: number, inset = 0) {
  const [viewport, setViewport] = useState({ top: 0, height: 0 });

  useLayoutEffect(() => {
    const element = container.current;
    if (!element) return;
    const update = () => setViewport({ top: element.scrollTop, height: element.clientHeight });
    update();
    const observer = new ResizeObserver(update);
    observer.observe(element);
    element.addEventListener("scroll", update, { passive: true });
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", update);
    };
  }, [container]);

  const first = Math.max(0, Math.floor((viewport.top - inset) / rowHeight) - OVERSCAN);
  const last = Math.min(count, Math.ceil((viewport.top - inset + viewport.height) / rowHeight) + OVERSCAN);

  /** Scrolls just enough to show the row at `index`. */
  const reveal = useCallback(
    (index: number) => {
      const element = container.current;
      if (!element) return;
      const top = inset + index * rowHeight;
      if (top < element.scrollTop) element.scrollTop = top;
      else if (top + rowHeight > element.scrollTop + element.clientHeight)
        element.scrollTop = top + rowHeight - element.clientHeight;
    },
    [container, rowHeight, inset],
  );

  return {
    first,
    last,
    /** Space that stands in for the rows above and below the rendered ones. */
    before: first * rowHeight,
    after: (count - last) * rowHeight,
    reveal,
  };
}
