<script setup lang="ts">
// The form that shares a local port or device with other members.
import { computed, ref } from "vue";
import type { PeerInfo, PortProto } from "../core/api-types.ts";
import { audienceCandidates, audienceOf, ownPortKind } from "./ports-view.ts";
import type { AudienceMode, OwnPorts } from "./ports-view.ts";
import type { PortAudience } from "./use-ports-actions.ts";
import AudiencePicker from "./AudiencePicker.vue";
import Stack from "../common/ui/Stack.vue";
import DeviceFields from "./DeviceFields.vue";
import { devicePortOf } from "./ports-devices.ts";
import type { PortSource } from "./ports-devices.ts";
import { PORTS_NAME_PLACEHOLDER, PORTS_OWN_WARNING, PORTS_PORT_PLACEHOLDER, PORTS_PROTO_BOTH, PORTS_PROTO_LABEL, PORTS_PROTO_TCP, PORTS_PROTO_UDP, PORTS_PUBLISH } from "./ports-texts.ts";

const props = defineProps<{
  busy: boolean;
  peers: PeerInfo[];
  ownPorts?: OwnPorts;
  publish: (port: unknown, name: unknown, audience: PortAudience, proto: PortProto | "both", address?: string) => Promise<boolean>;
}>();

const portValue = ref<string | number>("");
const nameValue = ref<string>("");
const proto = ref<PortProto | "both">("tcp");
const mode = ref<AudienceMode>("all");
const selected = ref<string[]>([]);
const source = ref<PortSource>("this");
const address = ref<string>("");
const candidates = computed(() => audienceCandidates(props.peers));

// A port of the node shared from this computer gives members what only this computer has. UDP does not reach it.
const ownWarning = computed<string | null>(() => {
  if (source.value !== "this" || proto.value === "udp") return null;
  const kind = ownPortKind(portValue.value, props.ownPorts ?? {});
  return kind === null ? null : PORTS_OWN_WARNING[kind];
});

function audience(): PortAudience {
  return audienceOf(mode.value, selected.value, candidates.value);
}

// The port of the device, when the address has one: it is the number that an empty field takes.
const portPlaceholder = computed<string>(() => {
  const port = source.value === "device" ? devicePortOf(address.value) : null;
  return port === null ? PORTS_PORT_PLACEHOLDER : String(port);
});

// A port of this computer goes without an address.
function publishNow(): Promise<boolean> {
  const args = [portValue.value, nameValue.value, audience(), proto.value] as const;
  return source.value === "device" ? props.publish(...args, address.value) : props.publish(...args);
}

async function add(): Promise<void> {
  if (!(await publishNow())) return;
  portValue.value = "";
  nameValue.value = "";
  proto.value = "tcp";
  mode.value = "all";
  selected.value = [];
  source.value = "this";
  address.value = "";
}
</script>

<template>
  <Stack gap="s">
    <DeviceFields v-model:source="source" v-model:address="address" id-prefix="port-add-" />
    <div class="row-inline">
      <input id="port-add-port" v-model="portValue" type="number" class="input input-port" min="1" max="65535" :placeholder="portPlaceholder" :aria-label="PORTS_PORT_PLACEHOLDER">
      <select id="port-add-proto" v-model="proto" class="input port-add-proto" :aria-label="PORTS_PROTO_LABEL">
        <option value="tcp">{{ PORTS_PROTO_TCP }}</option>
        <option value="udp">{{ PORTS_PROTO_UDP }}</option>
        <option value="both">{{ PORTS_PROTO_BOTH }}</option>
      </select>
      <input id="port-add-name" v-model="nameValue" type="text" class="input port-add-name" maxlength="64" :placeholder="PORTS_NAME_PLACEHOLDER">
      <button id="port-add-btn" type="button" class="btn btn-primary" :disabled="busy" @click="add">{{ PORTS_PUBLISH }}</button>
    </div>
    <p v-if="ownWarning" id="port-add-own-warning" class="hint warn" role="status">{{ ownWarning }}</p>
    <AudiencePicker v-model:mode="mode" v-model:selected="selected" id-prefix="port-add-" :candidates="candidates" />
  </Stack>
</template>
