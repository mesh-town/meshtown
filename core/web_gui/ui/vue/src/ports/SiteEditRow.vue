<script setup lang="ts">
// The editor row for an own shared site: ports and audience.
import { computed, ref } from "vue";
import type { PeerInfo, SiteConfig } from "../core/api-types.ts";
import Field from "../common/ui/Field.vue";
import AudiencePicker from "./AudiencePicker.vue";
import { audienceCandidatesWith, audienceOf } from "./ports-view.ts";
import type { AudienceMode } from "./ports-view.ts";
import { portsLine } from "./sites-view.ts";
import type { SiteInput } from "./sites-view.ts";
import { PORTS_CANCEL, PORTS_SAVE } from "./ports-texts.ts";
import { SITES_PORTS_LABEL, sitesEditTitleText } from "./sites-texts.ts";

// The editor of the ports and of "Shared with" under a row of "Sites I share". The name is the key and does not change.
const props = defineProps<{ name: string; ports: number[]; entry: SiteConfig | undefined; peers: PeerInfo[]; busy: boolean; error: string; save: (input: SiteInput) => Promise<boolean> }>();
const emit = defineEmits<{ (e: "cancel"): void; (e: "saved"): void }>();

const current = props.entry ? props.entry.for : "all";
const portsValue = ref<string>(portsLine(props.entry ? props.entry.ports : props.ports));
const mode = ref<AudienceMode>(current === "all" ? "all" : "nodes");
const selected = ref<string[]>(current === "all" ? [] : [...current]);
const candidates = computed(() => audienceCandidatesWith(props.peers, current === "all" ? [] : current));
const prefix = "site-edit-" + props.name + "-";

async function submit(): Promise<void> {
  const audience = audienceOf(mode.value, selected.value, candidates.value);
  if (await props.save({ name: props.name, ports: portsValue.value, audience })) emit("saved");
}
</script>

<template>
  <tr>
    <td colspan="5">
      <div class="port-edit">
        <h3>{{ sitesEditTitleText(name) }}</h3>
        <Field :label="SITES_PORTS_LABEL" :for-id="prefix + 'ports'">
          <input :id="prefix + 'ports'" v-model="portsValue" type="text" class="input" autocomplete="off" :data-site-edit-ports="name">
        </Field>
        <AudiencePicker v-model:mode="mode" v-model:selected="selected" :id-prefix="prefix" :candidates="candidates" />
        <p class="field-error-text" role="alert" :hidden="!error">{{ error }}</p>
        <div class="row-inline">
          <button type="button" class="btn btn-primary btn-sm" data-site-edit-save :disabled="busy" @click="submit">{{ PORTS_SAVE }}</button>
          <button type="button" class="btn btn-sm" data-site-edit-cancel :disabled="busy" @click="emit('cancel')">{{ PORTS_CANCEL }}</button>
        </div>
      </div>
    </td>
  </tr>
</template>
