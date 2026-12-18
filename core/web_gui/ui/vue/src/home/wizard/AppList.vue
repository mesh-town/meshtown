<script setup lang="ts">
// Which apps go through the network when the VPN is on: all of them, or the list the user keeps here.
// Used in the wizard and on the node page; tells its parent whether the list is enough to turn the VPN on.
import { computed, inject, nextTick, onMounted, ref, watch } from "vue";
import {
  APPS_ADD, APPS_ADD_BY_NAME, APPS_ALL, APPS_BROWSE, APPS_INPUT_LABEL, APPS_INPUT_PLACEHOLDER, APPS_INPUT_PLACEHOLDER_LINUX, APPS_INPUT_PLACEHOLDER_MAC, APPS_NEED_ONE, APPS_ONLY, APPS_QUESTION, APPS_REMOVE,
} from "../../common/pac-texts.ts";
import { STORE_KEY } from "../../core/store.ts";
import { detectOs } from "../browser/browser-setup.ts";
import { appsMode } from "../apps-mode.ts";
import { fetchInstalledApps, saveApps, withApp, withoutApp } from "../app-list.ts";
import type { InstalledApp } from "../app-list.ts";
import AppPicker from "./AppPicker.vue";

const props = withDefaults(defineProps<{ needText?: string; idPrefix?: string; disabled?: boolean; hideQuestion?: boolean; labelledby?: string }>(), { needText: APPS_NEED_ONE, idPrefix: "", disabled: false, hideQuestion: false, labelledby: "" });
const emit = defineEmits<{ ready: [boolean] }>();
const store = inject(STORE_KEY)!;
const saved = store.config?.tunnel?.apps ?? [];
const only = ref(appsMode(store.config?.tunnel) === "selected");
const list = ref<string[]>([...saved]);
const typed = ref("");
const error = ref("");
const picker = ref<HTMLInputElement | null>(null);
const os = detectOs(typeof navigator === "undefined" ? "" : navigator.userAgent || "");
const PLACEHOLDERS: Record<string, string> = { mac: APPS_INPUT_PLACEHOLDER_MAC, linux: APPS_INPUT_PLACEHOLDER_LINUX };
const placeholder = PLACEHOLDERS[os] ?? APPS_INPUT_PLACEHOLDER;
const installed = ref<InstalledApp[]>([]);
const byName = ref(false);
const pickable = computed(() => installed.value.length > 0);
const typing = computed(() => !pickable.value || byName.value);
onMounted(async () => {
  installed.value = await fetchInstalledApps();
});
const pid = (id: string): string => props.idPrefix + id;
// The form opens under the picker, and the picker stays on the screen.
async function openByName(): Promise<void> {
  byName.value = true;
  await nextTick();
  document.getElementById(pid("app-name"))?.focus();
}
const ready = computed(() => !only.value || list.value.length > 0);
watch(ready, (v) => emit("ready", v), { immediate: true });

// Opening "Only the apps I choose" with an empty list writes nothing; removing the last app does (see remove).
async function save(): Promise<void> {
  if (only.value && list.value.length === 0) return;
  error.value = await saveApps(store, !only.value, list.value);
}
async function pickScope(all: boolean): Promise<void> {
  only.value = !all;
  await save();
}
async function add(raw: string): Promise<void> {
  list.value = withApp(list.value, raw);
  typed.value = "";
  await save();
}
async function onTick(name: string, on: boolean): Promise<void> {
  list.value = on ? withApp(list.value, name) : withoutApp(list.value, name);
  error.value = await saveApps(store, !only.value, list.value); // like remove: an empty list is kept
}
async function onFile(e: Event): Promise<void> {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  if (file) await add(file.name);
  input.value = "";
}
async function remove(i: number): Promise<void> {
  list.value = list.value.filter((_, j) => j !== i);
  error.value = await saveApps(store, !only.value, list.value); // an empty list is kept: the node reads it as "no apps chosen yet"
}
</script>

<template>
  <div :id="pid('app-list')" class="app-list">
    <fieldset class="app-list-fields" :disabled="props.disabled">
    <h4 v-if="!props.hideQuestion" :id="pid('app-list-q')">{{ APPS_QUESTION }}</h4>
    <div role="radiogroup" :aria-labelledby="props.labelledby || pid('app-list-q')">
      <label class="exit-row"><input type="radio" :name="pid('app-scope')" :id="pid('apps-only')" :checked="only" @change="pickScope(false)"><span class="exit-label-text">{{ APPS_ONLY }}</span></label>
      <label class="exit-row"><input type="radio" :name="pid('app-scope')" :id="pid('apps-all')" :checked="!only" @change="pickScope(true)"><span class="exit-label-text">{{ APPS_ALL }}</span></label>
    </div>
    <div v-if="only" :id="pid('app-editor')">
      <AppPicker v-if="pickable" :installed="installed" :chosen="list" :id-prefix="props.idPrefix" @toggle="onTick" />
      <button v-if="!typing" type="button" class="link-more" :id="pid('app-by-name')" @click="openByName">{{ APPS_ADD_BY_NAME }}</button>
      <form v-if="typing" class="app-add" @submit.prevent="add(typed)">
        <input :id="pid('app-name')" type="text" :aria-label="APPS_INPUT_LABEL" :placeholder="placeholder" v-model="typed" autocomplete="off" spellcheck="false">
        <button type="submit" class="btn btn-sm" :id="pid('app-add')">{{ APPS_ADD }}</button>
        <button v-if="os === 'windows'" type="button" class="btn btn-sm" :id="pid('app-browse')" @click="picker?.click()">{{ APPS_BROWSE }}</button>
        <input v-if="os === 'windows'" ref="picker" :id="pid('app-file')" type="file" accept=".exe" hidden @change="onFile">
      </form>
      <ul :id="pid('app-rows')" class="app-rows">
        <li v-for="(app, i) in list" :key="app" class="app-row">
          <span class="app-name">{{ app }}</span> <button type="button" class="link-more app-remove" @click="remove(i)">{{ APPS_REMOVE }}</button>
        </li>
      </ul>
      <p v-if="!ready" class="hint" :id="pid('app-need-one')">{{ props.needText }}</p>
    </div>
    </fieldset>
    <p v-if="error" :id="pid('app-error')" class="field-error-text" role="alert">{{ error }}</p>
  </div>
</template>
