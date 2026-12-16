export const PROVIDER_NAMES: Record<string, string> = {
  "real-debrid": "Real-Debrid",
  torbox: "TorBox",
  premiumize: "Premiumize",
  alldebrid: "AllDebrid",
};

export function providerName(id: string): string {
  return PROVIDER_NAMES[id] ?? id;
}

/** Tier label when the provider supplies one (e.g. TorBox "Essential"), else Premium/Free. */
export function planLabel(user: { plan?: string | null; premium: boolean }): string {
  return user.plan || (user.premium ? "Premium" : "Free");
}
