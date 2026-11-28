import { useEffect, useRef, useState, type SyntheticEvent } from "react";
import { Button } from "./ui/Button";
import { PageSkeleton } from "./ui/Skeleton";

export function WorkspaceFrame({ title, src }: { title: string; src: string }) {
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [height, setHeight] = useState(680);
  const cleanup = useRef<() => void>(undefined);

  useEffect(() => () => cleanup.current?.(), []);

  function loaded(event: SyntheticEvent<HTMLIFrameElement>) {
    cleanup.current?.();
    const frame = event.currentTarget;
    const child = frame.contentWindow;
    const root = frame.contentDocument?.querySelector<HTMLElement>("[data-workspace-content]");
    if (!child || !root) {
      setState("error");
      return;
    }

    const resize = () => setHeight(Math.ceil(root.getBoundingClientRect().height));
    const observer = new ResizeObserver(resize);
    observer.observe(root);

    let scroll: number | undefined;
    const scrollToAnchor = () => {
      if (scroll !== undefined) window.cancelAnimationFrame(scroll);
      scroll = window.requestAnimationFrame(() => {
        try {
          const id = decodeURIComponent(child.location.hash.slice(1));
          if (id) root.ownerDocument.getElementById(id)?.scrollIntoView({ block: "start" });
        } catch {
          // The frame may have moved or the anchor may be malformed.
        }
      });
    };
    child.addEventListener("hashchange", scrollToAnchor);
    cleanup.current = () => {
      observer.disconnect();
      try { child.removeEventListener("hashchange", scrollToAnchor); } catch { /* The frame may have moved. */ }
      if (scroll !== undefined) window.cancelAnimationFrame(scroll);
    };
    resize();
    setState("ready");
    scrollToAnchor();
  }

  if (state === "error") {
    return (
      <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
        <div>
          <h1 className="ui-page-title">Couldn't open {title}</h1>
          <p className="mt-2 text-dim">If your session expired, reload the dashboard and sign in again.</p>
        </div>
        <Button variant="primary" onClick={() => setState("loading")}>Try again</Button>
      </div>
    );
  }

  return (
    <>
      {state === "loading" && <PageSkeleton />}
      <iframe
        className={state === "loading" ? "absolute h-px w-px opacity-0" : "block w-full border-0"}
        aria-hidden={state === "loading" || undefined}
        tabIndex={state === "loading" ? -1 : undefined}
        height={height}
        title={`Parallax ${title}`}
        src={src}
        onLoad={loaded}
      />
    </>
  );
}
