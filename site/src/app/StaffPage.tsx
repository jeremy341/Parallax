import { useEffect, useRef, useState, type SyntheticEvent } from "react";
import { Gate, Shell } from "./Shell";
import { isDemo, useMe } from "./api";
import { buttonClass } from "./ui/Button";
import { PageSkeleton } from "./ui/Skeleton";

type Section = "admin" | "review";

export default function StaffPage({ section }: { section: Section }) {
  const account = useMe();
  return (
    <Shell staffPage={section} account={account}>
      <Gate load={account}>
        {({ user }) => {
          const allowed = !isDemo() && (user?.role === "admin" || (section === "review" && user?.role === "reviewer"));
          return allowed ? <StaffFrame section={section} /> : (
            <div className="ui-widget mx-auto mt-16 max-w-[480px] items-center !p-8 text-center">
              <h1 className="ui-page-title">Nothing here</h1>
              <p className="mt-2 text-dim">This page is only available to authorized staff.</p>
            </div>
          );
        }}
      </Gate>
    </Shell>
  );
}

function StaffFrame({ section }: { section: Section }) {
  const [state, setState] = useState<"loading" | "ready" | "error">("loading");
  const [height, setHeight] = useState(680);
  const cleanup = useRef<(() => void) | undefined>(undefined);
  const title = section === "admin" ? "Admin" : "Review";

  useEffect(() => () => cleanup.current?.(), []);

  function loaded(event: SyntheticEvent<HTMLIFrameElement>) {
    cleanup.current?.();
    const frame = event.currentTarget;
    const child = frame.contentWindow;
    const root = frame.contentDocument?.querySelector<HTMLElement>("[data-staff-content]");
    // Refuse to display sign-in, error or unrelated documents that did not render the staff surface.
    if (!child || !root) {
      setState("error");
      return;
    }

    const resize = () => {
      // Measure the content, not the iframe viewport, so the frame can shrink again.
      setHeight(Math.ceil(root.getBoundingClientRect().height));
    };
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
          // The frame may have since moved to another address.
        }
      });
    };
    child.addEventListener("hashchange", scrollToAnchor);
    cleanup.current = () => {
      observer.disconnect();
      try { child.removeEventListener("hashchange", scrollToAnchor); } catch { /* The frame may be blocked. */ }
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
          <p className="mt-2 text-dim">Reload this page to retry or sign in again if your session expired.</p>
        </div>
        <a className={buttonClass("primary", "lg")} href={`/app/${section}/`}>Try again</a>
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
        src={`/${section}`}
        onLoad={loaded}
      />
    </>
  );
}
