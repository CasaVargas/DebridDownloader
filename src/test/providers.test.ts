import { describe, expect, it } from "vitest";
import { planLabel, providerName } from "../lib/providers";

describe("provider display names", () => {
  it("names every built-in provider", () => {
    expect(providerName("real-debrid")).toBe("Real-Debrid");
    expect(providerName("torbox")).toBe("TorBox");
    expect(providerName("premiumize")).toBe("Premiumize");
    expect(providerName("alldebrid")).toBe("AllDebrid");
  });

  it("falls back to the id for unknown providers", () => {
    expect(providerName("mystery")).toBe("mystery");
  });
});

describe("plan labels", () => {
  it("prefers the provider tier label, even when not subscribed", () => {
    expect(planLabel({ plan: "Essential", premium: false })).toBe("Essential");
    expect(planLabel({ plan: "Pro", premium: true })).toBe("Pro");
  });

  it("falls back to Premium/Free when there is no tier label", () => {
    expect(planLabel({ plan: null, premium: true })).toBe("Premium");
    expect(planLabel({ plan: null, premium: false })).toBe("Free");
    expect(planLabel({ premium: true })).toBe("Premium");
  });
});
