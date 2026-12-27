import { describe, expect, it } from "vitest";
import { cn } from "@/lib/utils";

describe("cn", () => {
  it("lets the later conflicting utility win and drops falsy input", () => {
    expect(cn("p-2 text-sm", false, "p-4")).toBe("text-sm p-4");
  });
});
