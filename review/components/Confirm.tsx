"use client";

// A button that asks first, in a dialog on the page.
import { useId, useRef, type ReactNode } from "react";
import { Button } from "./ui";

export function Confirm({ label, name, title, ask, yes = label, variant = "outline", small = true, disabled, ready = true, onYes, children }: {
  label: string;
  /** What a screen reader calls the button, when the label alone does not say which. */
  name?: string;
  title: string;
  ask: string;
  yes?: string;
  variant?: "primary" | "outline" | "ghost" | "danger";
  small?: boolean;
  disabled?: boolean;
  /** False while something inside the dialog is still missing. */
  ready?: boolean;
  onYes: () => void;
  /** Extra fields inside the dialog. */
  children?: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const id = useId();
  const close = () => dialog.current?.close();
  return (
    <>
      <Button variant={variant} small={small} disabled={disabled} aria-label={name} onClick={() => dialog.current?.showModal()}>{label}</Button>
      <dialog ref={dialog} className="hc-dialog" aria-labelledby={id}>
        {/* Not a form: these buttons are often inside one already. */}
        <div className="rv-ask">
          <h2 id={id} className="hc-heading">{title}</h2>
          <p>{ask}</p>
          {children}
          <div className="rv-actions rv-ask-buttons">
            <Button variant="ghost" onClick={close}>Cancel</Button>
            <Button variant={variant === "danger" ? "danger" : "primary"} disabled={!ready} onClick={() => { close(); onYes(); }}>{yes}</Button>
          </div>
        </div>
      </dialog>
    </>
  );
}
