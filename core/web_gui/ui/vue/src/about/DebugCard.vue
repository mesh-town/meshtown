<script setup lang="ts">
// The Debug block of About: the phone app shares the report with the log. A TV has nothing to share it with.
import { navigateTo } from "../common/navigate.ts";
import { getToken } from "../core/token.ts";
import { inAppPage, inTvPage } from "../home/browser/browser-setup.ts";
import { reportUrl } from "../log/log-view.ts";
import { ABOUT_DEBUG_HINT, ABOUT_DEBUG_TITLE, ABOUT_SHARE_LOG } from "./about-texts.ts";

const shown = inAppPage() && !inTvPage();

function share(): void {
  navigateTo(reportUrl(getToken()));
}
</script>

<template>
  <div v-if="shown" class="card" id="about-debug">
    <h2>{{ ABOUT_DEBUG_TITLE }}</h2>
    <div class="btn-row">
      <button type="button" class="btn" id="about-share-log" @click="share">{{ ABOUT_SHARE_LOG }}</button>
    </div>
    <p class="hint">{{ ABOUT_DEBUG_HINT }}</p>
  </div>
</template>
