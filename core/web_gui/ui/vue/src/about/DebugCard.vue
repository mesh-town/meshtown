<script setup lang="ts">
// The Debug block of About, in the phone and TV apps: share the report with the log, and choose which members may read it.
// A TV has nothing to share a file with.
import { computed, inject } from "vue";
import Stack from "../common/ui/Stack.vue";
import { navigateTo } from "../common/navigate.ts";
import { targetSlots } from "../core/save-config.ts";
import { STORE_KEY } from "../core/store.ts";
import { getToken } from "../core/token.ts";
import { inAppPage, inTvPage } from "../home/browser/browser-setup.ts";
import { reportUrl } from "../log/log-view.ts";
import { ABOUT_DEBUG_HINT, ABOUT_DEBUG_TITLE, ABOUT_SHARE_LOG } from "./about-texts.ts";
import LogReaders from "./LogReaders.vue";

const store = inject(STORE_KEY)!;
const inApp = inAppPage();
const canShare = !inTvPage();
// Only the towns that hold a key: the node drops the list of a town when this device joins it.
const towns = computed(() => targetSlots(store));
const shown = computed(() => inApp && (canShare || towns.value.length > 0));

function share(): void {
  navigateTo(reportUrl(getToken()));
}
</script>

<template>
  <div v-if="shown" class="card" id="about-debug">
    <h2>{{ ABOUT_DEBUG_TITLE }}</h2>
    <Stack gap="l">
      <div v-if="canShare">
        <div class="btn-row">
          <button type="button" class="btn" id="about-share-log" @click="share">{{ ABOUT_SHARE_LOG }}</button>
        </div>
        <p class="hint">{{ ABOUT_DEBUG_HINT }}</p>
      </div>
      <LogReaders v-for="slot in towns" :key="slot" :slot-id="slot" :many="towns.length > 1" />
    </Stack>
  </div>
</template>
