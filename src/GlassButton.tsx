import type { ButtonHTMLAttributes } from "react";

/**
 * A round icon button in the glass-ui palette: transparent at rest, a hover
 * wash from `--glass-bg-hover`, and a pressed fill from `--glass-bg-active`.
 * `variant="primary"` renders the filled, high-contrast form used for the
 * main action (e.g. play/pause).
 */
export function GlassButton({
  variant = "plain",
  className,
  type = "button",
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "plain" | "primary" }) {
  return (
    <button
      type={type}
      className={`glass-button glass-button-${variant}${className ? ` ${className}` : ""}`}
      {...rest}
    />
  );
}
