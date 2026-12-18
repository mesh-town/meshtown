<script setup lang="ts">
// "This computer" on Home: one line with the state and a link to Towns → This computer, where the name and the
// switch live. `bare` — the name field and the switch in place, without a card and title (step 3 of the setup).
import { computed, inject } from "vue";
import { STORE_KEY } from "../core/store.ts";
import { forDevice } from "../common/device.ts";
import NodeNameField from "./NodeNameField.vue";
import { HOME_COMPUTER_CHANGE, HOME_COMPUTER_TITLE, homeComputerAllow, homeComputerAppLine } from "./home-card-texts.ts";
import { exitServerHint } from "./home-words.ts";
import { netName } from "../core/slots.ts";
import { peersHash } from "../shell/nav.ts";
import { inAppPage } from "./browser/browser-setup.ts";
import { useHomeContext } from "./use-home.ts";
import Card from "../common/ui/Card.vue";
import Stack from "../common/ui/Stack.vue";

defineProps<{ bare?: boolean }>();
const inApp = inAppPage();
const store = inject(STORE_KEY)!;
const { form, exitServer, nameView, ...h } = useHomeContext(store);
const town = computed(() => netName(store.nets, store.lead));
const href = computed(() => peersHash(store.lead, "device"));

async function onToggle(ev: Event): Promise<void> {
  const box = ev.target as HTMLInputElement;
  const res = await h.saveExitServer(box.checked);
  box.checked = res === "saved" ? box.checked : exitServer.value.checked;
}
</script>

<template>
  <Card v-if="!bare" id="home-computer">
    <p id="home-computer-line" class="hint">
      {{ inApp ? homeComputerAppLine(town, nameView.value) : exitServerHint(exitServer.checked) }}
      <a class="quiet" id="home-computer-change" :href="href">{{ HOME_COMPUTER_CHANGE }}</a>
    </p>
  </Card>
  <Card v-else bare title-id="home-computer-title" :title="forDevice(HOME_COMPUTER_TITLE)">
    <Stack gap="m">
    <div id="home-name">
      <NodeNameField :with-save="inApp" />
    </div>
    <Stack v-if="!inApp" id="home-exit-server" gap="s">
      <label class="toggle-inline home-exit-toggle">
        <span class="toggle-inline-text">{{ homeComputerAllow(town) }}</span>
        <span class="toggle"><input type="checkbox" id="field-exit-enabled" :checked="exitServer.checked" :disabled="exitServer.readOnly" @change="onToggle"><span class="toggle-track"></span></span>
      </label>
      <p class="hint">{{ exitServer.hint }}</p>
      <p class="setting-desc cli-note" id="field-exit-enabled-cli-note" :hidden="!exitServer.cliNote">{{ exitServer.cliNote }}</p>
      <p class="field-status" :class="form.exitServerStatus.cls" id="field-exit-enabled-status" role="status" :hidden="!form.exitServerStatus.text">{{ form.exitServerStatus.text }}</p>
    </Stack>
    </Stack>
  </Card>
</template>
