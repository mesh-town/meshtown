<script setup lang="ts">
// The installed apps as rows with a checkbox each, narrowed by a search field. It only reports ticks; the parent keeps the list.
import { computed, ref } from "vue";
import { APPS_FIND_LABEL, APPS_FIND_NONE } from "../../common/pac-texts.ts";
import { hasApp } from "../app-list.ts";
import type { InstalledApp } from "../app-list.ts";

const props = withDefaults(defineProps<{ installed: InstalledApp[]; chosen: string[]; idPrefix?: string }>(), { idPrefix: "" });
const emit = defineEmits<{ toggle: [name: string, on: boolean] }>();
const query = ref("");
const shown = computed(() => {
  const q = query.value.trim().toLowerCase();
  return props.installed.filter((a) => a.name.toLowerCase().includes(q));
});
function onTick(name: string, e: Event): void {
  emit("toggle", name, (e.target as HTMLInputElement).checked);
}
</script>

<template>
  <div class="app-picker">
    <input :id="idPrefix + 'app-find'" type="search" :aria-label="APPS_FIND_LABEL" :placeholder="APPS_FIND_LABEL" v-model="query" autocomplete="off" spellcheck="false">
    <ul :id="idPrefix + 'app-installed'" class="app-rows app-installed">
      <li v-for="app in shown" :key="app.path || app.name" class="app-pick-row">
        <label><input type="checkbox" :checked="hasApp(chosen, app.name)" @change="onTick(app.name, $event)"> <span class="app-pick-name">{{ app.name }}</span></label>
      </li>
    </ul>
    <p v-if="shown.length === 0" class="hint">{{ APPS_FIND_NONE }}</p>
  </div>
</template>
