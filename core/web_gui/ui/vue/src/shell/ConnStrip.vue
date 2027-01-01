<script setup lang="ts">
// The connection strip: `strip` — `null | { kind, text }` (`kind: "changed"` — the settings were changed in another tab).
import { computed } from "vue";
import type { Strip, StripViewKind } from "./conn.ts";
import { SHELL_RELOAD } from "./shell-texts.ts";

// `hasSession` — the page has a session or the window asks for one: the "token needed" strip is not shown.
const props = withDefaults(defineProps<{ strip?: Strip<StripViewKind> | null; hasSession?: boolean }>(), { strip: null, hasSession: false });
const shown = computed<Strip<StripViewKind> | null>(() => (props.hasSession && props.strip?.kind === "bad_token" ? null : props.strip));
defineEmits<{
  (e: "reload"): void;
}>();
</script>

<template>
  <div id="conn-strip" class="warn-strip" role="alert" :hidden="!shown">
    <template v-if="shown && shown.kind === 'changed'">
      {{ shown.text }}
      <button id="conn-strip-reload" type="button" class="btn btn-sm" @click="$emit('reload')">{{ SHELL_RELOAD }}</button>
    </template>
    <template v-else-if="shown">{{ shown.text }}</template>
  </div>
</template>
