<script setup lang="ts">
// The form that shares a site with other members.
import { computed, ref } from "vue";
import type { PeerInfo } from "../core/api-types.ts";
import Field from "../common/ui/Field.vue";
import Stack from "../common/ui/Stack.vue";
import AudiencePicker from "./AudiencePicker.vue";
import { audienceCandidates, audienceOf } from "./ports-view.ts";
import type { AudienceMode } from "./ports-view.ts";
import type { SiteAudience, SiteInput } from "./sites-view.ts";
import { SITES_NAME_LABEL, SITES_NAME_PLACEHOLDER, SITES_PORTS_DEFAULT, SITES_PORTS_LABEL, SITES_SHARE } from "./sites-texts.ts";

// The form "Share site": the name, the ports and the audience. No audience is chosen at the start, so the page asks for a choice.
const props = defineProps<{ busy: boolean; peers: PeerInfo[]; share: (input: SiteInput) => Promise<boolean> }>();

const nameValue = ref<string>("");
const portsValue = ref<string>(SITES_PORTS_DEFAULT);
const mode = ref<AudienceMode>("none");
const selected = ref<string[]>([]);
const candidates = computed(() => audienceCandidates(props.peers));

const audience = (): SiteAudience => (mode.value === "none" ? null : audienceOf(mode.value, selected.value, candidates.value));

// A success clears the form; a refusal leaves it as it was.
async function add(): Promise<void> {
  if (!(await props.share({ name: nameValue.value, ports: portsValue.value, audience: audience() }))) return;
  nameValue.value = "";
  portsValue.value = SITES_PORTS_DEFAULT;
  mode.value = "none";
  selected.value = [];
}
</script>

<template>
  <Stack gap="s">
    <Field :label="SITES_NAME_LABEL" for-id="site-add-name">
      <input id="site-add-name" v-model="nameValue" type="text" class="input" maxlength="253" autocomplete="off" autocapitalize="off" spellcheck="false" :placeholder="SITES_NAME_PLACEHOLDER">
    </Field>
    <Field :label="SITES_PORTS_LABEL" for-id="site-add-ports">
      <input id="site-add-ports" v-model="portsValue" type="text" class="input" autocomplete="off">
    </Field>
    <AudiencePicker v-model:mode="mode" v-model:selected="selected" id-prefix="site-add-" :candidates="candidates" />
    <div class="row-inline">
      <button id="site-add-btn" type="button" class="btn btn-primary" :disabled="busy" @click="add">{{ SITES_SHARE }}</button>
    </div>
  </Stack>
</template>
