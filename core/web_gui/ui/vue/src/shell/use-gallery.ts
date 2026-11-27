/* The component gallery route: `#ui-gallery` shows the kit's showcase instead of the sections. */

import { onMounted, onUnmounted, ref } from "vue";
import type { Ref } from "vue";
import { defaultShellDeps } from "./shell-deps.ts";
import type { ShellDeps } from "./shell-deps.ts";

export const GALLERY_HASH = "#ui-gallery";

export function useGallery(deps: ShellDeps = defaultShellDeps): Ref<boolean> {
  const open = ref(deps.hash === GALLERY_HASH);
  const onHash = (): void => { open.value = deps.hash === GALLERY_HASH; };
  onMounted(() => deps.win?.addEventListener("hashchange", onHash));
  onUnmounted(() => deps.win?.removeEventListener("hashchange", onHash));
  return open;
}
