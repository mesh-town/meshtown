<script setup lang="ts">
// The About section: name, version, site link, the update state and the ways to update.
import { computed, inject, toRef } from "vue";
import { NET_NAME } from "../common/words.ts";
import { STORE_KEY } from "../core/store.ts";
import { inAppPage } from "../home/browser/browser-setup.ts";
import { UPDATE_ANDROID_DOWNLOAD_URL, UPDATE_DOWNLOAD, UPDATE_DOWNLOAD_URL, updateAvailableText } from "../home/update-texts.ts";
import { useUpdateCheck } from "../home/use-update-check.ts";
import {
  ABOUT_CHECKING, ABOUT_CHECK_AGAIN, ABOUT_CHECK_FAILED, ABOUT_COMMANDS, ABOUT_COMMANDS_MANUAL, ABOUT_COMMANDS_TITLE, ABOUT_LATEST,
  ABOUT_NO_VERSION, ABOUT_SITE_URL, ABOUT_UPDATE, ABOUT_VERSION_LABEL,
} from "./about-texts.ts";
import DebugCard from "./DebugCard.vue";

const store = inject(STORE_KEY)!;
const { own, latest, newer, checked, refresh } = useUpdateCheck(toRef(store, "state"));
const android = inAppPage();
const href = android ? UPDATE_ANDROID_DOWNLOAD_URL : UPDATE_DOWNLOAD_URL;
const action = android ? ABOUT_UPDATE : UPDATE_DOWNLOAD;
const status = computed(() => {
  if (!checked.value) return ABOUT_CHECKING;
  if (latest.value === null) return ABOUT_CHECK_FAILED;
  if (newer.value !== null) return updateAvailableText(newer.value, own.value ?? ABOUT_NO_VERSION);
  return ABOUT_LATEST;
});
</script>

<template>
  <div class="card" id="about-card">
    <p id="about-name">{{ NET_NAME }}</p>
    <p id="about-version">{{ ABOUT_VERSION_LABEL }} {{ own ?? ABOUT_NO_VERSION }}</p>
    <p><a id="about-site" :href="ABOUT_SITE_URL" target="_blank" rel="noopener">{{ ABOUT_SITE_URL }}</a></p>
    <p id="about-status" role="status">{{ status }}</p>
    <div class="btn-row">
      <a v-if="newer !== null" class="btn btn-primary" id="about-update" :href="href" target="_blank" rel="noopener">{{ action }}</a>
      <button type="button" class="btn" id="about-check" @click="refresh">{{ ABOUT_CHECK_AGAIN }}</button>
    </div>
    <div v-if="!android" id="about-commands">
      <p class="hint">{{ ABOUT_COMMANDS_TITLE }}</p>
      <ul class="hint">
        <li v-for="[where, cmd] in ABOUT_COMMANDS" :key="where">{{ where }} — <code>{{ cmd }}</code></li>
      </ul>
      <p class="hint">{{ ABOUT_COMMANDS_MANUAL }}</p>
    </div>
  </div>
  <DebugCard />
</template>
