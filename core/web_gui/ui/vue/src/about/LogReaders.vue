<script setup lang="ts">
// One town: the switch "Let members read this log" and the choice of the members. Each change is saved at once.
import { computed, inject, nextTick, ref, watch } from "vue";
import { netConfig, netName, stateOf } from "../core/slots.ts";
import { STORE_KEY } from "../core/store.ts";
import { onTvArrow } from "../home/tv-keys.ts";
import AudiencePicker from "../ports/AudiencePicker.vue";
import { audienceCandidatesWith, audienceOf } from "../ports/ports-view.ts";
import type { AudienceMode } from "../ports/ports-view.ts";
import { usePortsSave } from "../ports/use-ports-save.ts";
import { ABOUT_LOG_READERS, ABOUT_LOG_READERS_HINT, ABOUT_LOG_READERS_NOBODY, ABOUT_LOG_READERS_TOWNS_HINT } from "./about-texts.ts";
import { choiceOf } from "./log-readers.ts";

const props = defineProps<{ slotId: string; many: boolean }>();
const store = inject(STORE_KEY)!;
const { saving, save } = usePortsSave(store, () => props.slotId);

const loaded = computed(() => netConfig(store, props.slotId) !== null);
const readers = computed(() => netConfig(store, props.slotId)?.log?.readers ?? null);
const hint = computed(() => (props.many ? `${ABOUT_LOG_READERS_HINT} ${ABOUT_LOG_READERS_TOWNS_HINT}` : ABOUT_LOG_READERS_HINT));
const peers = computed(() => stateOf(store, props.slotId)?.peers);

const toggle = ref<HTMLInputElement | null>(null);
const on = ref(false);
const mode = ref<AudienceMode>("nodes");
const selected = ref<string[]>([]);
const error = ref("");
const candidates = computed(() => audienceCandidatesWith(peers.value, selected.value));

function sync(): void {
  const choice = choiceOf(readers.value, peers.value, selected.value);
  on.value = choice.on;
  mode.value = choice.mode;
  selected.value = choice.selected;
}
sync();
// A poll brings a new object each time, so compare the value. During a save the fields keep the choice of the user.
watch(() => JSON.stringify(readers.value), () => {
  if (!saving.value) sync();
});

// A field that is off during a save loses the focus. A TV remote would then start from the tabs again.
async function returnFocus(field: HTMLElement | null): Promise<void> {
  await nextTick();
  if (document.activeElement !== document.body) return;
  (field?.isConnected ? field : toggle.value)?.focus({ preventScroll: true });
}

// The fields return to the settings both after success and after a refusal.
async function write(value: "all" | string[] | null): Promise<void> {
  const field = document.activeElement as HTMLElement | null;
  error.value = "";
  await save({ "log.readers": value }, error, null);
  sync();
  await returnFocus(field);
}

function onToggle(ev: Event): void {
  on.value = (ev.target as HTMLInputElement).checked;
  mode.value = "nodes";
  selected.value = [];
  void write(on.value ? [] : null);
}

function choose(nextMode: AudienceMode, nextSelected: string[]): void {
  const value = audienceOf(nextMode, nextSelected, audienceCandidatesWith(peers.value, nextSelected));
  mode.value = nextMode;
  selected.value = nextSelected;
  void write(value);
}
</script>

<template>
  <div :id="'about-log-' + slotId">
    <h3 v-if="many" class="ui-subtitle">{{ netName(store.nets, slotId) }}</h3>
    <label class="toggle-inline log-readers-switch">
      <span class="toggle-inline-text">{{ ABOUT_LOG_READERS }}</span>
      <span class="toggle"><input :id="'about-log-readers-' + slotId" ref="toggle" type="checkbox" :checked="on" :disabled="saving || !loaded" @change="onToggle"><span class="toggle-track"></span></span>
    </label>
    <p class="hint">{{ hint }}</p>
    <fieldset v-if="on" class="log-readers-fields" :disabled="saving" @keydown.capture="onTvArrow">
      <AudiencePicker
        :mode="mode" :selected="selected" :id-prefix="'about-log-' + slotId + '-'" :candidates="candidates"
        @update:mode="choose($event, selected)" @update:selected="choose(mode, $event)"
      />
      <p v-if="mode === 'nodes' && !selected.length" class="hint log-readers-nobody">{{ ABOUT_LOG_READERS_NOBODY }}</p>
    </fieldset>
    <p class="field-error-text" role="alert" :hidden="!error">{{ error }}</p>
  </div>
</template>
