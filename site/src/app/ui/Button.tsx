import type { ButtonHTMLAttributes } from "react";

export type ButtonVariant = "primary" | "quiet" | "ghost";
export type ButtonSize = "sm" | "md" | "lg";

/** For links that look like buttons. */
export const buttonClass = (variant: ButtonVariant = "quiet", size: ButtonSize = "md") =>
  `ui-btn ui-btn-${variant}${size === "md" ? "" : ` ui-btn-${size}`}`;

export function Button({ variant, size, className = "", type = "button", ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: ButtonVariant; size?: ButtonSize }) {
  return <button type={type} className={`${buttonClass(variant, size)} ${className}`} {...props} />;
}
