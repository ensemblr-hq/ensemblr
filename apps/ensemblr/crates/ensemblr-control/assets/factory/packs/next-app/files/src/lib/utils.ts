import { type ClassValue, clsx } from "clsx";
import { twMerge } from "tailwind-merge";

/**
 * Composes class names and resolves conflicting Tailwind utilities.
 *
 * @param inputs - Class names, arrays or condition objects, in precedence order.
 * @returns One class string; a later utility wins over an earlier conflicting one.
 */
export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
