<script setup lang="ts">
// The strip on a page opened on this computer while the local network can reach it and the owner has not chosen yet.
// Two buttons save `web.access`.
import { computed, inject, ref } from "vue";
import { errReason } from "../common/words.ts";
import { saveConfigFields } from "../core/save-config.ts";
import { STORE_KEY } from "../core/store.ts";
import { ACCESS_BANNER_TEXT, ACCESS_KEEP_LAN, ACCESS_LATER, ACCESS_ONLY_HERE, accessSaveError } from "./access-texts.ts";
import { SHELL_NO_STORE } from "./shell-texts.ts";

const injected = inject(STORE_KEY);
if (!injected) throw new Error(SHELL_NO_STORE);
const store = injected;
const done = ref(false);
const error = ref("");
const shown = computed(() => {
  const web = store.state?.web;
  const node = store.state?.node;
  if (done.value || !web || web.access_chosen !== false || web.access !== "localnet") return false;
  return node?.via_iface == null && (node?.networks ?? []).some((n) => n.open);
});

async function choose(access: "localhost" | "localnet") {
  error.value = "";
  const res = await saveConfigFields(store, { "web.access": access });
  if (res.ok) done.value = true;
  else error.value = accessSaveError(errReason(res.error));
}
</script>

<template>
  <div v-if="shown" id="access-banner" class="warn-strip notice-banner" role="alert">
    <p class="notice-line">{{ ACCESS_BANNER_TEXT }} {{ ACCESS_LATER }}</p>
    <p class="notice-line">
      <button type="button" class="btn btn-sm" id="access-only-here" @click="choose('localhost')">{{ ACCESS_ONLY_HERE }}</button>
      <button type="button" class="btn btn-sm" id="access-keep-lan" @click="choose('localnet')">{{ ACCESS_KEEP_LAN }}</button>
    </p>
    <p v-if="error" class="notice-line" id="access-error">{{ error }}</p>
  </div>
</template>
