<script setup lang="ts">
// The two tabs of Diagnostics: Status and Log. A click writes the address, the shell reads the choice back from it.
import { diagHash } from "../shell/nav.ts";
import type { DiagTab } from "../shell/nav.ts";
import { DIAG_TABS_LABEL, DIAG_TAB_LOG, DIAG_TAB_STATUS } from "./diag-texts.ts";

defineProps<{ active: DiagTab }>();

const TABS: Array<{ id: DiagTab; label: string }> = [
  { id: "status", label: DIAG_TAB_STATUS },
  { id: "log", label: DIAG_TAB_LOG },
];

function open(tab: DiagTab): void {
  location.hash = diagHash(tab);
}
</script>

<template>
  <div class="home-tabs" id="diag-tabs" role="tablist" :aria-label="DIAG_TABS_LABEL">
    <button
      v-for="t in TABS"
      :id="'diag-tab-' + t.id"
      :key="t.id"
      type="button"
      class="home-tab"
      :class="{ active: active === t.id }"
      role="tab"
      :aria-selected="active === t.id ? 'true' : 'false'"
      @click="open(t.id)"
    >{{ t.label }}</button>
  </div>
</template>
