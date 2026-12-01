/* Words of the "password not set yet" instructions on the sign-in screen. Pure functions: the host comes as a parameter
 * (`location.hostname`), no DOM needed. */

import { forDevice } from "../common/device.ts";
import { NOPW_RUN_LOCAL, nopwRunRemoteText } from "./login-texts.ts";

export const CMD_RESET = "meshtown password reset";
export const CMD_ROUTER = "meshtown password reset --config /etc/meshtown/config.json";

const LOCAL_HOSTS = ["localhost", "127.0.0.1", "::1", "[::1]"];

export function isLocalHost(host: string): boolean {
  return LOCAL_HOSTS.includes(host);
}


export function stepRunText(host: string): string {
  if (isLocalHost(host)) return forDevice(NOPW_RUN_LOCAL);
  return nopwRunRemoteText(host);
}

export function showRouterLine(host: string): boolean {
  return !isLocalHost(host);
}
