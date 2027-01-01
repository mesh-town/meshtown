/* The port number at the end of an address such as `127.0.0.1:7777`. */

export function portOf(address: unknown): number | undefined {
  if (typeof address !== "string") return undefined;
  const m = /:(\d+)$/.exec(address);
  return m ? parseInt(m[1], 10) : undefined;
}
