/* A test hook: drops a shown network banner (its state lives in the module `home/add-net-banner.ts`). */

import { useNetBanner } from "../home/add-net-banner.ts";

export function resetNetBanner() {
  useNetBanner().clear();
}
