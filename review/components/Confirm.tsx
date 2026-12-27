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
  return (
    <>
      <Button variant={variant} small={small} disabled={disabled} aria-label={name} onClick={() => dialog.current?.showModal()}>{label}</Button>
      <dialog ref={dialog} className="hc-dialog" aria-labelledby={id}>
        <form className="rv-ask" method="dialog" onSubmit={(event) => {
          // The submitter says which button closed it.
          if ((event.nativeEvent as SubmitEvent).submitter?.getAttribute("value") === "yes") onYes();
        }}>
          <h2 id={id} className="hc-heading">{title}</h2>
          <p>{ask}</p>
          {children}
          <div className="rv-actions rv-ask-buttons">
            <Button type="submit" value="no" variant="ghost" formNoValidate>Cancel</Button>
            <Button type="submit" value="yes" variant={variant === "danger" ? "danger" : "primary"} disabled={!ready}>{yes}</Button>
          </div>
        </form>
      </dialog>
    </>
  );
}
