/* Which screen to show: the shell, sign-in or the first password. The node status (`GET /api/auth/status`) is read
 * on mount; a 401 on any poller request (`conn.awaitingToken`) also leads to sign-in. If the status is not
 * received (no network) — the shell. The desktop window first asks the tray for a link: the shell stays for 5 s. */

import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import type { ComputedRef, Ref } from "vue";
import { getToken } from "../core/token.ts";
import type { Conn } from "../shell/conn.ts";
import { authStatus } from "./login-api.ts";
import type { AuthStatus } from "./login-api.ts";
import { askWindow, clearSignedOut } from "./window-sign-in.ts";

type Screen = "app" | "login" | "setup";

interface AuthDeps {
  authStatus: () => Promise<AuthStatus>;
  getToken: () => string;
  askWindow: () => boolean;
}

// The time the window has to load a new link.
const WINDOW_WAIT_MS = 5000;

interface Auth {
  screen: ComputedRef<Screen>;
  hasSession: ComputedRef<boolean>;
  noPassword: ComputedRef<boolean>;
  loggedIn: () => void;
  passwordSet: () => void;
  // The window asked for a link and waits for it: the shell stays, without the "old link" strip.
  signingIn: Ref<boolean>;
}

const defaultAuthDeps: AuthDeps = { authStatus, getToken: () => getToken(), askWindow };

// No session and no token to get one — sign-in only.
function needsLogin(status: AuthStatus | null, token: string): boolean {
  return status !== null && status.via === null && !token;
}

// Only a session from a temporary token, and only while there is no password.
function needsSetup(status: AuthStatus | null, passwordDone: boolean): boolean {
  return !passwordDone && status !== null && status.via === "temp" && !status.password_set;
}

function pick(status: Ref<AuthStatus | null>, conn: Conn, deps: AuthDeps, passwordDone: boolean): Screen {
  if (needsSetup(status.value, passwordDone)) return "setup";
  if (conn.awaitingToken) return "login";
  return needsLogin(status.value, deps.getToken()) ? "login" : "app";
}

// Each time the screen would become sign-in, ask once; while the window loads the link, the shell stays.
function useWindowWait(wanted: ComputedRef<Screen>, ask: () => boolean): Ref<boolean> {
  const waiting = ref(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = () => {
    clearTimeout(timer);
    waiting.value = false;
  };
  watch(wanted, (screen) => {
    if (screen !== "login") return stop();
    if (!ask()) return;
    waiting.value = true;
    timer = setTimeout(stop, WINDOW_WAIT_MS);
  }, { immediate: true, flush: "sync" });
  onUnmounted(stop);
  return waiting;
}

export function useAuth(conn: Conn, overrides: Partial<AuthDeps> = {}): Auth {
  const deps = { ...defaultAuthDeps, ...overrides };
  const status = ref<AuthStatus | null>(null);
  const passwordDone = ref(false);
  const wanted = computed(() => pick(status, conn, deps, passwordDone.value));
  const signingIn = useWindowWait(wanted, deps.askWindow);
  const screen = computed(() => (signingIn.value ? "app" : wanted.value));
  const hasSession = computed(() => status.value !== null && status.value.via !== null);
  const noPassword = computed(() => status.value !== null && status.value.password_set === false);
  onMounted(async () => {
    status.value = await deps.authStatus().catch(() => null);
  });
  const loggedIn = () => {
    clearSignedOut();
    status.value = { password_set: true, access: "localnet", listening: "localnet", ...status.value, via: "password" };
  };
  return { screen, hasSession, noPassword, loggedIn, passwordSet: () => { passwordDone.value = true; }, signingIn };
}
