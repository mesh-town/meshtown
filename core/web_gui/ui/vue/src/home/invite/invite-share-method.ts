/* How the page hands the invite text to the system share sheet: a native bridge of the phone app first, then the browser
 * Web Share API; with neither there is no "Share invite…" button. */

export type ShareMethod = "bridge" | "web" | "none";

interface ShareHost {
  webkit?: { messageHandlers?: { share?: { postMessage?: (text: string) => void } } };
}

export function pickShareMethod(host: object = window, nav: object = navigator): ShareMethod {
  if (typeof (host as ShareHost).webkit?.messageHandlers?.share?.postMessage === "function") return "bridge";
  if (typeof (nav as { share?: unknown }).share === "function") return "web";
  return "none";
}

/** Share the text. Returns "done", "cancelled" (the user closed the sheet) or "failed". */
export async function shareInvite(text: string, host: object = window, nav: object = navigator): Promise<"done" | "cancelled" | "failed"> {
  const method = pickShareMethod(host, nav);
  try {
    if (method === "bridge") (host as ShareHost).webkit!.messageHandlers!.share!.postMessage!(text);
    else if (method === "web") await (nav as Navigator).share({ text });
    else return "failed";
    return "done";
  } catch (error) {
    return (error as { name?: string })?.name === "AbortError" ? "cancelled" : "failed";
  }
}
