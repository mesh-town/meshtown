<script setup lang="ts">
// "Internal network for exit users": the sites and address ranges that exit users can open on this network.
// One entry on each line; the node checks the entries.
import Field from "../common/ui/Field.vue";
import Stack from "../common/ui/Stack.vue";
import { computed, inject, ref, watch } from "vue";
import { api } from "../core/api.ts";
import { fieldErrorText, saveSlotFields } from "../core/save-config.ts";
import { netConfig } from "../core/slots.ts";
import { STORE_KEY } from "../core/store.ts";
import type { ConfigDocument } from "../core/api-types.ts";
import type { FieldStatus } from "../home/home-actions.ts";
import { HOME_SAVED } from "../home/home-flow-texts.ts";
import { configFieldAccess } from "../home/home-view.ts";
import { getPath } from "../settings/settings-fields.ts";
import { PEERS_NO_STORE } from "./peers-texts.ts";
import {
  EXIT_INTERNAL_FORMAT,
  EXIT_INTERNAL_HINT,
  EXIT_INTERNAL_IFACE,
  EXIT_INTERNAL_LABEL,
  EXIT_INTERNAL_RISK,
  EXIT_INTERNAL_SAVE,
  exitInternalAddText,
  exitInternalUncoveredText,
  type UncoveredSite,
} from "./exit-internal-texts.ts";

const PATH = "exit.internal_net";
const props = withDefaults(defineProps<{ slot: string; idSuffix?: string }>(), { idSuffix: "" });
const ids = computed(() => ({
  area: `you-exit-internal${props.idSuffix}`,
  save: `you-exit-internal-save${props.idSuffix}`,
  status: `you-exit-internal-status${props.idSuffix}`,
}));
const store = inject(STORE_KEY);
if (!store) throw new Error(PEERS_NO_STORE);

const NO_STATUS: FieldStatus = { text: "", cls: "" };
const meta = computed(() => (props.slot === "main" ? store.configMeta : (store.slots[props.slot]?.configMeta ?? null)));
const access = computed(() => configFieldAccess(meta.value, PATH));
const saved = computed(() => {
  const v = getPath(netConfig(store, props.slot) as ConfigDocument | null, PATH);
  return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
});
const ifaceChosen = computed(() => {
  const v = getPath(netConfig(store, props.slot) as ConfigDocument | null, "exit.interface");
  return typeof v === "string" && v !== "";
});
const text = ref(saved.value.join("\n"));
const status = ref<FieldStatus>(NO_STATUS);
// A new saved list (a reload, a change from another tab) replaces the text; a refused save keeps what was typed.
watch(saved, (list) => { text.value = list.join("\n"); });

const uncovered = ref<UncoveredSite[]>([]);

const lines = (): string[] => text.value.split("\n").map((l) => l.trim()).filter((l) => l !== "");

async function onSave(): Promise<void> {
  const changes = { [PATH]: lines() };
  const res = await saveSlotFields(store!, props.slot, changes);
  status.value = res.ok ? { text: HOME_SAVED, cls: "saved" } : { text: fieldErrorText(res.error, changes), cls: "field-error-text" };
  uncovered.value = res.ok ? await checkList(changes[PATH]) : [];
}

// Appends the range as one line, without saving; the range covers every warning that names it.
function addRange(site: UncoveredSite): void {
  if (!lines().includes(site.range)) {
    const sep = text.value === "" || text.value.endsWith("\n") ? "" : "\n";
    text.value = `${text.value}${sep}${site.range}`;
  }
  uncovered.value = uncovered.value.filter((u) => u.range !== site.range);
}

// Sites of the list with a private address that no range covers; a failed check shows nothing.
async function checkList(entries: string[]): Promise<UncoveredSite[]> {
  try {
    const res = await api<{ uncovered?: UncoveredSite[] }>("POST", "/api/exit-internal/check", { entries });
    return res.uncovered ?? [];
  } catch {
    return [];
  }
}
</script>

<template>
  <Stack gap="s">
    <Field :label="EXIT_INTERNAL_LABEL" :for-id="ids.area" :hint="EXIT_INTERNAL_HINT">
      <textarea :id="ids.area" v-model="text" class="input" rows="4" spellcheck="false" :disabled="access.readOnly"></textarea>
    </Field>
    <p class="hint">{{ EXIT_INTERNAL_FORMAT }}</p>
    <p class="hint warn">{{ EXIT_INTERNAL_RISK }}</p>
    <p v-if="ifaceChosen" class="hint warn">{{ EXIT_INTERNAL_IFACE }}</p>
    <button :id="ids.save" type="button" class="btn" :disabled="access.readOnly" @click="onSave">{{ EXIT_INTERNAL_SAVE }}</button>
    <div v-for="site in uncovered" :key="site.name + site.address">
      <p class="hint warn you-exit-internal-uncovered">{{ exitInternalUncoveredText(site) }}</p>
      <button type="button" class="btn btn-sm you-exit-internal-add" :disabled="access.readOnly" @click="addRange(site)">{{ exitInternalAddText(site) }}</button>
    </div>
    <p class="field-status" :class="status.cls" :id="ids.status" role="status" :hidden="!status.text">{{ status.text }}</p>
  </Stack>
</template>
