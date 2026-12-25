// Checks for what people type in Settings. No Svelte here, so tests are easy.

export type AddressField = "internetTestUrl" | "proxyTestUrl" | "networkConfigUrl" | "stunServer";

/** A web address, with or without http:// in front. */
export function isValidUrl(value: string): boolean {
  const address = value.trim();
  if (!address || (address.includes("://") && !/^https?:\/\//i.test(address))) return false;
  try {
    new URL(address.includes("://") ? address : `https://${address}`);
    return true;
  } catch {
    return false;
  }
}

/** `name:port` */
export function isValidStunServer(value: string): boolean {
  const match = value.trim().match(/^[a-zA-Z0-9._-]+:(\d+)$/);
  return match !== null && isValidListenPort(match[1]);
}

export function isValidListenPort(value: string): boolean {
  if (!/^\d+$/.test(value.trim())) return false;
  const port = Number(value);
  return port > 0 && port <= 65535;
}

/** What is wrong with a test address, or nothing when it can be used. */
export function addressProblem(field: AddressField, value: string): string | null {
  if (field === "stunServer") {
    return isValidStunServer(value) ? null : "Write it like stun.example.com:3478";
  }
  return isValidUrl(value) ? null : "Write it like https://example.com";
}
