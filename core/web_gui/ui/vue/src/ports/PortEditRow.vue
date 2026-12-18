<script setup lang="ts">
// The editor row for an own shared port: name and audience.
import { computed, ref } from "vue";
import type { DevicePortConfig, PeerInfo, PortProto, PublishedPortConfig } from "../core/api-types.ts";
import AudiencePicker from "./AudiencePicker.vue";
import DeviceFields from "./DeviceFields.vue";
import type { PortSource } from "./ports-devices.ts";
import { audienceCandidatesWith, audienceOf } from "./ports-view.ts";
import type { AudienceMode } from "./ports-view.ts";
import type { PortAudience } from "./use-ports-actions.ts";
import { portKey } from "./ports-proto.ts";
import { PORTS_CANCEL, PORTS_NAME_PLACEHOLDER, PORTS_SAVE, portsEditTitleText } from "./ports-texts.ts";

// The editor of the name, the device and "shared with" under a row of "My published ports"; the fields are filled with the current entry.
const props = withDefaults(defineProps<{
  port: number;
  proto?: PortProto;
  entry: PublishedPortConfig | DevicePortConfig | undefined;
  peers: PeerInfo[];
  busy: boolean;
  error: string;
  save: (port: number, name: unknown, audience: PortAudience, proto: PortProto, address: string | null) => Promise<boolean>;
}>(), { proto: "tcp" });
const emit = defineEmits<{ (e: "cancel"): void; (e: "saved"): void }>();

const current = props.entry ? props.entry.for : "all";
const device = props.entry && "address" in props.entry ? props.entry.address : "";
const source = ref<PortSource>(device ? "device" : "this");
const address = ref<string>(device);
const nameValue = ref<string>(props.entry ? props.entry.name : "");
const mode = ref<AudienceMode>(current === "all" ? "all" : "nodes");
const selected = ref<string[]>(current === "all" ? [] : [...current]);
const candidates = computed(() => audienceCandidatesWith(props.peers, current === "all" ? [] : current));
const prefix = "port-edit-" + props.port + "-" + (props.proto === "udp" ? "udp-" : "");

async function submit(): Promise<void> {
  const audience = audienceOf(mode.value, selected.value, candidates.value);
  if (await props.save(props.port, nameValue.value, audience, props.proto, source.value === "device" ? address.value : null)) emit("saved");
}
</script>

<template>
  <tr>
    <td colspan="5">
      <div class="port-edit">
        <h3>{{ portsEditTitleText(port, proto) }}</h3>
        <DeviceFields v-model:source="source" v-model:address="address" :id-prefix="prefix" />
        <div class="row-inline">
          <input :id="prefix + 'name'" v-model="nameValue" type="text" class="input" maxlength="64" :placeholder="PORTS_NAME_PLACEHOLDER" :data-port-edit-name="portKey(proto, port)">
        </div>
        <AudiencePicker v-model:mode="mode" v-model:selected="selected" :id-prefix="prefix" :candidates="candidates" />
        <p class="field-error-text" role="alert" :hidden="!error">{{ error }}</p>
        <div class="row-inline">
          <button type="button" class="btn btn-primary btn-sm" data-port-edit-save :disabled="busy" @click="submit">{{ PORTS_SAVE }}</button>
          <button type="button" class="btn btn-sm" data-port-edit-cancel :disabled="busy" @click="emit('cancel')">{{ PORTS_CANCEL }}</button>
        </div>
      </div>
    </td>
  </tr>
</template>
