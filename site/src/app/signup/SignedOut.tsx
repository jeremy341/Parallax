// The signed-out screen of /app/: the whole window, on the same flat orange and pixels as the home page's hero.
// Presentation only. Where "Sign in" goes is decided by whoever renders this.
import { useEffect, useRef, useState } from "react";
import Logo from "../../components/Logo";
import { mountStage, type Stage } from "./stage";
import "./signup.css";

const LEAN = { leanX: 0.4, leanY: 1.5 };
const FLAT = { leanX: 0, leanY: 0 };

export function SignedOut({ next, heading = "Sign in to see your time", note = "Your dashboard is only shown to you." }: {
  next: string;
  heading?: string;
  note?: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const slot = useRef<HTMLDivElement>(null);
  const stage = useRef<Stage>(null);
  const [drawn, setDrawn] = useState(false);

  useEffect(() => {
    stage.current = mountStage(host.current!, { canvas: canvas.current!, slot: slot.current, field: "orange", ...LEAN });
    setDrawn(true);
    return () => stage.current?.destroy();
  }, []);

  // Pointing at the way in turns the mark flat on: the logo, exactly.
  const flat = () => stage.current?.set(FLAT);
  const lean = () => stage.current?.set(LEAN);

  return (
    <div className="signed-out" ref={host} data-drawn={drawn || undefined}>
      <canvas className="signed-out-field" aria-hidden="true" ref={canvas} />
      <header className="signed-out-top">
        <a className="signed-out-brand" href="/">
          <Logo className="signed-out-logo" />
          <span>Parallax</span>
        </a>
        <a className="signed-out-link" href="/docs/">Docs</a>
      </header>
      <div className="signed-out-body">
        <h1>
          {heading.split(" ").map((word, i) => (
            <span key={i}>
              <span className="signed-out-mask"><span style={{ animationDelay: `${120 + i * 70}ms` }}>{word}</span></span>{" "}
            </span>
          ))}
        </h1>
        <p className="signed-out-note">{note}</p>
        <div className="signed-out-actions">
          <a
            className="signed-out-go"
            href={`/auth/login?next=${encodeURIComponent(next)}`}
            onPointerEnter={flat}
            onPointerLeave={lean}
            onFocus={flat}
            onBlur={lean}
            onClick={(event) => stage.current?.ring(event.currentTarget)}
          >
            Sign in <span aria-hidden="true">→</span>
          </a>
          <a className="signed-out-link" href="/docs/install/">New here? Install Parallax</a>
        </div>
      </div>
      {/* Holds the mark's place. The flat logo stands in until the canvas has drawn. */}
      <div className="signed-out-mark" aria-hidden="true" ref={slot}>
        <Logo className="signed-out-still" />
      </div>
    </div>
  );
}
