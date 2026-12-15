import type { ComponentPropsWithRef } from "react";
import { cva, type VariantProps } from "class-variance-authority";
import { clsx } from "clsx";
import { twMerge } from "tailwind-merge";

// Base Button do shadcn/ui, com variantes usadas no Alloy.
const buttonVariants = cva(
  "alloy-button inline-flex shrink-0 items-center justify-center gap-2 text-sm font-medium select-none",
  {
    variants: {
      variant: {
        outline: "border border-outline bg-surface px-3",
        ghost: "border border-transparent",
        // Confirmações primária e destrutiva dos diálogos (REF-030).
        primary: "alloy-confirm-primary border px-3",
        destructive: "alloy-confirm-destructive border px-3",
      },
      size: {
        icon: "size-9 rounded-control",
        default: "min-h-9 rounded-control",
      },
    },
    defaultVariants: { variant: "outline", size: "default" },
  },
);

type ButtonProps = ComponentPropsWithRef<"button"> &
  VariantProps<typeof buttonVariants>;

export function Button({
  className,
  variant,
  size,
  type = "button",
  ...props
}: ButtonProps) {
  return (
    <button
      data-slot="button"
      className={twMerge(clsx(buttonVariants({ variant, size }), className))}
      type={type}
      {...props}
    />
  );
}
